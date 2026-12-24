//! I1, I5 to I8, I10 and P1. Folders are temporary; the clock and `Pages` come from outside.
use super::{fixture::Home, places::{Look, OnDisk, Open}, read::{self, Pages, Reader}, settings::Folder, take::{self, Taken, Waits}, write, Code, Failure, Shared};
use harvest_core::{
    model::{self, ids::DocumentId, Model, State, WriteError},
    file::ledger,
    pdf::{Engine, Page, PdfError},
    sweep::{Item, Stamp},
};
use harvest_synth::{make, Made, Plan, Shape};
use sha2::{Digest, Sha256};
use std::{cell::Cell, collections::BTreeMap, fs, io::{self, Read, Write}, path::{Path, PathBuf}, sync::{mpsc, Mutex}};

fn engine() -> Engine {
    let (target, name) = if cfg!(windows) { ("x86_64-pc-windows-msvc", "pdfium.dll") } else { ("aarch64-apple-darwin", "libpdfium.dylib") };
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name));
    Engine::load(&path).expect("PDFium is there: python3 tools/fetch_pdfium.py")
}
fn statement(shape: Shape, card: u64, month: u8, lines: usize) -> Made {
    make(&Plan { shape, seed: card, closing: (2025, month, 20), lines, flaws: vec![], traits: vec![] })
}
fn hash(bytes: &[u8]) -> [u8; 32] { Sha256::digest(bytes).into() }
fn inbox(home: &Home) -> OnDisk { OnDisk { root: home.inbox(), inbox: true } }
fn put(home: &Home, name: &str, bytes: &[u8]) { fs::write(home.inbox().join(name), bytes).expect("writes") }
/// Two sweeps, ten seconds apart.
fn sweep_twice(home: &Home, shared: &Shared, folder: &dyn Look, settling: &mut Waits) -> Vec<(String, Taken)> {
    let mut taken = take::sweep(shared, Folder::Inbox, folder, settling).taken;
    home.pass(10);
    taken.extend(take::sweep(shared, Folder::Inbox, folder, settling).taken);
    taken
}
fn take_all(home: &Home, shared: &Shared) -> Vec<(String, Taken)> { sweep_twice(home, shared, &inbox(home), &mut Waits::default()) }
fn read_all(shared: &Shared, pages: &dyn Pages) {
    let mut reader = Reader::default();
    for _ in 0..500 {
        if !reader.step(shared, pages) { return; }
    }
    panic!("the reader does not come to an end");
}
/// Everything under a folder: bytes and time changed.
fn tree(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("lists").map(|e| e.expect("entry")) {
        if entry.path().is_dir() { out.extend(tree(&entry.path())); continue; }
        out.insert(entry.path(), (fs::read(entry.path()).expect("reads"), entry.metadata().expect("is").modified().expect("a time")));
    }
    out
}
fn states(home: &Home) -> Vec<(String, State)> { home.look(|m| m.documents().into_iter().map(|d| (d.name, d.state)).collect()) }
fn filed(home: &Home) -> usize { states(home).iter().filter(|s| matches!(s.1, State::In(_))).count() }
fn refused_as(home: &Home, what: &str) -> usize { states(home).iter().filter(|s| matches!(&s.1, State::Refused { name, .. } if name == what)).count() }
fn total(home: &Home) -> i64 { home.look(|m| m.year_totals(2025).expect("totals").values().map(|t| t.1.cents()).sum()) }
fn truth(made: &Made) -> i64 { made.truth.lines.iter().map(|l| l.cents.value).sum() }

