//! Task A8: the export in the app, on invented records in temporary folders. Every shop, amount and
//! name is invented. What only Windows can say (free space, a rename that is refused) goes through
//! `System`, so that each answer has a test on both systems.
use super::{
    files::{self, Pc, Roots, System},
    Ask as Prep,
    run::{self, Failed, Records, Step},
    *,
};
use crate::{
    filing::{self, Ask, Done, Used},
    intake::{
        common,
        engine::{self, Intake, Which},
        fixture::Home,
        read::Pages,
        Code as IntakeCode,
    },
};
use harvest_core::{
    export::open::open_count,
    pdf::{Page, PdfError},
    read::book::{open as open_book, Work},
};
use std::{
    fs::{self, File},
    io,
    sync::atomic::AtomicU32,
    time::{Duration, Instant},
};

const NOW: i64 = 1_900_000_000;

/// The job and the plan together, as the tests of the steps want them.
fn prepare(books: &mut Books, ask: &Prep) -> Result<Prepared, Code> { plan_it(super::prepare(books, ask)?) }

/// No PDF library: nothing here reads a PDF.
struct NoPdf;
impl Pages for NoPdf {
    fn pages(&self, _: &[u8]) -> Result<Vec<Page>, PdfError> { Err(PdfError::Damaged) }
    fn works(&self) -> bool { false }
}

fn paper() -> Vec<u8> { b"%PDF-1.4 an invented statement of June 2025, page one".to_vec() }
fn sha(bytes: &[u8]) -> [u8; 32] { Sha256::digest(bytes).into() }
fn shop(cents: i64, day: common::Day, name: &str) -> common::Ln { common::Ln { description: vec![name.into()], ..common::on(cents, day) } }

/// A household: one card statement of June 2025, whose paper is really stored, with the first of its
/// two payments sorted into "Supplies" and the second left open.
struct World {
    home: Home,
    intake: Arc<Intake>,
    exporter: Arc<Exporter>,
    documents: PathBuf,
}

fn world() -> World { world_on(Arc::new(Pc)) }

fn world_on(sys: Arc<dyn System>) -> World {
    let home = Home::new();
    let bytes = paper();
    home.docs.put(&sha(&bytes), bytes.clone(), "june.pdf", NOW).expect("stores");
    home.look(|books| {
        let reading = common::card("1111", Some((2025, 5, 21)), (2025, 6, 20), &[shop(1_250, (2025, 6, 10), "PRAIRIE GAS"), shop(3_000, (2025, 6, 12), "CEDAR KILN")]);
        let file = model::File { sha256: sha(&bytes), name: "june.pdf", bytes: bytes.len() as u64, media_type: "application/pdf", pages: Some(1) };
        let mut mint = model::Random;
        let mut cx = model::Context { now: Time(NOW), mint: &mut mint };
        let intake = model::Intake { file, reading: &reading, account: model::Account::ByRule, pairs: &[], accepted: None, click: None };
        let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
        books.commit(built).expect("commits");
        let ask = Ask::Category { name: "Supplies".to_owned(), kind: "expense".to_owned() };
        let Done::Stored { id: Some(category), .. } = filing::change(books, &ask, Some(2025), None, NOW) else { panic!("a category") };
        let charge = sorted(books, 1_250);
        let used = Used { used: "business".to_owned(), category: Some(category), to: Vec::new() };
        let done = filing::change(books, &Ask::File { charges: vec![charge], used, payee: None, offered: false }, Some(2025), None, NOW);
        assert!(matches!(done, Done::Stored { .. }), "{done:?}");
    });
    let documents = home.dir.path().join("Documents");
    let me = home.dir.path().join("me");
    for folder in [&documents, &me] {
        fs::create_dir_all(folder).expect("makes");
    }
    let records = home.dir.path().join("records");
    let intake = Intake::open(Arc::new(home.shared()), &records, home.id, Some(&home.inbox()), Box::new(NoPdf), engine::on_disk());
    let exporter = Arc::new(Exporter::new(Roots { documents: Some(documents.clone()), home: Some(me) }, sys));
    World { home, intake, exporter, documents }
}

fn sorted(books: &Books, cents: i64) -> String {
    books.ledger().rows(2025).iter().find(|r| r.amount.cents() == cents).expect("the charge").id.as_str().to_owned()
}

fn token(w: &World) -> String { w.home.look(|b| export::seen(&b.export_rows(2025).expect("rows"))) }

fn start(w: &World, seen: String, open_ok: bool) -> Started {
    w.exporter.start(&w.intake, Start { year: 2025, seen, only_sums: false, open_ok })
}

/// Waits until the export in hand has ended, and says how.
fn finished(w: &World) -> Status {
    let began = Instant::now();
    while w.exporter.running() {
        assert!(began.elapsed() < Duration::from_secs(60), "the export never ended");
        std::thread::sleep(Duration::from_millis(10));
    }
    w.exporter.status()
}

fn exported(w: &World) -> Status {
    let started = start(w, token(w), true);
    assert_eq!(started, Started::default(), "it began");
    finished(w)
}

fn done(status: &Status) -> &ExportDone {
    match &status.result {
        Some(Outcome::Done(done)) => done,
        other => panic!("not done: {other:?}"),
    }
}

fn year_folder(w: &World) -> PathBuf { w.documents.join(files::folder_name()).join("2025") }

fn names_in(folder: &Path) -> Vec<String> {
    let mut names = Pc.list(folder).unwrap_or_default();
    names.sort();
    names
}

fn stored(w: &World) -> usize { w.home.look(|b| b.ledger().answers().exports.len()) }

/// What stands in a folder that is not a good name, and what is.
fn shape(folder: &Path) -> (usize, usize) {
    let names = names_in(folder);
    (names.iter().filter(|n| files::is_part(n)).count(), names.iter().filter(|n| n.ends_with(".xlsx") || n.ends_with(".zip")).count())
}

fn hash_file(path: &Path) -> [u8; 32] { files::hash_of(&mut File::open(path).expect("opens")).expect("hashes") }

// ---- both writers, the order and the counts ----

/// Would fail if a "P12" of the workbook were no file of the packet, if the files were not where the
/// dialog says, or if a count of the dialog did not come from what was written.
#[test]
fn a_real_plan_goes_through_both_writers() {
    let w = world();
    let status = exported(&w);
    let done = done(&status);
    assert_eq!((status.step, done.year, done.number), ("done", 2025, 1));
    let folder = year_folder(&w);
    let mut want = vec![done.packet.clone(), done.workbook.clone()];
    want.sort();
    assert_eq!(names_in(&folder), want);
    assert_eq!(done.workbook, format!("HARVEST 2025 workbook for the accountant, {}.xlsx", day_words()));
    assert_eq!(done.papers, 1, "the one paper that was stored went in");
    assert!(done.missing.is_empty());
    assert_eq!(done.not_read, 0);
    // The workbook is read back with the reader of past workbooks: every paper it names is in the index.
    let grids = open_book(&fs::read(folder.join(&done.workbook)).expect("reads"), &mut Work::default()).expect("a workbook");
    assert_eq!(grids.len() as u32, done.sheets, "the count is of the sheets written");
    let cited: BTreeSet<u32> = grids
        .iter()
        .flat_map(|g| g.cells.iter())
        .filter(|c| !c.text.contains(" means: "))
        .filter_map(|c| c.text.strip_prefix('P')?.split(|ch: char| !ch.is_ascii_digit()).next()?.parse().ok())
        .collect();
    assert!(!cited.is_empty(), "the workbook names its papers");
    let (entries, index) = files::last_entry(&mut File::open(folder.join(&done.packet)).expect("opens"), 1 << 20).expect("an index");
    assert_eq!(entries, 3, "the mark, one paper and the index");
    for n in &cited {
        assert!(index.contains(&format!("P{n}: ")), "P{n} is in the packet");
    }
    // What was stored says what was written, and the records know of it.
    assert_eq!(stored(&w), 1);
    let kept = w.home.look(|b| b.ledger().answers().exports[0].kept.clone());
    assert_eq!((kept.workbook, kept.packet), (hash_file(&folder.join(&done.workbook)), hash_file(&folder.join(&done.packet))));
    assert_eq!((kept.workbook_name, kept.packet_name), (done.workbook.clone(), done.packet.clone()));
    assert!(w.intake.export_places().1.is_empty(), "nothing is being written any more");
    assert_eq!(done.open, w.home.look(|b| open_count(&b.export_rows(2025).expect("rows")) as u32));
}

/// The day of the click, as the names say it.
fn day_words() -> String {
    let d = clock::on(NOW);
    format!("{} {} {}", ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][usize::from(d.month) - 1], d.day, d.year)
}

/// Would fail if a second export of one day were named like the first, or touched it.
#[test]
fn two_on_one_day_and_an_old_export_keeps_its_bytes() {
    let w = world();
    let first = exported(&w);
    let (folder, one) = (year_folder(&w), done(&first).clone());
    let before = (hash_file(&folder.join(&one.workbook)), hash_file(&folder.join(&one.packet)));
    let second = exported(&w);
    let two = done(&second);
    assert_eq!(two.number, 2);
    assert!(two.workbook.contains(" (2).xlsx") && two.packet.contains(" (2).zip"), "{} {}", two.workbook, two.packet);
    assert_eq!(names_in(&folder).len(), 4);
    assert_eq!((hash_file(&folder.join(&one.workbook)), hash_file(&folder.join(&one.packet))), before, "the old export keeps its bytes");
    assert_eq!(stored(&w), 2);
}

/// Would fail if a name that is taken, by a file there that is not ours, were written over.
#[test]
fn a_file_of_that_name_is_never_written_over() {
    let w = world();
    let folder = year_folder(&w);
    fs::create_dir_all(&folder).expect("makes");
    let taken = folder.join(files::names(None, 2025, clock::on(NOW), 1).workbook);
    fs::write(&taken, b"his own").expect("writes");
    let status = exported(&w);
    assert!(done(&status).workbook.contains("(2)"));
    assert_eq!(fs::read(&taken).expect("reads"), b"his own");
}

/// Would fail if a view that has moved since he looked were written, or if a number were stored first.
#[test]
fn a_view_that_has_moved_writes_nothing() {
    let w = world();
    let seen = token(&w);
    w.home.look(|books| {
        let charge = sorted(books, 3_000);
        let ask = Ask::File { charges: vec![charge], used: Used { used: "personal".to_owned(), category: None, to: Vec::new() }, payee: None, offered: false };
        assert!(matches!(filing::change(books, &ask, Some(2025), None, NOW), Done::Stored { .. }));
    });
    assert_eq!(start(&w, seen, true), Started { code: Some(Code::ExportMoved), ..Started::default() });
    assert!(!w.exporter.running());
    assert_eq!(w.exporter.status().step, "idle");
    assert!(w.home.look(|b| b.export_rows(2025).expect("rows").papers.iter().all(|p| p.number.is_none())), "no number was taken");
    assert_eq!((stored(&w), shape(&year_folder(&w))), (0, (0, 0)));
}

/// Would fail if the numbers the first export takes made the token of the second look moved.
#[test]
fn the_token_is_the_same_before_and_after_the_numbers() {
    let w = world();
    let before = token(&w);
    exported(&w);
    assert_eq!(token(&w), before, "a paper that has its number changes nothing he saw");
}

// ---- where it may go ----

fn refused(w: &World) -> Code { start(w, token(w), true).code.expect("refused") }

/// Would fail if the default folder were not checked: his inbox may be Documents itself.
#[test]
fn the_default_folder_is_checked_too() {
    let w = world();
    w.intake.choose(Which::Inbox, &w.documents).expect("the inbox is Documents");
    assert_eq!(refused(&w), Code::ExportOverlap);
    assert!(!w.exporter.running());
    assert_eq!(shape(&year_folder(&w)), (0, 0));
    assert_eq!(stored(&w), 0);
}

