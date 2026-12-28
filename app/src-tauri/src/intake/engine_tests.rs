//! The turns, the status, his answers, backups and stops: I2, I4, I7 to I10.
use super::{
    common,
    engine::{self, Folders, Intake, Which},
    fixture::{Held, Home},
    places::{Look, OnDisk, Open},
    questions::{Done, Known, LineReply, Question, Reply},
    read::Pages,
    settings::Folder,
    take::{self, Taken, Waits},
    Books, Code, Desk, Job, Shared,
};
use harvest_core::{
    file::ledger,
    model::{self, ids::*, State},
    pdf::Engine,
    sweep::{Item, Stamp},
};
use harvest_synth::{make, Made, Plan, Shape};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering}, mpsc, Arc, Mutex, Weak},
    time::Duration,
};

pub fn engine() -> Engine {
    let (target, name) = if cfg!(windows) { ("x86_64-pc-windows-msvc", "pdfium.dll") } else { ("aarch64-apple-darwin", "libpdfium.dylib") };
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name));
    Engine::load(&path).expect("PDFium is there: python3 tools/fetch_pdfium.py")
}
pub(super) fn statement(card: u64, month: u8, lines: usize) -> Made {
    make(&Plan { shape: Shape::TwoDateCard, seed: card, closing: (2025, month, 20), lines, flaws: vec![], traits: vec![] })
}
pub(super) fn hash(bytes: &[u8]) -> [u8; 32] { Sha256::digest(bytes).into() }
pub(super) fn records(home: &Home) -> PathBuf { home.dir.path().join("records") }
pub(super) fn drive(home: &Home) -> PathBuf {
    let drive = home.dir.path().join("drive");
    fs::create_dir_all(&drive).expect("makes");
    drive
}
pub(super) fn put(dir: &Path, name: &str, bytes: &[u8]) { fs::write(dir.join(name), bytes).expect("writes") }
pub(super) fn open_with(home: &Home, shared: Shared, folders: Folders, pages: Box<dyn Pages + Send + Sync>) -> Arc<Intake> {
    let intake = Intake::open(Arc::new(shared), &records(home), home.id, Some(&home.inbox()), pages, folders);
    intake.start();
    intake
}
pub(super) fn open(home: &Home) -> Arc<Intake> { open_with(home, home.shared(), engine::on_disk(), Box::new(engine())) }
/// Every turn, over enough of the given clock for files to settle.
pub(super) fn work(home: &Home, intake: &Intake) {
    for _ in 0..4 {
        home.pass(10);
        intake.turn_inbox();
        for _ in 0..500 { if !intake.turn_watched(0) { break; } }
        for _ in 0..500 { if !intake.turn_reader() { break; } }
        intake.turn_backup();
    }
}
pub(super) fn tree(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("lists").map(|e| e.expect("entry")) {
        if entry.path().is_dir() { out.extend(tree(&entry.path())); continue; }
        out.insert(entry.path(), (fs::read(entry.path()).expect("reads"), entry.metadata().expect("is").modified().expect("a time")));
    }
    out
}
pub(super) fn states(home: &Home) -> Vec<(String, State)> { home.look(|m| m.queue().into_iter().map(|d| (d.name, d.state)).collect()) }
pub(super) fn filed(home: &Home) -> usize { states(home).iter().filter(|s| matches!(s.1, State::In(_))).count() }
pub(super) fn total(home: &Home) -> i64 { home.look(|m| m.year_totals(2025).expect("totals").values().map(|t| t.1.cents()).sum()) }
fn truth(made: &Made) -> i64 { made.truth.lines.iter().map(|l| l.cents.value).sum() }
fn click(done: Done) -> String {
    match done {
        Done::Click { click: Some(click), .. } => click,
        other => panic!("expected a click, got {other:?}"),
    }
}

fn named(status: &engine::Status) -> Vec<(&str, Code)> {
    status.not_taken.iter().map(|n| (n.name.as_str(), n.code)).collect()
}

/// What "Dismiss" beside the line of this name sends back.
fn dismissal(intake: &Intake, name: &str) -> String {
    intake.status().not_taken.into_iter().find(|n| n.name == name).and_then(|n| n.dismiss).expect("can be dismissed")
}

#[test]
fn both_folders_are_taken_in_and_the_status_counts_the_batch() {
    let home = Home::new();
    let drive = drive(&home);
    let intake = open(&home);
    intake.choose(Which::Watched, &drive).expect("chosen");
    put(&home.inbox(), "card.pdf", &statement(1, 3, 5).pdf);
    put(&home.inbox(), "run.pdf", b"MZ");
    fs::create_dir(drive.join("2025")).expect("makes");
    put(&drive.join("2025"), "note.txt", b"a note");
    put(&drive, "note again.txt", b"a note");
    let before = tree(&drive);
    work(&home, &intake);
    let status = intake.status();
    assert_eq!((status.found, status.stored, status.repeated, status.read, status.to_read), (4, 2, 1, 1, 0), "{status:?}");
    assert!(!status.adding, "a file not taken is done with too: {status:?}");
    assert_eq!(named(&status), [("run.pdf", Code::Program)]);
    assert_eq!((status.inbox.state, status.watched.as_ref().map(|w| w.state), status.pause, status.now.clone()), (Code::Watching, Some(Code::Watching), None, None));
    assert_eq!(filed(&home), 1);
    assert!(tree(&drive) == before, "the watched folder is as it was");
    let text = serde_json::to_string(&(intake.status(), intake.settings())).expect("serialises");
    assert!(!text.contains(home.dir.path().to_str().expect("text")), "{text}");
    assert_eq!(status.watched.expect("watched").label, engine::label(&fs::canonicalize(&drive).expect("there")));
    // A new batch starts the counts again.
    put(&home.inbox(), "later.txt", b"later");
    work(&home, &intake);
    let status = intake.status();
    assert_eq!((status.found, status.stored), (1, 1), "{status:?}");
}

/// The page asks once a second. One paper after another, each read between two looks, gives the same counts each time;
/// `changes` must still say that there is something new (seen on 2026-12-28: Overview kept the old figures).
#[test]
fn a_paper_read_between_two_looks_is_seen_by_its_number_of_changes() {
    let home = Home::new();
    let intake = open(&home);
    let mut before = intake.status().changes;
    for month in 3..6 {
        put(&home.inbox(), &format!("card {month}.pdf"), &statement(1, month, 5).pdf);
        work(&home, &intake);
        let status = intake.status();
        assert_eq!((status.read, status.to_read, status.adding), (1, 0, false), "the counts are those of the last batch: {status:?}");
        assert!(status.changes > before, "nothing says that a paper was read: {status:?}");
        before = status.changes;
    }
    work(&home, &intake);
    assert_eq!(intake.status().changes, before, "nothing new, and the page would read its lists again");
}

#[test]
fn a_watched_folder_can_be_paused_stopped_and_lost() {
    let home = Home::new();
    let drive = drive(&home);
    let intake = open(&home);
    assert_eq!(intake.status().watched, None);
    intake.choose(Which::Watched, &drive).expect("chosen");
    intake.set_paused(true).expect("kept");
    put(&drive, "a.txt", b"one");
    work(&home, &intake);
    assert_eq!((intake.status().watched.expect("watched").state, states(&home).len()), (Code::Paused, 0));
    intake.set_paused(false).expect("kept");
    work(&home, &intake);
    assert_eq!(states(&home).len(), 1);
    fs::rename(&drive, home.dir.path().join("moved")).expect("renames");
    intake.look_now();
    work(&home, &intake);
    assert_eq!(intake.status().watched.expect("watched").state, Code::FolderMissing);
    assert!(!super::locked(&intake.shared.seen).folder(Folder::Watched).is_empty(), "nothing is forgotten");
    intake.forget_watched().expect("kept");
    assert_eq!(intake.status().watched, None);
    assert!(super::locked(&intake.shared.seen).folder(Folder::Watched).is_empty());
    assert_eq!(intake.choose(Which::Watched, &home.inbox()), Err(Code::PlaceOverlap));
    assert_eq!(intake.choose(Which::Backup, &records(&home)), Err(Code::PlaceOverlap));
    assert_eq!(intake.choose(Which::Inbox, &home.dir.path().join("nowhere")), Err(Code::PlaceUnusable));
    assert!(!intake.set_empty_inbox(false).expect("kept").empty_inbox);
    // A new inbox is looked at from the start.
    let other = home.dir.path().join("other inbox");
    fs::create_dir(&other).expect("makes");
    put(&other, "b.txt", b"two");
    intake.choose(Which::Inbox, &other).expect("chosen");
    work(&home, &intake);
    assert_eq!(states(&home).len(), 2);
    // What he set is there after a restart.
    assert_eq!(open(&home).settings(), intake.settings());
}

#[test]
fn what_is_dropped_is_taken_once_it_is_old_enough_and_kept_until_then() {
    let mut home = Home::new();
    let intake = open(&home);
    let out = home.dir.path().join("elsewhere");
    fs::create_dir_all(out.join("folder/deep")).expect("makes");
    put(&out, "new.txt", b"just written");
    put(&out.join("folder/deep"), "c.txt", b"deep");
    put(&out.join("folder"), "run.exe", b"MZ");
    put(&out, "skip.tmp", b"unfinished");
    // The clock says the files were written now.
    let written = fs::metadata(out.join("new.txt")).expect("is").modified().expect("a time");
    let written = written.duration_since(std::time::UNIX_EPOCH).expect("since").as_secs() as i64;
    home.now.store(written, Ordering::SeqCst);
    intake.add(vec![out.join("new.txt"), out.join("folder"), out.join("skip.tmp"), out.join("gone.pdf")]);
    intake.turn_inbox();
    assert_eq!(states(&home).len(), 0, "too new");
    drop(intake);
    home.restart();
    let intake = open(&home);
    assert_eq!(super::locked(&intake.shared.seen).dropped.len(), 3, "kept until taken");
    work(&home, &intake);
    assert_eq!(states(&home).len(), 2, "{:?}", states(&home));
    // What is not there stays on the list, and after a minute he is told and may dismiss it.
    let gone = out.join("gone.pdf");
    assert_eq!(super::locked(&intake.shared.seen).dropped, std::slice::from_ref(&gone));
    home.pass(60);
    let dismiss = engine::token(&gone);
    assert_eq!(named(&intake.status()), [("gone.pdf", Code::NotFound), ("run.exe", Code::Program)]);
    assert_eq!(dismissal(&intake, "gone.pdf"), dismiss);
    intake.dismiss(&dismiss);
    assert!(super::locked(&intake.shared.seen).dropped.is_empty());
    assert_eq!(named(&intake.status()), [("run.exe", Code::Program)]);
    assert!(out.join("new.txt").is_file() && out.join("folder/deep/c.txt").is_file(), "dropped files stay where they are");
    // Dropped again: already here.
    intake.add(vec![out.join("new.txt")]);
    work(&home, &intake);
    assert_eq!(intake.status().repeated, 1);
}

/// A folder whose files cannot be opened until it is let, or never come back at all.
pub(super) struct Stubborn { folder: OnDisk, drive: Drive }
impl Look for Stubborn {
    fn list(&self, at: &str) -> io::Result<Vec<Item>> { self.folder.list(at) }
    fn open(&self, at: &str) -> io::Result<Box<dyn Open>> {
        self.drive.opens.fetch_add(1, Ordering::SeqCst);
        let hangs = self.drive.hangs.lock().expect("free").clone();
        if let Some(hangs) = hangs { drop(hangs.lock()); }
        if self.drive.refuses.load(Ordering::SeqCst) { return Err(io::ErrorKind::TimedOut.into()); }
        self.folder.open(at)
    }
    fn writing(&self, _: &str) -> bool { false }
}
#[derive(Default, Clone)]
pub(super) struct Drive {
    pub(super) refuses: Arc<AtomicBool>,
    /// While the test holds this, every open waits.
    hangs: Arc<Mutex<Option<Arc<Mutex<()>>>>>,
    opens: Arc<AtomicUsize>,
}
impl Drive {
    /// Only the watched folder is this drive.
    pub(super) fn folders(&self, drive: &Path) -> Folders {
        let this = self.clone();
        let drive = fs::canonicalize(drive).expect("there");
        Box::new(move |root, inbox| {
            let folder = OnDisk { root: root.to_path_buf(), inbox };
            if root == drive { Box::new(Stubborn { folder, drive: this.clone() }) } else { Box::new(folder) }
        })
    }
}