#[test]
fn i1_sixty_mixed_files_give_fifty_five_documents_and_the_generators_totals() {
    let home = Home::new();
    let mut wanted = 0;
    // From March: the invented one-date statement of February would overlap it.
    for month in 3..9 {
        for (shape, card) in [(Shape::TwoDateCard, 1), (Shape::OneDateCard, 2)] {
            let made = statement(shape, card, month, 9);
            wanted += truth(&made);
            put(&home, &format!("card {card} {month:02}.pdf"), &made.pdf);
        }
    }
    for n in 0..43 {
        let bytes = if n % 2 == 0 { format!("invented note {n}").into_bytes() } else { [b"\x89PNG\r\n\x1a\n".as_slice(), &[0, n]].concat() };
        put(&home, &format!("file {n}"), &bytes);
    }
    for n in 0..5 {
        let original = fs::read(home.inbox().join(format!("file {n}"))).expect("reads");
        put(&home, &format!("file {n} (1)"), &original);
    }
    let before = tree(&home.inbox());
    let shared = home.shared();
    take::start(&shared);
    let taken = take_all(&home, &shared);
    assert_eq!(taken.len(), 60);
    assert_eq!(taken.iter().filter(|t| matches!(t.1, Taken::Stored(_))).count(), 55);
    assert_eq!(taken.iter().filter(|t| matches!(t.1, Taken::Here(_))).count(), 5);
    assert_eq!(states(&home).len(), 55);
    read_all(&shared, &engine());
    assert_eq!(filed(&home), 12, "{:?}", states(&home));
    assert_eq!(total(&home), wanted);
    assert!(tree(&home.inbox()) == before, "the folder is as it was");
    // All seen: nothing is read again.
    assert!(take_all(&home, &shared).is_empty());
}

/// A folder whose file grows once while it is read, or is held by a writer.
struct Busy { folder: OnDisk, grows: Mutex<bool>, held: Mutex<bool> }
struct Growing { file: Box<dyn Open>, then: PathBuf }
impl Read for Growing {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read(buffer)?;
        if n == 0 && !self.then.as_os_str().is_empty() {
            fs::OpenOptions::new().append(true).open(&self.then)?.write_all(b" and the end")?;
            self.then = PathBuf::new();
        }
        Ok(n)
    }
}
impl Open for Growing {
    fn stamp(&self) -> io::Result<Stamp> { self.file.stamp() }
}
impl Look for Busy {
    fn list(&self, at: &str) -> io::Result<Vec<Item>> { self.folder.list(at) }
    fn open(&self, at: &str) -> io::Result<Box<dyn Open>> {
        let file = self.folder.open(at)?;
        if !std::mem::take(&mut *self.grows.lock().expect("free")) { return Ok(file); }
        Ok(Box::new(Growing { file, then: self.folder.root.join(at) }))
    }
    fn writing(&self, _: &str) -> bool { *self.held.lock().expect("free") }
}

#[test]
fn i5_a_file_held_or_changed_while_read_is_taken_once_with_its_final_bytes() {
    let home = Home::new();
    let shared = home.shared();
    put(&home, "a.txt", b"the beginning");
    let folder = Busy { folder: inbox(&home), grows: Mutex::new(false), held: Mutex::new(true) };
    let mut settling = Waits::default();
    assert_eq!(sweep_twice(&home, &shared, &folder, &mut settling), [("a.txt".to_owned(), Taken::Not(Code::InUse))]);
    *folder.held.lock().expect("free") = false;
    *folder.grows.lock().expect("free") = true;
    assert_eq!(take::sweep(&shared, Folder::Inbox, &folder, &mut settling).taken, [("a.txt".to_owned(), Taken::Later)]);
    assert!(states(&home).is_empty());
    // It has another size now, so it stands still again first.
    let taken = sweep_twice(&home, &shared, &folder, &mut settling);
    let end = hash(b"the beginning and the end");
    assert_eq!(taken, [("a.txt".to_owned(), Taken::Stored(end))]);
    assert_eq!(states(&home).len(), 1);
    assert_eq!(home.docs.get(&end).expect("stored").name, "a.txt");
}

