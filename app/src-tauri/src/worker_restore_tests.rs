//! Restore from the worker's side, with a secret store in memory, and C1 for its answers.
use super::*;
use harvest_core::{
    backup::Live,
    journal::{DataKey, SlotRow},
    file::ledger,
    model,
    slot::StoreId,
    vault::{SecretStore, StoreError, VaultError},
};
use sha2::Digest;
use std::{cell::RefCell, collections::HashMap, fs, path::PathBuf, rc::Rc};

const BUILD: Build = Build { version: "0.0.0", system: System::Windows };

#[derive(Clone, Default)]
struct Memory(Rc<RefCell<HashMap<String, [u8; 32]>>>);
impl SecretStore for Memory {
    fn load(&self, id: &StoreId) -> Result<Option<DataKey>, StoreError> {
        Ok(self.0.borrow().get(&id.hex()).map(|k| DataKey::from_bytes(*k)))
    }
    fn save(&self, id: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        self.0.borrow_mut().insert(id.hex(), *key.expose());
        Ok(())
    }
}

/// One PC: its records folder, and the id of the store once one is open.
struct Pc { session: Session, records: PathBuf, keys: Memory, id: Rc<RefCell<Option<StoreId>>>, docs: Rc<RefCell<Option<Arc<Docs>>>> }
fn pc(dir: &Path, name: &str, keys: Memory) -> Pc {
    let records = dir.join(name);
    let mut session = Session::new(records.clone(), Box::new(keys.clone()), BUILD);
    let (id, docs) = (Rc::new(RefCell::new(None)), Rc::new(RefCell::new(None)));
    let (told_id, told_docs) = (Rc::clone(&id), Rc::clone(&docs));
    session.on_open(Box::new(move |d, i| {
        *told_id.borrow_mut() = Some(i);
        *told_docs.borrow_mut() = Some(d);
    }));
    Pc { session, records, keys, id, docs }
}
fn set_up(pc: &mut Pc) -> String {
    let Answer::Setup(setup) = pc.session.setup_begin() else { panic!("set-up starts") };
    let typed = setup.words.join(" ");
    assert!(matches!(pc.session.setup_finish(&typed, false), Answer::State(_)));
    typed
}
/// One more stored file in the records.
fn add(pc: &mut Pc, n: u8) {
    let bytes = vec![n; 40];
    let sha256 = <[u8; 32]>::from(sha2::Sha256::digest(&bytes));
    let docs = pc.docs.borrow().clone().expect("open");
    docs.put(&sha256, bytes, "note.txt", i64::from(n)).expect("puts");
    let m = pc.session.model().expect("open");
    let file = model::File { sha256, name: "note.txt", bytes: 40, media_type: "text/plain", pages: None };
    let mut mint = model::Random;
    let built = model::store_change(m, &file, &mut model::Context { now: model::lit::Time(i64::from(n)), mint: &mut mint });
    m.commit(built.expect("builds").expect("new")).expect("commits");
}
struct Books<'a>(RefCell<&'a mut ledger::Books>);
impl Live for Books<'_> {
    fn head_at(&self, length: i64) -> Option<[u8; 32]> { self.0.borrow().head_at(length) }
    fn documents(&self) -> Vec<[u8; 32]> { self.0.borrow().queue().iter().map(|d| d.id.sha256()).collect() }
    fn mend_slot(&self, row: SlotRow) -> bool { self.0.borrow_mut().mend_slot(&row).is_ok() }
}
fn back_up(pc: &mut Pc, place: &Path, now: i64) {
    fs::create_dir_all(place).expect("makes");
    let (id, docs) = (pc.id.borrow().expect("open"), pc.docs.borrow().clone().expect("open"));
    let records = pc.records.join("records.harvest");
    let live = Books(RefCell::new(pc.session.model().expect("open")));
    Backup::at(place, &id).make(&records, &docs, &live, "", now, &|| true).expect("backs up");
}
fn code(answer: &RestoreAnswer) -> Code {
    match answer {
        RestoreAnswer::Refused(r) => r.code,
        RestoreAnswer::Choose { code, .. } | RestoreAnswer::File { code, .. } => *code,
        RestoreAnswer::State(s) => panic!("opened: {s:?}"),
        RestoreAnswer::Look { .. } => panic!("a look"),
    }
}
fn made(answer: RestoreAnswer) -> Vec<i64> {
    let RestoreAnswer::Look { made, sheet, .. } = answer else { panic!("{answer:?}") };
    assert_eq!(sheet.len(), 9);
    made
}

