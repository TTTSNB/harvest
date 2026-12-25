//! W2-workbooks Task 8 (K22 to K25): past workbooks are dropped in like any other file, read in the
//! reader thread, and teach the ledger labels, which move no figure. Every shop and amount is invented.
use super::{
    engine::{self, Intake},
    engine_tests::{open_with, put, states, work},
    fixture::Home,
    places::OnDisk,
    read::{self, Pages, Reader},
    settings::Folder,
    take::{self, Waits},
    Code,
};
use harvest_core::{
    file::{ledger, past::compared},
    model::{self, ids::{CategoryId, DocumentId}, CategoryKind, Answer, Decision, State},
    pdf::{Page, PdfError},
    read::book::{self, Book, BookError, Outcome},
};
use harvest_synth::workbook::{make, BookFlaw, BookPlan, DayPlan, InColumn, NameYear, Names, Place, RowPlan, SheetKind, SheetPlan};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    path::PathBuf,
    sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, mpsc, Arc, Mutex},
};

const HEADINGS: [&str; 5] = ["Clay", "Glaze", "Kiln", "Crates", "Fares"];

/// A workbook of a year with a column for each category: the given payments (name, day of March,
/// cents) under "Clay", and a line in every other column, so that its sums are proved.
pub(super) fn workbook(year: i32, paid: &[(&str, u8, i64)], flaws: &[BookFlaw]) -> Vec<u8> {
    let line = |name: &str, day: u8, column: usize, cents: i64| RowPlan {
        name: Some(name.to_owned()),
        day: DayPlan::Real((year, 3, day)),
        paid_with: None,
        amount: InColumn::One { column, cents },
    };
    let mut rows: Vec<_> = paid.iter().map(|(name, day, cents)| line(name, *day, 0, *cents)).collect();
    // A workbook of no amounts at all has none in the other columns either.
    let more = if paid.iter().all(|p| p.2 == 0) { 0 } else { 91_001 };
    rows.extend(["Ox", "Ewe", "Ram", "Kid"].iter().enumerate().map(|(i, n)| line(n, 20 + i as u8, i + 1, more + 7 * i as i64 * (more / 91_001))));
    let kind = SheetKind::Columns { total: Place::Below, names: Names::Left, headings: HEADINGS.map(str::to_owned).to_vec(), rows, outside: None };
    let sheets = vec![SheetPlan { name: "Costs".into(), hidden: false, kind }];
    make(&BookPlan { seed: 1, year, name_year: NameYear::Right, sheets, traits: vec![], flaws: flaws.to_vec() }).bytes
}

/// A running export: one payment of each (year, shop, day of March, cents he spent), oldest first.
fn export(paid: &[(i32, &str, u8, i64)]) -> Vec<u8> {
    let mut held = 900_000;
    let mut text = "Date,Time,TimeZone,Name,Type,Status,Currency,Amount,Balance,Transaction ID\n".to_owned();
    for (n, (year, shop, day, cents)) in paid.iter().enumerate() {
        held -= cents;
        text += &format!("03/{day:02}/{year},09:00:00,PST,{shop},General Payment,Completed,USD,-{}.{:02},{}.{:02},T{n}\n", cents / 100, cents % 100, held / 100, held % 100);
    }
    text.into_bytes()
}

pub(super) const KILN: (&str, u8, i64) = ("Cedar Kiln Works", 3, 4_000);
pub(super) const SHOP: (&str, u8, i64) = ("Invented Shop", 5, 700);
pub(super) const SHOPS: [(&str, u8, i64); 2] = [KILN, SHOP];
/// What the papers show: the shop in 2024, and both in 2025.
fn papers() -> Vec<u8> { export(&[(2024, SHOP.0, SHOP.1, SHOP.2), (2025, KILN.0, KILN.1, KILN.2), (2025, SHOP.0, SHOP.1, SHOP.2)]) }

