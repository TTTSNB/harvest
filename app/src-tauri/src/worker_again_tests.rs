//! W3-help task H3 in the app: what the next start does with a note (section 4.3), what comes along and
//! what stays (4.1), and that every command waits behind the exchange. The steps with the files, stopped
//! at each, are in `crates/core/src/vault/again_tests.rs`. Every name and amount is invented.
use super::*;
use crate::intake::settings::{self, Folder, LastGood, Outcome, Said, Seen, SeenFile, Settings};
use harvest_core::{
    docs::Small,
    journal::DataKey,
    model::{self, lit::Time, vocab, CategoryKind, Context, Decision, ExportKept, File as Doc, Random, Refused},
    sweep::Stamp,
    vault::{StoreError, Wanted},
};
use again::probe;
use sha2::Digest;
use std::{cell::RefCell, collections::BTreeMap, fs, path::PathBuf, rc::Rc, sync::Mutex};

const BUILD: Build = Build { version: "0.0.0", system: System::Windows };
const NOW: Time = Time(1_900_000_000);

#[derive(Clone, Default)]
struct Keys(Arc<Mutex<Option<[u8; 32]>>>);
impl SecretStore for Keys {
    fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(self.0.lock().unwrap().map(DataKey::from_bytes)) }
    fn save(&self, _: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        *self.0.lock().unwrap() = Some(*key.expose());
        Ok(())
    }
}

/// What the records told of themselves when they opened.
type Told = Option<(Arc<Docs>, StoreId)>;

/// A computer: the records folder, with the inbox and the folder of the other program beside it.
struct Pc { dir: tempfile::TempDir, keys: Keys, words: String }

/// A start of the app, as a new program: its worker state, and what the records told of themselves.
struct Run { session: Session, docs: Arc<Docs>, id: StoreId, state: AppState }

impl Pc {
    fn new() -> Pc {
        let mut pc = Pc { dir: tempfile::tempdir().unwrap(), keys: Keys::default(), words: String::new() };
        for folder in ["inbox", "drive", "stick"] { fs::create_dir(pc.dir.path().join(folder)).unwrap(); }
        let mut s = pc.session();
        let Answer::Setup(setup) = s.setup_begin() else { panic!("set-up starts") };
        pc.words = setup.words.join(" ");
        s.setup_finish(&pc.words, false);
        pc
    }
    fn folder(&self) -> PathBuf { self.dir.path().join("records") }
    fn session(&self) -> Session {
        let mut s = Session::new(self.folder(), Box::new(self.keys.clone()), BUILD);
        s.now = || 1_900_000_000;
        s
    }
    fn start(&self) -> Run {
        let mut session = self.session();
        let told: Rc<RefCell<Told>> = Rc::default();
        let into = Rc::clone(&told);
        session.on_open(Box::new(move |docs, id| *into.borrow_mut() = Some((docs, id))));
        let state = session.app_state();
        let (docs, id) = told.borrow_mut().take().unwrap_or_else(|| panic!("the records did not open: {state:?}"));
        Run { session, docs, id, state }
    }
}

impl Run {
    fn books(&mut self) -> &mut harvest_core::file::ledger::Books { self.session.model().expect("open") }
    fn session_leave_back(mut self, wanted: &Wanted) -> bool { let kept = self.kept(); self.session.leave_for_again(wanted, kept).is_ok() }
    /// Hands over to the next start, as the running app does.
    fn leave(mut self, wanted: &Wanted) -> bool {
        let kept = self.kept();
        self.session.leave_for_again(wanted, kept).is_ok()
    }
    /// The length and head of the records now, as a backup just made would have them.
    fn kept(&mut self) -> (i64, [u8; 32]) {
        let m = self.books();
        let length = m.records().len();
        (length, m.head_at(length).expect("a head"))
    }
    fn settings(&self) -> Settings { settings::load(&self.docs).unwrap() }
    fn seen(&self) -> Seen { settings::load_seen(&self.docs).unwrap() }
    /// The statements of the records, without the lines of the numbers' floor.
    fn text(&mut self) -> String { self.books().records().export().unwrap() }
    fn holds(&mut self, class: &str) -> bool {
        self.text().lines().any(|l| l.contains("22-rdf-syntax-ns#type>") && l.contains(&format!("<{}{class}>", vocab::H)))
    }
}