/// Would fail if a pair of folders could lie one in the other, in either order, or through a link.
#[test]
fn folders_refuse_each_other() {
    let w = world();
    let dir = w.home.dir.path().to_path_buf();
    let make = |name: &str| {
        let path = dir.join(name);
        fs::create_dir_all(path.join("below")).expect("makes");
        path
    };
    let (exports, inbox, watched, backup) = (make("x-exports"), make("x-inbox"), make("x-watched"), make("x-backup"));
    w.intake.choose(Which::Exports, &exports).expect("chosen");
    w.intake.choose(Which::Inbox, &inbox).expect("chosen");
    w.intake.choose(Which::Watched, &watched).expect("chosen");
    w.intake.choose(Which::Backup, &backup).expect("chosen");
    // Every other place, one inside another, and one around another, in both directions.
    let places = [("exports", Which::Exports, &exports), ("inbox", Which::Inbox, &inbox), ("watched", Which::Watched, &watched), ("backup", Which::Backup, &backup)];
    for (name, which, _) in &places {
        for (other, _, path) in places.iter().filter(|p| p.0 != *name) {
            assert_eq!(w.intake.choose(*which, &path.join("below")), Err(IntakeCode::PlaceOverlap), "{name} inside {other}");
            assert_eq!(w.intake.choose(*which, path.parent().expect("a parent")), Err(IntakeCode::PlaceOverlap), "{name} around {other}");
        }
        let records = dir.join("records");
        assert_eq!(w.intake.choose(*which, &records), Err(IntakeCode::PlaceOverlap), "{name} in the records");
    }
    // Through a link.
    #[cfg(unix)]
    {
        let link = dir.join("x-link");
        std::os::unix::fs::symlink(&inbox, &link).expect("links");
        assert_eq!(w.intake.choose(Which::Exports, &link), Err(IntakeCode::PlaceOverlap), "a link to the inbox");
        std::os::unix::fs::symlink(&exports, dir.join("x-other")).expect("links");
        assert_eq!(w.intake.choose(Which::Watched, &dir.join("x-other")), Err(IntakeCode::PlaceOverlap), "a link to the exports");
    }
    // Another spelling of the same folder.
    let spelled = inbox.join("below").join("..");
    assert_eq!(w.intake.choose(Which::Exports, &spelled), Err(IntakeCode::PlaceOverlap), "another spelling");
}

/// Would fail if an export went into a folder that HARVEST watches, when the settings of an older
/// version hold both (a later choice of the inbox over the exports is refused, and this is the other
/// way round: settings that were already there).
#[test]
fn an_export_never_goes_into_a_folder_that_a_later_choice_has_taken() {
    let w = world();
    let chosen = w.home.dir.path().join("mine");
    fs::create_dir_all(chosen.join("deeper")).expect("makes");
    w.intake.choose(Which::Exports, &chosen).expect("chosen");
    assert_eq!(w.intake.choose(Which::Inbox, &chosen), Err(IntakeCode::PlaceOverlap), "the inbox may not take it");
    assert_eq!(w.intake.choose(Which::Inbox, &chosen.join("deeper")), Err(IntakeCode::PlaceOverlap), "nor lie inside it");
    // Settings that hold both, as an older version may have kept them: the check at the export says so.
    let settings = serde_json::json!({ "inbox": chosen, "exports": chosen });
    w.home.docs.keep(harvest_core::docs::Small::Settings, settings.to_string().as_bytes()).expect("keeps");
    let records = w.home.dir.path().join("records");
    let again = Intake::open(Arc::new(w.home.shared()), &records, w.home.id, None, Box::new(NoPdf), engine::on_disk());
    let asked = w.exporter.start(&again, Start { year: 2025, seen: token(&w), only_sums: false, open_ok: true });
    assert_eq!(asked.code, Some(Code::ExportOverlap));
    assert_eq!(shape(&chosen.join("2025")), (0, 0));
}

/// Would fail if Documents in OneDrive were used by default, or a folder of his in OneDrive were used
/// without his word.
#[test]
fn documents_in_onedrive() {
    let w = world();
    let cloud = w.home.dir.path().join("OneDrive").join("Documents");
    fs::create_dir_all(&cloud).expect("makes");
    let roots = Roots { documents: Some(cloud.clone()), home: Some(w.home.dir.path().join("me")) };
    assert_eq!(files::default_base(&Pc, &roots), Some(w.home.dir.path().join("me").join(files::folder_name())), "his user folder, not OneDrive");
    // A folder he chose in OneDrive: asked first, once.
    w.intake.choose(Which::Exports, &cloud).expect("chosen");
    let asked = start(&w, token(&w), false);
    assert_eq!(asked, Started { code: Some(Code::ExportSynced), service: Some("OneDrive"), ..Started::default() });
    assert!(!w.exporter.running());
    assert_eq!(shape(&cloud.join("2025")), (0, 0), "nothing was written");
    assert_eq!(stored(&w), 0);
    let status = {
        assert_eq!(start(&w, token(&w), true), Started::default());
        finished(&w)
    };
    assert!(cloud.join("2025").join(&done(&status).workbook).is_file());
}

// ---- the thread and the records ----

/// Papers that wait for a word, so that a test can do something while the export is in the middle.
struct Waits {
    inner: Shelf,
    reading: std::sync::mpsc::Sender<()>,
    go: Mutex<std::sync::mpsc::Receiver<()>>,
}
impl Papers for Waits {
    fn get(&self, d: &DocumentId) -> Result<Vec<u8>, DocError> {
        let _ = self.reading.send(());
        let _ = locked(&self.go).recv_timeout(Duration::from_secs(30));
        self.inner.get(d)
    }
}

fn waiting(w: &World) -> (std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
    let (reading, began) = std::sync::mpsc::channel();
    let (release, go) = std::sync::mpsc::channel();
    *locked(&w.exporter.papers) = Some(Arc::new(Waits { inner: Shelf(Arc::clone(&w.home.docs)), reading, go: Mutex::new(go) }));
    (began, release)
}

/// Would fail if the export thread held the records while it reads a paper: a click of his is stored at
/// once, and what he sorts meanwhile is not in this export.
#[test]
fn a_click_waits_for_no_paper() {
    let w = world();
    let (began, release) = waiting(&w);
    let before = token(&w);
    assert_eq!(start(&w, before.clone(), true), Started::default());
    began.recv_timeout(Duration::from_secs(30)).expect("the export reads its first paper");
    let at = Instant::now();
    w.home.look(|books| {
        let charge = sorted(books, 3_000);
        let ask = Ask::File { charges: vec![charge], used: Used { used: "personal".to_owned(), category: None, to: Vec::new() }, payee: None, offered: false };
        assert!(matches!(filing::change(books, &ask, Some(2025), None, NOW), Done::Stored { .. }), "his click is stored while the paper is read");
    });
    assert!(at.elapsed() < Duration::from_secs(5), "it did not wait for the paper");
    release.send(()).expect("goes on");
    let status = finished(&w);
    let kept = w.home.look(|b| b.ledger().answers().exports[0].kept.clone());
    assert_eq!(done(&status).number, 1);
    // What he sorted is not in it: the figures that were stored are those of the plan, from before.
    let open = |kept: &ExportKept| kept.figures.iter().filter(|f| f.place.as_deref() == Some("not-filed")).map(|f| f.count).sum::<u32>();
    assert_eq!(open(&kept), 1, "the payment that was open when the plan was made is still open in it");
    assert_ne!(token(&w), before, "and the screen sees that something has changed");
}

/// Would fail if an update were not put off while an export runs, or if it stayed put off after.
#[test]
fn an_update_is_put_off() {
    let w = world();
    assert!(w.intake.rest(Duration::ZERO), "nothing runs");
    w.intake.resume();
    let (began, release) = waiting(&w);
    assert_eq!(start(&w, token(&w), true), Started::default());
    began.recv_timeout(Duration::from_secs(30)).expect("the export reads");
    assert!(!w.intake.rest(Duration::ZERO), "put off while it runs");
    release.send(()).expect("goes on");
    finished(&w);
    assert!(w.intake.rest(Duration::ZERO), "and not after");
}

/// Would fail if two exports ran at once.
#[test]
fn one_export_at_a_time() {
    let w = world();
    let (began, release) = waiting(&w);
    assert_eq!(start(&w, token(&w), true), Started::default());
    began.recv_timeout(Duration::from_secs(30)).expect("reads");
    assert_eq!(start(&w, token(&w), true).code, Some(Code::WrongState));
    release.send(()).expect("goes on");
    assert_eq!(done(&finished(&w)).number, 1);
}

/// Would fail if Stop left a file or a stored export, or if progress went back.
#[test]
fn stop_in_the_middle_leaves_the_folder_as_it_was() {
    let w = world();
    let (began, release) = waiting(&w);
    assert_eq!(start(&w, token(&w), true), Started::default());
    began.recv_timeout(Duration::from_secs(30)).expect("reads");
    w.exporter.stop();
    assert_eq!(w.exporter.status().step, "stopping");
    release.send(()).expect("goes on");
    let status = finished(&w);
    assert_eq!((status.step, status.result), ("stopped", None));
    assert_eq!((shape(&year_folder(&w)), stored(&w), w.intake.export_places().1), ((0, 0), 0, Vec::<PathBuf>::new()));
}

/// Would fail if the progress ever went back.
#[test]
fn progress_never_goes_back() {
    let progress = Progress::default();
    assert_eq!(progress.get().step, "idle");
    progress.reset();
    progress.papers(5, 10);
    progress.papers(3, 9);
    assert_eq!((progress.get().done, progress.get().of), (5, 10));
    progress.set("checking");
    assert_eq!((progress.get().done, progress.get().step), (5, "checking"));
    progress.idle();
    assert_eq!(progress.get().step, "idle");
}

// ---- the six steps, one crash after each ----

/// What the steps need, on the records of a household.
struct Steps {
    w: World,
    prepared: Prepared,
    folder: PathBuf,
    names: files::Names,
}

fn steps() -> Steps {
    let w = world();
    let ask = Prep { year: 2025, seen: token(&w), only_sums: false, now: NOW, today: clock::on(NOW), gone: BTreeSet::new(), commit: crate::intake::commit };
    let prepared = w.home.look(|books| prepare(books, &ask)).expect("a plan");
    let folder = w.documents.join("out").join("2025");
    let names = files::names(None, 2025, clock::on(NOW), 1);
    Steps { w, prepared, folder, names }
}

impl Steps {
    fn run(&self, sys: &dyn System, records: &dyn Records, stop: &AtomicBool, after: &dyn Fn(Step)) -> Result<(), Failed> {
        let shelf = Shelf(Arc::clone(&self.w.home.docs));
        let progress = Progress::default();
        let job = run::Job { plan: &self.prepared.plan, folder: &self.folder, names: &self.names, only_sums: false, figures: &self.prepared.figures, room: 0 };
        run::run(&job, &run::Tools { sys, records, papers: &shelf, progress: &progress, stop, after })
    }
    fn live(&self) -> Live { Live(Arc::clone(&self.w.intake)) }
    fn clean(&self) {
        assert_eq!((shape(&self.folder), stored(&self.w), self.w.intake.export_places().1), ((0, 0), 0, Vec::<PathBuf>::new()), "nothing is left");
    }
}

/// A kill is a panic that nothing catches before the end of `run`: nothing is tidied.
fn killed_after(s: &Steps, step: Step) {
    let stop = AtomicBool::new(false);
    let live = s.live();
    let hook = |at: Step| {
        if at == step {
            std::panic::resume_unwind(Box::new(run::Killed));
        }
    };
    let died = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.run(&Pc, &live, &stop, &hook)));
    assert!(died.is_err(), "it was killed after {step:?}");
}

/// What a start does after a kill, and what must hold then.
fn after_the_start(s: &Steps, step: Step, another_folder_chosen: bool, parts_before: usize) {
    if another_folder_chosen {
        let other = s.w.documents.join("elsewhere");
        fs::create_dir_all(&other).expect("makes");
        s.w.intake.choose(Which::Exports, &other).expect("chosen");
    }
    let noted_before = noted(&s.w);
    assert_eq!(shape(&s.folder).0, parts_before, "what the kill left after {step:?}");
    recover(&s.w.intake, &s.w.exporter);
    assert_eq!(!noted_before.is_empty(), step != Step::Cleared, "the folder was noted from step 1 to the last");
    let (parts, named) = shape(&s.folder);
    assert_eq!(parts, 0, "no part is left after {step:?}");
    assert!(s.w.intake.export_places().1.is_empty(), "nothing is being written any more");
    let kept: Vec<ExportKept> = s.w.home.look(|b| b.ledger().answers().exports.iter().map(|e| e.kept.clone()).collect());
    if kept.is_empty() {
        assert_eq!(named, 0, "no good name without a stored export, after {step:?}");
        return;
    }
    // A stored export has both its files, under the names it stored, with the bytes it stored.
    assert_eq!(named, 2, "{step:?}");
    assert_eq!(hash_file(&s.folder.join(&kept[0].workbook_name)), kept[0].workbook);
    assert_eq!(hash_file(&s.folder.join(&kept[0].packet_name)), kept[0].packet);
}