/// The workbook reader as a test wants it: a file that ends in `wait` holds the reader until it is
/// let go, one that ends in `panic` panics, `other` makes every workbook an unknown spreadsheet.
pub(super) struct Odd { wait: Mutex<mpsc::Receiver<()>>, began: mpsc::Sender<()>, other: Arc<AtomicBool> }
impl Pages for Odd {
    fn pages(&self, _: &[u8]) -> Result<Vec<Page>, PdfError> { Err(PdfError::Damaged) }
    fn book(&self, bytes: &[u8]) -> Result<Book, BookError> {
        assert!(!bytes.ends_with(b"panic"), "an invented fault");
        if bytes.ends_with(b"wait") {
            let _ = self.began.send(());
            let _ = self.wait.lock().expect("free").recv();
        }
        if self.other.load(Ordering::SeqCst) {
            return Ok(Book { outcome: Outcome::Other, sheets: vec![] });
        }
        book::read(bytes.strip_suffix(b"wait").or(bytes.strip_suffix(b"panic")).unwrap_or(bytes))
    }
}
/// The reader, the way to let a held read go (dropping it lets every one go), and the signal that a read began.
pub(super) fn odd() -> (Odd, mpsc::Sender<()>, mpsc::Receiver<()>, Arc<AtomicBool>) {
    let ((release, wait), (began, begun), other) = (mpsc::channel(), mpsc::channel(), Arc::new(AtomicBool::new(false)));
    (Odd { wait: Mutex::new(wait), began, other: Arc::clone(&other) }, release, begun, other)
}
pub(super) fn free() -> Odd { odd().0 }
pub(super) fn start(home: &Home, pages: Odd) -> Arc<Intake> { open_with(home, home.shared(), engine::on_disk(), Box::new(pages)) }