#[test]
fn a_file_google_drive_does_not_give_waits_and_is_asked_for_every_ten_minutes() {
    let home = Home::new();
    let drive = drive(&home);
    let google = Drive::default();
    let intake = open_with(&home, home.shared(), google.folders(&drive), Box::new(engine()));
    intake.choose(Which::Watched, &drive).expect("chosen");
    google.refuses.store(true, Ordering::SeqCst);
    put(&drive, "a.txt", b"in the cloud");
    work(&home, &intake);
    let watched = intake.status().watched.expect("watched");
    assert_eq!((watched.state, watched.waiting, google.opens.load(Ordering::SeqCst)), (Code::DriveWaiting, 1, 1));
    home.pass(500);
    work(&home, &intake);
    assert_eq!(google.opens.load(Ordering::SeqCst), 1, "not yet");
    home.pass(100);
    google.refuses.store(false, Ordering::SeqCst);
    work(&home, &intake);
    assert_eq!((intake.status().watched.expect("watched").state, states(&home).len()), (Code::Watching, 1));
}

#[test]
fn i9_with_both_drive_threads_hanging_the_inbox_is_taken_and_he_is_answered() {
    let home = Home::new();
    let drive = drive(&home);
    let google = Drive::default();
    let intake = open_with(&home, home.shared(), google.folders(&drive), Box::new(engine()));
    intake.choose(Which::Watched, &drive).expect("chosen");
    put(&drive, "a.txt", b"one");
    put(&drive, "b.txt", b"two");
    // Listed twice, so that both are due and queued.
    intake.turn_watched(0);
    home.pass(30);
    intake.turn_watched(0);
    let stuck = Arc::new(Mutex::new(()));
    let held = stuck.lock().expect("free");
    *google.hangs.lock().expect("free") = Some(Arc::clone(&stuck));
    std::thread::scope(|scope| {
        for slot in 0..engine::SLOTS {
            let intake = &intake;
            scope.spawn(move || intake.turn_watched(slot));
        }
        while google.opens.load(Ordering::SeqCst) < 2 { std::thread::yield_now(); }
        home.pass(121);
        let status = intake.status();
        assert_eq!(status.watched.as_ref().expect("watched").state, Code::DriveSlow, "{status:?}");
        put(&home.inbox(), "card.pdf", &statement(1, 3, 5).pdf);
        for _ in 0..3 {
            home.pass(10);
            intake.turn_inbox();
        }
        while intake.turn_reader() {}
        assert_eq!(filed(&home), 1);
        let id = home.look(|m| m.queue().into_iter().find(|d| d.name == "card.pdf").expect("there").id);
        click(intake.remove_document(id.as_str()));
        assert!(!intake.rest(Duration::from_millis(50)), "two files are in hand");
        drop(held);
    });
    assert!(intake.rest(Duration::from_secs(5)));
}

/// I9, on one queue of jobs, as the worker has: what stands before an answer is counted.
#[test]
fn i9_no_answer_waits_behind_more_than_one_intake_job() {
    struct Queue { jobs: mpsc::Sender<Job>, sent: Arc<AtomicU32>, done: Arc<AtomicU32>, most: Arc<AtomicU32> }
    impl Books for Queue {
        fn run(&self, job: Job) -> bool {
            let done = Arc::clone(&self.done);
            self.sent.fetch_add(1, Ordering::SeqCst);
            self.jobs.send(Box::new(move |m| {
                job(m);
                done.fetch_add(1, Ordering::SeqCst);
            })).is_ok()
        }
        fn run_now(&self, job: Job) -> bool {
            // `done` first: a job sent in between can only raise the count.
            let done = self.done.load(Ordering::SeqCst);
            let ahead = self.sent.load(Ordering::SeqCst).saturating_sub(done);
            self.most.fetch_max(ahead, Ordering::SeqCst);
            self.jobs.send(job).is_ok()
        }
    }
    let home = Home::new();
    let (jobs, queue) = mpsc::channel::<Job>();
    let held: Held = home.held.clone();
    let worker = std::thread::spawn(move || for job in queue {
        std::thread::sleep(Duration::from_millis(1));
        held.run(job);
    });
    let most = Arc::new(AtomicU32::new(0));
    let desk = Desk::new(Box::new(Queue { jobs, sent: Arc::default(), done: Arc::default(), most: Arc::clone(&most) }));
    let answered = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| while !answered.load(Ordering::SeqCst) { desk.ask(|m| m.queue().len()); });
        }
        for _ in 0..50 { desk.his(|_| ()); }
        answered.store(true, Ordering::SeqCst);
    });
    drop(desk);
    worker.join().expect("ends");
    assert_eq!(most.load(Ordering::SeqCst), 1);
}

#[test]
fn nothing_is_written_before_the_records_are_released_or_while_resting() {
    struct Kept(Held, Arc<AtomicBool>);
    impl Books for Kept {
        fn run(&self, job: Job) -> bool { self.1.load(Ordering::SeqCst) && self.0.run(job) }
        fn run_now(&self, job: Job) -> bool { self.0.run(job) }
        fn ready(&self) -> bool { self.1.load(Ordering::SeqCst) }
    }
    let home = Home::new();
    let released = Arc::new(AtomicBool::new(false));
    let now = Arc::clone(&home.now);
    let desk = Desk::new(Box::new(Kept(home.held.clone(), Arc::clone(&released))));
    let shared = Shared::new(Arc::clone(&home.docs), desk, Box::new(move || now.load(Ordering::SeqCst)));
    let intake = Intake::open(Arc::new(shared), &records(&home), home.id, Some(&home.inbox()), Box::new(engine()), engine::on_disk());
    put(&home.inbox(), "a.txt", b"one");
    home.pass(20);
    assert!(!intake.turn_inbox() && !intake.turn_reader() && !intake.turn_watched(0) && !intake.turn_backup());
    released.store(true, Ordering::SeqCst);
    intake.start();
    assert!(intake.rest(Duration::ZERO));
    assert!(!intake.turn_inbox(), "resting");
    intake.resume();
    work(&home, &intake);
    assert_eq!(states(&home).len(), 1);
}

#[test]
fn i10_a_full_disk_pauses_and_is_tried_again_each_minute() {
    static FULL: AtomicBool = AtomicBool::new(true);
    let home = Home::new();
    let mut shared = home.shared();
    shared.commit = |m, b| {
        if !FULL.load(Ordering::SeqCst) { return super::commit(m, b); }
        let e = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
        Err(model::WriteError::Journal(e.into()))
    };
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(engine()));
    put(&home.inbox(), "a.txt", b"one");
    for _ in 0..2 {
        home.pass(10);
        intake.turn_inbox();
    }
    assert_eq!(intake.status().pause, Some(Code::DiskFull));
    assert!(intake.status().adding, "a file of the batch is still to be taken in");
    FULL.store(false, Ordering::SeqCst);
    home.pass(30);
    assert!(!intake.turn_inbox(), "not yet");
    home.pass(30);
    work(&home, &intake);
    assert_eq!((intake.status().pause, states(&home).len()), (None, 1));
    assert!(!intake.status().adding);
}

fn which_account(intake: &Intake) -> Vec<Question> { intake.questions().into_iter().filter(|q| q.code == Code::WhichAccount).collect() }

#[test]
fn i7_three_cards_ask_once_for_each_new_ending_and_the_answer_files_them_all() {
    let home = Home::new();
    let intake = open(&home);
    for card in 1..4 {
        for month in 1..13 {
            put(&home.inbox(), &format!("card {card} month {month:02}.pdf"), &statement(card, month, 5).pdf);
        }
    }
    work(&home, &intake);
    let mut asked = 0;
    while let Some(question) = which_account(&intake).into_iter().next() {
        asked += 1;
        assert!(asked <= 2, "{asked} questions");
        assert!(question.ending.is_some() && question.files >= 1 && question.accounts.as_ref().is_some_and(|a| !a.is_empty()), "{question:?}");
        click(intake.answer(&question.id, &question.ask, Reply::Account("new".into())));
        work(&home, &intake);
    }
    assert_eq!((asked, filed(&home), intake.status().questions), (2, 36, 0), "{:?}", states(&home));
}

#[test]
fn i7_an_existing_account_can_be_the_answer() {
    let home = Home::new();
    let intake = open(&home);
    for (card, month) in [(1, 3), (2, 4)] {
        put(&home.inbox(), &format!("card {card}.pdf"), &statement(card, month, 5).pdf);
        work(&home, &intake);
    }
    assert_eq!(intake.status().questions, 1);
    let question = which_account(&intake).remove(0);
    let account = question.accounts.expect("accounts").remove(0);
    assert!(account.ending.is_some() && account.kind.is_some(), "{account:?}");
    assert!(account.from.is_some() && account.from <= account.to, "{account:?}");
    let wrong = Done::Refused { code: Code::WrongState };
    assert_eq!(intake.answer(&question.id, &question.ask, Reply::Account("x".into())), wrong);
    assert_eq!(intake.answer(&question.id, &question.ask, Reply::One(None)), wrong);
    assert_eq!(intake.answer(&question.id, &question.ask, Reply::Replace(true)), wrong, "nothing to replace");
    let bad = LineReply { line: None, charge: None, one: None };
    assert_eq!(intake.answer(&question.id, &question.ask, Reply::Lines(vec![bad])), wrong);
    click(intake.answer(&question.id, &question.ask, Reply::Account(account.id)));
    assert_eq!(filed(&home), 2);
    assert_eq!(intake.answer("nonsense", "", Reply::One(None)), wrong);
    assert_eq!(intake.remove_document("nonsense"), wrong);
    assert_eq!(intake.undo("nonsense"), wrong);
}

#[test]
fn i8_a_corrected_statement_counts_only_when_he_says_and_undo_brings_the_old_one_back() {
    let home = Home::new();
    let intake = open(&home);
    let first = statement(1, 3, 5);
    let ending = |m: &Made| m.truth.account.as_ref().expect("an ending").value.clone();
    let corrected = (2..).map(|seed| statement(seed, 3, 6)).find(|m| ending(m) == ending(&first)).expect("one");
    put(&home.inbox(), "card.pdf", &first.pdf);
    work(&home, &intake);
    put(&home.inbox(), "card.pdf", &corrected.pdf);
    home.pass(1);
    work(&home, &intake);
    let question = intake.questions().remove(0);
    assert_eq!((question.code, question.other.as_deref()), (Code::Replaces, Some("card.pdf")), "{question:?}");
    assert_eq!(total(&home), truth(&first));
    let left = click(intake.answer(&question.id, &question.ask, Reply::Replace(false)));
    assert!(intake.questions().is_empty());
    assert_eq!(total(&home), truth(&first));
    click(intake.undo(&left));
    let question = intake.questions().remove(0);
    let replaced = click(intake.answer(&question.id, &question.ask, Reply::Replace(true)));
    assert_eq!(total(&home), truth(&corrected));
    click(intake.undo(&replaced));
    assert_eq!(total(&home), truth(&first), "the old one is back");
    let kept = home.look(|m| m.queue().into_iter().find(|d| matches!(d.state, State::In(_))).expect("one").id);
    let removed = click(intake.remove_document(kept.as_str()));
    assert_eq!(total(&home), 0);
    click(intake.undo(&removed));
    click(intake.remove_document(kept.as_str()));
    click(intake.count_again(kept.as_str(), None));
    assert_eq!(total(&home), truth(&first), "it counts again");
    assert_eq!(intake.count_again(kept.as_str(), None), Done::Refused { code: Code::WrongState });
    // Counting the newer copy while the old one counts is a choice between the two, asked first.
    let newer = home.look(|m| m.queue().into_iter().find(|d| matches!(d.state, State::Out(_))).expect("one").id);
    let asked = intake.count_again(newer.as_str(), None);
    let Done::Changed { code: Code::Replaces, question } = asked else { panic!("{asked:?}") };
    assert_eq!(total(&home), truth(&first), "nothing changes until he chooses");
    click(intake.count_again(newer.as_str(), Some(&question.ask)));
    assert_eq!(total(&home), truth(&corrected));
    // The same for the old one, which the newer copy now stands in place of.
    let asked = intake.count_again(kept.as_str(), None);
    let Done::Changed { code: Code::Replaces, question } = asked else { panic!("{asked:?}") };
    assert_eq!(total(&home), truth(&corrected), "nothing changes until he chooses");
    let late = intake.count_again(kept.as_str(), Some("another"));
    assert!(matches!(late, Done::Changed { code: Code::QuestionChanged, .. }), "{late:?}");
    let chosen = click(intake.count_again(kept.as_str(), Some(&question.ask)));
    assert_eq!(total(&home), truth(&first), "the one he chose, alone");
    // And back again.
    click(intake.undo(&chosen));
    assert_eq!(total(&home), truth(&corrected));
}