#[test]
fn i5_each_kind_that_is_not_taken_gives_its_code_and_no_document() {
    let home = Home::new();
    let shared = home.shared();
    let link: &[u8] = &[0x4c, 0, 0, 0, 1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46];
    let cases: [(&str, &[u8], Code); 5] = [
        ("empty.pdf", b"", Code::Empty), ("a.zip", b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0", Code::Archive),
        ("run.pdf", b"MZ\0\0", Code::Program), ("to.pdf", link, Code::Shortcut), ("sheet.gsheet", b"{}", Code::GoogleLink),
    ];
    for (name, bytes, _) in cases { put(&home, name, bytes); }
    let large = fs::File::create(home.inbox().join("large.pdf")).expect("makes");
    large.set_len(harvest_core::docs::LIMIT as u64 + 1).expect("grows");
    // Windows says a file held open for writing is in use.
    drop(large);
    let taken: BTreeMap<String, Taken> = take_all(&home, &shared).into_iter().collect();
    for (name, _, code) in cases { assert_eq!(taken[name], Taken::Not(code), "{name}"); }
    assert_eq!(taken["large.pdf"], Taken::Not(Code::TooBig));
    assert!(states(&home).is_empty());
    assert!(take_all(&home, &shared).is_empty(), "each is remembered");
}

#[cfg(unix)]
#[test]
fn i5_a_link_to_a_folder_outside_is_not_entered() {
    let home = Home::new();
    let shared = home.shared();
    let outside = home.dir.path().join("outside");
    fs::create_dir(&outside).expect("makes");
    fs::write(outside.join("theirs.txt"), b"not in the inbox").expect("writes");
    std::os::unix::fs::symlink(&outside, home.inbox().join("to outside")).expect("links");
    std::os::unix::fs::symlink(outside.join("theirs.txt"), home.inbox().join("to a file")).expect("links");
    assert!(take_all(&home, &shared).is_empty());
    assert!(inbox(&home).open("to a file").is_err());
    assert!(inbox(&home).open("../outside/theirs.txt").is_err());
}

#[test]
fn a_folder_that_is_gone_is_said_and_forgets_nothing() {
    let home = Home::new();
    let shared = home.shared();
    put(&home, "a.txt", b"one");
    take_all(&home, &shared);
    let gone = OnDisk { root: home.dir.path().join("not there"), inbox: false };
    let swept = take::sweep(&shared, Folder::Inbox, &gone, &mut Waits::default());
    assert_eq!((swept.state, swept.taken.len()), (Some(Code::FolderMissing), 0));
    assert!(take_all(&home, &shared).is_empty());
    // Removed from a folder that lists: forgotten, and the document stays.
    fs::remove_file(home.inbox().join("a.txt")).expect("removes");
    take_all(&home, &shared);
    assert!(super::locked(&shared.seen).folder(Folder::Inbox).is_empty());
    assert_eq!(states(&home).len(), 1);
}

#[test]
fn i6_a_lost_seen_reads_all_again_and_adds_no_row() {
    let mut home = Home::new();
    put(&home, "a.txt", b"one");
    take_all(&home, &home.shared());
    let rows = home.look(|m| m.records().len());
    fs::remove_file(home.dir.path().join("records/seen.sealed")).expect("removes");
    home.restart();
    assert_eq!(take_all(&home, &home.shared()), [("a.txt".to_owned(), Taken::Here(hash(b"one")))]);
    assert_eq!(home.look(|m| m.records().len()), rows);
}

#[test]
fn i6_a_deleted_sealed_file_comes_back_from_the_unchanged_file_without_a_click() {
    let mut home = Home::new();
    put(&home, "a.txt", b"one");
    take_all(&home, &home.shared());
    let store = home.dir.path().join("records/documents");
    for file in fs::read_dir(&store).expect("lists") { fs::remove_file(file.expect("entry").path()).expect("removes"); }
    home.restart();
    let shared = home.shared();
    take::start(&shared);
    assert!(super::locked(&shared.missing).contains(&hash(b"one")));
    assert_eq!(take_all(&home, &shared), [("a.txt".to_owned(), Taken::Here(hash(b"one")))]);
    assert_eq!(home.docs.get(&hash(b"one")).expect("back").bytes, b"one");
    assert!(super::locked(&shared.missing).is_empty());
}

#[test]
fn a_sealed_file_without_a_record_gets_one_at_the_start_with_its_name_and_date() {
    let home = Home::new();
    home.docs.put(&hash(b"left behind"), b"left behind".to_vec(), "old.txt", 1_700_000_000).expect("puts");
    let shared = home.shared();
    take::start(&shared);
    let row = home.look(|m| m.documents().remove(0));
    assert_eq!((row.name.as_str(), row.added.0, row.bytes), ("old.txt", 1_700_000_000, 11));
    assert!(take::known(&shared, hash(b"left behind")));
}

#[test]
fn i6_a_later_reader_takes_up_what_the_earlier_one_could_not() {
    let home = Home::new();
    let shared = home.shared();
    put(&home, "a.pdf", b"%PDF-1.4 invented, no statement");
    take_all(&home, &shared);
    let mut reader = Reader::default();
    let pages = engine();
    while reader.step(&shared, &pages) {}
    assert_eq!(refused_as(&home, "damaged"), 1);
    let rows = home.look(|m| m.records().len());
    while Reader::default().step(&shared, &pages) {}
    assert_eq!(home.look(|m| m.records().len()), rows, "not again for the same version");
    home.look(|m| m.pretend_reader_version(harvest_core::read::VERSION + 1));
    let mut later = Reader::of(harvest_core::read::VERSION + 1);
    while later.step(&shared, &pages) {}
    assert_eq!(home.look(|m| m.documents()[0].read_by), Some(harvest_core::read::VERSION + 1));
}

/// What answering "a new account" does.
fn open_account(home: &Home, shared: &Shared, name: &str) {
    let row = home.look(|m| m.documents().into_iter().find(|d| d.name == name).expect("listed"));
    let sealed = home.docs.get(&row.id.sha256()).expect("stored");
    let reading = harvest_core::read::read(&engine().pages(&sealed.bytes).expect("pages")).expect("reads");
    let file = model::File { sha256: row.id.sha256(), name: &row.name, bytes: row.bytes, media_type: &row.media_type, pages: None };
    let intake = model::Intake { file, reading: &reading, account: model::Account::New, pairs: &[], accepted: None, click: None };
    home.look(|m| write(m, 0, super::commit, |m, cx| model::statement_change(m, &intake, cx))).expect("files");
    shared.changed.store(true, std::sync::atomic::Ordering::Relaxed);
}

#[test]
fn i7_three_cards_of_one_layout_ask_once_for_each_new_ending() {
    let home = Home::new();
    let shared = home.shared();
    for card in 1..4 {
        for month in 1..13 {
            put(&home, &format!("card {card} month {month:02}.pdf"), &statement(Shape::TwoDateCard, card, month, 5).pdf);
        }
    }
    take_all(&home, &shared);
    let pages = engine();
    let mut reader = Reader::default();
    while reader.step(&shared, &pages) {}
    let mut asked = 0;
    while let Some(name) = states(&home).iter().find(|s| matches!(&s.1, State::Refused { name, .. } if name == "which-account")).map(|s| s.0.clone()) {
        asked += 1;
        assert!(asked <= 2, "{asked} questions");
        open_account(&home, &shared, &name);
        while reader.step(&shared, &pages) {}
    }
    assert_eq!((asked, filed(&home)), (2, 36), "{:?}", states(&home));
}

#[test]
fn i8_a_corrected_statement_is_asked_about_and_the_next_month_is_not() {
    let home = Home::new();
    let shared = home.shared();
    let mut settling = Waits::default();
    let pages = engine();
    let first = statement(Shape::TwoDateCard, 1, 3, 5);
    put(&home, "card.pdf", &first.pdf);
    sweep_twice(&home, &shared, &inbox(&home), &mut settling);
    read_all(&shared, &pages);
    assert_eq!(total(&home), truth(&first));
    // The same card and month with a charge more: another invented seed that prints the same ending.
    let ending = |m: &Made| m.truth.account.as_ref().expect("an ending").value.clone();
    let corrected = (2..).map(|seed| statement(Shape::TwoDateCard, seed, 3, 6)).find(|m| ending(m) == ending(&first)).expect("one");
    put(&home, "card.pdf", &corrected.pdf);
    home.pass(1);
    sweep_twice(&home, &shared, &inbox(&home), &mut settling);
    read_all(&shared, &pages);
    assert_eq!((refused_as(&home, "replaces-statement"), filed(&home)), (1, 1), "{:?}", states(&home));
    assert_eq!(total(&home), truth(&first), "unchanged until he answers");
    let next = statement(Shape::TwoDateCard, 1, 4, 5);
    put(&home, "card.pdf", &next.pdf);
    sweep_twice(&home, &shared, &inbox(&home), &mut settling);
    read_all(&shared, &pages);
    assert_eq!((refused_as(&home, "replaces-statement"), filed(&home)), (1, 2), "{:?}", states(&home));
    assert_eq!(total(&home), truth(&first) + truth(&next));
}

/// Panics on a file that says so, waits on another, and reads the rest.
struct Faulty { real: Engine, wait: Mutex<mpsc::Receiver<()>>, began: mpsc::Sender<()> }
impl Pages for Faulty {
    fn pages(&self, pdf: &[u8]) -> Result<Vec<Page>, PdfError> {
        assert!(!pdf.ends_with(b"panic"), "an invented fault");
        if pdf.ends_with(b"wait") {
            let _ = self.began.send(());
            let _ = self.wait.lock().expect("free").recv();
        }
        self.real.pages(pdf)
    }
}
fn faulty() -> (Faulty, mpsc::Sender<()>, mpsc::Receiver<()>) {
    let ((release, wait), (began, begun)) = (mpsc::channel(), mpsc::channel());
    (Faulty { real: engine(), wait: Mutex::new(wait), began }, release, begun)
}

#[test]
fn p1_a_reader_that_panics_sets_the_file_aside_and_reads_the_next() {
    let home = Home::new();
    let shared = home.shared();
    put(&home, "a.pdf", b"%PDF- panic");
    put(&home, "b.pdf", &statement(Shape::TwoDateCard, 1, 3, 5).pdf);
    take_all(&home, &shared);
    read_all(&shared, &faulty().0);
    assert_eq!((refused_as(&home, "reader-stopped"), filed(&home)), (1, 1), "{:?}", states(&home));
}

/// Starts a read that does not return, does `then` while it is in hand, and lets it go without
/// writing anything, as a process that ends would.
fn hanging_read(home: &Home, shared: &Shared, then: impl FnOnce()) {
    let (pages, release, begun) = faulty();
    std::thread::scope(|scope| {
        let thread = scope.spawn(move || Reader::default().step(shared, &pages));
        begun.recv().expect("the read began");
        then();
        let model = home.held.0.lock().expect("free").take();
        let mark = fs::read(home.dir.path().join("records/reading.sealed")).expect("a mark");
        release.send(()).expect("releases");
        thread.join().expect("ends");
        *home.held.0.lock().expect("free") = model;
        fs::write(home.dir.path().join("records/reading.sealed"), mark).expect("as the end found it");
    });
}

#[test]
fn p1_a_read_over_sixty_seconds_is_said_and_set_aside_at_the_next_start() {
    let mut home = Home::new();
    put(&home, "a.pdf", b"%PDF- wait");
    let shared = home.shared();
    take_all(&home, &shared);
    hanging_read(&home, &shared, || {
        home.pass(60);
        assert!(!read::stuck(&shared));
        home.pass(1);
        assert!(read::stuck(&shared));
        // Files are still stored meanwhile.
        put(&home, "b.txt", b"one");
        assert_eq!(take_all(&home, &shared).len(), 1);
        read::close(&shared);
    });
    home.restart();
    read_all(&home.shared(), &faulty().0);
    assert_eq!(refused_as(&home, "reader-stopped"), 1, "{:?}", states(&home));
}

#[test]
fn p1_a_crash_counts_twice_and_an_ordinary_close_never() {
    for (closes, stopped) in [(true, 0), (false, 1)] {
        let mut home = Home::new();
        put(&home, "a.pdf", b"%PDF- wait");
        take_all(&home, &home.shared());
        for _ in 0..2 {
            let shared = home.shared();
            hanging_read(&home, &shared, || if closes { read::close(&shared) });
            home.restart();
        }
        let (pages, release, _begun) = faulty();
        drop(release);
        read_all(&home.shared(), &pages);
        assert_eq!((refused_as(&home, "reader-stopped"), refused_as(&home, "damaged")), (stopped, 1 - stopped), "closes: {closes}");
    }
}

thread_local!(static CALLS: Cell<u32> = const { Cell::new(0) });
fn first() -> bool { CALLS.with(|c| { c.set(c.get() + 1); c.get() == 1 }) }
fn stale_once(m: &mut ledger::Books, b: model::Built) -> Result<i64, WriteError> {
    if first() { return Err(WriteError::Stale); }
    super::commit(m, b)
}
fn reject_once(m: &mut ledger::Books, b: model::Built) -> Result<i64, WriteError> {
    if first() { return Err(WriteError::Rejected(vec![model::Breach { rule: model::Rule::Shape("OneFact"), node: String::new(), message: "" }])); }
    super::commit(m, b)
}
fn broken(_: &mut ledger::Books, _: model::Built) -> Result<i64, WriteError> { Err(WriteError::Broken) }
fn full(_: &mut ledger::Books, _: model::Built) -> Result<i64, WriteError> {
    let e = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
    Err(WriteError::Journal(e.into()))
}

#[test]
fn i10_stale_builds_again_once_and_broken_or_a_full_disk_stops() {
    let home = Home::new();
    let id = hash(b"x");
    let change = |m: &Model, cx: &mut model::Context| model::store_change(m, &model::File { sha256: id, name: "x", bytes: 1, media_type: "text/plain", pages: None }, cx);
    assert_eq!(home.look(|m| write(m, 0, |_, _| Err(WriteError::Stale), change)), Err(Failure::Broken));
    assert_eq!(home.look(|m| write(m, 0, broken, change)), Err(Failure::Broken));
    assert_eq!(home.look(|m| write(m, 0, full, change)), Err(Failure::Full));
    CALLS.set(0);
    assert_eq!(home.look(|m| write(m, 0, reject_once, change)), Err(Failure::Rejected("OneFact")));
    CALLS.set(0);
    assert_eq!(home.look(|m| write(m, 0, stale_once, change)), Ok(Some(None)));
    assert!(home.look(|m| m.document(&DocumentId::of(&id)).is_ok()));
    for (commit, code) in [(full as super::Commit, Code::DiskFull), (broken, Code::Io)] {
        let mut shared = home.shared();
        shared.commit = commit;
        put(&home, "a.txt", format!("{code:?}").as_bytes());
        put(&home, "b.txt", b"another");
        let taken = take_all(&home, &shared);
        assert_eq!(taken, [("a.txt".to_owned(), Taken::Halt(code))]);
        assert_eq!(shared.trouble(), Some(code));
        assert!(!Reader::default().step(&shared, &engine()), "nothing more is written");
        shared.set_trouble(None);
        assert_eq!(shared.trouble(), (code == Code::Io).then_some(code), "only a restart mends broken records");
    }
}

#[test]
fn i10_a_rejected_filing_is_kept_as_the_rule_it_failed() {
    let home = Home::new();
    let mut shared = home.shared();
    put(&home, "a.pdf", &statement(Shape::TwoDateCard, 1, 3, 5).pdf);
    take_all(&home, &shared);
    shared.commit = reject_once;
    CALLS.set(0);
    read_all(&shared, &engine());
    assert_eq!(refused_as(&home, "rule-one-fact"), 1, "{:?}", states(&home));
}

#[test]
fn a_missing_document_is_read_once_it_is_back() {
    let home = Home::new();
    let shared = home.shared();
    put(&home, "a.pdf", &statement(Shape::TwoDateCard, 1, 3, 5).pdf);
    take_all(&home, &shared);
    let store = home.dir.path().join("records/documents");
    for file in fs::read_dir(&store).expect("lists") { fs::remove_file(file.expect("entry").path()).expect("removes"); }
    let pages = engine();
    let mut reader = Reader::default();
    while reader.step(&shared, &pages) {}
    assert_eq!((filed(&home), super::locked(&shared.missing).len()), (0, 1));
    take_all(&home, &shared);
    while reader.step(&shared, &pages) {}
    assert_eq!(filed(&home), 1, "{:?}", states(&home));
}

/// I9, the one-job rule: however many threads ask, one job is with the worker.
#[test]
fn i9_intake_threads_have_one_job_at_the_worker() {
    use std::sync::{atomic::{AtomicU32, Ordering}, Arc};
    struct Counting { held: super::fixture::Held, now: Arc<AtomicU32>, most: Arc<AtomicU32> }
    impl super::Books for Counting {
        fn run(&self, job: super::Job) -> bool {
            self.most.fetch_max(self.now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::yield_now();
            // Time for another thread to get here if nothing holds it back.
            std::thread::sleep(std::time::Duration::from_millis(2));
            let done = self.held.run(job);
            self.now.fetch_sub(1, Ordering::SeqCst);
            done
        }
    }
    let home = Home::new();
    let most = Arc::new(AtomicU32::new(0));
    let desk = super::Desk::new(Box::new(Counting { held: home.held.clone(), now: Arc::default(), most: Arc::clone(&most) }));
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| for _ in 0..10 { assert_eq!(desk.ask(|m| m.documents().len()), Some(0)); });
        }
    });
    assert_eq!(most.load(Ordering::SeqCst), 1);
}