pub(super) fn codes(intake: &Intake) -> Vec<(String, Code)> {
    let mut out: Vec<_> = intake.documents().into_iter().map(|r| (r.name, r.code)).collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
pub(super) fn stored(home: &Home, name: &str) -> String {
    match states(home).into_iter().find(|s| s.0 == name).expect("stored").1 {
        State::Refused { name, .. } => name,
        State::Waiting => "waiting".to_owned(),
        State::In(_) => "in".to_owned(),
        State::Out(_) => "out".to_owned(),
    }
}

/// The documents that keep the year 2025 from being complete.
pub(super) fn waiting(home: &Home) -> usize {
    home.look(|m| m.ledger().complete(2025).open.iter().filter(|o| matches!(o, ledger::Open::Document(_))).count())
}

#[test]
fn each_spreadsheet_has_its_word() {
    let home = Home::new();
    let intake = start(&home, free());
    let files: [(&str, Vec<u8>); 10] = [
        ("past.xlsx", workbook(2025, &SHOPS, &[])),
        ("blank.xlsx", workbook(2025, &[("Invented Shop", 5, 0)], &[])),
        ("far.xlsx", workbook(2025, &SHOPS, &[BookFlaw::FarCorner])),
        ("old.xls", workbook(2025, &SHOPS, &[BookFlaw::OldForm])),
        ("locked.xlsx", workbook(2025, &SHOPS, &[BookFlaw::Password])),
        ("twice.xlsx", workbook(2025, &SHOPS, &[BookFlaw::PartTwice])),
        ("cut.xlsx", workbook(2025, &SHOPS, &[BookFlaw::CutFile])),
        ("huge.xlsx", workbook(2025, &SHOPS, &[BookFlaw::LongCell])),
        ("saved.xlsx", workbook(2025, &SHOPS, &[BookFlaw::ResavedExport])),
        ("list.csv", papers()),
    ];
    for (name, bytes) in &files { put(&home.inbox(), name, bytes); }
    work(&home, &intake);
    let words: Vec<(String, String, Code)> = codes(&intake).into_iter().map(|(name, code)| (stored(&home, &name), name, code)).collect();
    let words: Vec<(&str, &str, Code)> = words.iter().map(|(s, n, c)| (n.as_str(), s.as_str(), *c)).collect();
    let expected = [
        ("blank.xlsx", "blank-workbook", Code::BlankWorkbook),
        ("far.xlsx", "other-spreadsheet", Code::OtherSpreadsheet),
        ("huge.xlsx", "workbook-too-large", Code::WorkbookTooLarge),
        ("list.csv", "in", Code::Filed),
        ("locked.xlsx", "old-workbook", Code::OldWorkbook),
        ("old.xls", "old-workbook", Code::OldWorkbook),
        ("past.xlsx", "past-workbook", Code::PastWorkbook),
        ("saved.xlsx", "resaved", Code::Resaved),
        ("twice.xlsx", "damaged", Code::DamagedFile),
    ];
    assert_eq!(words, expected, "{:?}", states(&home));
    // A file cut short has lost the list of its parts at its end, which is how a workbook is told: it is
    // left in the inbox as an archive, and never stored.
    let left: Vec<_> = intake.status().not_taken.into_iter().map(|n| (n.name, n.code)).collect();
    assert_eq!(left, [("cut.xlsx".to_owned(), Code::Archive)]);
    assert!(words.iter().all(|w| w.2 != Code::NotReadable && w.2 != Code::Later), "none is 'could not be read'");
}

#[test]
fn a_workbook_is_no_gap_in_a_year_and_any_other_spreadsheet_still_is() {
    let home = Home::new();
    let intake = start(&home, free());
    put(&home.inbox(), "list.csv", &papers());
    work(&home, &intake);
    let base = waiting(&home);
    put(&home.inbox(), "past.xlsx", &workbook(2025, &SHOPS, &[]));
    put(&home.inbox(), "blank.xlsx", &workbook(2025, &[("Invented Shop", 5, 0)], &[]));
    work(&home, &intake);
    assert_eq!((stored(&home, "past.xlsx"), stored(&home, "blank.xlsx"), waiting(&home)), ("past-workbook".to_owned(), "blank-workbook".to_owned(), base));
    put(&home.inbox(), "far.xlsx", &workbook(2025, &SHOPS, &[BookFlaw::FarCorner]));
    work(&home, &intake);
    assert_eq!(waiting(&home), base + 1, "an unknown spreadsheet may hold payments");
    put(&home.inbox(), "old.xls", &workbook(2025, &SHOPS, &[BookFlaw::OldForm]));
    work(&home, &intake);
    assert_eq!(waiting(&home), base + 2, "so may one that must be saved again");
}

/// What he decided for the workbooks: the year of each, and that "Clay" is Pottery.
fn decide(home: &Home, books: &[(&str, i32)]) -> CategoryId {
    home.look(|b| {
        let mut mint = model::Random;
        let mut cx = model::Context { now: model::lit::Time(0), mint: &mut mint };
        let (pottery, built) = model::category_change(b.model(), "Pottery", CategoryKind::Expense, &mut cx).expect("builds");
        b.commit(built).expect("commits");
        let mut said: Vec<Answer> = books.iter().map(|(n, year)| Answer { decision: Decision::PastBook(document_in(b, n), Some(*year)), reason: None }).collect();
        said.push(Answer { decision: Decision::Heading(compared("Clay"), Some(pottery.clone())), reason: None });
        let built = model::answer_change(b.model(), &said, &mut cx).expect("builds");
        b.commit(built).expect("commits");
        pottery
    })
}
pub(super) fn document_in(b: &ledger::Books, name: &str) -> DocumentId { b.documents().into_iter().find(|d| d.name == name).expect("stored").id }

/// The figures of 2025, and how many suggestions the workbooks give.
pub(super) fn figures(home: &Home) -> (ledger::Year, usize) {
    home.look(|b| (b.ledger().year(2025).expect("a year"), b.ledger().labels().all().len()))
}

/// Two workbooks, each of one shop, and the papers of both shops, read and decided about.
pub(super) fn two_books() -> (Home, Arc<Intake>, CategoryId) {
    let home = Home::new();
    let intake = start(&home, free());
    put(&home.inbox(), "list.csv", &papers());
    put(&home.inbox(), "kiln.xlsx", &workbook(2025, &[KILN], &[]));
    home.pass(10);
    put(&home.inbox(), "shop.xlsx", &workbook(2024, &[SHOP], &[]));
    work(&home, &intake);
    let pottery = decide(&home, &[("kiln.xlsx", 2025), ("shop.xlsx", 2024)]);
    assert_eq!(figures(&home).1, 2, "{:?}", states(&home));
    (home, intake, pottery)
}

pub(super) fn sealed(home: &Home) -> BTreeSet<PathBuf> {
    fs::read_dir(home.dir.path().join("records/documents")).expect("lists").map(|e| e.expect("entry").path()).collect()
}
/// Stores a file's sealed copy again, and says where it is.
pub(super) fn put_back(home: &Home, name: &str, bytes: &[u8]) -> PathBuf {
    let before = sealed(home);
    home.docs.put(&Sha256::digest(bytes).into(), bytes.to_vec(), name, 0).expect("puts");
    sealed(home).difference(&before).next().cloned().expect("a new file")
}

#[test]
fn a_workbook_that_cannot_be_read_at_start() {
    let (mut home, intake, pottery) = two_books();
    let before = figures(&home).0;
    drop(intake);
    // Every sealed copy is gone when the records open again, and the inbox holds none to store again;
    // all but the kiln workbook's are put back.
    for path in sealed(&home).into_iter().chain(fs::read_dir(home.inbox()).expect("lists").map(|e| e.expect("entry").path())) {
        fs::remove_file(path).expect("removes");
    }
    home.restart();
    put_back(&home, "list.csv", &papers());
    put_back(&home, "shop.xlsx", &workbook(2024, &[SHOP], &[]));
    let intake = start(&home, free());
    // The ledger is open and works before a single workbook has been read.
    assert_eq!(figures(&home), (before.clone(), 0));
    work(&home, &intake);
    assert_eq!(figures(&home), (before.clone(), 1), "the other workbook teaches, and no figure moves");
    assert_eq!(codes(&intake).into_iter().find(|c| c.0 == "kiln.xlsx").map(|c| c.1), Some(Code::DocumentMissing));
    // Present, but not to be opened for a while: tried again after a minute.
    drop(intake);
    let kiln = workbook(2025, &[KILN], &[]);
    let path = put_back(&home, "kiln.xlsx", &kiln);
    fs::remove_file(&path).expect("removes");
    fs::create_dir(&path).expect("makes");
    home.restart();
    let intake = start(&home, free());
    work(&home, &intake);
    assert_eq!(figures(&home), (before.clone(), 1), "{:?}", codes(&intake));
    fs::remove_dir(&path).expect("removes");
    assert_eq!(put_back(&home, "kiln.xlsx", &kiln), path);
    home.pass(61);
    work(&home, &intake);
    assert_eq!(figures(&home), (before, 2), "readable again: its suggestions are back");
    assert!(home.look(|b| b.ledger().labels().all().iter().all(|l| l.category == pottery)));
}

#[test]
fn a_workbook_kept_for_later_is_taken_up_by_itself() {
    let home = Home::new();
    let shared = home.shared();
    put(&home.inbox(), "old-news.xlsx", &workbook(2025, &SHOPS, &[]));
    let (folder, mut waits) = (OnDisk { root: home.inbox(), inbox: true }, Waits::default());
    for _ in 0..2 {
        take::sweep(&shared, Folder::Inbox, &folder, &mut waits);
        home.pass(10);
    }
    assert_eq!(stored(&home, "old-news.xlsx"), "waiting");
    let mut reader = Reader::default();
    while reader.step(&shared, &free()) {}
    assert_eq!(stored(&home, "old-news.xlsx"), "past-workbook");
}

#[test]
fn a_workbook_that_panics_is_set_aside_and_the_others_are_read() {
    let home = Home::new();
    let intake = start(&home, free());
    put(&home.inbox(), "list.csv", &papers());
    put(&home.inbox(), "bad.xlsx", &[workbook(2025, &SHOPS, &[]), b"panic".to_vec()].concat());
    put(&home.inbox(), "good.xlsx", &workbook(2025, &SHOPS, &[]));
    work(&home, &intake);
    assert_eq!((stored(&home, "bad.xlsx"), stored(&home, "good.xlsx")), ("reader-stopped".to_owned(), "past-workbook".to_owned()));
    assert_eq!(codes(&intake).into_iter().find(|c| c.0 == "bad.xlsx").map(|c| c.1), Some(Code::ReaderStopped));
}

/// A file whose lines are more than the records take in one change is set aside like any other that
/// is too large. The records have no fault, and what comes after it is read.
#[test]
fn a_file_too_large_for_one_change_is_set_aside_and_the_others_are_read() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let home = Home::new();
    let mut shared = home.shared();
    shared.commit = |m, built| {
        // The first is the stored file, the second its lines; the journal refuses before it writes.
        if CALLS.fetch_add(1, Ordering::SeqCst) == 1 { return Err(model::WriteError::Journal(harvest_core::journal::Error::TooBig)); }
        super::commit(m, built)
    };
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(free()));
    put(&home.inbox(), "list.csv", &papers());
    work(&home, &intake);
    assert_eq!(intake.shared.trouble(), None);
    put(&home.inbox(), "shop.xlsx", &workbook(2024, &[SHOP], &[]));
    work(&home, &intake);
    assert_eq!(codes(&intake), [("list.csv".to_owned(), Code::TableTooLarge), ("shop.xlsx".to_owned(), Code::PastWorkbook)]);
}

