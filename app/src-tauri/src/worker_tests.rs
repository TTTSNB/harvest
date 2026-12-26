//! A2 to A5. Every worker function, without a window, with a secret store in memory.
use super::*;
use harvest_core::journal::DataKey;
use harvest_core::recovery::RecoveryCode;
use harvest_core::slot::StoreId;
use harvest_core::vault::StoreError;
use serde_json::{json, Value};
use std::{cell::RefCell, collections::HashMap, fs, path::Path, rc::Rc, sync::{Arc, Mutex}};

const BUILD: Build = Build { version: "0.0.0", system: System::Windows };
/// The words of the known answer in the specification.
const VECTOR: &str = "abandon amount liar amount expire adjust cage coach";

#[derive(Default)]
struct Held { keys: HashMap<String, [u8; 32]>, load: Option<StoreError>, save: Option<StoreError> }
#[derive(Clone, Default)]
struct Memory(Rc<RefCell<Held>>);
impl SecretStore for Memory {
    fn load(&self, id: &StoreId) -> Result<Option<DataKey>, StoreError> {
        let held = self.0.borrow();
        match held.load {
            Some(e) => Err(e),
            None => Ok(held.keys.get(&id.hex()).map(|k| DataKey::from_bytes(*k))),
        }
    }
    fn save(&self, id: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        let mut held = self.0.borrow_mut();
        if let Some(e) = held.save { return Err(e); }
        held.keys.insert(id.hex(), *key.expose());
        Ok(())
    }
}

fn session(dir: &Path, store: &Memory) -> Session { Session::new(dir.to_path_buf(), Box::new(store.clone()), BUILD) }
fn value(a: impl Serialize) -> Value { serde_json::to_value(a).expect("serialises") }
fn words(a: &Value) -> String {
    a["words"].as_array().map(|w| w.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")).unwrap_or_default()
}
/// Sets up new records and returns the words and what `setup_finish` answered.
fn set_up(s: &mut Session) -> (String, Value) {
    let typed = words(&value(s.setup_begin()));
    let done = value(s.setup_finish(&typed, false));
    (typed, done)
}
fn screen(a: &Value) -> (&str, &str) { (a["screen"].as_str().unwrap_or("-"), a["code"].as_str().unwrap_or("-")) }

fn contract(name: &str, made: Value) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract").join(name);
    let text = serde_json::to_string_pretty(&made).expect("serialises") + "\n";
    if std::env::var_os("HARVEST_WRITE_CONTRACT").is_some_and(|v| v == "1") {
        fs::write(&path, &text).expect("writes the contract");
    }
    assert_eq!(fs::read_to_string(&path).unwrap_or_default(), text, "{name} differs from what the real types serialise");
}

#[test]
fn a2_the_contract_files_are_what_the_real_types_serialise() {
    let sheet = || Some(StoreId::from_bytes([0x11; 16]).sheet());
    let state = |screen, code, sheet, notices| AppState::new(BUILD, screen, code, sheet, notices);
    let states = [
        state(Screen::FirstRun, None, None, vec![]),
        state(Screen::NeedsCode, Some(Code::Missing), sheet(), vec![]),
        state(Screen::NeedsCode, Some(Code::Mismatch), sheet(), vec![]),
        state(Screen::NeedsCode, Some(Code::Unavailable), sheet(), vec![]),
        state(Screen::Open, None, None, vec![]),
        state(Screen::Open, None, None, vec![Code::SheetDamaged, Code::KeyNotSaved]),
        state(Screen::Problem, Some(Code::Busy), None, vec![]),
        state(Screen::Problem, Some(Code::Newer), None, vec![]),
        state(Screen::Problem, Some(Code::Damaged), None, vec![]),
        state(Screen::Problem, Some(Code::NoKeyPossible), None, vec![]),
        state(Screen::Problem, Some(Code::Io), None, vec![]),
        state(Screen::Problem, Some(Code::RecordsGone), None, vec![]),
        state(Screen::Problem, Some(Code::RecordsHeld), None, vec![]),
        state(Screen::Open, None, None, vec![Code::RestoredLive]),
        state(Screen::Open, None, None, vec![Code::RestoredMissing, Code::RecordsFault, Code::RestoredUnread]),
        AppState::new(Build { system: System::Macos, ..BUILD }, Screen::FirstRun, None, None, vec![]),
    ];
    contract("states.json", value(states));

    let entropy: [u8; 10] = std::array::from_fn(|i| i as u8);
    let setup = Setup { words: RecoveryCode::from_entropy(entropy).words(), sheet: StoreId::from_bytes([0x11; 16]).sheet(), ask: 3 };
    assert_eq!(setup.words.join(" "), VECTOR);
    assert_eq!(setup.sheet, "1111-1111");
    contract("setup.json", value(setup));

    let refused = |code, at| Refusal { code, at };
    contract("errors.json", value([
        refused(Code::SheetWrong, None),
        refused(Code::CodeCount, None),
        refused(Code::CodeWord, Some(3)),
        refused(Code::CodeChecksum, None),
        refused(Code::WrongCode, None),
        refused(Code::StoreUnavailable, None),
        refused(Code::WrongState, None),
    ]));
}