#[test]
fn a_statement_of_no_known_layout_is_kept_with_the_readers_word() {
    let home = Home::new();
    let shared = home.shared();
    let flaw = harvest_synth::Flaw::UnknownLayout;
    let made = make(&Plan { shape: Shape::TwoDateCard, seed: 1, closing: (2025, 3, 20), lines: 5, flaws: vec![flaw], traits: vec![] });
    put(&home, "a.pdf", &made.pdf);
    take_all(&home, &shared);
    read_all(&shared, &engine());
    assert_eq!(refused_as(&home, "unknown-layout"), 1, "{:?}", states(&home));
}

#[test]
fn what_cannot_be_read_or_written_now_waits() {
    let home = Home::new();
    let mut shared = home.shared();
    let records = home.dir.path().join("records");
    let pages = engine();
    // No folder for the documents: nothing is stored and nothing is remembered.
    fs::write(records.join("documents"), b"in the way").expect("writes");
    put(&home, "a.pdf", &statement(Shape::TwoDateCard, 1, 3, 5).pdf);
    assert!(take_all(&home, &shared).iter().all(|t| t.1 == Taken::Unread));
    fs::remove_file(records.join("documents")).expect("removes");
    take_all(&home, &shared);
    // No mark can be written: nothing is read.
    fs::create_dir(records.join("reading.sealed")).expect("makes");
    let mut reader = Reader::default();
    assert!(!reader.step(&shared, &pages));
    assert_eq!((filed(&home), shared.trouble()), (0, None));
    fs::remove_dir(records.join("reading.sealed")).expect("removes");
    // The records take nothing: the document stays in the queue.
    shared.commit = broken;
    assert!(!reader.step(&shared, &pages));
    assert_eq!(shared.trouble(), Some(Code::Io));
    let mut shared = home.shared();
    shared.commit = super::commit;
    assert!(reader.step(&shared, &pages));
    assert_eq!(filed(&home), 1);
    // A later reader that finds nothing new takes it up once.
    let mut later = Reader::of(harvest_core::read::VERSION + 1);
    assert!(later.step(&shared, &pages));
    assert!(!later.step(&shared, &pages));
    // A stored file that cannot be read now is left for the next start.
    let sealed = fs::read_dir(records.join("documents")).expect("lists").next().expect("one").expect("entry").path();
    fs::remove_file(&sealed).expect("removes");
    fs::create_dir(&sealed).expect("makes");
    let mut later = Reader::of(harvest_core::read::VERSION + 1);
    assert!(later.step(&shared, &pages));
    assert!(!later.step(&shared, &pages));
    assert!(super::locked(&shared.missing).is_empty());
}