pub(super) fn file_reading(home: &Home, n: u8, reading: &harvest_core::read::Reading, account: Option<AccountId>) {
    let account = account.map_or(model::Account::New, model::Account::Existing);
    home.look(|m| {
        let file = common::file(n, "paper.pdf");
        let intake = model::Intake { file, reading, account, pairs: &[], accepted: None, click: None };
        super::write(m, 0, super::commit, |m, cx| model::statement_change(m, &intake, cx)).expect("files");
    });
}
pub(super) fn two() -> [common::Ln; 2] { [common::on(1_250, (2025, 6, 2)), common::on(700, (2025, 6, 3))] }
pub(super) fn june() -> harvest_core::read::Reading { common::card("1111", Some((2025, 5, 21)), (2025, 6, 20), &two()) }

#[test]
fn a_charge_that_may_repeat_is_asked_line_by_line() {
    let home = Home::new();
    let intake = open(&home);
    file_reading(&home, 1, &june(), None);
    let account = home.look(|m| m.transactions(2025).expect("rows")[0].account.clone());
    let report = common::report("1111", 2025, &[common::on(1_300, (2025, 6, 2)), common::on(700, (2025, 6, 3))]);
    // A stored file that was asked about, with what reading it gives.
    let bytes = b"%PDF- invented".to_vec();
    let sha256 = hash(&bytes);
    home.docs.put(&sha256, bytes, "report.pdf", 5).expect("puts");
    home.look(|m| {
        let file = model::File { sha256, name: "report.pdf", bytes: 14, media_type: "application/pdf", pages: None };
        super::write(m, 0, super::commit, |m, cx| model::refused_change(m, &file, model::Refused::MayRepeat, cx)).expect("writes");
    });
    super::locked(&intake.questions.readings).insert(sha256, Known::of("report.pdf", 14, report));
    super::locked(&intake.shared.seen).note_choice(&sha256, &(super::settings::Noted::Account(model::Account::Existing(account)), None));
    let id = DocumentId::of(&sha256);
    let question = intake.questions().remove(0);
    let lines = question.lines.clone().expect("lines");
    assert!(!lines.is_empty() && lines.iter().any(|l| !l.may_be.is_empty()), "{question:?}");
    let replies = lines.iter().map(|l| LineReply { line: l.line, charge: l.charge.clone(), one: l.may_be.first().map(|c| c.id.clone()) }).collect();
    click(intake.answer(id.as_str(), &question.ask, Reply::Lines(replies)));
    assert!(intake.questions().is_empty(), "{:?}", intake.questions());
    assert_eq!(filed(&home), 2);
}

#[test]
fn a_charge_held_as_not_answered_is_asked_and_settled() {
    for one in [true, false] {
        let home = Home::new();
        let intake = open(&home);
        file_reading(&home, 1, &june(), None);
        let account = home.look(|m| m.transactions(2025).expect("rows")[0].account.clone());
        file_reading(&home, 2, &common::report("1111", 2025, &two()), Some(account));
        // The statement is moved: its charges may be the report's.
        file_reading(&home, 1, &june(), None);
        let mut asked = intake.questions();
        assert!(!asked.is_empty(), "{asked:?}");
        intake.recount();
        assert_eq!(intake.status().questions as usize, asked.len());
        let mut rounds = 0;
        while let Some(question) = asked.first().cloned() {
            assert_eq!(question.code, Code::MayRepeat);
            let line = question.lines.expect("a line").remove(0);
            let with = one.then(|| line.may_be[0].id.clone());
            click(intake.answer(&question.id, &question.ask, Reply::One(with)));
            asked = intake.questions();
            rounds += 1;
            assert!(rounds <= 4, "{asked:?}");
        }
        assert!(home.look(|m| m.not_answered()).is_empty());
    }
}

#[test]
fn a_backup_follows_two_quiet_minutes_and_says_what_stands_in_its_way() {
    let home = Home::new();
    let stick = home.dir.path().join("stick");
    fs::create_dir(&stick).expect("makes");
    let intake = open(&home);
    assert_eq!(intake.status().backup.code, Code::BackupNone);
    assert!(!intake.turn_backup(), "no place");
    intake.choose(Which::Backup, &stick).expect("chosen");
    assert!(intake.turn_backup(), "never backed up");
    let first = intake.status().backup;
    assert_eq!((first.code, first.at, first.late, first.missing), (Code::BackupGood, Some(home.now.load(Ordering::SeqCst)), false, 0), "{first:?}");
    assert!(!intake.turn_backup(), "nothing has changed");
    put(&home.inbox(), "a.txt", b"one");
    for _ in 0..2 {
        home.pass(10);
        intake.turn_inbox();
    }
    while intake.turn_reader() {}
    assert!(!intake.turn_backup(), "not yet quiet");
    home.pass(119);
    assert!(!intake.turn_backup());
    home.pass(1);
    assert!(intake.turn_backup());
    intake.backup_now();
    assert!(intake.turn_backup(), "asked");
    intake.check_backup();
    intake.backup_now();
    assert!(intake.turn_backup());
    assert_eq!(intake.status().backup.code, Code::BackupGood);
    fs::rename(&stick, home.dir.path().join("unplugged")).expect("renames");
    intake.backup_now();
    assert!(intake.turn_backup());
    assert_eq!(intake.status().backup.code, Code::BackupPlaceMissing);
    assert!(!stick.exists(), "a place that is gone is not made again");
    put(&home.inbox(), "b.txt", b"two");
    for _ in 0..2 {
        home.pass(10);
        intake.turn_inbox();
    }
    while intake.turn_reader() {}
    assert!(!intake.turn_backup(), "left alone for a minute");
    home.pass(8 * 86_400);
    assert!(intake.status().backup.late);
    assert!(intake.turn_backup(), "tried again");
    fs::rename(home.dir.path().join("unplugged"), &stick).expect("renames");
    home.pass(60);
    assert!(intake.turn_backup());
    let good = intake.status().backup;
    assert_eq!((good.code, good.late), (Code::BackupGood, false), "{good:?}");
}

/// What must be the same however the work was interrupted.
fn outcome(home: &Home) -> (BTreeSet<(String, String, bool)>, i64, usize) {
    home.look(|m| {
        let docs = m.queue().into_iter().map(|d| (d.name, d.media_type, matches!(d.state, State::In(_)))).collect();
        let rows = m.transactions(2025).expect("rows");
        (docs, rows.iter().map(|r| r.amount.cents()).sum(), rows.len())
    })
}

/// I2: the program stops after each boundary and starts again.
#[test]
fn i2_stopping_after_any_step_gives_the_same_records() {
    let made = statement(1, 3, 5);
    let files = |home: &Home| {
        put(&home.inbox(), "card.pdf", &made.pdf);
        put(&home.inbox(), "note.txt", b"a note");
    };
    let whole = {
        let home = Home::new();
        files(&home);
        work(&home, &open(&home));
        outcome(&home)
    };
    assert_eq!(whole.1, truth(&made));
    fn stops(_: &mut ledger::Books, _: model::Built) -> Result<i64, model::WriteError> { Err(model::WriteError::Broken) }
    for boundary in ["seen", "sealed", "row", "read", "filed", "seen written", "backed up"] {
        let mut home = Home::new();
        files(&home);
        let stick = home.dir.path().join("stick");
        fs::create_dir(&stick).expect("makes");
        {
            let mut shared = home.shared();
            if boundary == "sealed" { shared.commit = stops; }
            let folder = OnDisk { root: home.inbox(), inbox: true };
            let held = Mutex::new(Waits::default());
            take::plan(&shared, Folder::Inbox, &folder, &held);
            home.pass(10);
            let due = take::plan(&shared, Folder::Inbox, &folder, &held).due;
            let take_due = |shared: &Shared, n: usize| for (path, stamp) in due.iter().take(n) {
                take::take(shared, &folder, path, Some(*stamp), &held);
            };
            match boundary {
                "seen" => {}
                "sealed" => take_due(&shared, 1),
                "row" => take_due(&shared, 2),
                "read" => {
                    take_due(&shared, 2);
                    shared.commit = stops;
                    super::read::Reader::default().step(&shared, &engine());
                }
                "filed" => {
                    take_due(&shared, 2);
                    super::read::Reader::default().step(&shared, &engine());
                }
                _ => {
                    let mut waits = Waits::default();
                    take::sweep(&shared, Folder::Inbox, &folder, &mut waits);
                    home.pass(10);
                    take::sweep(&shared, Folder::Inbox, &folder, &mut waits);
                    if boundary == "backed up" {
                        let intake = open(&home);
                        intake.choose(Which::Backup, &stick).expect("chosen");
                        assert!(intake.turn_backup());
                    }
                }
            }
        }
        home.restart();
        let intake = open(&home);
        work(&home, &intake);
        assert_eq!(outcome(&home), whole, "stopped after: {boundary}");
    }
}

/// I4: seeded histories of a folder against a simple model.
#[test]
fn i4_every_content_that_stood_still_is_stored_exactly_once() {
    let mut home = Home::new();
    let folder = OnDisk { root: home.inbox(), inbox: false };
    let mut stood: BTreeSet<Vec<u8>> = BTreeSet::new();
    let (mut shared, mut waits) = (home.shared(), Waits::default());
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut random = move |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    for history in 0..300 {
        let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for entry in fs::read_dir(home.inbox()).expect("lists") { fs::remove_file(entry.expect("entry").path()).expect("removes"); }
        for step in 0..4 {
            let name = format!("{}.txt", random(3));
            match random(8) {
                0 | 1 => { files.insert(name, format!("history {history} step {step}").into_bytes()); }
                2 => if let Some(bytes) = files.get_mut(&name) { bytes.extend(b" grown"); },
                3 => if let Some(bytes) = files.remove(&name) { files.insert(format!("renamed {name}"), bytes); },
                4 => if let Some(bytes) = files.get(&name).cloned() { files.insert(format!("copy of {name}"), bytes); },
                5 => { files.remove(&name); }
                6 => {
                    // The folder is gone for a sweep.
                    let gone = OnDisk { root: home.dir.path().join("gone"), inbox: false };
                    take::sweep(&shared, Folder::Inbox, &gone, &mut waits);
                }
                _ => {
                    if history % 100 == 0 { home.restart(); }
                    (shared, waits) = (home.shared(), Waits::default());
                }
            }
            for entry in fs::read_dir(home.inbox()).expect("lists") {
                let entry = entry.expect("entry");
                if !files.contains_key(&entry.file_name().to_string_lossy().into_owned()) { fs::remove_file(entry.path()).expect("removes"); }
            }
            for (name, bytes) in &files {
                if fs::read(home.inbox().join(name)).ok().as_ref() != Some(bytes) { put(&home.inbox(), name, bytes); }
            }
            let before = tree(&home.inbox());
            let sweeps = 1 + random(2);
            for _ in 0..sweeps {
                take::sweep(&shared, Folder::Inbox, &folder, &mut waits);
                home.pass(10);
            }
            if sweeps == 2 { stood.extend(files.values().cloned()); }
            assert!(tree(&home.inbox()) == before, "history {history}: the folder was changed");
        }
    }
    let stored = home.look(|m| m.queue().into_iter().map(|d| d.id.sha256()).collect::<Vec<_>>());
    let distinct: BTreeSet<[u8; 32]> = stored.iter().copied().collect();
    assert_eq!(distinct.len(), stored.len(), "once each");
    for bytes in &stood {
        assert!(distinct.contains(&hash(bytes)), "{}", String::from_utf8_lossy(bytes));
    }
    assert!(stood.len() > 150, "{}", stood.len());
}