fn cx(mint: &mut Random) -> Context<'_> { Context { now: NOW, mint } }
/// The bytes of paper `n` and their hash: the store keeps a file only under the hash of its bytes.
fn paper(n: u8) -> Vec<u8> { if n == 4 { b"a paper that came since".to_vec() } else { format!("an invented paper {n}").into_bytes() } }
fn sha_of(n: u8) -> [u8; 32] { sha2::Sha256::digest(paper(n)).into() }

/// Records with files (one stopped on), a number each for two of them, an export, and answers.
fn fill(run: &mut Run) {
    let docs = Arc::clone(&run.docs);
    let m = run.books();
    let mut mint = Random;
    for n in 1..=3u8 {
        docs.put(&sha_of(n), paper(n), "p.pdf", 0).unwrap();
        let name = format!("paper {n}.pdf");
        let built = model::store_change(m, &Doc { sha256: sha_of(n), name: &name, bytes: 20, media_type: "application/pdf", pages: Some(1) }, &mut cx(&mut mint)).unwrap().unwrap();
        m.commit(built).unwrap();
    }
    let ids: Vec<_> = [1u8, 2].iter().map(|n| model::ids::DocumentId::of(&sha_of(*n))).collect();
    let built = model::numbers_change(m, &ids, &mut cx(&mut mint)).unwrap().unwrap();
    m.commit(built).unwrap();
    let stopped = Doc { sha256: sha_of(3), name: "paper 3.pdf", bytes: 20, media_type: "application/pdf", pages: Some(1) };
    let built = model::refused_change(m, &stopped, Refused::Stopped, &mut cx(&mut mint)).unwrap().unwrap();
    m.commit(built).unwrap();
    let export = ExportKept {
        year: 2025, number: 1, workbook: [0x22; 32], packet: [0x33; 32], workbook_name: "Rental 2025.xlsx".into(),
        packet_name: "Rental 2025.zip".into(), only_sums: false, figures: vec![],
    };
    let (_, built) = model::category_change(m, "Fuel", CategoryKind::Expense, &mut cx(&mut mint)).unwrap();
    m.commit(built).unwrap();
    for decision in [Decision::Export(export), Decision::OwnTaxReturn(true), Decision::Certainty(99)] {
        let built = model::answer_change(m, &[model::Answer { decision, reason: None }], &mut cx(&mut mint)).unwrap();
        m.commit(built).unwrap();
    }
    // "Leave it out" of a file: one of the first two, which has no statement.
    let built = model::leave_out_change(m, &model::ids::DocumentId::of(&sha_of(2)), &mut cx(&mut mint)).unwrap();
    m.commit(built).unwrap();
    m.set_today(harvest_core::read::Date::of_unix(1_900_000_000)).unwrap();
}

fn left_out(run: &mut Run, n: u8) -> bool {
    let id = model::ids::DocumentId::of(&sha_of(n));
    run.books().documents().iter().any(|d| d.id == id && matches!(d.state, model::State::Out(_)))
}

/// What belongs to this PC and what he half typed.
fn fill_small(run: &Run, pc: &Pc) {
    let mut s = settings::load(&run.docs).unwrap();
    s.inbox = Some(pc.dir.path().join("inbox"));
    s.watched = Some(pc.dir.path().join("drive"));
    s.backup = Some(pc.dir.path().join("stick"));
    s.exports = Some(pc.dir.path().join("papers"));
    s.paused = true;
    s.empty_inbox = true;
    s.good = Some(LastGood { at: 5, length: 3, head: [7; 32] });
    s.next = "ab".into();
    settings::save(&run.docs, &s).unwrap();
    let mut seen = Seen::default();
    seen.folder_mut(Folder::Inbox).insert("a.pdf".into(), SeenFile::new(Stamp { size: 4, changed: 9 }, Outcome::Document(sha_of(1))));
    seen.folder_mut(Folder::Watched).insert("d/b.pdf".into(), SeenFile::new(Stamp { size: 5, changed: 8 }, Outcome::Document(sha_of(2))));
    seen.dropped.push("dropped.pdf".into());
    seen.was_dropped.push("was.pdf".into());
    seen.binned.insert("binned.pdf".into(), sha_of(3));
    seen.put_back.insert(sha_of(2));
    seen.said.insert("some file".into(), Said { account: Some("new".into()), word: None });
    settings::save_seen(&run.docs, &seen).unwrap();
    run.docs.keep(Small::Page, b"half-typed answers").unwrap();
}