#[test]
fn a_start_that_cannot_record_an_orphan_says_why() {
    for (commit, code) in [(full as super::Commit, Code::DiskFull), (broken, Code::Io)] {
        let home = Home::new();
        home.docs.put(&hash(b"left"), b"left".to_vec(), "a.txt", 5).expect("puts");
        let mut shared = home.shared();
        shared.commit = commit;
        take::start(&shared);
        assert_eq!(shared.trouble(), Some(code));
    }
}

#[test]
fn each_rule_that_rejects_a_change_is_named() {
    use model::Rule;
    fn with(rule: Rule, _: &mut ledger::Books) -> Result<i64, WriteError> {
        Err(WriteError::Rejected(vec![model::Breach { rule, node: String::new(), message: "" }]))
    }
    let cases: [(super::Commit, &str); 6] = [
        (|m, _| with(Rule::NotThere, m), "NotThere"), (|m, _| with(Rule::AlreadyThere, m), "AlreadyThere"),
        (|m, _| with(Rule::NotCanonical, m), "NotCanonical"), (|m, _| with(Rule::UnknownTerm, m), "UnknownTerm"),
        (|m, _| with(Rule::OneFact, m), "OneFact"), (|m, _| with(Rule::Placement, m), "Placement"),
    ];
    let home = Home::new();
    for (commit, name) in cases {
        let change = |m: &Model, cx: &mut model::Context| model::store_change(m, &model::File { sha256: [9; 32], name: "x", bytes: 1, media_type: "text/plain", pages: None }, cx);
        assert_eq!(home.look(|m| write(m, 0, commit, change)), Err(Failure::Rejected(name)));
    }
}