#[test]
fn a_new_pc_restores_from_the_folder_he_picks_with_his_words() {
    let dir = tempfile::tempdir().expect("a folder");
    let stick = dir.path().join("stick");
    let mut old = pc(dir.path(), "old", Memory::default());
    let typed = set_up(&mut old);
    add(&mut old, 1);
    back_up(&mut old, &stick, 1_900_000_000);
    add(&mut old, 2);
    back_up(&mut old, &stick, 1_900_000_100);
    let mut new = pc(dir.path(), "new", Memory::default());
    let steps = Steps::default();
    assert_eq!(code(&new.session.restore(1, &typed, &steps)), Code::WrongState, "nothing looked at");
    assert_eq!(code(&new.session.restore_look(&dir.path().join("nowhere"))), Code::BackupPlaceMissing);
    assert_eq!(code(&new.session.restore_look(&new.records)), Code::BackupNotFound);
    let found = made(new.session.restore_look(&stick));
    assert_eq!(found, [1_900_000_100, 1_900_000_000]);
    assert_eq!(code(&new.session.restore(5, &typed, &steps)), Code::WrongState, "no such file");
    assert_eq!(code(&new.session.restore(found[0], "abandon", &steps)), Code::CodeCount);
    assert_eq!(code(&new.session.restore(found[0], "abandon amount liar amount expire adjust cage coach", &steps)), Code::WrongCode);
    assert!(new.session.take_used().is_none(), "nothing was restored, so no file was used");
    let RestoreAnswer::State(state) = new.session.restore(found[0], &typed, &steps) else { panic!("restores") };
    assert_eq!((state.screen, state.notices.as_slice()), (Screen::Open, [].as_slice()));
    let report = state.restored.expect("says what it did");
    assert_eq!((report.used, report.missing, report.unread, report.passed_over.len()), (Some(found[0]), 0, 0, 0));
    assert_eq!(steps.read(), Step { done: 2, of: 2 });
    assert_eq!(report.places, None, "the places are looked at on the other side of the worker");
    let used = new.session.take_used().expect("the file the records came from is kept for the places");
    assert_eq!((used.made, used.path().parent().and_then(Path::parent)), (found[0], Some(stick.as_path())), "it lies in a folder of the sheet in the place he picked");
    assert!(new.session.take_used().is_none(), "once");
    assert_eq!(new.session.model().expect("open").queue().len(), 2);
    assert_eq!(new.session.app_state().screen, Screen::Open);
    assert_eq!(code(&new.session.restore_look(&stick)), Code::WrongState, "the records are open");
}

#[test]
fn an_earlier_backup_can_be_chosen_and_a_lost_document_is_counted() {
    let dir = tempfile::tempdir().expect("a folder");
    let stick = dir.path().join("stick");
    let mut old = pc(dir.path(), "old", Memory::default());
    let typed = set_up(&mut old);
    add(&mut old, 1);
    back_up(&mut old, &stick, 1_900_000_000);
    add(&mut old, 2);
    back_up(&mut old, &stick, 1_900_000_100);
    let mut new = pc(dir.path(), "new", Memory::default());
    let found = made(new.session.restore_look(&stick));
    // One sealed file of the backup is gone.
    let folder = fs::read_dir(&stick).expect("lists").next().expect("one").expect("entry").path().join("documents");
    let first = fs::read_dir(&folder).expect("lists").next().expect("one").expect("entry").path();
    fs::remove_dir_all(first).expect("removes");
    let RestoreAnswer::State(state) = new.session.restore(found[1], &typed, &Steps::default()) else { panic!("restores") };
    let report = state.restored.expect("a report");
    assert_eq!(report.used, Some(found[1]), "the earlier one");
    assert_eq!(report.missing + u32::try_from(new.session.model().expect("open").queue().len()).expect("few"), report.missing + 1);
}

/// Records here and a backup that have gone different ways, on a PC that has lost its keys.
fn parted(dir: &Path) -> (Pc, String, PathBuf) {
    let stick = dir.join("stick");
    let mut a = pc(dir, "a", Memory::default());
    let typed = set_up(&mut a);
    add(&mut a, 1);
    drop(a.session);
    fs::create_dir(dir.join("b")).expect("makes");
    fs::create_dir(dir.join("b/documents")).expect("makes");
    fs::copy(a.records.join("records.harvest"), dir.join("b/records.harvest")).expect("copies");
    let mut b = pc(dir, "b", a.keys.clone());
    assert_eq!(b.session.app_state().screen, Screen::Open);
    add(&mut b, 2);
    drop(b.session);
    let mut a = pc(dir, "a", a.keys);
    assert_eq!(a.session.app_state().screen, Screen::Open);
    add(&mut a, 3);
    add(&mut a, 4);
    back_up(&mut a, &stick, 1_900_000_000);
    // The keys of b are lost: neither the store nor the sheet's row.
    let db = rusqlite::Connection::open(dir.join("b/records.harvest")).expect("opens");
    db.execute("DELETE FROM keyslot", []).expect("deletes");
    drop(db);
    (pc(dir, "b", Memory::default()), typed, stick)
}