#[test]
fn a3_no_answer_holds_a_path_a_folder_name_or_an_error_text() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("folderq7");
    let store = Memory::default();
    let mut seen: Vec<(&str, Value)> = Vec::new();
    let mut s = session(&dir, &store);
    seen.push(("first_run", value(s.app_state())));
    assert_eq!(screen(&seen[0].1), ("first_run", "-"));
    let typed = words(&value(s.setup_begin()));
    seen.push(("sheet_wrong", value(s.setup_finish(VECTOR, false))));
    seen.push(("code_count", value(s.setup_finish("one two", false))));
    seen.push(("code_word", value(s.setup_finish("abandon amount zzzz amount expire adjust cage coach", false))));
    seen.push(("code_checksum", value(s.setup_finish("abandon amount liar amount expire adjust cage zoo", false))));
    seen.push(("wrong_state", value(s.recover(&typed))));
    store.0.borrow_mut().save = Some(StoreError::Unavailable);
    seen.push(("store_unavailable", value(s.setup_finish(&typed, false))));
    store.0.borrow_mut().save = None;
    // A directory where the new file goes: it cannot be swept or built.
    fs::create_dir(dir.join("records.harvest.new")).unwrap();
    seen.push(("io", value(s.setup_finish(&typed, false))));
    fs::remove_dir(dir.join("records.harvest.new")).unwrap();
    s.retry();
    seen.push(("open", value(s.setup_finish(&typed, false))));
    seen.push(("busy", value(session(&dir, &store).app_state())));
    drop(s);

    let start = |name: &'static str, seen: &mut Vec<(&str, Value)>| seen.push((name, value(session(&dir, &store).app_state())));
    store.0.borrow_mut().load = Some(StoreError::Unavailable);
    start("unavailable", &mut seen);
    store.0.borrow_mut().load = Some(StoreError::Malformed);
    start("mismatch", &mut seen);
    store.0.borrow_mut().load = None;
    store.0.borrow_mut().keys.clear();
    start("missing", &mut seen);
    {
        let mut s = session(&dir, &store);
        s.app_state();
        seen.push(("wrong_code", value(s.recover(VECTOR))));
        seen.push(("code_count", value(s.recover("one"))));
        store.0.borrow_mut().save = Some(StoreError::Unavailable);
        seen.push(("key_not_saved", value(s.recover(&typed))));
        store.0.borrow_mut().save = None;
    }
    let db = dir.join("records.harvest");
    let sql = |text: &str| rusqlite::Connection::open(&db).unwrap().execute_batch(text).unwrap();
    sql("DROP TABLE keyslot");
    start("no_key_possible", &mut seen);
    // A newer version says so twice: the number and the first byte of the key row.
    sql("CREATE TABLE keyslot(body BLOB NOT NULL, nonce BLOB NOT NULL, proof BLOB NOT NULL); INSERT INTO keyslot VALUES(x'09', x'00', x'00'); PRAGMA user_version=9");
    start("newer", &mut seen);
    fs::write(&db, b"not a database, and long enough to be read as one header of sixteen bytes").unwrap();
    start("damaged", &mut seen);

    let debug = [
        "VaultError", "StoreError", "Busy", "Newer(", "Damaged", "NoKeyPossible", "SheetWrong", "Code(",
        "Count(", "Word(", "Checksum", "WrongCode", "Store(", "Unavailable", "Malformed", "WrongState", "Io",
    ];
    for (name, answer) in &seen {
        let text = answer.to_string();
        let shown = answer["code"].as_str().or_else(|| answer["notices"][0].as_str()).or_else(|| answer["screen"].as_str());
        let expected = if *name == "key_not_saved" { "key_not_saved" } else { name };
        assert_eq!(shown, Some(expected), "the error was made to happen: {text}");
        assert!(!text.contains('/') && !text.contains('\\') && !text.contains("folderq7"), "{name}: {text}");
        for d in debug {
            assert!(!text.contains(d), "{name} holds {d}: {text}");
        }
    }
    assert_eq!(seen.len(), 19);
}