/// Starts one read that does not return, and lets it go without writing anything, as a process that
/// ends would. `slow`: it has lasted over sixty seconds, which counts as both starts.
fn crash(home: &Home, slow: bool) {
    let shared = home.shared();
    let (pages, release, begun, _) = odd();
    std::thread::scope(|scope| {
        let (shared, pages) = (&shared, &pages);
        let thread = scope.spawn(move || Reader::default().step(shared, pages));
        begun.recv_timeout(std::time::Duration::from_secs(20)).expect("the read began");
        if slow {
            home.pass(61);
            assert!(read::stuck(shared), "a read over sixty seconds is said");
        }
        let model = home.held.0.lock().expect("free").take();
        let mark = fs::read(home.dir.path().join("records/reading.sealed")).expect("a mark");
        release.send(()).expect("releases");
        thread.join().expect("ends");
        *home.held.0.lock().expect("free") = model;
        fs::write(home.dir.path().join("records/reading.sealed"), mark).expect("as the end found it");
    });
}

#[test]
fn a_workbook_that_stops_the_reader_at_start() {
    let home = Home::new();
    let intake = start(&home, free());
    put(&home.inbox(), "list.csv", &papers());
    put(&home.inbox(), "stuck.xlsx", &[workbook(2025, &[KILN], &[]), b"wait".to_vec()].concat());
    work(&home, &intake);
    // The older one is read first at each start.
    put(&home.inbox(), "fine.xlsx", &workbook(2024, &[SHOP], &[]));
    work(&home, &intake);
    drop(intake);
    let mut home = home;
    decide(&home, &[("stuck.xlsx", 2025), ("fine.xlsx", 2024)]);
    let before = figures(&home);
    assert_eq!(before.1, 2);
    // Killed twice while it was read at start.
    for _ in 0..2 {
        home.restart();
        crash(&home, false);
    }
    home.restart();
    let intake = start(&home, free());
    work(&home, &intake);
    let found = codes(&intake);
    assert_eq!(found.iter().find(|c| c.0 == "stuck.xlsx").map(|c| c.1), Some(Code::ReaderStopped), "{found:?}");
    assert_eq!(found.iter().find(|c| c.0 == "fine.xlsx").map(|c| c.1), Some(Code::PastWorkbook), "{found:?}");
    assert_eq!(figures(&home), (before.0.clone(), 1), "the other is read, and no figure changed");
    // A higher version tries once more.
    let shared = home.shared();
    home.look(|m| m.pretend_reader_version(harvest_core::read::VERSION + 1));
    let mut later = Reader::of(harvest_core::read::VERSION + 1);
    while later.step(&shared, &free()) {}
    assert_eq!(stored(&home, "stuck.xlsx"), "past-workbook");
    assert_eq!(figures(&home), (before.0, 2));
}