#[test]
fn when_both_have_gone_on_he_is_asked_and_the_page_sends_only_a_side() {
    for side in [Side::Backup, Side::Here] {
        let dir = tempfile::tempdir().expect("a folder");
        let (mut pc, typed, stick) = parted(dir.path());
        let steps = Steps::default();
        assert_eq!(pc.session.app_state().screen, Screen::Problem);
        assert_eq!(code(&pc.session.restore_side(side, &steps)), Code::WrongState, "no question is open");
        let found = made(pc.session.restore_look(&stick));
        let answer = pc.session.restore(found[0], &typed, &steps);
        let RestoreAnswer::Choose { code: asked, here, backup } = answer.clone() else { panic!("{answer:?}") };
        assert_eq!(asked, Code::Parted);
        let here = here.expect("both sides");
        assert!(here.rows < backup.rows && here.last.is_some() && backup.last.is_some(), "{answer:?}");
        assert_eq!((here.documents, backup.documents), (Some(2), Some(3)));
        assert_eq!((here.made, backup.made), (None, Some(found[0])), "only the backup has a day");
        assert_eq!(code(&pc.session.restore_again(false, &steps)), Code::WrongState, "not a file question");
        let RestoreAnswer::State(state) = pc.session.restore_side(side, &steps) else { panic!("restores") };
        assert_eq!(state.screen, Screen::Open);
        let rows = pc.session.model().expect("open").records().len();
        assert_eq!(rows, if side == Side::Backup { backup.rows } else { here.rows });
        assert_eq!(code(&pc.session.restore_side(side, &steps)), Code::WrongState);
    }
}

#[test]
fn each_of_the_three_answers_of_the_vault_has_its_own_code_and_can_be_answered() {
    let dir = tempfile::tempdir().expect("a folder");
    let (mut pc, typed, stick) = parted(dir.path());
    let steps = Steps::default();
    let history = History { rows: 7, head: [9; 32], last: Some(5), documents: Some(3), made: None };
    let from = Backup::find(&stick).expect("finds");
    let asked = |pc: &mut Pc, e: VaultError| pc.session.not_restored(e, Attempt { typed: Zeroizing::new(typed.clone()), from: from.clone(), newer: vec![], answer: None });
    let shown = Figures { rows: 7, documents: Some(3), last: Some(5), made: None };
    assert_eq!(asked(&mut pc, VaultError::LiveUnread { backup: history }), RestoreAnswer::Choose { code: Code::LiveUnread, here: None, backup: shown.clone() });
    assert_eq!(asked(&mut pc, VaultError::Parted { here: history, backup: history }), RestoreAnswer::Choose { code: Code::Parted, here: Some(shown.clone()), backup: shown });
    let file = from[0].clone();
    assert_eq!(asked(&mut pc, VaultError::FileUnread { file: file.clone() }), RestoreAnswer::File { code: Code::FileUnread, made: file.made });
    assert_eq!(code(&pc.session.restore_side(Side::Here, &steps)), Code::WrongState, "not a side question");
    // Without the only file there is nothing to restore from.
    assert_eq!(code(&pc.session.restore_again(true, &steps)), Code::BackupNotFound);
    asked(&mut pc, VaultError::FileUnread { file });
    assert!(matches!(pc.session.restore_again(false, &steps), RestoreAnswer::Choose { .. }), "tried again");
    for (error, want) in [
        (VaultError::Unread, Code::RecordsUnread), (VaultError::Io, Code::Io), (VaultError::Damaged, Code::Damaged),
        (VaultError::Newer(9), Code::Newer), (VaultError::NoBackup, Code::BackupNotFound), (VaultError::Stopped, Code::WrongState),
        (VaultError::Store(StoreError::Unavailable), Code::StoreUnavailable), (VaultError::WrongCode, Code::WrongCode),
    ] {
        assert_eq!(code(&asked(&mut pc, error)), want);
    }
}