#[test]
fn a4_one_code_until_finish_and_steps_only_where_they_fit() {
    let dir = tempfile::tempdir().unwrap();
    let store = Memory::default();
    let mut s = session(dir.path(), &store);
    assert_eq!(screen(&value(s.app_state())), ("first_run", "-"));
    assert_eq!(value(s.recover(VECTOR)), json!({"code": "wrong_state"}));
    let first = value(s.setup_begin());
    assert_eq!(value(s.setup_begin()), first);
    assert_eq!(words(&first).split(' ').count(), 8);
    assert!((1..=4).contains(&first["ask"].as_u64().unwrap_or(0)));
    let done = value(s.setup_finish(&words(&first), false));
    assert_eq!(screen(&done), ("open", "-"));
    assert_eq!(done["notices"], json!([]));
    assert_eq!(value(s.app_state()), done);
    assert_eq!(value(s.setup_begin()), json!({"code": "wrong_state"}));
    assert_eq!(value(s.setup_finish(&words(&first), false)), json!({"code": "wrong_state"}));
    assert_eq!(value(s.recover(&words(&first))), json!({"code": "wrong_state"}));
    assert_eq!(value(s.retry()), done, "open records are left as they are");
}

#[test]
fn a4_a_printed_sheet_is_confirmed_by_the_asked_pair() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session(dir.path(), &Memory::default());
    s.app_state();
    let shown = value(s.setup_begin());
    let ask = shown["ask"].as_u64().unwrap_or(1) as usize;
    let all = words(&shown);
    let pair = all.split(' ').skip((ask - 1) * 2).take(2).collect::<Vec<_>>().join(" ");
    assert_eq!(value(s.setup_finish(&all, true)), json!({"code": "sheet_wrong"}));
    assert_eq!(screen(&value(s.setup_finish(&pair, true))), ("open", "-"));
}

#[test]
fn a5_retry_keeps_the_words_after_a_failed_finish() {
    let dir = tempfile::tempdir().unwrap();
    let store = Memory::default();
    let mut s = session(dir.path(), &store);
    s.app_state();
    let first = value(s.setup_begin());
    store.0.borrow_mut().save = Some(StoreError::Unavailable);
    assert_eq!(value(s.setup_finish(&words(&first), false)), json!({"code": "store_unavailable"}));
    assert_eq!(screen(&value(s.retry())), ("first_run", "-"));
    assert_eq!(value(s.setup_begin()), first);
    store.0.borrow_mut().save = None;

    fs::create_dir(dir.path().join("records.harvest.new")).unwrap();
    assert_eq!(screen(&value(s.setup_finish(&words(&first), false))), ("problem", "io"));
    fs::remove_dir(dir.path().join("records.harvest.new")).unwrap();
    assert_eq!(screen(&value(s.retry())), ("first_run", "-"));
    assert_eq!(value(s.setup_begin()), first);
    assert_eq!(screen(&value(s.setup_finish(&words(&first), false))), ("open", "-"));
}

#[test]
fn a5_retry_opens_after_a_freed_lock_or_a_restored_secret_store() {
    let dir = tempfile::tempdir().unwrap();
    let store = Memory::default();
    let mut first = session(dir.path(), &store);
    first.app_state();
    set_up(&mut first);
    let mut second = session(dir.path(), &store);
    assert_eq!(screen(&value(second.app_state())), ("problem", "busy"));
    drop(first);
    assert_eq!(screen(&value(second.app_state())), ("problem", "busy"), "only retry looks again");
    assert_eq!(screen(&value(second.retry())), ("open", "-"));
    drop(second);

    store.0.borrow_mut().load = Some(StoreError::Unavailable);
    let mut third = session(dir.path(), &store);
    let asked = value(third.app_state());
    assert_eq!(screen(&asked), ("needs_code", "unavailable"));
    assert_eq!(asked["sheet"].as_str().map(str::len), Some(9));
    assert_eq!(value(third.setup_begin()), json!({"code": "wrong_state"}));
    store.0.borrow_mut().load = None;
    assert_eq!(screen(&value(third.retry())), ("open", "-"));
}