#[test]
fn the_threads_take_turns_until_the_app_closes() {
    let home = Home::new();
    let intake = open(&home);
    put(&home.inbox(), "card.pdf", &statement(1, 3, 5).pdf);
    let threads = intake.spawn();
    for _ in 0..600 {
        if filed(&home) == 1 { break; }
        home.pass(10);
        intake.look_now();
        std::thread::sleep(Duration::from_millis(20));
    }
    intake.close();
    for thread in threads { thread.join().expect("ends"); }
    assert_eq!(filed(&home), 1);
}

// ---- I3: another process, killed ----

const CHILD: &str = "HARVEST_I3_DIR";

/// Waits for ever on the chosen file, after saying so.
struct Hangs(Engine, bool);
impl Pages for Hangs {
    fn pages(&self, pdf: &[u8]) -> Result<Vec<harvest_core::pdf::Page>, harvest_core::pdf::PdfError> {
        if self.1 && pdf.ends_with(b"chosen") {
            println!("reading");
            loop { std::thread::sleep(Duration::from_secs(1)); }
        }
        self.0.pages(pdf)
    }
}

/// Takes turns until nothing is left to do.
fn finish(home: &Home, now: &dyn Fn(), intake: &Intake) {
    let (mut quiet, mut known) = (0, 0);
    // A watched file needs two listings half a minute apart.
    while quiet < 12 {
        now();
        intake.turn_inbox();
        for _ in 0..500 { if !intake.turn_watched(0) { break; } }
        let mut read = false;
        while intake.turn_reader() { read = true; }
        let count = home.look(|m| m.queue().len());
        quiet = if read || count != known { 0 } else { quiet + 1 };
        known = count;
    }
}

/// The process that is killed, running the threads the app runs. It does nothing unless the
/// parent says where.
#[test]
#[ignore = "run by the I3 tests"]
fn i3_child() {
    let Some(dir) = std::env::var_os(CHILD).map(PathBuf::from) else { return };
    let text = std::env::var("HARVEST_I3_KEY").expect("a key");
    let key: [u8; 32] = std::array::from_fn(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex"));
    let (_vault, _store, opened) = super::fixture::opened(&dir.join("records"), key);
    let (docs, id) = (Arc::clone(&opened.docs), opened.records.store_id().expect("an id"));
    let held = Held(Arc::new(Mutex::new(Some(super::fixture::books(opened)))));
    let clock = Arc::new(std::sync::atomic::AtomicI64::new(1_900_000_000));
    let told = Arc::clone(&clock);
    let shared = Shared::new(docs, Desk::new(Box::new(held)), Box::new(move || told.load(Ordering::SeqCst)));
    let pages = Hangs(engine(), std::env::var_os("HARVEST_I3_HANG").is_some());
    let (watched, stick) = (dir.join("drive"), dir.join("stick"));
    for folder in [&watched, &stick] { fs::create_dir_all(folder).expect("makes"); }
    let intake = Intake::open(Arc::new(shared), &dir.join("records"), id, Some(&dir.join("inbox")), Box::new(pages), engine::on_disk());
    intake.choose(Which::Watched, &watched).expect("chosen");
    intake.choose(Which::Backup, &stick).expect("chosen");
    println!("open");
    let threads = intake.spawn();
    let began = std::time::Instant::now();
    let mut still = 0;
    while still < 15 {
        assert!(began.elapsed() < Duration::from_secs(150), "the threads never finished");
        // Not while a file is read: it is not to look stuck because the clock is ours.
        if super::locked(&intake.shared.reading).is_none() {
            clock.fetch_add(10, Ordering::SeqCst);
            intake.look_now();
        }
        std::thread::sleep(Duration::from_millis(5));
        let rows = intake.documents();
        let status = intake.status();
        let done = rows.len() == 40 && rows.iter().filter(|r| r.code == Code::Filed).count() == 4
            && status.to_read == 0 && status.backup.code == Code::BackupGood;
        still = if done { still + 1 } else { 0 };
    }
    intake.close();
    for thread in threads { thread.join().expect("ends"); }
}

fn child(home: &mut Home, hang: bool) -> (std::process::Child, std::io::Lines<io::BufReader<std::process::ChildStdout>>) {
    home.close();
    let key: String = home.key().iter().map(|b| format!("{b:02x}")).collect();
    let mut command = std::process::Command::new(std::env::current_exe().expect("this test program"));
    command.args(["--exact", "intake::engine_tests::i3_child", "--ignored", "--nocapture", "--test-threads=1"])
        .env(CHILD, home.dir.path()).env("HARVEST_I3_KEY", key).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::inherit());
    if hang { command.env("HARVEST_I3_HANG", "1"); }
    let mut child = command.spawn().expect("starts");
    let lines = io::BufRead::lines(io::BufReader::new(child.stdout.take().expect("piped")));
    (child, lines)
}
fn wait_for(lines: &mut std::io::Lines<io::BufReader<std::process::ChildStdout>>, word: &str) {
    assert!(lines.by_ref().map_while(Result::ok).any(|l| l.ends_with(word)), "the child never said {word}");
}
/// Straight after a kill, before anything else runs: no row is without its sealed file, and no
/// file has two rows.
fn check_after_kill(home: &mut Home) {
    home.restart();
    let known: Vec<[u8; 32]> = home.look(|m| m.queue().into_iter().map(|d| d.id.sha256()).collect());
    assert_eq!(known.iter().collect::<BTreeSet<_>>().len(), known.len(), "a row twice");
    let look = home.docs.look(&known).expect("looks");
    assert!(look.missing.is_empty(), "{} rows stand without their sealed file", look.missing.len());
}
fn finished(home: &mut Home) -> (BTreeSet<(String, String, bool)>, i64, usize) {
    home.restart();
    let intake = open(home);
    // One killed early had not chosen it yet.
    if intake.status().watched.is_none() {
        let watched = drive(home);
        intake.choose(Which::Watched, &watched).expect("chosen");
    }
    finish(home, &|| home.pass(10), &intake);
    drop(intake);
    outcome(home)
}
fn forty_files(home: &Home) {
    let watched = drive(home);
    let folder = |n: u32| if n.is_multiple_of(2) { home.inbox() } else { watched.clone() };
    for month in 3..7u8 { put(&folder(month.into()), &format!("card {month}.pdf"), &statement(1, month, 5).pdf); }
    for n in 0..36u32 { put(&folder(n), &format!("note {n}.txt"), format!("invented note {n}").as_bytes()); }
}

/// 10 seeds as a rule; the 200 of the specification with `HARVEST_I3_SEEDS`, in parts with
/// `HARVEST_I3_FROM`.
#[test]
fn i3_a_process_killed_at_any_moment_loses_and_doubles_nothing() {
    let number = |name: &str, or: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (from, seeds) = (number("HARVEST_I3_FROM", 0), number("HARVEST_I3_SEEDS", 10));
    let template = Home::new();
    forty_files(&template);
    // How long an unbroken run takes, to choose the moments within it.
    let mut unbroken = template.copy();
    let (mut run, mut lines) = child(&mut unbroken, false);
    wait_for(&mut lines, "open");
    let began = std::time::Instant::now();
    assert!(run.wait().expect("ends").success());
    let length = began.elapsed().as_micros() as u64;
    let whole = finished(&mut unbroken);
    assert_eq!((whole.0.len(), whole.0.iter().filter(|d| d.2).count()), (40, 4));
    // Four at a time: each has a folder of its own.
    let all: Vec<u64> = (from..from + seeds).collect();
    for group in all.chunks(4) {
        let mut homes: Vec<(u64, Home)> = group.iter().map(|seed| (*seed, template.copy())).collect();
        let before: Vec<_> = homes.iter().map(|(_, home)| tree(&drive(home))).collect();
        std::thread::scope(|scope| {
            for (seed, run) in homes.iter_mut().map(|(seed, home)| (*seed, child(home, false))) {
                let (mut run, mut lines) = run;
                scope.spawn(move || {
                    wait_for(&mut lines, "open");
                    std::thread::sleep(Duration::from_micros(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) % length.max(1)));
                    let _ = run.kill();
                    let _ = run.wait();
                });
            }
        });
        for ((seed, home), before) in homes.iter_mut().zip(before) {
            check_after_kill(home);
            assert_eq!(finished(home), whole, "seed {seed}");
            assert!(tree(&drive(home)) == before, "seed {seed}: the watched folder is as it was");
        }
    }
}

#[test]
fn i3_killed_twice_while_reading_a_file_the_third_start_sets_it_aside_and_reads_the_next() {
    let home = Home::new();
    put(&home.inbox(), "a.pdf", b"%PDF- chosen");
    put(&home.inbox(), "b.pdf", &statement(1, 3, 5).pdf);
    let mut ran = home.copy();
    for _ in 0..2 {
        let (mut run, mut lines) = child(&mut ran, true);
        wait_for(&mut lines, "reading");
        run.kill().expect("kills");
        let _ = run.wait();
        check_after_kill(&mut ran);
    }
    let done = finished(&mut ran);
    assert_eq!(done.0.iter().filter(|d| d.2).count(), 1, "{done:?}");
    assert!(states(&ran).iter().any(|s| matches!(&s.1, State::Refused { name, .. } if name == "reader-stopped")), "{:?}", states(&ran));
}

#[test]
fn every_document_is_listed_with_what_it_is() {
    let home = Home::new();
    let intake = open(&home);
    let made = statement(1, 3, 5);
    put(&home.inbox(), "card.pdf", &made.pdf);
    put(&home.inbox(), "broken.pdf", b"%PDF- broken");
    put(&home.inbox(), "note.txt", b"a note");
    put(&home.inbox(), "list.csv", include_bytes!("../../../../fixtures/synthetic/card-list-ordinary.csv"));
    work(&home, &intake);
    let rows = intake.documents();
    assert_eq!(codes_sorted(&rows), ["broken.pdf DamagedFile", "card.pdf Filed", "list.csv WhichAccount", "note.txt Later"]);
    let card = rows.iter().find(|r| r.name == "card.pdf").expect("listed");
    assert_eq!((card.lines, card.kind.as_str()), (5, "application/pdf"));
    assert!(card.period.is_some() && card.account.is_some(), "{card:?}");
    click(intake.remove_document(&card.id));
    assert!(codes_sorted(&intake.documents()).contains(&"card.pdf Out".to_owned()));
    super::locked(&intake.shared.missing).insert(hash(b"a note"));
    assert!(codes_sorted(&intake.documents()).contains(&"note.txt DocumentMissing".to_owned()));
}
fn codes_sorted(rows: &[super::listing::DocumentRow]) -> Vec<String> {
    let mut out: Vec<String> = rows.iter().map(|r| format!("{} {:?}", r.name, r.code)).collect();
    out.sort();
    out
}