#[test]
fn records_that_are_gone_and_records_that_can_no_longer_be_written_are_problems() {
    let dir = tempfile::tempdir().expect("a folder");
    let mut a = pc(dir.path(), "a", Memory::default());
    set_up(&mut a);
    add(&mut a, 1);
    a.session.broken();
    let state = a.session.app_state();
    assert_eq!((state.screen, state.code), (Screen::Problem, Some(Code::Io)));
    assert_eq!(a.session.retry().code, Some(Code::Io), "until a restart");
    drop(a.session);
    fs::remove_file(a.records.join("records.harvest")).expect("removes");
    let mut a = pc(dir.path(), "a", a.keys);
    let state = a.session.app_state();
    assert_eq!((state.screen, state.code), (Screen::Problem, Some(Code::RecordsGone)));
}

/// A PC with two files stored and backed up once each time, and a new one that has looked.
fn twice_backed_up(dir: &Path) -> (PathBuf, String) {
    let stick = dir.join("stick");
    let mut old = pc(dir, "old", Memory::default());
    let typed = set_up(&mut old);
    add(&mut old, 1);
    back_up(&mut old, &stick, 1_900_000_000);
    add(&mut old, 2);
    back_up(&mut old, &stick, 1_900_000_100);
    (stick, typed)
}

#[test]
fn a_newest_file_that_is_damaged_is_passed_over_and_named() {
    let dir = tempfile::tempdir().expect("a folder");
    let (stick, typed) = twice_backed_up(dir.path());
    let newest = Backup::find(&stick).expect("finds").remove(0);
    fs::write(newest.path(), b"not records").expect("damages");
    let mut new = pc(dir.path(), "new", Memory::default());
    let found = made(new.session.restore_look(&stick));
    let RestoreAnswer::State(state) = new.session.restore(found[0], &typed, &Steps::default()) else { panic!("restores") };
    let report = state.restored.expect("a report");
    assert_eq!(report.used, Some(found[1]));
    assert_eq!(report.passed_over, [PassedOver { made: found[0], why: Why::Damaged }]);
}

#[test]
fn documents_neither_side_has_are_said_on_the_screen() {
    let dir = tempfile::tempdir().expect("a folder");
    let (stick, typed) = twice_backed_up(dir.path());
    let sheet = fs::read_dir(&stick).expect("lists").next().expect("one").expect("entry").path();
    fs::remove_dir_all(sheet.join("documents")).expect("removes");
    let mut new = pc(dir.path(), "new", Memory::default());
    let found = made(new.session.restore_look(&stick));
    let RestoreAnswer::State(state) = new.session.restore(found[0], &typed, &Steps::default()) else { panic!("restores") };
    assert_eq!(state.notices, [Code::RestoredMissing]);
    assert_eq!(state.restored.expect("a report").missing, 2);
}

#[test]
fn when_only_the_keys_were_lost_the_records_here_are_kept_and_he_is_told() {
    let dir = tempfile::tempdir().expect("a folder");
    let stick = dir.path().join("stick");
    let mut a = pc(dir.path(), "a", Memory::default());
    let typed = set_up(&mut a);
    add(&mut a, 1);
    back_up(&mut a, &stick, 1_900_000_000);
    add(&mut a, 2);
    drop(a.session);
    let db = rusqlite::Connection::open(a.records.join("records.harvest")).expect("opens");
    db.execute("DELETE FROM keyslot", []).expect("deletes");
    drop(db);
    let mut a = pc(dir.path(), "a", Memory::default());
    let found = made(a.session.restore_look(&stick));
    let RestoreAnswer::State(state) = a.session.restore(found[0], &typed, &Steps::default()) else { panic!("restores") };
    assert_eq!(state.notices, [Code::RestoredLive]);
    assert_eq!(state.restored.expect("a report").used, None, "not from the backup");
    assert_eq!(a.session.model().expect("open").queue().len(), 2);
}

#[test]
fn words_that_are_not_a_code_say_what_is_wrong_with_them() {
    let dir = tempfile::tempdir().expect("a folder");
    let (stick, _) = twice_backed_up(dir.path());
    let mut new = pc(dir.path(), "new", Memory::default());
    let found = made(new.session.restore_look(&stick));
    let steps = Steps::default();
    let unknown = new.session.restore(found[0], "abandon abandon zzzz abandon abandon abandon abandon abandon", &steps);
    assert_eq!(unknown, RestoreAnswer::Refused(Refusal { code: Code::CodeWord, at: Some(3) }));
    // The two differ in the check word alone, so one of them at least is no code.
    let said = ["abandon", "ability"].map(|last| {
        let typed = format!("abandon abandon abandon abandon abandon abandon abandon {last}");
        code(&new.session.restore(found[0], &typed, &steps))
    });
    assert!(said.contains(&Code::CodeChecksum), "{said:?}");
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_listed_is_not_taken_for_one_without_backups() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("a folder");
    let closed = dir.path().join("closed");
    fs::create_dir(&closed).expect("makes");
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).expect("closes");
    let mut new = pc(dir.path(), "new", Memory::default());
    let answer = new.session.restore_look(&closed);
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).expect("opens");
    assert_eq!(code(&answer), Code::Io);
}