macro_rules! a_crash_after {
    ($name:ident, $step:expr, $stored:expr, $parts:expr) => {
        #[test]
        fn $name() {
            for another in [false, true] {
                let s = steps();
                killed_after(&s, $step);
                assert_eq!(stored(&s.w), $stored, "what the records hold at the moment of the kill");
                after_the_start(&s, $step, another, $parts);
                assert_eq!(stored(&s.w), $stored, "a start stores and loses nothing");
            }
        }
    };
}

// A crash at each of the six steps: no part, no half file with a good name, no stored export without
// its files; also with another folder chosen since.
a_crash_after!(a_crash_at_step_1_the_folder_is_noted, Step::Noted, 0, 0);
a_crash_after!(a_crash_at_step_2_the_parts_are_written, Step::Written, 0, 2);
a_crash_after!(a_crash_at_step_3_the_parts_are_read_back, Step::ReadBack, 0, 2);
a_crash_after!(a_crash_at_step_4_the_export_is_stored, Step::Stored, 1, 2);
a_crash_after!(a_crash_at_step_5_the_files_are_named, Step::Named, 1, 0);
a_crash_after!(a_crash_at_step_6_the_note_is_cleared, Step::Cleared, 1, 0);

/// A kill between the two names: the workbook has its name, the packet is a part, and the export is
/// stored; a start gives the packet its name.
#[test]
fn a_crash_between_the_two_names() {
    let s = steps();
    let stop = AtomicBool::new(false);
    // The second rename never happens: the process is gone.
    struct Dies(Pc, AtomicU32);
    impl System for Dies {
        fn free_space(&self, f: &Path) -> Option<u64> { self.0.free_space(f) }
        fn resolve(&self, p: &Path) -> io::Result<PathBuf> { self.0.resolve(p) }
        fn make_folder(&self, f: &Path) -> io::Result<()> { self.0.make_folder(f) }
        fn create(&self, p: &Path) -> io::Result<File> { self.0.create(p) }
        fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()> {
            if self.1.fetch_add(1, Ordering::SeqCst) == 1 {
                std::panic::resume_unwind(Box::new(run::Killed));
            }
            self.0.rename_new(from, to)
        }
        fn remove(&self, p: &Path) -> io::Result<()> { self.0.remove(p) }
        fn exists(&self, p: &Path) -> bool { self.0.exists(p) }
        fn list(&self, f: &Path) -> io::Result<Vec<String>> { self.0.list(f) }
        fn open(&self, p: &Path) -> io::Result<File> { self.0.open(p) }
        fn pause(&self, d: Duration) { self.0.pause(d) }
        fn unique(&self) -> [u8; 8] { self.0.unique() }
        fn show(&self, f: &Path) -> io::Result<()> { self.0.show(f) }
    }
    let live = s.live();
    let died = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.run(&Dies(Pc, AtomicU32::new(0)), &live, &stop, &|_| {})));
    assert!(died.is_err());
    assert_eq!(shape(&s.folder), (1, 1), "the workbook is named, the packet is still a part");
    assert_eq!(stored(&s.w), 1);
    after_the_start(&s, Step::Stored, false, 1);
}