#[test]
fn a_pdf_library_that_does_not_load_reads_nothing_and_blames_no_file() {
    let home = Home::new();
    let pages = super::read::Pdfium::load(&home.dir.path().join("none.dll"));
    let intake = open_with(&home, home.shared(), engine::on_disk(), Box::new(pages));
    put(&home.inbox(), "card.pdf", &statement(1, 3, 5).pdf);
    work(&home, &intake);
    assert_eq!(states(&home), [("card.pdf".to_owned(), State::Waiting)]);
    assert_eq!(intake.status().pause, Some(Code::ReaderStuck));
}

#[test]
fn a_statement_put_to_an_account_that_has_its_month_asks_again_and_can_replace_it() {
    let home = Home::new();
    let intake = open(&home);
    let (first, second) = (statement(1, 3, 5), statement(2, 3, 6));
    put(&home.inbox(), "first.pdf", &first.pdf);
    work(&home, &intake);
    put(&home.inbox(), "second.pdf", &second.pdf);
    work(&home, &intake);
    let question = which_account(&intake).remove(0);
    let account = question.accounts.expect("accounts").remove(0).id;
    assert_eq!(intake.answer(&question.id, &question.ask, Reply::Account(account)), Done::Refused { code: Code::Replaces });
    let question = intake.questions().remove(0);
    assert_eq!((question.code, question.other.as_deref()), (Code::Replaces, Some("first.pdf")), "{question:?}");
    assert_eq!(total(&home), truth(&first));
    click(intake.answer(&question.id, &question.ask, Reply::Replace(true)));
    assert_eq!(total(&home), truth(&second));
    assert!(intake.questions().is_empty());
}

#[test]
fn a_statement_whose_charges_a_report_has_asks_about_each_and_one_with_nothing_in_the_way_is_filed() {
    let home = Home::new();
    let intake = open(&home);
    file_reading(&home, 1, &common::report("1111", 2025, &[common::posted(800, (2025, 6, 5))]), None);
    let account = home.look(|m| m.transactions(2025).expect("rows")[0].account.clone());
    let bytes = b"%PDF- invented".to_vec();
    let sha256 = hash(&bytes);
    home.docs.put(&sha256, bytes, "june.pdf", 5).expect("puts");
    home.look(|m| {
        let file = model::File { sha256, name: "june.pdf", bytes: 14, media_type: "application/pdf", pages: None };
        super::write(m, 0, super::commit, |m, cx| model::refused_change(m, &file, model::Refused::MayRepeat, cx)).expect("writes");
    });
    let statement = common::card("1111", Some((2025, 5, 21)), (2025, 6, 20), &[common::made(800, (2025, 6, 3))]);
    super::locked(&intake.questions.readings).insert(sha256, Known::of("june.pdf", 14, statement));
    super::locked(&intake.shared.seen).note_choice(&sha256, &(super::settings::Noted::Account(model::Account::Existing(account)), None));
    let question = intake.questions().remove(0);
    let lines = question.lines.clone().expect("lines");
    assert_eq!((lines.len(), lines[0].line, lines[0].may_be.len()), (1, Some(1), 1), "{question:?}");
    // A reading with nothing in its way is filed by the next round, without him.
    let other = common::card("2222", Some((2025, 6, 21)), (2025, 7, 20), &[common::made(100, (2025, 7, 3))]);
    super::locked(&intake.questions.readings).insert(sha256, Known::of("june.pdf", 14, other));
    super::locked(&intake.shared.seen).note_choice(&sha256, &(super::settings::Noted::Account(model::Account::New), None));
    intake.shared.changed.store(false, Ordering::Relaxed);
    assert!(intake.questions()[0].lines.is_none());
    assert!(intake.shared.changed.load(Ordering::Relaxed));
}

#[test]
fn an_answer_that_cannot_be_written_says_why_and_a_stuck_reader_is_not_waited_for() {
    let home = Home::new();
    let mut shared = home.shared();
    static FAIL: AtomicUsize = AtomicUsize::new(0);
    shared.commit = |m, b| match FAIL.load(Ordering::SeqCst) {
        0 => super::commit(m, b),
        1 => {
            let e = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
            Err(model::WriteError::Journal(e.into()))
        }
        2 => Err(model::WriteError::Rejected(vec![])),
        _ => Err(model::WriteError::Broken),
    };
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(engine()));
    put(&home.inbox(), "card.pdf", &statement(1, 3, 5).pdf);
    work(&home, &intake);
    let id = home.look(|m| m.queue()[0].id.clone());
    for (fail, code) in [(1, Code::DiskFull), (2, Code::Rule), (3, Code::Io)] {
        FAIL.store(fail, Ordering::SeqCst);
        assert_eq!(intake.remove_document(id.as_str()), Done::Refused { code });
    }
    assert_eq!(intake.status().pause, Some(Code::Io));
    // A file in hand for over a minute holds the PDF library.
    super::locked(&intake.shared.reading).replace(super::read::InHand::begun(hash(b"x"), home.now.load(Ordering::SeqCst) - 61));
    let other = b"%PDF- other".to_vec();
    let sha256 = hash(&other);
    home.docs.put(&sha256, other, "other.pdf", 1).expect("puts");
    home.look(|m| {
        let file = model::File { sha256, name: "other.pdf", bytes: 11, media_type: "application/pdf", pages: None };
        super::write(m, 0, super::commit, |m, cx| model::refused_change(m, &file, model::Refused::MayRepeat, cx)).expect("writes");
    });
    assert_eq!(intake.answer(DocumentId::of(&sha256).as_str(), "", Reply::Account("new".into())), Done::Refused { code: Code::ReaderStuck });
}

#[test]
fn a_backup_never_made_and_one_of_records_that_lost_their_key_row() {
    let home = Home::new();
    let (stick, other) = (home.dir.path().join("stick"), home.dir.path().join("other"));
    fs::create_dir(&stick).expect("makes");
    fs::create_dir(&other).expect("makes");
    let intake = open(&home);
    intake.choose(Which::Backup, &stick).expect("chosen");
    assert_eq!(intake.status().backup.code, Code::BackupNone, "chosen, not yet made");
    assert!(intake.turn_backup());
    let drop_row = || {
        let db = rusqlite::Connection::open(records(&home).join("records.harvest")).expect("opens");
        db.execute("DELETE FROM keyslot", []).expect("deletes");
    };
    drop_row();
    intake.backup_now();
    assert!(intake.turn_backup());
    assert!(home.look(|m| m.records().store_id().is_some()), "the backup had the row: {:?}", intake.status().backup);
    drop_row();
    intake.choose(Which::Backup, &other).expect("chosen");
    assert!(intake.turn_backup());
    assert_eq!(intake.status().backup.code, Code::BackupNoSheet);
}

/// A folder that lists a name that is not text, and a file that cannot be opened.
struct Odd { folder: OnDisk, refuses: bool }
impl Look for Odd {
    fn list(&self, at: &str) -> io::Result<Vec<Item>> {
        let mut items = self.folder.list(at)?;
        items.push(Item { name: "caf\u{fffd}.pdf".to_owned(), sort: harvest_core::sweep::Sort::Unnamed, hidden: false, stamp: Stamp { size: 1, changed: 1 } });
        Ok(items)
    }
    fn open(&self, at: &str) -> io::Result<Box<dyn Open>> {
        if self.refuses { return Err(io::ErrorKind::TimedOut.into()); }
        self.folder.open(at)
    }
    fn writing(&self, _: &str) -> bool { false }
}

#[test]
fn a_dropped_folder_tells_a_name_that_is_not_text_and_keeps_what_cannot_be_read_now() {
    let home = Home::new();
    let folders: Folders = Box::new(|root, inbox| Box::new(Odd { folder: OnDisk { root: root.to_path_buf(), inbox }, refuses: !inbox }));
    let intake = open_with(&home, home.shared(), folders, Box::new(engine()));
    let out = home.dir.path().join("elsewhere");
    fs::create_dir(&out).expect("makes");
    put(&out, "a.txt", b"not now");
    intake.add(vec![out.clone()]);
    work(&home, &intake);
    assert_eq!(super::locked(&intake.shared.seen).dropped, [out]);
    let names: Vec<(String, Code)> = intake.status().not_taken.into_iter().map(|n| (n.name, n.code)).collect();
    assert_eq!(names, vec![("caf\u{fffd}.pdf".to_owned(), Code::BadName); 2], "the inbox and the dropped folder");
}

#[test]
fn a_write_that_breaks_tells_the_keeper_of_the_records() {
    struct Told(Held, Arc<AtomicU32>);
    impl Books for Told {
        fn run(&self, job: Job) -> bool { self.0.run(job) }
        fn run_now(&self, job: Job) -> bool { self.0.run(job) }
        fn broken(&self) { self.1.fetch_add(1, Ordering::SeqCst); }
    }
    let home = Home::new();
    let told = Arc::new(AtomicU32::new(0));
    let now = Arc::clone(&home.now);
    let desk = Desk::new(Box::new(Told(home.held.clone(), Arc::clone(&told))));
    let mut shared = Shared::new(Arc::clone(&home.docs), desk, Box::new(move || now.load(Ordering::SeqCst)));
    shared.commit = |_, _| Err(model::WriteError::Broken);
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(engine()));
    put(&home.inbox(), "a.txt", b"one");
    work(&home, &intake);
    assert_eq!((intake.status().pause, told.load(Ordering::SeqCst)), (Some(Code::Io), 1));
}

#[test]
fn the_list_is_made_a_part_at_a_time_so_that_nothing_waits_for_all_of_it() {
    struct Counted(Held, Arc<AtomicU32>);
    impl Books for Counted {
        fn run(&self, job: Job) -> bool { self.0.run(job) }
        fn run_now(&self, job: Job) -> bool {
            self.1.fetch_add(1, Ordering::SeqCst);
            self.0.run(job)
        }
    }
    let home = Home::new();
    for n in 0..90 { put(&home.inbox(), &format!("note {n:02}.txt"), format!("invented note {n}").as_bytes()); }
    let jobs = Arc::new(AtomicU32::new(0));
    let now = Arc::clone(&home.now);
    let desk = Desk::new(Box::new(Counted(home.held.clone(), Arc::clone(&jobs))));
    let shared = Shared::new(Arc::clone(&home.docs), desk, Box::new(move || now.load(Ordering::SeqCst)));
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(engine()));
    work(&home, &intake);
    jobs.store(0, Ordering::SeqCst);
    let rows = intake.documents();
    // One for the order, then one for each 40.
    assert_eq!((rows.len(), jobs.load(Ordering::SeqCst)), (90, 4));
    let whole: Vec<String> = home.look(|m| m.documents().into_iter().map(|d| d.name).collect());
    assert_eq!(rows.into_iter().map(|r| r.name).collect::<Vec<_>>(), whole);
}

/// A Recycle Bin that is a folder of the test.
struct Bin { into: PathBuf, full: Arc<AtomicBool> }
impl crate::recycle::Bin for Bin {
    fn bin(&self, path: &Path) -> io::Result<()> {
        if self.full.load(Ordering::SeqCst) { return Err(io::ErrorKind::Other.into()); }
        fs::rename(path, self.into.join(path.file_name().expect("a name")))
    }
}
/// Intake with a bin, a filed statement and a note in the inbox, and a backup place.
fn with_a_bin(home: &Home) -> (Arc<Intake>, Arc<AtomicBool>, PathBuf) {
    let intake = open(home);
    let (into, stick) = (home.dir.path().join("bin"), home.dir.path().join("stick"));
    fs::create_dir_all(&into).expect("makes");
    fs::create_dir_all(&stick).expect("makes");
    let full = Arc::new(AtomicBool::new(false));
    intake.set_bin(Box::new(Bin { into, full: Arc::clone(&full) }));
    put(&home.inbox(), "card.pdf", &statement(1, 3, 5).pdf);
    put(&home.inbox(), "note.txt", b"a note");
    work(home, &intake);
    intake.set_empty_inbox(true).expect("kept");
    (intake, full, stick)
}
fn back_up(intake: &Intake, stick: &Path) {
    intake.choose(Which::Backup, stick).expect("chosen");
    intake.backup_now();
    assert!(intake.turn_backup());
}
fn empty(home: &Home, intake: &Intake) -> bool {
    home.pass(10);
    intake.turn_bin()
}