fn paper_numbers(run: &mut Run) -> BTreeMap<[u8; 32], u32> {
    run.books().paper_numbers().unwrap().into_iter().map(|(id, n)| (id.sha256(), n)).collect()
}

#[test]
fn leaving_needs_open_records_and_writes_nothing_else() {
    let pc = Pc::new();
    let mut s = pc.session();
    assert!(s.leave_for_again(&Wanted::Begin, (0, [0; 32])).is_err(), "the records are not open");
    assert!(!pc.folder().join("start-over.txt").exists());
    let run = pc.start();
    assert!(run.leave(&Wanted::Begin));
    assert!(pc.folder().join("start-over.txt").exists(), "the note");
    // The records and the lock were let go: another program can take them at once.
    harvest_core::vault::Vault::acquire(&pc.folder()).expect("the lock is free");
}

/// One test walks the whole table of 4.1: each thing, starting over and going back.
#[test]
fn the_whole_table_of_4_1() {
    let pc = Pc::new();
    let mut run = pc.start();
    let first_id = run.id;
    fill(&mut run);
    fill_small(&run, &pc);
    fs::write(pc.dir.path().join("inbox").join("his paper.pdf"), b"in the inbox").unwrap();
    let (papers, before_text) = (paper_numbers(&mut run), run.text());
    assert!(run.holds("Category") && run.books().ledger().exported().contains(&2025));
    assert!(left_out(&mut run, 2), "he left a file out");
    let (length, head) = {
        let m = run.books();
        let length = m.records().len();
        (length, m.head_at(length).unwrap())
    };
    assert!(run.leave(&Wanted::Begin));

    // ---- starting over ----
    let mut run = pc.start();
    assert_eq!(run.state.screen, Screen::Open);
    assert_eq!(run.state.notices, vec![Code::StartedOver]);
    assert_eq!(run.id, first_id, "the same key, store id and recovery sheet");
    assert!(!pc.folder().join("start-over.txt").exists(), "the note goes last");
    // Answers, accounts, categories: gone. His files, numbers and how sure he must be: stay.
    for class in ["Category", "Account", "Transaction", "Rule"] {
        assert!(!run.holds(class), "{class} came along");
    }
    assert!(before_text.contains("Category"));
    assert!(run.books().answers().unwrap().own_tax_return.is_none());
    assert_eq!(run.books().answers().unwrap().certainty, 99, "as it is now");
    assert!(!left_out(&mut run, 2), "'left out' is gone: the file is read and counted again, or asked about");
    assert_eq!(paper_numbers(&mut run), papers, "the number of each paper stays");
    assert_eq!(run.books().documents().len(), 3, "stored files stay, and are read again");
    for n in 1..=3 { assert!(run.docs.get(&sha_of(n)).is_ok(), "file {n} is stored"); }
    assert_eq!(run.books().next_export(2025), Ok(2), "the number of a past export is never given again");
    assert!(run.books().ledger().exported().is_empty(), "no year exported: nothing asks first");
    let carried = model::Carried::of(run.books()).unwrap();
    assert!(carried.files.iter().find(|f| f.sha256 == sha_of(3)).unwrap().stopped, "a file that stopped the reader stays set aside");
    // What belongs to the PC stays; what he half typed does not.
    let s = run.settings();
    assert_eq!((s.inbox.is_some(), s.watched.is_some(), s.backup.is_some(), s.exports.is_some()), (true, true, true, true));
    assert!(s.paused && s.empty_inbox && s.good == Some(LastGood { at: 5, length: 3, head: [7; 32] }) && s.next == "ab");
    assert_eq!(s.earlier.len(), 1, "the records he left are on the list");
    assert_eq!((s.earlier[0].length, s.earlier[0].head, s.earlier[0].at), (length, head, 1_900_000_000));
    let seen = run.seen();
    assert!(seen.said.is_empty() && run.docs.kept(Small::Page).unwrap().is_none(), "drafts and what he said of files not read yet");
    assert_eq!((seen.folder(Folder::Inbox).len(), seen.folder(Folder::Watched).len()), (1, 1), "the list of files seen stays");
    assert_eq!((seen.dropped.len(), seen.was_dropped.len(), seen.binned.len(), seen.put_back.len()), (1, 1, 1, 1));
    assert_eq!(fs::read(pc.dir.path().join("inbox").join("his paper.pdf")).unwrap(), b"in the inbox", "files in the inbox are not touched");
    assert_eq!(run.state.notices.len(), 1);

    // ---- answers since, a file since, another way of being sure ----
    {
        let docs = Arc::clone(&run.docs);
        let m = run.books();
        let mut mint = Random;
        docs.put(&sha_of(4), paper(4), "p.pdf", 0).unwrap();
        let built = model::store_change(m, &Doc { sha256: sha_of(4), name: "paper 4.pdf", bytes: 20, media_type: "application/pdf", pages: Some(1) }, &mut cx(&mut mint)).unwrap().unwrap();
        m.commit(built).unwrap();
        let (_, built) = model::category_change(m, "Lodging", CategoryKind::Expense, &mut cx(&mut mint)).unwrap();
        m.commit(built).unwrap();
        let built = model::answer_change(m, &[model::Answer { decision: Decision::Certainty(95), reason: None }], &mut cx(&mut mint)).unwrap();
        m.commit(built).unwrap();
    }
    run.docs.keep(Small::Page, b"half-typed again").unwrap();
    let since = paper_numbers(&mut run);
    let (back_length, back_head) = {
        let m = run.books();
        let length = m.records().len();
        (length, m.head_at(length).unwrap())
    };

    // ---- going back ----
    // The one he asks for is the one on the list.
    let listed = run.settings().earlier[0].clone();
    assert!(run.leave(&Wanted::Back { length: listed.length, head: listed.head }));
    let mut run = pc.start();
    assert_eq!(run.state.notices, vec![Code::GoneBack]);
    assert!(run.holds("Category") && !run.text().contains("Lodging"), "the answers of then, not those since");
    assert!(run.books().answers().unwrap().own_tax_return == Some(true));
    assert!(left_out(&mut run, 2), "'left out' is as then");
    assert_eq!(run.books().answers().unwrap().certainty, 95, "how sure he must be is as it is now, not as then");
    assert_eq!(run.books().documents().len(), 4, "the files added since stay");
    assert!(run.docs.get(&sha_of(4)).is_ok());
    let now = paper_numbers(&mut run);
    assert!(papers.iter().all(|(k, v)| now.get(k) == Some(v)) && since.iter().all(|(k, v)| now.get(k) == Some(v)), "all numbers, also those given since");
    assert!(run.books().ledger().exported().contains(&2025), "the years exported are those of then");
    assert!(carried_stopped(&mut run), "a file that stopped the reader is as then");
    let s = run.settings();
    assert_eq!(s.earlier.len(), 1, "the set he goes back to leaves the list; the one he left joins it");
    assert_eq!((s.earlier[0].length, s.earlier[0].head), (back_length, back_head));
    assert!(run.seen().said.is_empty() && run.docs.kept(Small::Page).unwrap().is_none(), "drafts are gone going back too");
    assert!(s.inbox.is_some() && s.paused, "what belongs to the PC stays");
    // Every set he left is still a file on the disk.
    let aside = fs::read_dir(pc.folder()).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with("records.harvest set aside ")).count();
    assert!(aside >= 2, "set-aside files stay on the disk");
}