#[cfg(unix)]
#[test]
fn a_name_that_is_not_text_comes_with_replacement_characters() {
    use std::os::unix::ffi::OsStringExt;
    let odd = std::ffi::OsString::from_vec(vec![b'a', 0xff, b'.', b'p']);
    assert_eq!(super::places::named(odd), ("a\u{fffd}.p".to_owned(), false));
    assert_eq!(super::places::named("a.pdf".into()), ("a.pdf".to_owned(), true));
}

/// A drive whose listing never agrees with the open file, as far as size and time go.
struct Askew { folder: OnDisk, wrong_open: bool }
struct Lies(Box<dyn Open>, Cell<i64>);
impl Read for Lies {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> { self.0.read(buffer) }
}
impl Open for Lies {
    // Another time at each asking.
    fn stamp(&self) -> io::Result<Stamp> {
        self.1.set(self.1.get() + 1);
        self.0.stamp().map(|s| Stamp { changed: s.changed + self.1.get(), ..s })
    }
}
impl Look for Askew {
    fn list(&self, at: &str) -> io::Result<Vec<Item>> {
        let mut items = self.folder.list(at)?;
        for item in &mut items { item.stamp.size += 7; }
        Ok(items)
    }
    fn open(&self, at: &str) -> io::Result<Box<dyn Open>> {
        let file = self.folder.open(at)?;
        Ok(if self.wrong_open { Box::new(Lies(file, Cell::new(0))) } else { file })
    }
    fn writing(&self, _: &str) -> bool { false }
}