#[test]
fn r1_a_counted_file_leaves_the_inbox_once_it_is_backed_up_and_no_other() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    assert!(!empty(&home, &intake), "no backup yet");
    back_up(&intake, &stick);
    intake.set_empty_inbox(false).expect("kept");
    assert!(!empty(&home, &intake), "the tick is off");
    intake.set_empty_inbox(true).expect("kept");
    assert!(empty(&home, &intake));
    assert!(!home.inbox().join("card.pdf").exists());
    assert!(home.dir.path().join("bin/card.pdf").exists());
    assert!(home.inbox().join("note.txt").exists(), "he cannot open the stored copy yet");
    assert_eq!(filed(&home), 1);
}

#[test]
fn r1_a_file_stays_while_the_backup_is_behind_or_lacks_it() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    // Something more was recorded since: the history is not the one backed up.
    put(&home.inbox(), "later.txt", b"later");
    work(&home, &intake);
    assert!(!empty(&home, &intake));
    // The copy in the backup is gone.
    back_up(&intake, &stick);
    fn sealed(dir: &Path, out: &mut Vec<PathBuf>) {
        for path in fs::read_dir(dir).expect("lists").map(|e| e.expect("entry").path()) {
            if path.is_dir() { sealed(&path, out); } else if path.extension().is_some_and(|e| e == "sealed") { out.push(path); }
        }
    }
    let mut copies = Vec::new();
    sealed(&stick, &mut copies);
    for copy in copies { fs::remove_file(copy).expect("removes"); }
    assert!(!empty(&home, &intake));
    assert!(home.inbox().join("card.pdf").exists());
}

#[test]
fn r1_a_file_a_question_is_about_stays() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    let first = statement(1, 3, 5);
    let ending = |m: &Made| m.truth.account.as_ref().expect("an ending").value.clone();
    let corrected = (2..).map(|seed| statement(seed, 3, 6)).find(|m| ending(m) == ending(&first)).expect("one");
    put(&home.inbox(), "newer.pdf", &corrected.pdf);
    home.pass(1);
    work(&home, &intake);
    assert_eq!(intake.questions()[0].code, Code::Replaces);
    back_up(&intake, &stick);
    assert!(!empty(&home, &intake), "one is asked about, the other is what it is asked against");
    assert!(home.inbox().join("card.pdf").exists() && home.inbox().join("newer.pdf").exists());
}

#[test]
fn r1_nothing_dropped_is_moved_and_a_changed_file_stays() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    fs::write(home.inbox().join("card.pdf"), b"saved over").expect("writes");
    assert!(!empty(&home, &intake), "changed since it was read");
    put(&home.inbox(), "card.pdf", &statement(1, 3, 5).pdf);
    work(&home, &intake);
    back_up(&intake, &stick);
    intake.add(vec![home.inbox().join("card.pdf")]);
    assert!(!empty(&home, &intake), "he dropped it on the window");
    assert!(home.inbox().join("card.pdf").exists());
}

#[test]
fn r1_what_a_stop_left_aside_is_brought_back_and_a_refusal_shows_once() {
    let home = Home::new();
    let (intake, full, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    let aside = home.inbox().join(crate::recycle::ASIDE);
    fs::create_dir_all(&aside).expect("makes");
    fs::rename(home.inbox().join("card.pdf"), aside.join("card.pdf")).expect("moves");
    full.store(true, Ordering::SeqCst);
    assert!(!empty(&home, &intake));
    assert!(home.inbox().join("card.pdf").exists() && !aside.exists());
    assert_eq!(named(&intake.status()), [("card.pdf", Code::BinRefused)]);
    intake.dismiss(&dismissal(&intake, "card.pdf"));
    full.store(false, Ordering::SeqCst);
    assert!(!empty(&home, &intake), "not tried again in this run");
    assert_eq!(intake.status().not_taken, []);
}

#[test]
fn a_dismissed_file_is_listed_again_when_it_is_offered_again() {
    let home = Home::new();
    let intake = open(&home);
    put(&home.inbox(), "run.pdf", b"MZ");
    work(&home, &intake);
    assert_eq!(intake.status().not_taken.len(), 1);
    intake.dismiss(&dismissal(&intake, "run.pdf"));
    work(&home, &intake);
    assert_eq!(intake.status().not_taken, []);
    fs::remove_file(home.inbox().join("run.pdf")).expect("removes");
    work(&home, &intake);
    put(&home.inbox(), "run.pdf", b"MZ");
    work(&home, &intake);
    assert_eq!(intake.status().not_taken.len(), 1);
}

#[test]
fn r1_the_tick_starts_off() {
    let home = Home::new();
    assert!(!open(&home).settings().empty_inbox);
}

#[test]
fn r1_a_file_he_puts_back_stays_for_good() {
    let mut home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    assert!(empty(&home, &intake));
    let (binned, path) = (home.dir.path().join("bin/card.pdf"), home.inbox().join("card.pdf"));
    fs::rename(&binned, &path).expect("put back");
    assert!(!empty(&home, &intake), "before the next look");
    work(&home, &intake);
    back_up(&intake, &stick);
    assert!(!empty(&home, &intake), "after it");
    drop(intake);
    home.restart();
    let intake = open(&home);
    intake.set_bin(Box::new(Bin { into: home.dir.path().join("bin"), full: Arc::default() }));
    work(&home, &intake);
    back_up(&intake, &stick);
    assert!(!empty(&home, &intake), "and after a restart");
    assert!(path.exists());
}

#[test]
fn r1_nothing_moves_while_the_drive_folder_cannot_be_found() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    let drive = home.dir.path().join("drive");
    fs::create_dir_all(&drive).expect("makes");
    intake.choose(Which::Watched, &drive).expect("chosen");
    back_up(&intake, &stick);
    fs::remove_dir(&drive).expect("goes");
    assert!(!empty(&home, &intake));
    fs::create_dir_all(&drive).expect("comes back");
    assert!(empty(&home, &intake));
}

#[cfg(unix)]
#[test]
fn r1_a_linked_hidden_folder_is_refused_and_nothing_behind_it_is_touched() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    let outside = home.dir.path().join("outside");
    fs::create_dir_all(outside.join("empty")).expect("makes");
    std::os::unix::fs::symlink(&outside, home.inbox().join(crate::recycle::ASIDE)).expect("links");
    assert!(!empty(&home, &intake));
    assert!(home.inbox().join("card.pdf").exists() && outside.join("empty").is_dir());
    assert_eq!(named(&intake.status()), [("card.pdf", Code::BinRefused)]);
}

#[test]
fn r1_a_restore_into_the_hidden_folder_comes_home_under_its_name_and_stays() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    assert!(empty(&home, &intake));
    // The bin of the system gives it back to where it was taken from.
    let aside = home.inbox().join(crate::recycle::ASIDE);
    fs::create_dir_all(&aside).expect("makes");
    fs::rename(home.dir.path().join("bin/card.pdf"), aside.join("card.pdf")).expect("restored");
    put(&home.inbox(), "card.pdf", b"another file of that name");
    assert!(!empty(&home, &intake));
    assert!(home.inbox().join("card (2).pdf").exists() && !aside.exists());
    work(&home, &intake);
    back_up(&intake, &stick);
    assert!(!empty(&home, &intake), "it stays");
}

/// A second statement of the same card, so that both are filed by rule.
fn two_statements(home: &Home) -> (Arc<Intake>, PathBuf) {
    let (intake, _, stick) = with_a_bin(home);
    put(&home.inbox(), "next.pdf", &statement(1, 4, 5).pdf);
    home.pass(1);
    work(home, &intake);
    assert_eq!(filed(home), 2, "{:?}", states(home));
    back_up(&intake, &stick);
    (intake, stick)
}
fn there(home: &Home) -> usize { ["card.pdf", "next.pdf"].iter().filter(|n| home.inbox().join(n).exists()).count() }

#[test]
fn r1_a_file_he_stopped_counting_stays() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    let id = home.look(|m| m.queue().into_iter().find(|d| d.name == "card.pdf").expect("there").id);
    click(intake.remove_document(id.as_str()));
    back_up(&intake, &stick);
    assert!(!empty(&home, &intake));
    assert!(home.inbox().join("card.pdf").exists());
}

#[test]
fn r1_nothing_moves_without_the_list_of_files_or_after_a_part_failed() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    for flag in [&intake.shared.seen_lost, &intake.shared.seen_unread, &intake.hurt] {
        flag.store(true, Ordering::SeqCst);
        assert!(!empty(&home, &intake));
        flag.store(false, Ordering::SeqCst);
    }
    assert!(empty(&home, &intake));
}

#[test]
fn r1_a_path_that_could_not_be_taken_at_the_last_look_stays() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    intake.stall(0, "card.pdf", Taken::Unread);
    assert!(!empty(&home, &intake));
    intake.stall(0, "card.pdf", Taken::Stored([0; 32]));
    assert!(empty(&home, &intake));
}

#[cfg(unix)]
#[test]
fn r1_the_drive_folder_is_never_emptied_wherever_it_has_come_to_lie() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    let (drive, inside) = (home.dir.path().join("drive"), home.inbox().join("sub"));
    fs::create_dir_all(&drive).expect("makes");
    intake.choose(Which::Watched, &drive).expect("chosen");
    fs::create_dir_all(&inside).expect("makes");
    put(&inside, "next.pdf", &statement(1, 4, 5).pdf);
    home.pass(1);
    work(&home, &intake);
    back_up(&intake, &stick);
    // Chosen outside; now it is a link into the inbox.
    fs::remove_dir(&drive).expect("goes");
    std::os::unix::fs::symlink(&inside, &drive).expect("links");
    super::locked(&intake.settings).watched = Some(drive);
    assert!(empty(&home, &intake), "the other one goes");
    assert!(inside.join("next.pdf").exists() && !home.inbox().join("card.pdf").exists());
}

#[test]
fn r1_a_charge_that_waits_for_an_answer_keeps_its_paper() {
    let home = Home::new();
    let intake = open(&home);
    let (into, stick) = (home.dir.path().join("bin"), home.dir.path().join("stick"));
    fs::create_dir_all(&into).expect("makes");
    fs::create_dir_all(&stick).expect("makes");
    intake.set_bin(Box::new(Bin { into, full: Arc::default() }));
    intake.set_empty_inbox(true).expect("kept");
    file_reading(&home, 1, &june(), None);
    let account = home.look(|m| m.transactions(2025).expect("rows")[0].account.clone());
    file_reading(&home, 2, &common::report("1111", 2025, &two()), Some(account));
    file_reading(&home, 1, &june(), None);
    let asked = home.look(|m| {
        let charge = m.not_answered().into_iter().next().expect("one is held");
        m.lines(&charge).expect("lines")[0].1.sha256()
    });
    let listed: Vec<[u8; 32]> = home.look(|m| m.queue().into_iter().map(|d| d.id.sha256()).collect());
    let (length, head) = home.look(|m| (m.records().len(), m.head_at(m.records().len()).expect("a head")));
    let go = home.look(|m| super::emptying::may_go(m, length, head, &listed));
    assert!(!go.contains(&asked), "{go:?}");
}