#[test]
fn a5_the_code_alone_opens_records_whose_key_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let store = Memory::default();
    let mut s = session(dir.path(), &store);
    s.app_state();
    let (typed, _) = set_up(&mut s);
    drop(s);
    store.0.borrow_mut().keys.clear();
    let mut s = session(dir.path(), &store);
    assert_eq!(screen(&value(s.app_state())), ("needs_code", "missing"));
    let back = value(s.recover(&typed));
    assert_eq!(screen(&back), ("open", "-"));
    assert_eq!(back["notices"], json!([]));
    assert_eq!(store.0.borrow().keys.len(), 1);
}

/// Records which thread each credential call came from.
struct Seen(Arc<Mutex<Vec<thread::ThreadId>>>);
impl SecretStore for Seen {
    fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> {
        self.0.lock().unwrap().push(thread::current().id());
        Err(StoreError::Unavailable)
    }
    fn save(&self, _: &StoreId, _: &DataKey) -> Result<(), StoreError> {
        self.0.lock().unwrap().push(thread::current().id());
        Err(StoreError::Unavailable)
    }
}

#[test]
fn every_credential_call_is_made_on_the_one_worker_thread() {
    let dir = tempfile::tempdir().unwrap();
    let store = Memory::default();
    let mut s = session(dir.path(), &store);
    s.app_state();
    let (typed, _) = set_up(&mut s);
    drop(s);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let (seen, path) = (calls.clone(), dir.path().to_path_buf());
    let worker = Worker::spawn(move || Session::new(path, Box::new(Seen(seen)), BUILD));
    for _ in 0..3 {
        let answer = async_runtime::block_on(worker.ask(Session::retry));
        assert_eq!(answer.map(|a| a.screen), Some(Screen::NeedsCode));
    }
    // Opening with the sheet saves the key again.
    let opened = async_runtime::block_on(worker.ask(move |s| value(s.recover(&typed))));
    assert_eq!(opened.as_ref().map(screen), Some(("open", "-")));
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 4);
    assert!(calls.iter().all(|t| *t == calls[0] && *t != thread::current().id()));
}

#[test]
fn background_work_is_held_until_release_and_opened_records_are_told_once() {
    use crate::intake::Books;
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("records");
    let worker = Worker::spawn(move || Session::new(path, Box::new(Memory::default()), BUILD));
    let (told, opened) = std::sync::mpsc::channel();
    worker.on_open(move |_, id| told.send(id.sheet()).expect("heard"));
    let (ran, run) = std::sync::mpsc::channel::<&str>();
    // No records yet: an answer's job is dropped unrun.
    let early = ran.clone();
    assert!(worker.run_now(Box::new(move |_| early.send("early").expect("heard"))));
    let sheet = async_runtime::block_on(worker.ask(|s| {
        let Answer::Setup(setup) = s.setup_begin() else { panic!("set-up starts") };
        let typed = setup.words.join(" ");
        assert!(matches!(s.setup_finish(&typed, false), Answer::State(_)));
        setup.sheet
    })).expect("runs");
    assert_eq!(opened.recv().expect("told"), sheet);
    let job = ran.clone();
    assert!(!worker.ready() && !worker.run(Box::new(move |_| job.send("held").expect("heard"))));
    assert_eq!(worker.background(|_| ()), Err(Held));
    let job = ran.clone();
    assert!(worker.run_now(Box::new(move |_| job.send("his").expect("heard"))));
    assert_eq!(run.recv(), Ok("his"));
    worker.release();
    let job = ran.clone();
    assert!(worker.ready() && worker.run(Box::new(move |_| job.send("intake").expect("heard"))));
    assert_eq!(run.recv(), Ok("intake"));
}

/// Would fail if `model` did not tell the ledger of a new day: the year would stay "not over".
#[test]
fn the_ledger_is_brought_to_the_day_of_each_job() {
    use harvest_core::{file::ledger::Open, read::Date};
    let dir = tempfile::tempdir().expect("a folder");
    let store = Memory::default();
    let mut s = session(dir.path(), &store);
    s.today = || Date { year: 2030, month: 3, day: 9 };
    set_up(&mut s);
    let over = |s: &mut Session| !s.model().expect("open").ledger().complete(2030).open.contains(&Open::NotOver);
    assert!(!over(&mut s));
    s.today = || Date { year: 2031, month: 1, day: 1 };
    assert!(over(&mut s));
}