#[test]
fn records_that_could_not_be_read_leave_the_question_open_for_another_try() {
    let dir = tempfile::tempdir().expect("a folder");
    let (mut pc, typed, stick) = parted(dir.path());
    let steps = Steps::default();
    let from = Backup::find(&stick).expect("finds");
    let history = History { rows: 7, head: [9; 32], last: Some(5), documents: None, made: None };
    let shown = Shown { here: Some(history), backup: history };
    let attempt = Attempt { typed: Zeroizing::new(typed), from, newer: vec![], answer: Some((Side::Here, shown)) };
    assert_eq!(code(&pc.session.not_restored(VaultError::Unread, attempt)), Code::RecordsUnread);
    let RestoreAnswer::State(state) = pc.session.restore_side(Side::Here, &steps) else { panic!("asked again") };
    assert_eq!(state.screen, Screen::Open);
}

#[test]
fn a_vault_in_the_wrong_state_is_looked_at_afresh() {
    let dir = tempfile::tempdir().expect("a folder");
    let (mut pc, typed, stick) = parted(dir.path());
    let from = Backup::find(&stick).expect("finds");
    let attempt = Attempt { typed: Zeroizing::new(typed), from, newer: vec![], answer: None };
    assert_eq!(code(&pc.session.not_restored(VaultError::WrongState, attempt)), Code::WrongState);
    assert_eq!(pc.session.app_state().screen, Screen::Problem);
}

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

#[test]
fn c1_the_restore_answers_are_in_the_contract_file() {
    let figures = |rows, documents, made| Figures { rows, documents: Some(documents), last: Some(1_900_000_000), made };
    let backup = || figures(150, 12, Some(1_900_000_000));
    let refused = |code, at| RestoreAnswer::Refused(Refusal { code, at });
    let mut state = AppState::new(BUILD, Screen::Open, None, None, vec![Code::RestoredMissing]);
    state.restored = Some(Report {
        used: Some(1_900_000_000), missing: 2, unread: 0, leapt: Some(1_013),
        places: Some(Places { backup: Some("My Drive \u{203a} HARVEST backup".to_owned()), papers: Some("My Drive \u{203a} HARVEST papers".to_owned()) }),
        passed_over: vec![PassedOver { made: 1_900_000_100, why: Why::Damaged }, PassedOver { made: 1_900_000_200, why: Why::Newer }, PassedOver { made: 1_900_000_300, why: Why::Faulty }],
    });
    // Only the backup place came back, and none did.
    let placed = |places: Places| {
        let mut other = state.clone();
        other.restored.as_mut().expect("says what it did").places = Some(places);
        RestoreAnswer::State(other)
    };
    let backup_only = placed(Places { backup: Some("My Drive \u{203a} HARVEST backup".to_owned()), papers: None });
    let none = placed(Places::default());
    contract("restore.json", serde_json::json!({
        "look": RestoreAnswer::Look { sheet: "1111-1111".to_owned(), made: vec![1_900_000_100, 1_900_000_000], kept: vec![1_900_000_000] },
        "restored": RestoreAnswer::State(state.clone()),
        "restored_backup_only": backup_only,
        "restored_no_place": none,
        "choose": [
            RestoreAnswer::Choose { code: Code::Parted, here: Some(figures(120, 11, None)), backup: backup() },
            RestoreAnswer::Choose { code: Code::LiveUnread, here: None, backup: backup() },
            RestoreAnswer::File { code: Code::FileUnread, made: 1_900_000_100 },
        ],
        "refused": [
            refused(Code::BackupNotFound, None), refused(Code::BackupPlaceMissing, None), refused(Code::NothingChosen, None),
            refused(Code::CodeWord, Some(3)), refused(Code::WrongCode, None), refused(Code::RecordsUnread, None), refused(Code::Io, None),
        ],
        "step": Step { done: 12, of: 400 },
    }));
}