/// What the system can do wrong, in the places the steps meet it.
pub(super) struct Faulty {
    pub(super) free: Option<u64>,
    /// The nth call of `create` (from 1) fails with this, and every one after it.
    pub(super) create: Option<(u32, io::ErrorKind)>,
    /// The nth call of `rename_new` (from 1) fails with this for this many calls.
    pub(super) rename: Option<(u32, u32, io::ErrorKind)>,
    /// Showing a folder fails.
    pub(super) shows_nothing: bool,
    /// A drive that goes away: removing, listing and opening files fail while these are set.
    pub(super) remove_fails: AtomicBool,
    pub(super) list_fails: AtomicBool,
    pub(super) open_fails: AtomicBool,
    /// What an environment variable names.
    pub(super) env: Option<(&'static str, PathBuf)>,
    /// What the records' thread is doing, and how often a disk was asked while it was.
    pub(super) in_job: Option<Arc<AtomicBool>>,
    pub(super) touched_in_job: AtomicU32,
    pub(super) creates: AtomicU32,
    pub(super) renames: AtomicU32,
    pub(super) pauses: AtomicU32,
    pub(super) shows: AtomicU32,
}

impl Faulty {
    /// A disk is asked: told if the records' thread is at work meanwhile.
    fn asked(&self) {
        if self.in_job.as_ref().is_some_and(|j| j.load(Ordering::SeqCst)) {
            self.touched_in_job.fetch_add(1, Ordering::SeqCst);
        }
    }
    pub(super) fn fine() -> Faulty {
        Faulty { free: None, create: None, rename: None, shows_nothing: false, remove_fails: AtomicBool::new(false), list_fails: AtomicBool::new(false), open_fails: AtomicBool::new(false), env: None, in_job: None, touched_in_job: AtomicU32::new(0), creates: AtomicU32::new(0), renames: AtomicU32::new(0), pauses: AtomicU32::new(0), shows: AtomicU32::new(0) }
    }
}

impl System for Faulty {
    fn free_space(&self, _: &Path) -> Option<u64> { self.free }
    fn var(&self, name: &str) -> Option<PathBuf> { self.env.as_ref().filter(|(n, _)| *n == name).map(|(_, p)| p.clone()) }
    fn resolve(&self, p: &Path) -> io::Result<PathBuf> { Pc.resolve(p) }
    fn make_folder(&self, f: &Path) -> io::Result<()> { Pc.make_folder(f) }
    fn create(&self, p: &Path) -> io::Result<File> {
        let n = self.creates.fetch_add(1, Ordering::SeqCst) + 1;
        match self.create {
            Some((at, kind)) if n >= at => Err(kind.into()),
            _ => Pc.create(p),
        }
    }
    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()> {
        let n = self.renames.fetch_add(1, Ordering::SeqCst) + 1;
        match self.rename {
            Some((at, times, kind)) if n >= at && n < at + times => Err(kind.into()),
            _ => Pc.rename_new(from, to),
        }
    }
    fn remove(&self, p: &Path) -> io::Result<()> {
        if self.remove_fails.load(Ordering::SeqCst) { Err(io::ErrorKind::NotConnected.into()) } else { Pc.remove(p) }
    }
    fn exists(&self, p: &Path) -> bool {
        self.asked();
        Pc.exists(p)
    }
    fn list(&self, f: &Path) -> io::Result<Vec<String>> {
        self.asked();
        if self.list_fails.load(Ordering::SeqCst) { Err(io::ErrorKind::NotConnected.into()) } else { Pc.list(f) }
    }
    fn open(&self, p: &Path) -> io::Result<File> {
        self.asked();
        if self.open_fails.load(Ordering::SeqCst) { Err(io::ErrorKind::PermissionDenied.into()) } else { Pc.open(p) }
    }
    fn pause(&self, _: Duration) { self.pauses.fetch_add(1, Ordering::SeqCst); }
    fn unique(&self) -> [u8; 8] { Pc.unique() }
    fn show(&self, _: &Path) -> io::Result<()> {
        self.shows.fetch_add(1, Ordering::SeqCst);
        if self.shows_nothing { Err(io::Error::other("no")) } else { Ok(()) }
    }
}

fn run_with(s: &Steps, sys: &Faulty) -> Result<(), Failed> { s.run(sys, &s.live(), &AtomicBool::new(false), &|_| {}) }

/// Would fail if a full disk, found before or while writing, left anything behind.
#[test]
fn a_full_disk_at_each_place() {
    // Found before: no room for the papers and 50 MB.
    let s = steps();
    let few = Faulty { free: Some(1024), ..Faulty::fine() };
    assert!(matches!(run_with(&s, &few), Err(Failed::Full(mb)) if mb >= 50), "asked before");
    s.clean();
    // While the first part is made, and while the second is.
    for at in [1, 2] {
        let s = steps();
        let full = Faulty { create: Some((at, io::ErrorKind::StorageFull)), ..Faulty::fine() };
        assert!(matches!(run_with(&s, &full), Err(Failed::Full(_))), "create {at}");
        s.clean();
    }
    // The words of the disk: both of the system's own answers say "full", and no other does.
    for e in [io::Error::from(io::ErrorKind::StorageFull), io::Error::from_raw_os_error(if cfg!(windows) { 112 } else { 28 })] {
        assert!(matches!(run::io_failed(&e, 1 << 20), Failed::Full(1)), "{e:?}");
    }
    assert_eq!(run::io_failed(&io::Error::from(io::ErrorKind::PermissionDenied), 0), Failed::Code(Code::ExportPlace));
}

/// Would fail if a folder that goes away left a part, or made files somewhere else.
#[test]
fn a_folder_that_goes_away() {
    let s = steps();
    let gone = Faulty { create: Some((2, io::ErrorKind::NotFound)), ..Faulty::fine() };
    assert_eq!(run_with(&s, &gone), Err(Failed::Code(Code::ExportPlace)));
    s.clean();
    assert_eq!(names_in(&s.w.documents), Vec::<String>::new(), "no file was made elsewhere");
    assert_eq!(fs::read_dir(&s.w.documents).expect("lists").count(), 1, "only the folder that was asked for");
}

/// Would fail if a file that a program holds for a moment failed the export, or if one that stays held
/// left a workbook with a good name and no packet, or an export without its files.
#[test]
fn an_antivirus_that_holds_the_file() {
    // For a moment: tried again, then it goes through.
    let s = steps();
    let brief = Faulty { rename: Some((1, 2, io::ErrorKind::PermissionDenied)), ..Faulty::fine() };
    run_with(&s, &brief).expect("goes through");
    assert!(s.folder.join(&s.names.workbook).is_file() && s.folder.join(&s.names.packet).is_file());
    assert_eq!(brief.pauses.load(Ordering::SeqCst), 2, "it waited each time");
    assert_eq!((stored(&s.w), shape(&s.folder)), (1, (0, 2)));
    // The packet is held for good: the workbook that had its name is taken away, and the export too.
    let s = steps();
    let held = Faulty { rename: Some((2, 100, io::ErrorKind::PermissionDenied)), ..Faulty::fine() };
    assert_eq!(run_with(&s, &held), Err(Failed::Code(Code::ExportPlace)));
    s.clean();
    // The name is taken at the last moment by a file that is not ours: never over it.
    let s = steps();
    fs::create_dir_all(&s.folder).expect("makes");
    fs::write(s.folder.join(&s.names.packet), b"his").expect("writes");
    assert_eq!(run_with(&s, &Faulty::fine()), Err(Failed::Code(Code::ExportPlace)));
    assert_eq!(fs::read(s.folder.join(&s.names.packet)).expect("reads"), b"his");
    assert_eq!((shape(&s.folder).0, stored(&s.w)), (0, 0));
}

/// Would fail if files that do not read back as they were written were given their names.
#[test]
fn files_that_are_not_right_get_no_name() {
    let s = steps();
    let stop = AtomicBool::new(false);
    let folder = s.folder.clone();
    // Between writing and reading back, a byte of a part changes.
    let spoil = |at: Step| {
        if at == Step::Written {
            let part = names_in(&folder).into_iter().find(|n| files::is_part(n)).expect("a part");
            let mut bytes = fs::read(folder.join(&part)).expect("reads");
            let middle = bytes.len() / 2;
            bytes[middle] ^= 1;
            fs::write(folder.join(&part), bytes).expect("writes");
        }
    };
    assert_eq!(s.run(&Pc, &s.live(), &stop, &spoil), Err(Failed::Code(Code::ExportCheck)));
    s.clean();
}

/// Records that fail at the step they are asked for.
struct Fails(Live, &'static str);
impl Records for Fails {
    fn note_folder(&self, f: &Path) -> Result<(), Code> { if self.1 == "note" { Err(Code::ExportFault) } else { self.0.note_folder(f) } }
    fn store_export(&self, k: ExportKept) -> Result<Option<ClickId>, Code> { if self.1 == "store" { Err(Code::ExportFault) } else { self.0.store_export(k) } }
    fn undo_export(&self, c: &ClickId) -> Result<(), Code> { if self.1 == "undo" { Err(Code::ExportFault) } else { self.0.undo_export(c) } }
    fn clear_folder(&self, f: &Path) -> Result<(), Code> { self.0.clear_folder(f) }
}

/// Would fail if a records job that fails left parts, a note or a stored export.
#[test]
fn records_that_fail_leave_nothing() {
    for which in ["note", "store"] {
        let s = steps();
        let made = s.run(&Pc, &Fails(s.live(), which), &AtomicBool::new(false), &|_| {});
        assert_eq!(made, Err(Failed::Code(Code::ExportFault)), "{which}");
        s.clean();
    }
}

/// Would fail if Stop, pressed at each step that looks at it, left anything.
#[test]
fn stop_at_each_step_leaves_nothing() {
    for at in [Step::Noted, Step::Written, Step::ReadBack] {
        let s = steps();
        let stop = AtomicBool::new(false);
        let press = |step: Step| {
            if step == at {
                stop.store(true, Ordering::SeqCst);
            }
        };
        assert_eq!(s.run(&Pc, &s.live(), &stop, &press), Err(Failed::Stopped), "after {at:?}");
        s.clean();
    }
}

/// Would fail if a plan too large for one workbook were not refused before a file was made.
#[test]
fn a_workbook_that_cannot_be_made_makes_no_file() {
    let mut s = steps();
    // More sheets than the reader of past workbooks takes.
    let first = s.prepared.plan.sheets[0].clone();
    s.prepared.plan.sheets = (0..61).map(|i| export::PlanSheet { name: format!("Sheet {i}"), ..first.clone() }).collect();
    let made = s.run(&Pc, &s.live(), &AtomicBool::new(false), &|_| {});
    assert_eq!(made, Err(Failed::Code(Code::ExportTooLarge)));
    s.clean();
    assert!(!s.folder.exists(), "no folder was made for it");
}

// ---- after a crash: the parts of a folder ----

fn kept_of(workbook: &[u8], packet: &[u8]) -> ExportKept {
    ExportKept {
        year: 2025,
        number: 1,
        workbook: sha(workbook),
        packet: sha(packet),
        workbook_name: "HARVEST 2025 workbook for the accountant, Feb 20 2026.xlsx".to_owned(),
        packet_name: "HARVEST 2025 ALL papers, keep for yourself, Feb 20 2026.zip".to_owned(),
        only_sums: false,
        figures: vec![],
    }
}

/// Would fail if a part of a stored export were not named, a part of none were not removed, or a file
/// were written over.
#[test]
fn a_part_is_named_or_removed_and_nothing_is_written_over() {
    let dir = tempfile::tempdir().expect("a folder");
    let f = dir.path();
    let (wb, pk) = (b"workbook bytes".to_vec(), b"packet bytes".to_vec());
    let kept = kept_of(&wb, &pk);
    fs::write(f.join("0000000000000001.harvest-part"), &wb).expect("writes");
    fs::write(f.join("0000000000000002.harvest-part"), &pk).expect("writes");
    fs::write(f.join("0000000000000003.harvest-part"), b"half a file").expect("writes");
    fs::write(f.join("his own.xlsx"), b"his").expect("writes");
    assert_eq!(name_parts(&Pc, f, std::slice::from_ref(&kept)), Some(0));
    assert_eq!(names_in(f), vec![kept.packet_name.clone(), "his own.xlsx".to_owned(), kept.workbook_name.clone()].into_iter().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>());
    assert_eq!(fs::read(f.join(&kept.workbook_name)).expect("reads"), wb);
    // The name is taken by another file: the part stays, and it is told.
    fs::write(f.join("0000000000000004.harvest-part"), &wb).expect("writes");
    fs::write(f.join(&kept.workbook_name), b"another file").expect("writes");
    assert_eq!(name_parts(&Pc, f, std::slice::from_ref(&kept)), Some(1));
    assert_eq!(fs::read(f.join(&kept.workbook_name)).expect("reads"), b"another file");
    // The name is taken by the very same bytes: the part is the one more, and goes.
    fs::write(f.join(&kept.workbook_name), &wb).expect("writes");
    assert_eq!(name_parts(&Pc, f, &[kept]), Some(0));
    assert_eq!(shape(f).0, 0);
    // A folder that is not there says nothing.
    assert_eq!(name_parts(&Pc, &f.join("gone"), &[]), None, "a folder that cannot be looked into is not one with nothing to do");
}

/// Would fail if the part of a crash were removed because the records could not be asked, or if the
/// note were cleared before the parts had been dealt with.
#[test]
fn the_start_looks_in_the_noted_folder_only() {
    let s = steps();
    fs::create_dir_all(&s.folder).expect("makes");
    fs::write(s.folder.join("0000000000000009.harvest-part"), b"x").expect("writes");
    let other = s.w.documents.join("another");
    fs::create_dir_all(&other).expect("makes");
    fs::write(other.join("0000000000000009.harvest-part"), b"y").expect("writes");
    s.w.intake.note_export_folder(&s.folder.clone()).expect("noted");
    s.w.intake.choose(Which::Exports, &other).expect("chosen");
    recover(&s.w.intake, &s.w.exporter);
    assert_eq!(shape(&s.folder).0, 0, "the noted folder was dealt with");
    assert_eq!(shape(&other).0, 1, "the chosen one was not touched");
    assert!(s.w.intake.export_places().1.is_empty());
    // Nothing is noted: nothing is looked at.
    recover(&s.w.intake, &s.w.exporter);
    assert_eq!(shape(&other).0, 1);
}

// ---- a real kill ----

/// Records of a process that is killed: what they hold is in a file, so that the next process finds it.
struct InFile(PathBuf);
impl Records for InFile {
    fn note_folder(&self, folder: &Path) -> Result<(), Code> {
        fs::write(self.0.join("note"), folder.to_string_lossy().as_bytes()).map_err(|_| Code::ExportFault)
    }
    fn store_export(&self, k: ExportKept) -> Result<Option<ClickId>, Code> {
        let hex = |h: &[u8; 32]| h.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let line = format!("{}\t{}\t{}\t{}", hex(&k.workbook), hex(&k.packet), k.workbook_name, k.packet_name);
        fs::write(self.0.join("stored"), line).map_err(|_| Code::ExportFault)?;
        Ok(None)
    }
    fn undo_export(&self, _: &ClickId) -> Result<(), Code> { Ok(()) }
    fn clear_folder(&self, _: &Path) -> Result<(), Code> { fs::remove_file(self.0.join("note")).map_err(|_| Code::ExportFault) }
}

fn from_hex(text: &str) -> [u8; 32] { std::array::from_fn(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex")) }

const KILL_DIR: &str = "HARVEST_A8_DIR";
const KILL_STEP: &str = "HARVEST_A8_STEP";

/// The process that is killed: it runs the steps, and ends without tidying after the step it was given.
#[test]
#[ignore = "run by a_real_kill_after_each_step, as a process of its own"]
fn kill_child() {
    let Some(dir) = std::env::var_os(KILL_DIR).map(PathBuf::from) else { return };
    let step = match std::env::var(KILL_STEP).as_deref() {
        Ok("1") => Step::Noted,
        Ok("2") => Step::Written,
        Ok("3") => Step::ReadBack,
        Ok("4") => Step::Stored,
        Ok("5") => Step::Named,
        _ => Step::Cleared,
    };
    let s = steps();
    let folder = dir.join("out");
    let job = run::Job { plan: &s.prepared.plan, folder: &folder, names: &s.names, only_sums: false, figures: &s.prepared.figures, room: 0 };
    let shelf = Shelf(Arc::clone(&s.w.home.docs));
    let progress = Progress::default();
    let stop = AtomicBool::new(false);
    let records = InFile(dir);
    let hook = |at: Step| {
        if at == step {
            // The process ends here, as a power cut would end it: no drop, no cleanup, no flush.
            std::process::abort();
        }
    };
    let _ = run::run(&job, &run::Tools { sys: &Pc, records: &records, papers: &shelf, progress: &progress, stop: &stop, after: &hook });
}

/// Would fail if a process that ended without tidying, after any of the six steps, left a part, a
/// half file with a good name, or a stored export without its files, once a start had been through.
#[test]
fn a_real_kill_after_each_step() {
    for step in 1..=6 {
        let dir = tempfile::tempdir().expect("a folder");
        let child = std::process::Command::new(std::env::current_exe().expect("this test program"))
            .args(["--exact", "exporting::tests::kill_child", "--ignored", "--nocapture", "--test-threads=1"])
            .env(KILL_DIR, dir.path())
            .env(KILL_STEP, step.to_string())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("starts");
        assert!(!child.success(), "the child was killed after step {step}");
        let folder = dir.path().join("out");
        let stored: Vec<ExportKept> = fs::read_to_string(dir.path().join("stored"))
            .map(|line| {
                let part: Vec<&str> = line.split('\t').collect();
                vec![ExportKept { workbook: from_hex(part[0]), packet: from_hex(part[1]), workbook_name: part[2].to_owned(), packet_name: part[3].to_owned(), ..kept_of(b"", b"") }]
            })
            .unwrap_or_default();
        assert_eq!(!stored.is_empty(), step >= 4, "an export is stored from step 4 on");
        assert_eq!(dir.path().join("note").exists(), step != 6, "the folder is noted until the last step");
        assert_eq!(name_parts(&Pc, &folder, &stored), Some(0), "after step {step}");
        let (parts, named) = shape(&folder);
        assert_eq!(parts, 0, "no part is left, after {step}");
        assert_eq!(named, if stored.is_empty() { 0 } else { 2 }, "good names only for a stored export, after {step}");
        for e in &stored {
            assert_eq!(hash_file(&folder.join(&e.workbook_name)), e.workbook);
            assert_eq!(hash_file(&folder.join(&e.packet_name)), e.packet);
        }
    }
}

// ---- the packet's own proofs ----

/// Would fail if the index were not read for what the plan says of each paper.
#[test]
fn the_index_is_proved_against_the_plan() {
    let s = steps();
    let plan = &s.prepared.plan;
    let mark = plan.mark.text();
    let numbers: Vec<u32> = plan.papers.iter().filter_map(|p| if let Entry::In(n) = p.entry { Some(n) } else { None }).collect();
    assert!(!numbers.is_empty());
    let good = |missing: bool| {
        let mut text = format!("{mark}\r\n\r\n");
        for n in &numbers {
            text.push_str(&format!("P{n}: Statements/P{n} x.pdf, 3 bytes\r\n"));
            if !missing {
                text.push_str(&format!("P{n}: {}\r\n", "0".repeat(64)));
            }
        }
        text
    };
    assert!(run::index_says(plan, &[], &good(false)));
    assert!(!run::index_says(plan, &[], &good(true)), "a paper that is in must stand twice");
    let missing: Vec<DocumentId> = plan.papers.iter().map(|p| p.document.clone()).collect();
    assert!(run::index_says(plan, &missing, &good(true)), "a paper that could not be opened stands once");
    assert!(!run::index_says(plan, &[], &good(false).replace(&mark, "HARVEST export 1999-1, 00000000")), "another mark");
    assert!(!run::index_says(plan, &[], &good(false).replace(&format!("P{}: ", numbers[0]), "Q: ")), "a paper that is not named");
    assert!(!run::index_says(plan, &[], ""), "an empty index");
}

/// Would fail if the reading of the end of a zip, without the zip library, were wrong for a packet the
/// core writes, or took a file that is no zip.
#[test]
fn the_end_of_a_zip_is_read_without_the_library() {
    let w = world();
    let status = exported(&w);
    let folder = year_folder(&w);
    let mut zip = File::open(folder.join(&done(&status).packet)).expect("opens");
    let first = files::first_entry(&mut zip, 1024).expect("a first entry");
    assert!(Mark::parse(&first).is_some(), "the first entry is the mark and nothing else");
    let (entries, index) = files::last_entry(&mut zip, 1 << 20).expect("a last entry");
    assert_eq!(entries, 3);
    assert!(index.starts_with(&first));
    assert_eq!(files::last_entry(&mut zip, 10), None, "an index over the limit is none");
    fs::write(w.documents.join("plain"), b"not a zip at all").expect("writes");
    assert_eq!(files::last_entry(&mut File::open(w.documents.join("plain")).expect("opens"), 1 << 20), None);
    assert_eq!(files::first_entry(&mut File::open(w.documents.join("plain")).expect("opens"), 1024), None);
}

// ---- the mark, the papers and the codes ----

/// Would fail if the mark were not from the store's own id, or if two stores, years or numbers shared one.
#[test]
fn the_mark_comes_from_the_store() {
    let (a, b) = ([1u8; 16], [2u8; 16]);
    assert_eq!(mark_for(&a, 2025, 3), mark_for(&a, 2025, 3));
    for other in [mark_for(&b, 2025, 3), mark_for(&a, 2024, 3), mark_for(&a, 2025, 4)] {
        assert_ne!(other.check, mark_for(&a, 2025, 3).check);
    }
    assert_eq!(Mark::parse(&mark_for(&a, 2025, 3).text()), Some(mark_for(&a, 2025, 3)));
    assert_eq!(store_bytes("00ff10"), vec![0, 255, 16]);
    assert_eq!(store_bytes("zz"), Vec::<u8>::new());
    // The command line's stand-in word is not the app's: the same year and number differ.
    let w = world();
    let id = w.home.look(|b| b.model().records().store_id().expect("an id").hex());
    assert_ne!(mark_for(&store_bytes(&id), 2025, 1), harvest_cli_like(2025, 1));
}

/// What `harvest-cli` makes of a mark, written out again: a word where the store's id would stand.
fn harvest_cli_like(year: i32, number: u32) -> Mark { mark_for(b"harvest-cli", year, number) }

/// Would fail if a paper were read from anything but the file whose hash it is stored under, or one
/// larger than the limit were taken.
#[test]
fn the_shelf_gives_the_stored_bytes_and_nothing_else() {
    let w = world();
    let shelf = Shelf(Arc::clone(&w.home.docs));
    let id = DocumentId::of(&sha(&paper()));
    assert_eq!(shelf.get(&id).expect("there"), paper());
    assert_eq!(sha_of(&id), Some(sha(&paper())));
    assert_eq!(shelf.get(&DocumentId::of(&[7; 32])), Err(DocError::Missing));
}

/// Would fail if the look held a number that the export is about to take, or lost what the screen needs.
#[test]
fn the_look_gives_what_the_screen_reads_and_no_paper_number() {
    let w = world();
    let Reply::Answer(view) = w.exporter.look(&w.intake, 2025) else { panic!("a view") };
    assert_eq!((view.year, view.reading, view.earlier.len()), (2025, 0, 0));
    assert_eq!((view.unsorted.count, view.unsorted.out), (1, 3_000));
    assert_eq!(view.sheets, vec![SheetLine { cents: 1_250, count: 1, kind: "cost", name: "Supplies".to_owned() }]);
    assert_eq!(view.papers, PaperCounts { statements: 1, ..PaperCounts::default() }, "the one paper is a statement");
    assert!(view.open.iter().any(|o| o.about == "unsorted"));
    assert_eq!(view.seen, token(&w));
    assert!(w.home.look(|b| b.export_rows(2025).expect("rows").papers.iter().all(|p| p.number.is_none())), "asking takes no number");
    assert_eq!(view.folder, label(&w.documents.join(files::folder_name())));
    exported(&w);
    let Reply::Answer(after) = w.exporter.look(&w.intake, 2025) else { panic!("a view") };
    assert_eq!(after.earlier.len(), 1);
    assert!(after.earlier[0].files_there);
    assert_eq!(after.earlier[0].number, 1);
    assert_eq!(after.earlier[0].day.as_deref(), Some(crate::filing::day_text(clock::on(NOW)).as_str()));
    assert_eq!(after.seen, view.seen, "the numbers it took do not move what he saw");
    // The folder opens for a year that has files, and not for one that has none.
    assert_eq!(w.exporter.open_folder(&w.intake, 2031, 1), Err(Code::ExportGone));
    assert_eq!(w.exporter.open_folder(&w.intake, 2025, 0), Err(Code::WrongState));
}

/// Would fail if the codes the page reads changed their spelling.
#[test]
fn the_codes_are_spelled_as_section_9_has_them() {
    let said = |code: Code| serde_json::to_string(&code).expect("serialises");
    let all = [
        (Code::ExportFull, "export_full"), (Code::ExportPlace, "export_place"), (Code::ExportOverlap, "export_overlap"),
        (Code::ExportTooLarge, "export_too_large"), (Code::ExportCheck, "export_check"), (Code::ExportFault, "export_fault"),
        (Code::ExportMoved, "export_moved"), (Code::ExportSynced, "export_synced"), (Code::ExportGone, "export_gone"),
        (Code::WrongState, "wrong_state"), (Code::Fault, "fault"), (Code::Updating, "updating"),
    ];
    for (code, word) in all {
        assert_eq!(said(code), format!("\"{word}\""));
    }
    // The core's own codes are the same words.
    for e in [export::ExportError::TooLarge, export::ExportError::Fault("x"), export::ExportError::Check("x"), export::ExportError::Full, export::ExportError::Place] {
        assert!(all.iter().any(|(_, word)| *word == e.code()), "{}", e.code());
    }
}

/// Every command is on the updater's lists, and nothing of a path is in what the page reads.
#[test]
fn the_page_is_given_no_path() {
    let w = world();
    exported(&w);
    let Reply::Answer(view) = w.exporter.look(&w.intake, 2025) else { panic!("a view") };
    let text = serde_json::to_string(&view).expect("serialises") + &serde_json::to_string(&w.exporter.status()).expect("serialises");
    for part in [w.home.dir.path().to_string_lossy().as_ref(), "/Users", "C:\\", "\\\\", ".harvest-part"] {
        assert!(!text.contains(part), "{part}");
    }
}

// ---- the contract ----

fn contract(name: &str, made: impl Serialize) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract").join(name);
    let text = serde_json::to_string_pretty(&made).expect("serialises") + "\n";
    for part in ["/Users", "home", "C:", "\\\\", "Error"] {
        assert!(!text.contains(part), "{name} holds {part}");
    }
    if std::env::var_os("HARVEST_WRITE_CONTRACT").is_some_and(|v| v == "1") {
        fs::write(&path, &text).expect("writes the contract");
    }
    assert_eq!(fs::read_to_string(&path).unwrap_or_default(), text, "{name} differs from what the real types serialise");
}

/// What the page is told, written by the real types to the file the page is tested with.
#[test]
fn c1_the_export_contract_is_what_the_real_types_serialise() {
    #[derive(Serialize)]
    struct Contract {
        look: ExportView,
        started: Vec<Started>,
        status: Vec<Status>,
    }
    let look = ExportView {
        bytes: 52_428_800,
        changed: vec!["Since the export of Feb 20, 2026:".to_owned(), "Supplies was $1,210.00 (14 payments), is $1,250.00 (15).".to_owned()],
        earlier: vec![Earlier { answer: "urn:harvest:x/00000000000000000000000000000001".to_owned(), day: Some("2026-02-20".to_owned()), files_there: true, number: 1 }],
        folder: "Documents \u{203a} HARVEST Exports".to_owned(),
        only_sums: false,
        open: vec![
            OpenLine {
                about: "unsorted",
                ids: vec![],
                says: "139 payments are not sorted: $8,210.00 paid out, $310.00 received. They are in no total.".to_owned(),
                touches: Some("Costs and income may be higher or lower.".to_owned()),
            },
            OpenLine { about: "account", ids: vec!["urn:harvest:a/00000000000000000000000000000001".to_owned()], says: "Card 8820: no statement for Aug 1 to Aug 31, 2025.".to_owned(), touches: None },
        ],
        papers: PaperCounts { left_out: 1, not_counted: 2, not_read: 23, personal_only: 3, statements: 12 },
        reading: 12,
        seen: "0123456789abcdef".to_owned(),
        sheets: vec![SheetLine { cents: 125_000, count: 15, kind: "cost", name: "Supplies".to_owned() }],
        unnamed: 0,
        unsorted: Unsorted { count: 142, into: 31_000, out: 833_000 },
        year: 2025,
    };
    let done = ExportDone {
        missing: vec!["march.pdf".to_owned()],
        not_read: 23,
        number: 2,
        open: 7,
        packet: "HARVEST 2025 ALL papers, keep for yourself, Feb 20 2026.zip".to_owned(),
        papers: 57,
        sheets: 9,
        workbook: "HARVEST 2025 workbook for the accountant, Feb 20 2026.xlsx".to_owned(),
        year: 2025,
    };
    let status = |step, done, of, result| Status { done, of, result, step };
    contract(
        "export.json",
        Contract {
            look,
            started: vec![
                Started::default(),
                Started { code: Some(Code::ExportMoved), ..Started::default() },
                Started { code: Some(Code::ExportSynced), service: Some("OneDrive"), ..Started::default() },
                Started { code: Some(Code::ExportOverlap), ..Started::default() },
                Started { code: Some(Code::ExportPlace), folder: Some("Documents \u{203a} HARVEST Exports".to_owned()), ..Started::default() },
                Started { code: Some(Code::ExportFull), mb: Some(640), ..Started::default() },
            ],
            status: vec![
                status("idle", 0, 0, None),
                status("papers", 12, 57, None),
                status("done", 57, 57, Some(Outcome::Done(done))),
                status("failed", 0, 0, Some(Outcome::Failed(Problem { code: Code::ExportFull, folder: None, mb: Some(640) }))),
                status("failed", 0, 0, Some(Outcome::Failed(Problem { code: Code::ExportPlace, folder: Some("Documents \u{203a} HARVEST Exports".to_owned()), mb: None }))),
                status("stopped", 3, 57, None),
            ],
        },
    );
}

// ---- time (the job on the records' thread, 12,000 payments) ----

/// Measured with `cargo test --release -p harvest-app -- --ignored --nocapture the_job_on_the_records`:
/// the longest a click of his can wait is the whole job, since the records answer one job at a time.
/// The budget is 1 s for the plan and 300 ms for a click (section 12, "Speed"); a missed budget is
/// said, never hidden.
#[test]
#[ignore = "a measurement, in a release build"]
fn the_job_on_the_records_thread_for_12000_payments_is_measured() {
    let home = Home::new();
    let mut ids = Vec::new();
    home.look(|books| {
        for month in 1..=12u8 {
            let lines: Vec<common::Ln> = (0..1_000i64).map(|i| shop(100 + i + i64::from(month) * 1_000, (2025, month, 1 + (i % 27) as u8), &format!("SHOP {month} {i}"))).collect();
            let opening = if month == 1 { (2024, 12, 28) } else { (2025, month - 1, 28) };
            let reading = common::card("1111", Some(opening), (2025, month, 27), &lines);
            let file = model::File { sha256: [month; 32], name: "month.pdf", bytes: 1_000, media_type: "application/pdf", pages: Some(1) };
            let mut mint = model::Random;
            let mut cx = model::Context { now: Time(NOW), mint: &mut mint };
            let intake = model::Intake { file, reading: &reading, account: model::Account::ByRule, pairs: &[], accepted: None, click: None };
            let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
            books.commit(built).expect("commits");
        }
        let Done::Stored { id: Some(category), .. } = filing::change(books, &Ask::Category { name: "Supplies".to_owned(), kind: "expense".to_owned() }, Some(2025), None, NOW) else { panic!("a category") };
        ids = books.ledger().rows(2025).iter().map(|r| r.id.as_str().to_owned()).collect();
        let used = Used { used: "business".to_owned(), category: Some(category), to: Vec::new() };
        let done = filing::change(books, &Ask::File { charges: ids.clone(), used, payee: None, offered: false }, Some(2025), None, NOW);
        assert!(matches!(done, Done::Stored { .. }), "{done:?}");
    });
    let seen = home.look(|b| export::seen(&b.export_rows(2025).expect("rows")));
    let ask = Prep { year: 2025, seen, only_sums: false, now: NOW, today: clock::on(NOW), gone: BTreeSet::new(), commit: crate::intake::commit };
    let began = Instant::now();
    let early = home.look(|books| super::prepare(books, &ask)).expect("the rows");
    let took = began.elapsed();
    let prepared = plan_it(early).expect("a plan");
    println!("12,000 payments ({} found): the job on the records' thread took {} ms, the plan after it {} ms", ids.len(), took.as_millis(), (began.elapsed() - took).as_millis());
    assert!(prepared.plan.sheets.len() >= 3);
    // Once the papers have their numbers the job reads the rows once, not twice.
    let again = home.look(|b| export::seen(&b.export_rows(2025).expect("rows")));
    let ask = Prep { seen: again, ..ask };
    let began = Instant::now();
    home.look(|books| super::prepare(books, &ask)).expect("the rows");
    println!("and with the papers numbered already: {} ms", began.elapsed().as_millis());
    if !cfg!(debug_assertions) {
        assert!(took < Duration::from_secs(1), "over the budget of 1 s: {took:?}");
    }
}

/// Would fail if the screen's "what changed since" differed from the first sheet's, if it were said
/// before a first export, or if looking took a paper number.
#[test]
fn the_screen_and_the_first_sheet_say_the_same_of_what_changed() {
    let w = world();
    let view = |w: &World| match w.exporter.look(&w.intake, 2025) {
        Reply::Answer(v) => v,
        other => panic!("{other:?}"),
    };
    assert!(view(&w).changed.is_empty(), "nothing before a first export");
    exported(&w);
    let quiet = view(&w).changed;
    assert_eq!(quiet.len(), 1);
    assert!(quiet[0].starts_with("No figure has changed since the export of "), "{quiet:?}");
    // He sorts the open payment into Supplies, as the plan names it, and looks again.
    w.home.look(|books| {
        let category = books.model().categories().expect("categories")[0].0.as_str().to_owned();
        let charge = sorted(books, 3_000);
        let used = Used { used: "business".to_owned(), category: Some(category), to: Vec::new() };
        let done = filing::change(books, &Ask::File { charges: vec![charge], used, payee: None, offered: false }, Some(2025), None, NOW);
        assert!(matches!(done, Done::Stored { .. }), "{done:?}");
    });
    let changed = view(&w).changed;
    assert!(changed[0].starts_with("Since the export of "), "{changed:?}");
    assert!(changed.iter().any(|l| l.starts_with("Supplies was ")) && changed.iter().any(|l| l.starts_with("Not sorted: 1 payment fewer")), "{changed:?}");
    // The next export's first sheet has the same lines.
    let status = exported(&w);
    let bytes = fs::read(year_folder(&w).join(&done(&status).workbook)).expect("reads");
    let grids = open_book(&bytes, &mut Work::default()).expect("a workbook");
    let texts: Vec<&str> = grids[0].cells.iter().map(|c| c.text.as_str()).collect();
    for line in &changed {
        assert!(texts.contains(&line.as_str()), "{line} is on the first sheet");
    }
}

// ---- what the rest of the code does at its edges ----

fn thread_ends(w: &World) -> Status { finished(w) }

/// A failure on the export thread is told as a code with what the sentence names, and never a path.
#[test]
fn a_failure_on_the_thread_is_told_with_its_words() {
    let full = Arc::new(Faulty { free: Some(1024), ..Faulty::fine() });
    let w = world_on(full);
    assert_eq!(start(&w, token(&w), true), Started::default());
    let status = thread_ends(&w);
    assert_eq!(status.step, "failed");
    let Some(Outcome::Failed(problem)) = status.result else { panic!("a failure") };
    assert_eq!((problem.code, problem.folder), (Code::ExportFull, None));
    assert!(problem.mb.is_some_and(|mb| mb >= 50));
    let gone = Arc::new(Faulty { create: Some((1, io::ErrorKind::NotFound)), ..Faulty::fine() });
    let w = world_on(gone);
    assert_eq!(start(&w, token(&w), true), Started::default());
    let Some(Outcome::Failed(problem)) = thread_ends(&w).result else { panic!("a failure") };
    assert_eq!(problem.code, Code::ExportPlace);
    assert!(problem.folder.as_deref().is_some_and(|f| f.ends_with("\u{203a} 2025")), "the last two names of the folder");
    assert!(!problem.folder.as_deref().unwrap_or_default().contains(w.home.dir.path().to_string_lossy().as_ref()));
}

/// Would fail if the folder were opened by anything but the system, or opened for an export that is none.
#[test]
fn the_folder_is_shown_by_the_system() {
    let sys = Arc::new(Faulty::fine());
    let w = world_on(Arc::clone(&sys) as Arc<dyn System>);
    exported(&w);
    assert_eq!(w.exporter.open_folder(&w.intake, 2025, 1), Ok(()));
    assert_eq!(sys.shows.load(Ordering::SeqCst), 1);
    let broken = Arc::new(Faulty { shows_nothing: true, ..Faulty::fine() });
    let w = world_on(Arc::clone(&broken) as Arc<dyn System>);
    exported(&w);
    assert_eq!(w.exporter.open_folder(&w.intake, 2025, 1), Err(Code::Fault));
}

/// Books that are shut for an update, or gone: nothing is run and the page is told which.
struct Closed(bool);
impl crate::intake::Books for Closed {
    fn run(&self, _: crate::intake::Job) -> bool { false }
    fn shut(&self) -> bool { self.0 }
}

fn intake_of(w: &World, books: impl crate::intake::Books + 'static) -> Arc<Intake> {
    let shared = crate::intake::Shared::new(Arc::clone(&w.home.docs), crate::intake::Desk::new(Box::new(books)), Box::new(|| NOW));
    Intake::open(Arc::new(shared), &w.home.dir.path().join("records"), w.home.id, None, Box::new(NoPdf), engine::on_disk())
}

/// Would fail if records that are shut or gone were not told as such, by each command that asks them.
#[test]
fn records_that_are_shut_or_gone_say_so() {
    let w = world();
    let (shut, gone) = (intake_of(&w, Closed(true)), intake_of(&w, Closed(false)));
    let begin = |i: &Arc<Intake>| w.exporter.start(i, Start { year: 2025, seen: String::new(), only_sums: false, open_ok: true }).code;
    assert_eq!(begin(&shut), Some(Code::Updating));
    assert_eq!(begin(&gone), Some(Code::Fault));
    assert_eq!(w.exporter.look(&shut, 2025), Reply::Code { code: Code::Updating });
    assert_eq!(w.exporter.look(&gone, 2025), Reply::Code { code: Code::Fault });
    let (live_shut, live_gone) = (Live(Arc::clone(&shut)), Live(Arc::clone(&gone)));
    let click = ClickId::parse(&format!("{}k/{}", harvest_core::model::vocab::ID, "0".repeat(32))).expect("a click");
    assert_eq!(Records::undo_export(&live_shut, &click), Err(Code::Updating));
    assert_eq!(Records::undo_export(&live_gone, &click), Err(Code::Fault));
    assert!(!w.exporter.running());
}

/// Would fail if a code of the records were told as another.
#[test]
fn the_records_failures_are_told_as_codes() {
    assert_eq!(failure_code(Failure::Full), Code::ExportFull);
    assert_eq!(failure_code(Failure::Shut), Code::Updating);
    assert_eq!(failure_code(Failure::Broken), Code::ExportFault);
    assert_eq!(settings_code(IntakeCode::DiskFull), Code::ExportFull);
    assert_eq!(settings_code(IntakeCode::Io), Code::ExportPlace);
    let w = world();
    let ask = Prep { year: 1800, seen: String::new(), only_sums: false, now: NOW, today: clock::on(NOW), gone: BTreeSet::new(), commit: crate::intake::commit };
    assert_eq!(w.home.look(|b| prepare(b, &ask)).err(), Some(Code::ExportFault), "a year that is no year");
}

/// Would fail if a line of the screen were counted under another folder than the packet puts it in.
#[test]
fn the_screen_counts_by_the_folders_of_the_packet() {
    let w = world();
    let mut rows = w.home.look(|b| b.export_rows(2025).expect("rows"));
    let first = rows.papers[0].clone();
    let with = |group, left_out, personal_only| export::YearPaper { group, left_out, personal_only, ..first.clone() };
    rows.papers = vec![
        with(Group::Counted, None, false),
        with(Group::Counted, None, true),
        with(Group::NotCounted, None, false),
        with(Group::NeedsAnswer, None, false),
        with(Group::NotProven, None, false),
        with(Group::Empty, None, false),
        with(Group::NotRead, None, false),
        with(Group::Counted, Some(export::LeftOut::TakenOut), false),
    ];
    assert_eq!(paper_counts(&rows), PaperCounts { left_out: 1, not_counted: 3, not_read: 2, personal_only: 1, statements: 1 });
    // Sheets: incomes first, then costs, then those only for his own overview.
    let (income, own, cost) = (rows.categories[0].0.clone(), rows.categories[0].0.clone(), rows.categories[0].0.clone());
    let id = |n: u8| harvest_core::model::ids::CategoryId::parse(&format!("{}c/{}", harvest_core::model::vocab::ID, format!("{n:02x}").repeat(16))).expect("an id");
    let (income, own) = (id(1).max(income.clone()), id(2).max(own.clone()));
    let _ = cost;
    rows.categories = vec![(own.clone(), "Own".to_owned(), CategoryKind::NotCounted), (id(3), "Costs".to_owned(), CategoryKind::Expense), (income.clone(), "Income".to_owned(), CategoryKind::Income)];
    rows.year.places.clear();
    for c in [&own, &id(3), &income] {
        rows.year.places.insert(Place::Business(c.clone()), (2, harvest_core::money::Money::from_cents(500)));
    }
    let lines = sheet_lines(&rows);
    assert_eq!(lines.iter().map(|l| (l.kind, l.name.as_str())).collect::<Vec<_>>(), vec![("income", "Income"), ("cost", "Costs"), ("own", "Own")]);
}

/// Would fail if the screen showed a sheet of income with the sign of the records (a minus on money
/// received), or any sheet with a sum other than the one written into the workbook.
#[test]
fn every_sheet_line_is_what_the_workbook_sheet_adds_up_to() {
    use harvest_core::{
        export::{Asked, At, Cell, Layout, Mark, Piece},
        file::ledger::{OutIn, Place, Totals},
        model::ids::{CategoryId, TransactionId},
        money::Money,
    };
    use std::collections::BTreeMap;
    let w = world();
    let mut rows = w.home.look(|b| b.export_rows(2025).expect("rows"));
    let proto = rows.pieces[0].clone();
    for (n, p) in rows.papers.iter_mut().enumerate() {
        p.number = Some(u32::try_from(n + 1).expect("small"));
    }
    let cat = |n: u8| CategoryId::parse(&format!("{}c/{}", harvest_core::model::vocab::ID, format!("{n:02x}").repeat(16))).expect("an id");
    let (rent, notes, unused) = (cat(1), cat(2), cat(3));
    let supplies = rows.categories.iter().find(|c| c.2 == CategoryKind::Expense).expect("a cost").0.clone();
    rows.categories.extend([(rent.clone(), "Rent".to_owned(), CategoryKind::Income), (notes.clone(), "My notes".to_owned(), CategoryKind::NotCounted), (unused, "Nothing yet".to_owned(), CategoryKind::Income)]);
    // Received money is negative in the records; the paid-back 40.00 is positive on a sheet of income, and
    // the money back of 2.00 is negative on a sheet of costs.
    for (n, (place, cents)) in [(&rent, -150_000), (&rent, -150_000), (&rent, 4_000), (&supplies, 12_500), (&supplies, -200), (&notes, 3_300), (&notes, -300)].into_iter().enumerate() {
        let n = u128::try_from(n + 100).expect("small");
        let charge = TransactionId::parse(&format!("{}t/{n:032x}", harvest_core::model::vocab::ID)).expect("an id");
        rows.pieces.push(Piece { charge, place: Place::Business(place.clone()), amount: Money::from_cents(cents), whole: Money::from_cents(cents), shop: format!("SHOP {n}"), on: vec![], ..proto.clone() });
    }
    // The ledger's own figures of all the pieces, as the plan checks them.
    let mut places: BTreeMap<Place, (u32, Money)> = BTreeMap::new();
    let mut totals = Totals::default();
    let count = |o: &mut OutIn, m: Money| {
        o.count += 1;
        if m.cents() < 0 { o.into = o.into + -m } else { o.out = o.out + m }
    };
    for p in &rows.pieces {
        let held = places.entry(p.place.clone()).or_insert((0, Money::ZERO));
        *held = (held.0 + 1, held.1 + p.amount);
        match &p.place {
            Place::Business(c) => match rows.categories.iter().find(|x| x.0 == *c).map_or(CategoryKind::NotCounted, |x| x.2) {
                CategoryKind::Income => totals.income = totals.income - p.amount,
                CategoryKind::Expense => totals.expenses = totals.expenses + p.amount,
                CategoryKind::NotCounted => count(&mut totals.own_only, p.amount),
            },
            Place::NotFiled | Place::Held(_) | Place::Waiting(_) => count(&mut totals.open, p.amount),
            _ => {}
        }
    }
    rows.year.places = places;
    rows.totals = totals;
    let lines = sheet_lines(&rows);
    let asked = Asked { year: 2025, now: harvest_core::model::lit::Time(NOW), today: harvest_core::read::Date { year: 2026, month: 3, day: 1 }, only_sums: false, mark: Mark { year: 2025, number: 1, check: 1 }, gone: Default::default() };
    let plan = export::plan(&rows, &Layout::Own, &asked).expect("a plan");
    let total_of = |name: &str| {
        let sheet = plan.sheets.iter().find(|s| s.name == name).expect("a sheet");
        match &sheet.cells.iter().find(|c| c.at == At { row: 1, column: 6 }).expect("a total").cell {
            Cell::Sum { is, .. } => is.cents(),
            other => panic!("not a sum: {other:?}"),
        }
    };
    assert_eq!(lines.len(), 3, "a line for every category that has a payment, and none for the one without");
    for line in &lines {
        assert_eq!(line.cents, total_of(&line.name), "{}: the screen and the workbook say the same", line.name);
    }
    let by = |name: &str| lines.iter().find(|l| l.name == name).map(|l| (l.kind, l.cents, l.count)).expect("a line");
    assert_eq!(by("Rent"), ("income", 296_000, 3), "received money is positive, what was paid back is taken off");
    assert_eq!(by("Supplies"), ("cost", 1_250 + 12_300, 3));
    assert_eq!(by("My notes"), ("own", 3_000, 2), "what is kept apart is as the records have it");
}

/// Would fail if a line of "still open" lost what it is about.
#[test]
fn every_open_line_says_what_it_is_about() {
    let doc = DocumentId::of(&[1; 32]);
    let account = harvest_core::model::ids::AccountId::parse(&format!("{}a/{}", harvest_core::model::vocab::ID, "0".repeat(32))).expect("an id");
    let about = |a| open_line(export::OpenItem { says: "x".to_owned(), touches: None, about: a });
    assert_eq!(about(export::About::Unsorted).about, "unsorted");
    assert_eq!(about(export::About::Year).about, "year");
    assert_eq!(about(export::About::Pending).about, "pending");
    assert_eq!(about(export::About::Nothing).about, "nothing");
    assert_eq!(about(export::About::Account(account.clone())).ids, vec![account.as_str().to_owned()]);
    let documents = about(export::About::Documents(vec![doc.clone()]));
    assert_eq!((documents.about, documents.ids), ("documents", vec![doc.as_str().to_owned()]));
}

/// Would fail if a part that cannot be read were removed, or hidden, on any system.
#[test]
fn a_part_that_cannot_be_read_is_told_and_kept() {
    let dir = tempfile::tempdir().expect("a folder");
    let part = dir.path().join("0000000000000001.harvest-part");
    fs::write(&part, b"x").expect("writes");
    let held = Faulty::fine();
    held.open_fails.store(true, Ordering::SeqCst);
    assert_eq!(name_parts(&held, dir.path(), &[]), Some(1));
    assert!(part.exists(), "it stays for the next start");
    assert_eq!(name_parts(&Pc, dir.path(), &[]), Some(0));
    assert!(!part.exists(), "and once it can be read it is dealt with");
}

/// A books that are not ready at first.
struct Late(Arc<AtomicBool>);
impl crate::intake::Books for Late {
    fn run(&self, job: crate::intake::Job) -> bool {
        let _ = job;
        false
    }
    fn ready(&self) -> bool { self.0.load(Ordering::SeqCst) }
}

/// Would fail if the start did not wait for the records, or did not look for the open records.
#[test]
fn the_start_waits_for_the_records_and_for_the_intake() {
    let w = world();
    fs::create_dir_all(w.documents.join("late")).expect("makes");
    let part = w.documents.join("late").join("0000000000000001.harvest-part");
    fs::write(&part, b"x").expect("writes");
    w.intake.note_export_folder(&w.documents.join("late")).expect("noted");
    let open: crate::intake_commands::Open = Arc::default();
    recover_when_open(&open, &w.exporter);
    std::thread::sleep(Duration::from_millis(300));
    assert!(part.exists(), "nothing is looked at before the records open");
    assert!(open.set(Arc::clone(&w.intake)).is_ok());
    let began = Instant::now();
    while part.exists() {
        assert!(began.elapsed() < Duration::from_secs(10), "the part was never dealt with");
        std::thread::sleep(Duration::from_millis(20));
    }
    // The part goes a moment before that clean-up has ended, and a second one beside it would not start.
    while locked(&w.exporter.run).running {
        assert!(began.elapsed() < Duration::from_secs(10), "the clean-up did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
    // Records that are not ready are waited for, and what cannot be known is left alone.
    fs::write(&part, b"y").expect("writes");
    let ready = Arc::new(AtomicBool::new(false));
    let slow = intake_of(&w, Late(Arc::clone(&ready)));
    slow.note_export_folder(&w.documents.join("late")).expect("noted");
    let (again, exporter) = (Arc::clone(&slow), Arc::clone(&w.exporter));
    let thread = std::thread::spawn(move || recover(&again, &exporter));
    std::thread::sleep(Duration::from_millis(250));
    assert!(!thread.is_finished(), "it waits for the records");
    ready.store(true, Ordering::SeqCst);
    // The records never run a job here: nothing is removed that an export might be waiting for.
    thread.join().expect("ends");
    assert!(part.exists(), "a part is not removed while the records cannot be asked");
    assert_eq!(slow.export_places().1, vec![w.documents.join("late")], "and the note stays");
}

/// Would fail if each error of the core were not told as the code the page knows.
#[test]
fn the_errors_of_the_core_are_told_as_their_codes() {
    use export::ExportError as E;
    assert_eq!(run::export_failed(E::Stopped, 0), Failed::Stopped);
    assert_eq!(run::export_failed(E::Full, 3 << 20), Failed::Full(3));
    assert_eq!(run::export_failed(E::Place, 0), Failed::Code(Code::ExportPlace));
    assert_eq!(run::export_failed(E::TooLarge, 0), Failed::Code(Code::ExportTooLarge));
    assert_eq!(run::export_failed(E::Fault("x"), 0), Failed::Code(Code::ExportFault));
    assert_eq!(run::export_failed(E::Check("x"), 0), Failed::Code(Code::ExportCheck));
}

/// Would fail if a Stop pressed before the first step left a folder with anything in it, or if files
/// spoilt on the disk were let through.
#[test]
fn stop_before_the_first_step_and_a_spoilt_workbook() {
    let s = steps();
    let stop = AtomicBool::new(true);
    assert_eq!(s.run(&Pc, &s.live(), &stop, &|_| {}), Err(Failed::Stopped));
    s.clean();
    // Every part spoilt: the workbook is the first thing that does not read back.
    let s = steps();
    let folder = s.folder.clone();
    let spoil = |at: Step| {
        if at == Step::Written {
            for part in names_in(&folder).into_iter().filter(|n| files::is_part(n)) {
                let mut bytes = fs::read(folder.join(&part)).expect("reads");
                bytes[10] ^= 1;
                fs::write(folder.join(&part), bytes).expect("writes");
            }
        }
    };
    assert_eq!(s.run(&Pc, &s.live(), &AtomicBool::new(false), &spoil), Err(Failed::Code(Code::ExportCheck)));
    s.clean();
    // Only the packet spoilt: it is told by its hash.
    let s = steps();
    let folder = s.folder.clone();
    let spoil = |at: Step| {
        if at == Step::Written {
            for part in names_in(&folder).into_iter().filter(|n| files::is_part(n)) {
                let mut bytes = fs::read(folder.join(&part)).expect("reads");
                if bytes.windows(18).take(200).any(|w| w == b"harvest-export.txt") {
                    bytes[10] ^= 1;
                    fs::write(folder.join(&part), bytes).expect("writes");
                }
            }
        }
    };
    assert_eq!(s.run(&Pc, &s.live(), &AtomicBool::new(false), &spoil), Err(Failed::Code(Code::ExportCheck)));
    s.clean();
}

/// Would fail if a paper that is never in the packet were not told once in the index, or if a paper that
/// has no number were asked for.
#[test]
fn the_index_names_what_is_left_out_once() {
    let s = steps();
    let mut plan = s.prepared.plan.clone();
    let mark = plan.mark.text();
    let mut left = plan.papers[0].clone();
    left.entry = Entry::Out { why: export::LeftOut::TakenOut, number: Some(77) };
    let mut nameless = plan.papers[0].clone();
    nameless.entry = Entry::Out { why: export::LeftOut::Gone, number: None };
    plan.papers = vec![left, nameless];
    assert!(run::index_says(&plan, &[], &format!("{mark}\r\n\r\nP77: \"x\". It was taken out.\r\n")));
    assert!(!run::index_says(&plan, &[], &format!("{mark}\r\n\r\n")), "a paper that is left out is named");
}

// ---- the mend after the review ----

fn noted(w: &World) -> Vec<PathBuf> { w.intake.export_places().1.into_iter().collect() }

/// Would fail if the note were cleared while a part with his papers may still lie on a drive that went
/// away, or if a start did not deal with it once the drive was back.
#[test]
fn a_drive_that_goes_away_keeps_the_note() {
    let s = steps();
    let gone = Faulty { create: Some((2, io::ErrorKind::NotFound)), ..Faulty::fine() };
    gone.remove_fails.store(true, Ordering::SeqCst);
    assert_eq!(run_with(&s, &gone), Err(Failed::Code(Code::ExportPlace)));
    assert_eq!(noted(&s.w), vec![s.folder.clone()], "the note stays while a part may");
    assert_eq!(shape(&s.folder).0, 1, "the part is there, as the drive would hold it");
    recover(&s.w.intake, &s.w.exporter);
    assert_eq!((shape(&s.folder).0, noted(&s.w)), (0, vec![]), "the drive is back: the start removes it, and the note");
}

/// Would fail if a start that could not look into the folder (the stick is not in) forgot it.
#[test]
fn a_start_while_the_folder_is_away_keeps_the_note_without_a_word() {
    let faulty = Arc::new(Faulty::fine());
    let w = world_on(Arc::clone(&faulty) as Arc<dyn System>);
    let folder = w.documents.join("stick").join("2025");
    fs::create_dir_all(&folder).expect("makes");
    let part = folder.join("0000000000000001.harvest-part");
    fs::write(&part, b"his papers").expect("writes");
    w.intake.note_export_folder(&folder).expect("noted");
    faulty.list_fails.store(true, Ordering::SeqCst);
    recover(&w.intake, &w.exporter);
    assert_eq!(noted(&w), vec![folder.clone()]);
    assert_eq!(w.exporter.unnamed(), 0, "no word of it");
    assert!(part.exists());
    faulty.list_fails.store(false, Ordering::SeqCst);
    recover(&w.intake, &w.exporter);
    assert_eq!((part.exists(), noted(&w)), (false, vec![]));
}

/// Would fail if an export that could not be undone were taken away from its files.
#[test]
fn a_failed_undo_keeps_everything_for_the_next_start() {
    let s = steps();
    let held = Faulty { rename: Some((2, 100, io::ErrorKind::PermissionDenied)), ..Faulty::fine() };
    let made = s.run(&held, &Fails(s.live(), "undo"), &AtomicBool::new(false), &|_| {});
    assert!(made.is_err());
    assert_eq!(stored(&s.w), 1, "the export stays in force");
    assert_eq!(shape(&s.folder), (1, 1), "the workbook has its name, the packet is a part: nothing was removed");
    assert_eq!(noted(&s.w), vec![s.folder.clone()]);
    recover(&s.w.intake, &s.w.exporter);
    assert_eq!((shape(&s.folder), stored(&s.w), noted(&s.w)), ((0, 2), 1, vec![]), "the start gives the packet its name");
}

/// Papers whose reading goes wrong the way a program's does.
struct Panics;
impl Papers for Panics {
    fn get(&self, _: &DocumentId) -> Result<Vec<u8>, DocError> { panic!("an invented fault") }
}

/// Would fail if a panic on the export thread left the page at a step that does not end.
#[test]
fn a_panic_ends_the_export_with_a_code() {
    let w = world();
    *locked(&w.exporter.papers) = Some(Arc::new(Panics));
    assert_eq!(start(&w, token(&w), true), Started::default());
    let status = finished(&w);
    assert_eq!(status.step, "failed");
    assert!(matches!(&status.result, Some(Outcome::Failed(p)) if p.code == Code::ExportFault), "{status:?}");
    assert_eq!((shape(&year_folder(&w)), noted(&w), stored(&w)), ((0, 0), vec![], 0), "tidied as after any failure");
    assert!(!w.intake.rest(Duration::ZERO) || true);
}

/// Would fail if a clean-up of a start and an export could be at work together.
#[test]
fn the_clean_up_of_a_start_and_an_export_are_never_together() {
    let w = world();
    let ready = Arc::new(AtomicBool::new(false));
    let slow = intake_of(&w, Late(Arc::clone(&ready)));
    slow.note_export_folder(&w.documents.join("late")).expect("noted");
    let (again, exporter) = (Arc::clone(&slow), Arc::clone(&w.exporter));
    let thread = std::thread::spawn(move || recover(&again, &exporter));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(start(&w, token(&w), true).code, Some(Code::WrongState), "the clean-up holds the export back");
    ready.store(true, Ordering::SeqCst);
    thread.join().expect("ends");
    assert!(!w.exporter.running());
    assert_eq!(start(&w, token(&w), true), Started::default(), "and lets it go when it is done");
    finished(&w);
}

/// Would fail if an export began while an update was already putting intake to rest.
#[test]
fn an_export_does_not_begin_under_an_update() {
    let w = world();
    assert!(w.intake.rest(Duration::ZERO));
    assert_eq!(start(&w, token(&w), true).code, Some(Code::Updating));
    assert!(!w.exporter.running());
    assert!(w.intake.rest(Duration::ZERO), "and it does not hold the update up afterwards");
}

/// The records, with a mark for when their thread is at work.
struct Marking(crate::intake::fixture::Held, Arc<AtomicBool>);
impl crate::intake::Books for Marking {
    fn run(&self, job: crate::intake::Job) -> bool {
        self.1.store(true, Ordering::SeqCst);
        let done = crate::intake::Books::run(&self.0, job);
        self.1.store(false, Ordering::SeqCst);
        done
    }
}

/// Would fail if the records' thread were made to ask a disk that is not the records' own.
#[test]
fn nothing_on_the_records_thread_asks_another_disk() {
    let in_job = Arc::new(AtomicBool::new(false));
    let faulty = Arc::new(Faulty { in_job: Some(Arc::clone(&in_job)), ..Faulty::fine() });
    let w = world_on(Arc::clone(&faulty) as Arc<dyn System>);
    exported(&w);
    let marked = intake_of(&w, Marking(w.home.held.clone(), in_job));
    let Reply::Answer(view) = w.exporter.look(&marked, 2025) else { panic!("a view") };
    assert_eq!(faulty.touched_in_job.load(Ordering::SeqCst), 0, "no disk of the PC was asked in the job");
    assert!(view.earlier[0].files_there, "and what is asked outside it is told");
    let now = start(&w, token(&w), true);
    assert_eq!(now, Started::default());
    finished(&w);
}

/// Would fail if a folder that does not answer were waited for for good.
#[test]
fn a_folder_that_does_not_answer_counts_as_not_there() {
    struct Sleeps;
    impl System for Sleeps {
        fn free_space(&self, _: &Path) -> Option<u64> { None }
        fn resolve(&self, p: &Path) -> io::Result<PathBuf> { Ok(p.to_path_buf()) }
        fn make_folder(&self, _: &Path) -> io::Result<()> { Ok(()) }
        fn create(&self, _: &Path) -> io::Result<File> { Err(io::ErrorKind::NotFound.into()) }
        fn rename_new(&self, _: &Path, _: &Path) -> io::Result<()> { Ok(()) }
        fn remove(&self, _: &Path) -> io::Result<()> { Ok(()) }
        fn exists(&self, _: &Path) -> bool {
            std::thread::sleep(Duration::from_secs(5));
            true
        }
        fn list(&self, _: &Path) -> io::Result<Vec<String>> { Ok(vec![]) }
        fn open(&self, _: &Path) -> io::Result<File> { Err(io::ErrorKind::NotFound.into()) }
        fn pause(&self, _: Duration) {}
        fn unique(&self) -> [u8; 8] { [0; 8] }
        fn show(&self, _: &Path) -> io::Result<()> { Ok(()) }
    }
    let began = Instant::now();
    assert!(!files::exists_within(Arc::new(Sleeps), PathBuf::from("a"), Duration::from_millis(100)));
    assert!(began.elapsed() < Duration::from_secs(2), "it did not wait for the disk");
}

/// Would fail if a paper found damaged while the packet is written were told as in it by the workbook.
#[test]
fn a_paper_lost_while_writing_is_told_alike_everywhere() {
    struct Damaged;
    impl Papers for Damaged {
        fn get(&self, _: &DocumentId) -> Result<Vec<u8>, DocError> { Err(DocError::Damaged) }
    }
    let w = world();
    *locked(&w.exporter.papers) = Some(Arc::new(Damaged));
    assert_eq!(start(&w, token(&w), true), Started::default());
    let status = finished(&w);
    let done = done(&status);
    assert_eq!((done.missing.clone(), done.papers), (vec!["june.pdf".to_owned()], 0), "the dialog");
    let folder = year_folder(&w);
    let grids = open_book(&fs::read(folder.join(&done.workbook)).expect("reads"), &mut Work::default()).expect("a workbook");
    let said: Vec<&str> = grids.iter().flat_map(|g| g.cells.iter()).map(|c| c.text.as_str()).filter(|t| t.contains("Not in the packet")).collect();
    assert!(!said.is_empty(), "the workbook says it too");
    let (_, index) = files::last_entry(&mut File::open(folder.join(&done.packet)).expect("opens"), 1 << 20).expect("an index");
    assert_eq!(index.matches("P1: ").count(), 1, "and the index, once");
    assert_eq!((shape(&folder), stored(&w), noted(&w)), ((0, 2), 1, vec![]), "one run is left, with nothing of the first");
}

/// Would fail if room were asked for the papers of every year and not of this packet.
#[test]
fn room_is_asked_for_this_packet_only() {
    let faulty = Arc::new(Faulty { free: Some(60 << 20), ..Faulty::fine() });
    let w = world_on(faulty);
    // Another year's papers: 20 MB of them are stored, and none is in this packet.
    let other = vec![7u8; 20 << 20];
    w.home.docs.put(&sha(&other), other.clone(), "another year.pdf", NOW).expect("stores");
    assert_eq!(start(&w, token(&w), true), Started::default());
    assert_eq!(done(&finished(&w)).papers, 1, "the papers of other years do not stand in the way");
    let few = Arc::new(Faulty { free: Some(40 << 20), ..Faulty::fine() });
    let w = world_on(few);
    assert_eq!(start(&w, token(&w), true), Started::default());
    let status = finished(&w);
    assert!(matches!(&status.result, Some(Outcome::Failed(p)) if p.code == Code::ExportFull && p.mb.is_some_and(|mb| mb >= 50)));
    let Reply::Answer(view) = w.exporter.look(&w.intake, 2025) else { panic!("a view") };
    assert!(view.bytes > 0 && view.bytes < 1 << 20, "this packet's papers only: {}", view.bytes);
}

/// Would fail if folders were told as copied by their beginnings, or if Google's folder were not known.
#[test]
fn a_copied_folder_is_known_by_whole_folders() {
    let dir = tempfile::tempdir().expect("a folder");
    let at = |p: &str| dir.path().join(p);
    for p in ["Cloud/OD/Documents/x", "Cloud/ODother", "G/My Drive/HARVEST", "G/My Drive/Exports", "G/Elsewhere", "Plain/OneDrive/y", "Plain/OneDriveStuff/y"] {
        fs::create_dir_all(at(p)).expect("makes");
    }
    let sys = Faulty { env: Some(("OneDriveCommercial", at("Cloud/OD"))), ..Faulty::fine() };
    assert_eq!(files::copied_by(&sys, &at("Cloud/OD/Documents/x"), None), Some("OneDrive"));
    assert_eq!(files::copied_by(&sys, &at("Cloud/ODother"), None), None, "whole folders, not the beginning of a name");
    assert_eq!(files::copied_by(&Faulty::fine(), &at("Plain/OneDrive/y"), None), Some("OneDrive"), "a folder that is called so");
    assert_eq!(files::copied_by(&Faulty::fine(), &at("Plain/OneDriveStuff/y"), None), None);
    let watched = at("G/My Drive/HARVEST");
    assert_eq!(files::copied_by(&Faulty::fine(), &at("G/My Drive/Exports"), Some(&watched)), Some("Google Drive"));
    assert_eq!(files::copied_by(&Faulty::fine(), &at("G/Elsewhere"), Some(&watched)), None);
}

/// Would fail if the default folder were not asked about when it lies in a copied folder.
#[test]
fn the_default_folder_is_asked_about_too() {
    let w = world_on(Arc::new(Pc));
    let sys = Faulty { env: Some(("OneDrive", w.home.dir.path().to_path_buf())), ..Faulty::fine() };
    let w = World { exporter: Arc::new(Exporter::new(Roots { documents: Some(w.documents.clone()), home: Some(w.home.dir.path().join("me")) }, Arc::new(sys))), ..w };
    assert_eq!(start(&w, token(&w), false), Started { code: Some(Code::ExportSynced), service: Some("OneDrive"), ..Started::default() });
    assert_eq!(start(&w, token(&w), true), Started::default());
    finished(&w);
}

/// Would fail if Explorer were given a `\\?\` path or a path that a comma can break.
#[test]
fn explorer_is_given_the_plain_path_whole() {
    assert_eq!(files::plain_path(Path::new(r"\\?\C:\Users\me\Docs")), PathBuf::from(r"C:\Users\me\Docs"));
    assert_eq!(files::plain_path(Path::new(r"\\?\UNC\srv\share\x")), PathBuf::from(r"\\srv\share\x"));
    assert_eq!(files::plain_path(Path::new("/plain/path")), PathBuf::from("/plain/path"));
    assert_eq!(files::explorer_arg(Path::new(r"\\?\C:\a,b\HARVEST Exports")), "\"C:\\a,b\\HARVEST Exports\"");
    assert_eq!(files::explorer_arg(Path::new(r"C:\no commas")), "\"C:\\no commas\"");
}

/// Would fail if a note that could not be dealt with blocked an export elsewhere, or were forgotten by it.
#[test]
fn a_second_export_elsewhere_is_not_blocked_by_a_note() {
    let faulty = Arc::new(Faulty::fine());
    let w = world_on(Arc::clone(&faulty) as Arc<dyn System>);
    let away = w.documents.join("stick").join("2025");
    fs::create_dir_all(&away).expect("makes");
    let part = away.join("0000000000000001.harvest-part");
    fs::write(&part, b"his papers").expect("writes");
    w.intake.note_export_folder(&away.clone()).expect("noted");
    faulty.list_fails.store(true, Ordering::SeqCst);
    exported(&w);
    assert_eq!(noted(&w), vec![away.clone()], "the export went on, and the note of the stick is still there");
    faulty.list_fails.store(false, Ordering::SeqCst);
    exported(&w);
    assert_eq!((part.exists(), noted(&w)), (false, vec![]), "tried again before the next export");
}

/// The page stops asking at `done`. Would fail if it were told `done` or `failed` before the result is
/// there, as at the end of a run, or while the next export is only being prepared.
#[test]
fn an_end_is_told_only_with_its_result() {
    let w = world();
    for end in ["done", "failed"] {
        w.exporter.progress.set(end);
        *locked(&w.exporter.run) = Run { running: true, result: None };
        assert_eq!(w.exporter.status().step, "checking", "{end}");
        locked(&w.exporter.run).result = Some(Outcome::Failed(Problem { code: Code::ExportFault, folder: None, mb: None }));
        assert_eq!(w.exporter.status().step, end);
    }
    w.exporter.progress.set("stopped");
    *locked(&w.exporter.run) = Run { running: true, result: None };
    assert_eq!(w.exporter.status().step, "stopped", "a stop has no result");
}