fn carried_stopped(run: &mut Run) -> bool {
    model::Carried::of(run.books()).unwrap().files.iter().find(|f| f.sha256 == sha_of(3)).is_some_and(|f| f.stopped)
}

#[test]
fn old_drafts_and_said_are_gone_killed_before_step_5_too() {
    let pc = Pc::new();
    let mut run = pc.start();
    fill_small(&run, &pc);
    let _ = run.books();
    assert!(run.leave(&Wanted::Begin));
    // The start is killed after the records were exchanged and before anything of the app's was done:
    // the note says "exchanged", the small files are as they were.
    {
        let vault = Vault::acquire(&pc.folder()).unwrap();
        let mut mint = Random;
        let done = vault.exchange(&pc.keys, &mut Context { now: NOW, mint: &mut mint }).unwrap();
        assert!(matches!(done, harvest_core::vault::Exchanged::Done { .. }));
    }
    let run = pc.start();
    assert!(run.seen().said.is_empty(), "he said it of files the new records do not know");
    assert!(run.docs.kept(Small::Page).unwrap().is_none());
    assert_eq!(run.settings().earlier.len(), 1);
    assert_eq!(run.state.notices, vec![Code::StartedOver], "the next start says it too");
    // And a start after that does nothing of it again.
    drop(run);
    let run = pc.start();
    assert_eq!((run.state.notices.len(), run.settings().earlier.len()), (0, 1));
}