#[test]
fn after_three_sweeps_two_equal_readings_are_trusted_over_the_listed_values() {
    for wrong_open in [false, true] {
        let home = Home::new();
        let shared = home.shared();
        put(&home, "a.txt", b"as it is");
        let folder = Askew { folder: inbox(&home), wrong_open };
        let mut waits = take::Waits::default();
        let mut sweeps = vec![];
        for _ in 0..6 {
            sweeps.push(take::sweep(&shared, Folder::Inbox, &folder, &mut waits).taken);
            home.pass(10);
        }
        let later = vec![("a.txt".to_owned(), Taken::Later)];
        let stored = vec![("a.txt".to_owned(), Taken::Stored(hash(b"as it is")))];
        // Nothing while it settles, three sweeps that miss, one reading, and one that agrees.
        assert_eq!(sweeps, [vec![], later.clone(), later.clone(), later.clone(), later, stored], "wrong_open: {wrong_open}");
        assert!(take::sweep(&shared, Folder::Inbox, &folder, &mut waits).taken.is_empty());
    }
}

#[test]
fn two_readings_that_differ_are_not_trusted() {
    let home = Home::new();
    let shared = home.shared();
    let folder = Askew { folder: inbox(&home), wrong_open: false };
    let mut waits = take::Waits::default();
    put(&home, "a.txt", b"one 1");
    for n in 0..8 {
        // The same length and, as listed, the same stamp: only the bytes tell.
        let at = fs::metadata(home.inbox().join("a.txt")).expect("is").modified().expect("a time");
        put(&home, "a.txt", format!("one {n}").as_bytes());
        fs::File::options().write(true).open(home.inbox().join("a.txt")).expect("opens").set_modified(at).expect("sets");
        take::sweep(&shared, Folder::Inbox, &folder, &mut waits);
        home.pass(10);
    }
    assert!(states(&home).is_empty());
}