/// A bin that does something while it takes the first file.
struct Meanwhile { into: PathBuf, intake: Weak<Intake>, then: fn(&Intake) }
impl crate::recycle::Bin for Meanwhile {
    fn bin(&self, path: &Path) -> io::Result<()> {
        (self.then)(&self.intake.upgrade().expect("open"));
        fs::rename(path, self.into.join(path.file_name().expect("a name")))
    }
}

#[test]
fn r1_the_tick_turned_off_or_a_rest_ends_the_turn_between_two_files() {
    let off: fn(&Intake) = |i| { i.set_empty_inbox(false).expect("kept"); };
    let rest: fn(&Intake) = |i| i.resting.store(true, Ordering::SeqCst);
    for then in [off, rest] {
        let home = Home::new();
        let intake = open(&home);
        let (into, stick) = (home.dir.path().join("bin"), home.dir.path().join("stick"));
        fs::create_dir_all(&into).expect("makes");
        fs::create_dir_all(&stick).expect("makes");
        intake.set_bin(Box::new(Meanwhile { into, intake: Arc::downgrade(&intake), then }));
        intake.set_empty_inbox(true).expect("kept");
        put(&home.inbox(), "card.pdf", &statement(1, 3, 5).pdf);
        put(&home.inbox(), "next.pdf", &statement(1, 4, 5).pdf);
        work(&home, &intake);
        back_up(&intake, &stick);
        assert!(empty(&home, &intake));
        assert_eq!(there(&home), 1);
    }
}

#[test]
fn r1_the_backup_of_another_history_does_not_count() {
    let home = Home::new();
    let (intake, _) = two_statements(&home);
    let other = Home::new();
    let (theirs, stick) = two_statements(&other);
    drop(theirs);
    super::locked(&intake.settings).backup = Some(stick);
    assert!(!empty(&home, &intake));
    assert_eq!(there(&home), 2);
}

#[test]
fn r1_a_file_that_stayed_is_proved_again_only_once_the_inbox_has_taken_it_anew() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    let path = home.inbox().join("card.pdf");
    let bytes = fs::read(&path).expect("reads");
    let changed = fs::metadata(&path).expect("is").modified().expect("a time");
    let write = |bytes: &[u8]| {
        fs::write(&path, bytes).expect("writes");
        fs::File::options().write(true).open(&path).expect("opens").set_modified(changed).expect("sets");
    };
    write(&vec![b'x'; bytes.len()]);
    assert!(!empty(&home, &intake), "not the stored one");
    write(&bytes);
    assert!(!empty(&home, &intake), "not read again for nothing");
    put(&home.inbox(), "card.pdf", &bytes);
    work(&home, &intake);
    back_up(&intake, &stick);
    assert!(empty(&home, &intake));
}

#[test]
fn r1_nothing_moves_that_cannot_be_noted_first() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    let list = records(&home).join("seen.sealed");
    fs::remove_file(&list).expect("removes");
    fs::create_dir(&list).expect("in its place");
    assert!(!empty(&home, &intake));
    assert!(home.inbox().join("card.pdf").exists());
}

#[test]
fn r1_lost_settings_leave_the_tick_off() {
    let mut home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    back_up(&intake, &stick);
    drop(intake);
    fs::write(records(&home).join("settings.sealed"), b"not the settings").expect("writes");
    home.restart();
    let intake = open(&home);
    assert_eq!((intake.settings().code, intake.settings().empty_inbox), (Some(Code::SettingsLost), false));
}

#[test]
fn r1_a_document_says_what_was_put_back_and_that_a_copy_was_there() {
    let home = Home::new();
    let (intake, _, stick) = with_a_bin(&home);
    put(&home.inbox(), "copy.pdf", &statement(1, 3, 5).pdf);
    home.pass(1);
    work(&home, &intake);
    back_up(&intake, &stick);
    assert!(empty(&home, &intake));
    let row = |intake: &Intake| intake.documents().into_iter().find(|r| r.kind == "application/pdf").expect("there");
    let seen = row(&intake);
    assert_eq!((seen.copy, seen.put_back), (true, false));
    fs::rename(home.dir.path().join("bin/card.pdf"), home.inbox().join("card.pdf")).expect("put back");
    work(&home, &intake);
    back_up(&intake, &stick);
    assert!(!empty(&home, &intake));
    assert!(row(&intake).put_back);
}

#[test]
fn a_dismissal_that_takes_a_folder_with_it_says_which() {
    let home = Home::new();
    let intake = open(&home);
    let folder = home.dir.path().join("papers");
    fs::create_dir_all(&folder).expect("makes");
    put(&folder, "a.txt", b"a");
    intake.add(vec![folder.clone()]);
    intake.stall(1, &folder.join("a.txt").to_string_lossy(), Taken::Unread);
    home.pass(60);
    let line = intake.status().not_taken.remove(0);
    assert_eq!((line.name.as_str(), line.folder.as_deref()), ("a.txt", Some("papers")));
    intake.dismiss(&line.dismiss.expect("can be dismissed"));
    assert!(intake.status().not_taken.is_empty() && super::locked(&intake.shared.seen).dropped.is_empty());
}

#[test]
fn settings_that_turn_out_damaged_when_read_again_are_said_lost_and_an_inbox_is_made() {
    let home = Home::new();
    let path = records(&home).join("settings.sealed");
    fs::create_dir_all(&path).expect("cannot be read");
    let intake = open(&home);
    assert_eq!(intake.status().pause, Some(Code::ListUnread));
    assert_eq!(intake.forget_watched(), Err(Code::Io));
    assert_eq!(intake.set_empty_inbox(true), Err(Code::Io));
    fs::remove_dir(&path).expect("removes");
    fs::write(&path, b"not the settings").expect("damaged");
    let view = intake.set_empty_inbox(false).expect("can be chosen again");
    assert_eq!((view.code, view.inbox.is_empty()), (Some(Code::SettingsLost), false));
    assert_eq!(intake.status().pause, Some(Code::SettingsLost));
}

#[test]
fn a_list_that_turns_out_damaged_when_read_again_is_said_lost() {
    let home = Home::new();
    let path = records(&home).join("seen.sealed");
    fs::create_dir_all(&path).expect("cannot be read");
    let intake = open(&home);
    assert_eq!(intake.status().pause, Some(Code::ListUnread));
    fs::remove_dir(&path).expect("removes");
    fs::write(&path, b"not the list").expect("damaged");
    intake.set_paused(false).expect("kept");
    assert_eq!(intake.status().pause, Some(Code::ListLost));
}

#[test]
fn a_setting_that_cannot_be_kept_is_refused() {
    let home = Home::new();
    let intake = open(&home);
    let path = records(&home).join("settings.sealed");
    let _ = fs::remove_file(&path);
    fs::create_dir(&path).expect("in its place");
    assert_eq!(intake.set_empty_inbox(true), Err(Code::Io));
}

/// Records that hold their settings file as it was and then cannot keep another: a folder stands in its place.
struct Unkeepable { path: PathBuf, kept: Vec<u8> }
impl Unkeepable {
    fn at(home: &Home) -> Unkeepable {
        let path = records(home).join("settings.sealed");
        let kept = fs::read(&path).expect("settings are kept");
        fs::remove_file(&path).expect("removes");
        fs::create_dir(&path).expect("in its place");
        Unkeepable { path, kept }
    }
    fn mend(self) {
        fs::remove_dir(&self.path).expect("removes");
        fs::write(&self.path, self.kept).expect("puts it back");
    }
}
fn folder(home: &Home, name: &str) -> PathBuf {
    let path = home.dir.path().join(name);
    fs::create_dir(&path).expect("makes");
    path
}
fn entries(dir: &Path) -> usize { fs::read_dir(dir).expect("lists").count() }
/// Every sealed file below a folder.
fn sealed(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).expect("lists").map(|e| e.expect("entry")) {
        let path = entry.path();
        if path.is_dir() { found.extend(sealed(&path)); } else if path.extension().is_some_and(|e| e == "sealed") { found.push(path); }
    }
    found
}

#[test]
fn f3_a_save_that_fails_changes_nothing() {
    let home = Home::new();
    let (old, new, watched_old, watched_new, inbox_new) = (folder(&home, "old"), folder(&home, "new"), folder(&home, "w-old"), folder(&home, "w-new"), folder(&home, "i-new"));
    let intake = open(&home);
    intake.choose(Which::Backup, &old).expect("chosen");
    intake.choose(Which::Watched, &watched_old).expect("chosen");
    assert!(intake.turn_backup(), "backed up in the old place");
    let stamp = Stamp { size: 1, changed: 1 };
    for which in [Folder::Inbox, Folder::Watched] {
        super::locked(&intake.shared.seen).folder_mut(which).insert("known.pdf".into(), super::settings::SeenFile::new(stamp, super::settings::Outcome::Document([4; 32])));
    }
    let before = super::locked(&intake.settings).clone();
    let state = intake.status().backup;
    assert_eq!(state.code, Code::BackupGood);

    let broken = Unkeepable::at(&home);
    let to_new = new.clone();
    assert_eq!(intake.change(|s| (s.watched, s.backup, s.first) = (Some(watched_new.clone()), Some(to_new), Some(0))), Err(Code::Io), "both places in one change");
    assert_eq!(intake.choose(Which::Backup, &new), Err(Code::Io));
    assert_eq!(intake.choose(Which::Watched, &watched_new), Err(Code::Io));
    assert_eq!(intake.choose(Which::Inbox, &inbox_new), Err(Code::Io));
    assert_eq!(intake.forget_watched(), Err(Code::Io));
    assert_eq!(*super::locked(&intake.settings), before, "memory has the old places");
    assert_eq!(intake.status().backup, state, "what was known of the backup stays");
    for which in [Folder::Inbox, Folder::Watched] {
        assert!(super::locked(&intake.shared.seen).folder(which).contains_key("known.pdf"), "what was seen in {which:?} stays");
    }
    broken.mend();
    assert_eq!(super::settings::load(&home.docs), Ok(before.clone()), "the file has the old places");

    intake.backup_now();
    assert!(intake.turn_backup());
    assert_eq!(entries(&new), 0, "no file in the new place");
    assert!(entries(&old) > 0);
    let after = super::locked(&intake.settings).clone();
    assert_eq!((after.backup, after.watched, after.inbox, after.first), (before.backup, before.watched, before.inbox, before.first));
}

type Once = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;
/// The records, with a job to do once, in the middle of a turn of the backup.
struct Stirs { held: Held, once: Once, skip: Arc<AtomicUsize> }
impl Books for Stirs {
    fn run(&self, job: Job) -> bool {
        let skipped = self.skip.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_ok();
        let then = if skipped { None } else { self.once.lock().expect("free").take() };
        if let Some(then) = then { then(); }
        self.held.run(job)
    }
}
/// The records, that answer only so many more jobs: after that the list of documents is not given.
struct Cuts { held: Held, allow: Arc<AtomicUsize> }
impl Books for Cuts {
    fn run(&self, job: Job) -> bool {
        self.allow.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_ok() && self.held.run(job)
    }
}
/// Intake whose next turn of the backup does `then` after it has taken the place it makes the backup in.
fn stirred(home: &Home) -> (Arc<Intake>, Once, Arc<AtomicUsize>) {
    let (once, skip) = (Once::default(), Arc::new(AtomicUsize::new(0)));
    let now = Arc::clone(&home.now);
    let desk = Desk::new(Box::new(Stirs { held: home.held.clone(), once: Arc::clone(&once), skip: Arc::clone(&skip) }));
    let shared = Shared::new(Arc::clone(&home.docs), desk, Box::new(move || now.load(Ordering::SeqCst)));
    (open_with(home, shared, engine::on_disk(), Box::new(engine())), once, skip)
}