#[test]
fn small_files_that_cannot_be_read_now_keep_the_note() {
    let pc = Pc::new();
    let run = pc.start();
    fill_small(&run, &pc);
    // A folder where the file of what he said goes: reading fails, and nothing says it is bad.
    let said = pc.folder().join("seen.sealed");
    fs::remove_file(&said).unwrap();
    fs::create_dir(&said).unwrap();
    assert!(run.leave(&Wanted::Begin));
    let run = pc.start();
    assert_eq!(run.state.screen, Screen::Open);
    assert!(pc.folder().join("start-over.txt").exists(), "the note stays until the small files are in order");
    assert!(run.settings().earlier.is_empty(), "nothing was written over what could not be read");
    fs::remove_dir(&said).unwrap();
    drop(run);
    let run = pc.start();
    assert!(!pc.folder().join("start-over.txt").exists());
    assert_eq!(run.settings().earlier.len(), 1);
}

#[test]
fn a_file_that_is_held_is_the_problem_screen_with_try_again() {
    let pc = Pc::new();
    let mut s = pc.session();
    let state = s.problem(&VaultError::Held);
    assert_eq!((state.screen, state.code), (Screen::Problem, Some(Code::AgainWaits)));
    // Try again runs the same start, since nothing is open.
    assert_eq!(s.retry().screen, Screen::Open);
}

#[test]
fn records_that_stayed_held_through_the_wait_of_the_start_are_the_problem_screen_with_try_again() {
    let pc = Pc::new();
    let mut s = pc.session();
    let state = s.problem(&VaultError::InUse);
    assert_eq!((state.screen, state.code), (Screen::Problem, Some(Code::RecordsHeld)));
    assert_eq!(serde_json::to_value(Code::RecordsHeld).unwrap(), "records_held");
    // Try again runs the same start, since nothing is open.
    assert_eq!(s.retry().screen, Screen::Open);
}

#[test]
fn every_command_waits() {
    let pc = Pc::new();
    let mut run = pc.start();
    fill(&mut run);
    assert!(run.holds("Category"));
    assert!(run.leave(&Wanted::Begin));
    let (folder, keys) = (pc.folder(), pc.keys.clone());
    let worker = Worker::spawn(move || {
        let mut s = Session::new(folder, Box::new(keys), BUILD);
        s.now = || 1_900_000_000;
        s
    });
    // The first job of a start; commands sent before it has run are queued behind it.
    worker.first(true);
    let answered = tauri::async_runtime::block_on(worker.ask(|s| {
        let notices = s.app_state().notices;
        let m = s.model().expect("the records are open when the first command is answered");
        (notices, m.records().export().unwrap().contains("Category"), m.documents().len())
    })).expect("the worker runs");
    assert_eq!(answered, (vec![Code::StartedOver], false, 3), "answered from the new set");
    assert!(!worker.putting_in_order(), "and the page is no longer told that the records are being put in order");
}