#[test]
fn a_table_is_stored_under_its_own_type_and_read() {
    let home = Home::new();
    let shared = home.shared();
    let made = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic/card-list-ordinary.csv")).expect("reads");
    put(&home, "export.csv", &made);
    put(&home, "note.csv", b"a,b\n1,2\n");
    take_all(&home, &shared);
    let types: Vec<String> = home.look(|m| m.queue().into_iter().map(|d| d.media_type).collect());
    // A table by its headings or by its name.
    assert_eq!(types, ["text/csv", "text/csv"]);
    assert!(Reader::default().step(&shared, &engine()), "the table reader takes it");
}

/// The real check, which only Windows can make.
#[cfg(windows)]
#[test]
fn i5_a_file_a_writer_holds_open_is_in_use_until_it_is_closed() {
    let home = Home::new();
    let shared = home.shared();
    let mut writer = fs::File::create(home.inbox().join("a.txt")).expect("makes");
    writer.write_all(b"being written").expect("writes");
    let mut waits = Waits::default();
    assert_eq!(sweep_twice(&home, &shared, &inbox(&home), &mut waits), [("a.txt".to_owned(), Taken::Not(Code::InUse))]);
    assert!(states(&home).is_empty());
    drop(writer);
    assert_eq!(sweep_twice(&home, &shared, &inbox(&home), &mut waits), [("a.txt".to_owned(), Taken::Stored(hash(b"being written")))]);
}