#[test]
fn f4_a_backup_that_ends_late_does_not_count_for_the_new_place() {
    for check in [false, true] {
        let home = Home::new();
        let (old, new) = (folder(&home, "old"), folder(&home, "new"));
        let (intake, once, skip) = stirred(&home);
        intake.choose(Which::Backup, &old).expect("chosen");
        // What a check looks at.
        if check { assert!(intake.turn_backup()); }
        let weak = Arc::downgrade(&intake);
        let to_new = new.clone();
        *once.lock().expect("free") = Some(Box::new(move || { weak.upgrade().expect("open").choose(Which::Backup, &to_new).expect("chosen"); }));
        // The first job of a turn asks for the length; a check then asks for the documents, a backup for the head.
        if check { skip.store(1, Ordering::SeqCst); intake.check_backup(); }
        let before = entries(&old);
        assert!(intake.turn_backup());
        assert_eq!(entries(&old) > before, !check, "a backup was made where it was begun, a check made nothing");
        let settings = super::locked(&intake.settings).clone();
        assert_eq!((settings.backup.as_deref(), settings.good, settings.next.as_str()), (Some(fs::canonicalize(&new).expect("resolves").as_path()), None, ""), "good stays empty");
        let state = intake.status().backup;
        assert_eq!((state.code, state.at, state.checked), (Code::BackupNone, None, None), "{state:?}");
        assert_eq!(entries(&new), 0);

        assert!(intake.turn_backup(), "the next turn makes one in the new place");
        if check { assert_eq!(intake.status().backup.checked, None); }
        assert!(entries(&new) > 0);
        assert_eq!(intake.status().backup.code, Code::BackupGood);
        assert!(super::locked(&intake.settings).good.is_some());
    }
}

#[test]
fn f4_a_backup_before_an_update_that_ends_late_is_refused() {
    let home = Home::new();
    let (old, new) = (folder(&home, "old"), folder(&home, "new"));
    let (intake, once, _) = stirred(&home);
    intake.choose(Which::Backup, &old).expect("chosen");
    let weak = Arc::downgrade(&intake);
    *once.lock().expect("free") = Some(Box::new(move || { weak.upgrade().expect("open").choose(Which::Backup, &new).expect("chosen"); }));
    assert_eq!(intake.backup_before_update(), Err(Code::BackupFailed));
    assert_eq!(super::locked(&intake.settings).good, None);
    assert_eq!(intake.backup_before_update(), Ok(()), "and one in the new place is good");
    assert!(super::locked(&intake.settings).good.is_some());
}

#[test]
fn f5_first_stands_where_it_was_written_and_otherwise_where_the_settings_say() {
    use super::settings::{self, Settings};
    let with = |first, backup: bool| Settings { first, backup: backup.then(|| "stick".into()), ..Settings::default() };
    // Absent: a place that is set wins, then no document, otherwise finished.
    assert_eq!([(true, true), (true, false), (false, true), (false, false)].map(|(backup, docs)| with(None, backup).first_step(docs)), [0, 0, 0, 3]);
    // Written: what was written, whatever else is there.
    assert_eq!([(Some(3), true, true), (Some(3), false, true), (Some(0), false, false), (Some(7), false, false)].map(|(first, backup, docs)| with(first, backup).first_step(docs)), [3, 3, 0, 0]);

    // An older file opens.
    let home = Home::new();
    home.docs.keep(harvest_core::docs::Small::Settings, br#"{"paused":true,"backup":"stick"}"#).expect("keeps");
    assert_eq!(settings::load(&home.docs).map(|s| (s.first, s.paused)), Ok((None, true)));

    // Place set and no document: finished. No place and no document: step 3. A document: finished.
    let home = Home::new();
    settings::save(&home.docs, &with(None, true)).expect("keeps");
    assert_eq!(open(&home).first_step(), 0);
    let home = Home::new();
    let intake = open(&home);
    assert_eq!(intake.first_step(), 3);
    put(&home.inbox(), "a.txt", b"one");
    work(&home, &intake);
    assert!(filed(&home) + states(&home).len() > 0, "a document is there");
    assert_eq!(intake.first_step(), 0);

    // Choosing a backup folder writes 0, over a 3 that was there.
    let home = Home::new();
    let place = folder(&home, "place");
    let intake = open(&home);
    intake.change(|s| s.first = Some(3)).expect("kept");
    assert_eq!(intake.first_step(), 3);
    intake.choose(Which::Backup, &place).expect("chosen");
    assert_eq!(settings::load(&home.docs).map(|s| s.first), Ok(Some(0)));
    assert_eq!(intake.first_step(), 0);
    for which in [Which::Inbox, Which::Watched, Which::Exports] {
        intake.change(|s| s.first = Some(3)).expect("kept");
        intake.choose(which, &folder(&home, &format!("place-{which:?}"))).expect("chosen");
        assert_eq!(super::locked(&intake.settings).first, Some(3), "{which:?} leaves it");
    }
    // Absent, a place set, and the records emptied of documents: finished, never led through step 3 again.
    assert_eq!(Settings { backup: Some("stick".into()), ..Settings::default() }.first_step(false), 0);
    // "Start over" keeps the settings: a 0 stays.
    intake.change(|s| s.first = Some(0)).expect("kept");
    assert!(settings::after_exchange(&home.docs, harvest_core::vault::Wanted::Begin, None));
    assert_eq!(settings::load(&home.docs).map(|s| s.first), Ok(Some(0)));
}

#[test]
fn f6_the_check_answers_what_it_found_and_a_fault_another_place_and_a_restart_leave_no_line() {
    let home = Home::new();
    let (old, other) = (folder(&home, "old"), folder(&home, "other"));
    let intake = open(&home);
    put(&home.inbox(), "a.txt", b"one");
    intake.choose(Which::Backup, &old).expect("chosen");
    work(&home, &intake);
    intake.backup_now();
    assert!(intake.turn_backup());
    assert_eq!(intake.status().backup.code, Code::BackupGood);
    let checked = |intake: &Intake| { intake.check_backup(); assert!(intake.turn_backup()); intake.status().backup };
    let at = || home.now.load(Ordering::SeqCst);

    // Nothing found.
    let state = checked(&intake);
    assert_eq!((state.code, state.checked), (Code::BackupGood, Some(super::backups::Checked { at: at(), mended: 0, damaged: false })));

    // A document of the backup copied again.
    let held = sealed(&old.join(fs::read_dir(&old).expect("lists").next().expect("a folder").expect("entry").file_name()));
    assert!(!held.is_empty(), "the backup holds a document");
    fs::remove_file(&held[0]).expect("removes");
    home.pass(5);
    let state = checked(&intake);
    assert_eq!(state.checked, Some(super::backups::Checked { at: at(), mended: 1, damaged: false }), "{state:?}");

    // A newer copy of the records that does not open, an earlier one did.
    let backup = fs::read_dir(&old).expect("lists").next().expect("a folder").expect("entry").path();
    fs::write(backup.join("records 2031-01-01 000000 00000001 abcdef12.harvest"), b"not records").expect("writes");
    let state = checked(&intake);
    assert_eq!((state.code, state.checked), (Code::BackupGood, Some(super::backups::Checked { at: at(), mended: 0, damaged: true })), "{state:?}");

    // A restart does not know it.
    assert_eq!(open(&home).status().backup.checked, None);
    // A backup made since ends the line only when it says that the newest copy did not open.
    intake.backup_now();
    assert!(intake.turn_backup());
    assert_eq!(intake.status().backup.checked, None);
    fs::remove_file(backup.join("records 2031-01-01 000000 00000001 abcdef12.harvest")).expect("removes");
    let line = checked(&intake).checked;
    assert_eq!(line.map(|c| (c.mended, c.damaged)), Some((0, false)));
    intake.backup_now();
    assert!(intake.turn_backup());
    assert_eq!(intake.status().backup.checked, line, "a backup does not end the line of a check");

    // A fault, a check that could not end, and another place.
    let documents = sealed(&home.dir.path().join("records"));
    let held = sealed(&backup);
    assert!(!documents.is_empty() && !held.is_empty());
    for gone in documents.iter().chain(&held).filter(|p| p.parent().is_some_and(|d| d.file_name().is_some_and(|n| n != "records"))) { let _ = fs::remove_file(gone); }
    let state = checked(&intake);
    assert!(state.checked.is_none() && state.code != Code::BackupGood, "{state:?}");
    intake.backup_now();
    assert!(intake.turn_backup());
    checked(&intake);
    fs::rename(&old, home.dir.path().join("away")).expect("renames");
    let state = checked(&intake);
    assert_eq!((state.code, state.checked), (Code::BackupPlaceMissing, None));
    fs::rename(home.dir.path().join("away"), &old).expect("renames");
    intake.choose(Which::Backup, &other).expect("chosen");
    assert_eq!(intake.status().backup.checked, None);
}

fn records_files(place: &Path) -> usize {
    let folder = fs::read_dir(place).expect("lists").map(|e| e.expect("entry").path()).find(|p| p.is_dir()).expect("a backup folder");
    fs::read_dir(folder).expect("lists").filter(|e| e.as_ref().expect("entry").file_name().to_string_lossy().starts_with("records ")).count()
}

#[test]
fn f7_a_backup_whose_note_cannot_be_kept_is_not_made_again_but_noted_once_it_can() {
    let home = Home::new();
    let place = folder(&home, "place");
    let intake = open(&home);
    intake.choose(Which::Backup, &place).expect("chosen");
    assert!(intake.turn_backup());
    let begun = records_files(&place);
    put(&home.inbox(), "a.txt", b"one");
    work(&home, &intake);
    let good = super::locked(&intake.settings).good.clone();
    let broken = Unkeepable::at(&home);
    intake.backup_now();
    assert!(intake.turn_backup());
    assert_eq!(intake.status().backup.code, Code::BackupFailed);
    let made = records_files(&place);
    assert!(made > begun, "one more was made");
    for _ in 0..5 {
        home.pass(61);
        intake.backup_now();
        assert!(intake.turn_backup());
        assert_eq!(records_files(&place), made, "the note is tried again, not the backup");
    }
    broken.mend();
    home.pass(61);
    assert!(intake.turn_backup());
    let now = super::locked(&intake.settings).good.clone();
    assert!(now.is_some() && now != good, "noted");
    assert_eq!(records_files(&place), made);
    assert_eq!(intake.status().backup.code, Code::BackupGood);
    home.pass(61);
    assert!(!intake.turn_backup(), "and nothing more is due");
    assert_eq!(records_files(&place), made);
}

#[test]
fn f8_a_check_whose_list_of_documents_was_not_given_does_not_find_no_fault() {
    let home = Home::new();
    let place = folder(&home, "place");
    let allow = Arc::new(AtomicUsize::new(usize::MAX));
    let desk = Desk::new(Box::new(Cuts { held: home.held.clone(), allow: Arc::clone(&allow) }));
    let now = Arc::clone(&home.now);
    let shared = Shared::new(Arc::clone(&home.docs), desk, Box::new(move || now.load(Ordering::SeqCst)));
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(engine()));
    intake.choose(Which::Backup, &place).expect("chosen");
    assert!(intake.turn_backup());
    // The length is given, the list of documents is not.
    allow.store(1, Ordering::SeqCst);
    intake.check_backup();
    assert!(intake.turn_backup());
    let state = intake.status().backup;
    assert_eq!((state.code, state.checked), (Code::BackupFailed, None));
}

#[test]
fn f9_a_backup_before_an_update_or_a_start_over_that_cannot_be_noted_is_refused() {
    let home = Home::new();
    let place = folder(&home, "place");
    let intake = open(&home);
    assert_eq!(intake.backup_before_again(), Err(Code::BackupNone), "no start over without a place");
    intake.choose(Which::Backup, &place).expect("chosen");
    let broken = Unkeepable::at(&home);
    assert_eq!(intake.backup_before_update(), Err(Code::BackupFailed));
    assert_eq!(intake.backup_before_again(), Err(Code::BackupFailed));
    broken.mend();
    assert_eq!(intake.backup_before_update(), Ok(()));
    assert!(intake.backup_before_again().is_ok());
}