#[test]
fn nothing_is_done_without_a_note() {
    let pc = Pc::new();
    let mut run = pc.start();
    fill(&mut run);
    drop(run);
    let run = pc.start();
    assert_eq!(run.state.notices, Vec::<Code>::new());
    assert!(run.settings().earlier.is_empty());
    assert!(fs::read_dir(pc.folder()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().contains("set aside")));
}

#[test]
fn a_set_he_asked_for_that_is_gone_is_told_and_the_old_records_open() {
    let pc = Pc::new();
    let mut run = pc.start();
    fill(&mut run);
    assert!(run.leave(&Wanted::Back { length: 99, head: [1; 32] }));
    let mut run = pc.start();
    assert_eq!(run.state.notices, vec![Code::EarlierGone]);
    assert!(run.holds("Category"), "the old records, as they were");
    assert!(!pc.folder().join("start-over.txt").exists());
}

#[test]
fn the_probe_of_the_smoke_test_counts_ten_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let mut restarts = 0;
    probe(dir.path(), || restarts += 1);
    assert_eq!(restarts, 0, "without the file nothing happens");
    assert!(!dir.path().join("restart-probe.log").exists());
    fs::write(dir.path().join("restart-probe.txt"), "10").unwrap();
    let mut starts = 0;
    while dir.path().join("restart-probe.txt").exists() {
        starts += 1;
        let mut again = false;
        probe(dir.path(), || again = true);
        assert!(again || !dir.path().join("restart-probe.txt").exists());
        assert!(starts < 50);
    }
    assert_eq!(starts, 11, "ten restarts are eleven starts");
    assert_eq!(fs::read_to_string(dir.path().join("restart-probe.log")).unwrap().lines().count(), 11);
}

#[test]
fn an_exchange_that_was_given_up_says_so_and_the_old_records_open() {
    let pc = Pc::new();
    let mut run = pc.start();
    fill(&mut run);
    drop(run);
    // Three tries have gone by, each of them stopped.
    fs::write(pc.folder().join("start-over.txt"), "HARVEST start over\nwant begin\ntries 3\n").unwrap();
    let mut run = pc.start();
    assert_eq!(run.state.notices, vec![Code::AgainFailed]);
    assert!(run.holds("Category"), "as if nothing had been");
    assert!(!pc.folder().join("start-over.txt").exists());
}

#[test]
fn without_the_key_nothing_changes_and_the_words_are_asked_for() {
    let pc = Pc::new();
    let run = pc.start();
    assert!(run.leave(&Wanted::Begin));
    *pc.keys.0.lock().unwrap() = None;
    let state = pc.session().app_state();
    assert_eq!((state.screen, state.code), (Screen::NeedsCode, Some(Code::Missing)));
    assert!(!pc.folder().join("start-over.txt").exists(), "the note goes, and no set was set aside");
    assert!(fs::read_dir(pc.folder()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().contains("set aside")));
}

/// R4, sequence a: the exchange is carried on at a start without the key; the words open the records;
/// the small files are put in order then, and he reads what was done.
#[test]
fn the_small_files_are_put_in_order_when_the_words_open_the_records() {
    let pc = Pc::new();
    let run = pc.start();
    fill_small(&run, &pc);
    assert!(run.leave(&Wanted::Begin));
    // The exchange was made, and the program stopped before it could do anything of the app's.
    {
        let vault = Vault::acquire(&pc.folder()).unwrap();
        let mut mint = Random;
        vault.exchange(&pc.keys, &mut Context { now: NOW, mint: &mut mint }).unwrap();
    }
    *pc.keys.0.lock().unwrap() = None;
    let mut s = pc.session();
    let told: Rc<RefCell<Told>> = Rc::default();
    let into = Rc::clone(&told);
    s.on_open(Box::new(move |docs, id| *into.borrow_mut() = Some((docs, id))));
    assert_eq!(s.app_state().screen, Screen::NeedsCode);
    let Answer::State(state) = s.recover(&pc.words) else { panic!("the words open the records") };
    assert_eq!((state.screen, state.notices), (Screen::Open, vec![Code::StartedOver]));
    let docs = Arc::clone(&told.borrow().as_ref().expect("told").0);
    assert!(settings::load_seen(&docs).unwrap().said.is_empty() && docs.kept(Small::Page).unwrap().is_none());
    assert_eq!(settings::load(&docs).unwrap().earlier.len(), 1);
    assert!(!pc.folder().join("start-over.txt").exists());
}