#[test]
fn a_workbook_read_over_sixty_seconds_is_set_aside_at_the_next_start() {
    let mut home = Home::new();
    let intake = start(&home, free());
    put(&home.inbox(), "stuck.xlsx", &[workbook(2025, &[KILN], &[]), b"wait".to_vec()].concat());
    work(&home, &intake);
    drop(intake);
    home.restart();
    crash(&home, true);
    home.restart();
    let intake = start(&home, free());
    work(&home, &intake);
    assert_eq!(codes(&intake), [("stuck.xlsx".to_owned(), Code::ReaderStopped)]);
}

#[test]
fn a_higher_reader_version_moves_no_place() {
    let (mut home, intake, _) = two_books();
    let before = figures(&home);
    drop(intake);
    home.restart();
    let (pages, _release, _begun, other) = odd();
    other.store(true, Ordering::SeqCst);
    let shared = home.shared();
    home.look(|m| m.pretend_reader_version(harvest_core::read::VERSION + 1));
    let mut later = Reader::of(harvest_core::read::VERSION + 1);
    while later.step(&shared, &pages) {}
    assert_eq!((stored(&home, "kiln.xlsx"), stored(&home, "shop.xlsx")), ("other-spreadsheet".to_owned(), "other-spreadsheet".to_owned()));
    let after = figures(&home);
    assert_eq!(after, (before.0, 0), "no figure changes, and the workbooks teach nothing now");
    let said = home.look(|b| b.model().answers().expect("reads").past_books.len());
    assert_eq!(said, 2, "his answers about them are still there");
}