/// Note 7: no key at the start; the words come; the old records open, and he is told it did not happen.
#[test]
fn without_the_key_he_is_told_after_the_words() {
    let pc = Pc::new();
    let run = pc.start();
    assert!(run.leave(&Wanted::Begin));
    *pc.keys.0.lock().unwrap() = None;
    let mut s = pc.session();
    assert_eq!(s.app_state().screen, Screen::NeedsCode);
    let Answer::State(state) = s.recover(&pc.words) else { panic!("the words open the records") };
    assert_eq!(state.notices, vec![Code::AgainFailed]);
}

/// R4, sequence b: the small files are put in order once; what he typed since is his.
#[test]
fn the_small_files_are_put_in_order_once() {
    let pc = Pc::new();
    let run = pc.start();
    let left = harvest_core::vault::Left { at: 1, length: 4, head: [9; 32] };
    assert!(intake::after_exchange(&run.docs, Wanted::Begin, Some(left)));
    run.docs.keep(Small::Page, b"a day of drafts").unwrap();
    let mut seen = run.seen();
    seen.said.insert("some file".into(), Said { account: Some("new".into()), word: None });
    settings::save_seen(&run.docs, &seen).unwrap();
    // The note stayed, and the next start does it again.
    assert!(intake::after_exchange(&run.docs, Wanted::Begin, Some(left)));
    assert!(run.docs.kept(Small::Page).unwrap().is_some() && !run.seen().said.is_empty());
    assert_eq!(run.settings().earlier.len(), 1);
}

/// K: a change that came in after the backup was copied is "not now".
#[test]
fn records_that_are_longer_than_the_backup_are_not_left() {
    let pc = Pc::new();
    let mut run = pc.start();
    fill_small(&run, &pc);
    let (length, head) = run.kept();
    let ok = run.session.leave_for_again(&Wanted::Back { length: 1, head: [0; 32] }, (length - 1, head));
    assert_eq!(ok, Err(VaultError::WrongState));
    assert!(!pc.folder().join("start-over.txt").exists(), "nothing was written");
    assert!(run.session.model().is_some(), "and the records are open still");
}

/// L: the page must not say "being put in order" for good after a panic.
#[test]
fn the_flag_of_the_start_is_lowered_also_after_a_panic() {
    let flag = std::sync::atomic::AtomicBool::new(true);
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| again::lowered_after(&flag, || panic!("a start that fails"))));
    assert!(caught.is_err());
    assert!(!flag.load(std::sync::atomic::Ordering::SeqCst));
}

/// N: records that are on the list and not on this PC: the line goes off the list.
#[test]
fn a_line_of_records_that_are_not_on_this_pc_goes_off_the_list() {
    let pc = Pc::new();
    let run = pc.start();
    let mut s = run.settings();
    s.earlier.push(LastGood { at: 5, length: 99, head: [1; 32] });
    s.earlier.push(LastGood { at: 6, length: 7, head: [2; 32] });
    settings::save(&run.docs, &s).unwrap();
    assert!(run.session_leave_back(&Wanted::Back { length: 99, head: [1; 32] }));
    let run = pc.start();
    assert_eq!(run.state.notices, vec![Code::EarlierGone]);
    assert_eq!(run.settings().earlier.iter().map(|e| e.length).collect::<Vec<_>>(), vec![7], "only the line that was asked for");
}

/// G: asking again on the words screen does not lose what the exchange said.
#[test]
fn what_the_exchange_said_is_kept_when_the_start_is_asked_again() {
    let pc = Pc::new();
    let run = pc.start();
    assert!(run.leave(&Wanted::Begin));
    *pc.keys.0.lock().unwrap() = None;
    let mut s = pc.session();
    assert_eq!(s.app_state().screen, Screen::NeedsCode);
    assert_eq!(s.retry().screen, Screen::NeedsCode, "the note is gone; the start runs again");
    let Answer::State(state) = s.recover(&pc.words) else { panic!("the words open the records") };
    assert_eq!(state.notices, vec![Code::AgainFailed]);
}

/// E: no room is no room, not a held file.
#[test]
fn no_room_at_the_end_has_its_own_word() {
    let pc = Pc::new();
    let mut s = pc.session();
    let state = s.problem(&VaultError::Full);
    assert_eq!((state.screen, state.code), (Screen::Problem, Some(Code::AgainRoom)));
}

/// F: records he kept here are opened as they are, and what the exchange left is put in order.
#[test]
fn a_restore_that_kept_the_records_here_still_puts_the_small_files_in_order() {
    for kept_live in [true, false] {
        let pc = Pc::new();
        let run = pc.start();
        run.docs.keep(Small::Page, b"half-typed").unwrap();
        drop(run);
        let vault = Vault::acquire(&pc.folder()).unwrap();
        let Ok(harvest_core::vault::Start::Open(opened)) = vault.start(&pc.keys) else { panic!("opens") };
        let docs = Arc::clone(&opened.docs);
        let restored = harvest_core::vault::Restored { opened, missing: 0, kept_live, fault: false, unread: 0, used: None, passed_over: Vec::new(), leapt: None };
        let mut s = Session::new(pc.folder(), Box::new(pc.keys.clone()), BUILD);
        s.owed = Some((Wanted::Begin, None));
        let _ = s.restored(restored);
        assert_eq!(docs.kept(Small::Page).unwrap().is_none(), kept_live, "kept_live {kept_live}");
    }
}

/// C: the list is read before anything is wiped, and "done already" means these very records, left at this time.
#[test]
fn nothing_is_wiped_while_the_list_cannot_be_read_and_a_new_leaving_of_the_same_records_is_one() {
    let pc = Pc::new();
    let run = pc.start();
    let left = harvest_core::vault::Left { at: 1, length: 4, head: [9; 32] };
    // Settings held: nothing of his is wiped, and the note stays.
    run.docs.keep(Small::Page, b"half-typed").unwrap();
    let file = pc.folder().join("settings.sealed");
    let kept = fs::read(&file).ok();
    let _ = fs::remove_file(&file);
    fs::create_dir(&file).unwrap();
    assert!(!intake::after_exchange(&run.docs, Wanted::Begin, Some(left)));
    assert!(run.docs.kept(Small::Page).unwrap().is_some(), "the draft is still there");
    fs::remove_dir(&file).unwrap();
    if let Some(kept) = kept { fs::write(&file, kept).unwrap(); }
    // Done once; the same records left again at another time are another leaving, with the page wiped again.
    assert!(intake::after_exchange(&run.docs, Wanted::Begin, Some(left)));
    run.docs.keep(Small::Page, b"typed since").unwrap();
    assert!(intake::after_exchange(&run.docs, Wanted::Begin, Some(left)));
    assert!(run.docs.kept(Small::Page).unwrap().is_some(), "the same leaving: done already");
    let later = harvest_core::vault::Left { at: 2, ..left };
    assert!(intake::after_exchange(&run.docs, Wanted::Begin, Some(later)));
    assert!(run.docs.kept(Small::Page).unwrap().is_none(), "another leaving of the same records");
    assert_eq!(run.settings().earlier.len(), 1);
    assert_eq!(run.settings().earlier[0].at, 2, "the line has the time of the last leaving");
    assert!(intake::after_exchange(&run.docs, Wanted::Begin, Some(later)));
}
