//! Lock, start, first run and recovery. Every value here is invented.
use harvest_core::graph::{Change, Records};
use harvest_core::journal::{DataKey, Journal};
use harvest_core::recovery::{CodeError, RecoveryCode};
use harvest_core::slot::{self, StoreId};
use harvest_core::vault::{Opened, Pending, SecretStore, Start, StoreError, Vault, VaultError, Why};
use oxigraph::model::{GraphName, Literal, NamedNode, Quad};
use rusqlite::{types::Value, Connection};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

const DB: &str = "records.harvest";
const WAL: &str = "records.harvest-wal";
const LIST: &str = include_str!("../src/bip39-english.txt");

#[derive(Clone, Copy, Default, PartialEq)]
enum Fault { #[default] None, Refuse, Malformed, FailSave, ReadBackOther, ReadBackNothing }

#[derive(Default)]
struct Memory { keys: RefCell<HashMap<String, [u8; 32]>>, fault: Cell<Fault>, saves: Cell<u32> }
impl Memory {
    fn lose(&self) { self.keys.borrow_mut().clear(); }
    fn corrupt(&self) { for k in self.keys.borrow_mut().values_mut() { k[0] ^= 1; } }
    fn put(&self, id: &str, key: [u8; 32]) { self.keys.borrow_mut().insert(id.to_string(), key); }
    fn only(&self) -> [u8; 32] { assert_eq!(self.keys.borrow().len(), 1); *self.keys.borrow().values().next().unwrap() }
}
impl SecretStore for Memory {
    fn load(&self, id: &StoreId) -> Result<Option<DataKey>, StoreError> {
        let saved = self.saves.get() > 0;
        match self.fault.get() {
            Fault::Refuse => return Err(StoreError::Unavailable),
            Fault::Malformed => return Err(StoreError::Malformed),
            Fault::ReadBackOther if saved => return Ok(Some(DataKey::from_bytes([9; 32]))),
            Fault::ReadBackNothing if saved => return Ok(None),
            _ => {}
        }
        Ok(self.keys.borrow().get(&id.hex()).map(|k| DataKey::from_bytes(*k)))
    }
    fn save(&self, id: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        if matches!(self.fault.get(), Fault::FailSave | Fault::Refuse) { return Err(StoreError::Unavailable); }
        self.saves.set(self.saves.get() + 1);
        self.put(&id.hex(), *key.expose());
        Ok(())
    }
}

fn dir() -> tempfile::TempDir { tempfile::tempdir().unwrap() }
fn vault(d: &Path) -> Vault { Vault::acquire(d).expect("the folder can be locked") }
fn quad(s: &str, v: &str) -> Quad { Quad::new(NamedNode::new(format!("urn:h:{s}")).unwrap(), NamedNode::new("urn:h:amount").unwrap(), Literal::from(v), GraphName::DefaultGraph) }
fn add(r: &mut Records, s: &str) { r.commit(&Change { add: vec![quad(s, "91.37")], ..Default::default() }).unwrap(); }
fn words(p: &Pending) -> String { p.words().join(" ") }
fn create(v: &Vault, s: &Memory) -> (String, Opened) {
    let p = v.begin().expect("begin");
    let typed = words(&p);
    let o = v.finish(&p, &typed, false, s).expect("finish");
    (typed, o)
}
/// A finished store holding one change, closed again.
fn made(s: &Memory) -> (tempfile::TempDir, String) {
    let d = dir();
    let (typed, mut o) = create(&vault(d.path()), s);
    add(&mut o.records, "t1");
    (d, typed)
}
fn opened(r: Result<Start, VaultError>) -> Opened {
    match r {
        Ok(Start::Open(o)) => o,
        Ok(Start::FirstRun) => panic!("expected Open, got FirstRun"),
        Ok(Start::NeedsCode { why, .. }) => panic!("expected Open, got NeedsCode({why:?})"),
        Err(e) => panic!("expected Open, got {e:?}"),
    }
}
fn needs_code(r: Result<Start, VaultError>) -> (Why, String) {
    match r {
        Ok(Start::NeedsCode { why, sheet }) => (why, sheet),
        Ok(Start::FirstRun) => panic!("expected NeedsCode, got FirstRun"),
        Ok(Start::Open(_)) => panic!("expected NeedsCode, got Open"),
        Err(e) => panic!("expected NeedsCode, got {e:?}"),
    }
}
fn failed<T>(r: Result<T, VaultError>) -> VaultError { match r { Ok(_) => panic!("expected an error"), Err(e) => e } }
fn db(d: &Path) -> Connection { Connection::open(d.join(DB)).unwrap() }
fn sql(d: &Path, s: &str) { db(d).execute_batch(s).unwrap(); }
fn table(c: &Connection, q: &str) -> Vec<Vec<Value>> {
    let mut st = c.prepare(q).unwrap();
    let n = st.column_count();
    st.query_map([], |r| (0..n).map(|i| r.get::<_, Value>(i)).collect()).unwrap().map(Result::unwrap).collect()
}
type Snapshot = [Vec<Vec<Value>>; 3];
fn rows(d: &Path) -> Snapshot {
    let c = db(d);
    let or_empty = |name: &str| if table(&c, &format!("SELECT name FROM sqlite_schema WHERE name='{name}'")).is_empty() { vec![] } else { table(&c, &format!("SELECT * FROM {name} ORDER BY 1")) };
    [or_empty("store"), or_empty("keyslot"), or_empty("journal")]
}
fn files(d: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(d).unwrap().map(|f| f.unwrap()).filter(|f| f.file_type().unwrap().is_file())
        .map(|f| {
            let name = f.file_name().into_string().unwrap();
            // Windows does not let a second handle read the locked file, which is always empty.
            let bytes = if name == "harvest.lock" { vec![] } else { std::fs::read(f.path()).unwrap() };
            (name, bytes)
        }).collect()
}
fn names(d: &Path) -> Vec<String> { files(d).into_keys().collect() }
/// What a sudden stop leaves: the database and its log, copied while the records are open.
fn crash_image(d: &Path) -> tempfile::TempDir {
    let to = dir();
    for n in [DB, WAL] { std::fs::copy(d.join(n), to.path().join(n)).unwrap(); }
    to
}
fn slot_body(d: &Path) -> Vec<u8> { db(d).query_row("SELECT body FROM keyslot", [], |r| r.get(0)).unwrap() }
fn set_slot(d: &Path, body: &[u8]) { db(d).execute("UPDATE keyslot SET body=?", [body]).unwrap(); }
/// Every way slot 2 can be visibly damaged.
fn damaged_slots(good: &[u8]) -> Vec<Vec<u8>> {
    let mut params = good.to_vec();
    params[24] ^= 1;
    let mut other_id = good.to_vec();
    other_id[1] ^= 1;
    vec![good[..116].to_vec(), params, other_id]
}

#[test]
fn v1_set_up_then_start_again_without_a_code() {
    let (d, s) = (dir(), Memory::default());
    let v = vault(d.path());
    assert!(matches!(v.start(&s), Ok(Start::FirstRun)));
    let p = v.begin().expect("begin");
    assert!((1..=4).contains(&p.ask()));
    let o = v.finish(&p, &words(&p), false, &s).expect("finish");
    assert!(o.sheet_ok && o.key_saved);
    assert!(o.records.store().is_empty().unwrap());
    drop((o, v));
    let again = opened(vault(d.path()).start(&s));
    assert!(again.sheet_ok && again.key_saved);
}

#[test]
fn v2_a_lost_key_is_brought_back_by_the_code() {
    let s = Memory::default();
    let (d, typed) = made(&s);
    let v = vault(d.path());
    let before = opened(v.start(&s)).records.export().unwrap();
    assert!(before.contains("91.37"));
    let key = s.only();
    let sheet = StoreId::from_bytes(<[u8; 16]>::try_from(slot_body(d.path())[1..17].to_vec()).unwrap()).sheet();
    s.lose();
    assert_eq!(needs_code(v.start(&s)), (Why::Missing, sheet));
    let o = v.recover(&typed, &s).expect("recover");
    assert!(o.sheet_ok && o.key_saved);
    assert_eq!(o.records.export().unwrap(), before);
    assert_eq!(s.only(), key);
    drop(o);
    assert_eq!(opened(v.start(&s)).records.export().unwrap(), before);
}

#[test]
fn v3_an_online_backup_opens_by_code_alone() {
    let (s, d, copy) = (Memory::default(), dir(), dir());
    let v = vault(d.path());
    let (typed, mut o) = create(&v, &s);
    add(&mut o.records, "t1");
    db(d.path()).backup(rusqlite::MAIN_DB, copy.path().join(DB), None).unwrap();
    let (was, is) = (rows(d.path()), rows(copy.path()));
    assert_eq!(was[..2], is[..2]);
    assert_eq!((is[0].len(), is[1].len()), (1, 1));
    let empty = Memory::default();
    let w = vault(copy.path());
    assert_eq!(needs_code(w.start(&empty)).0, Why::Missing);
    assert_eq!(w.recover(&typed, &empty).expect("recover").records.export().unwrap(), o.records.export().unwrap());
}

#[test]
fn v4_a_wrong_pair_leaves_nothing_behind() {
    let (d, s) = (dir(), Memory::default());
    let v = vault(d.path());
    // One pair in 2,048 is the same word twice, where swapping would be no error.
    let (p, at) = loop {
        let p = v.begin().expect("begin");
        let at = usize::from(p.ask() - 1) * 2;
        if p.words()[at] != p.words()[at + 1] { break (p, at); }
    };
    let swapped = format!("{} {}", p.words()[at + 1], p.words()[at]);
    assert_eq!(failed(v.finish(&p, &swapped, true, &s)), VaultError::SheetWrong);
    assert_eq!(names(d.path()), ["harvest.lock"]);
    assert!(s.keys.borrow().is_empty());
}

#[test]
fn v5_refusals_change_nothing() {
    let s = Memory::default();
    let (d, _typed) = made(&s);
    let v = vault(d.path());
    let other = RecoveryCode::from_entropy([3; 10]).words().join(" ");

    s.lose();
    let before = rows(d.path());
    assert_eq!(failed(v.recover(&other, &s)), VaultError::WrongCode);
    assert_eq!(rows(d.path()), before);
    assert!(s.keys.borrow().is_empty());

    s.fault.set(Fault::Refuse);
    assert_eq!(needs_code(v.start(&s)).0, Why::Unavailable);
    assert_eq!(rows(d.path()), before);
    s.fault.set(Fault::None);

    sql(d.path(), "DELETE FROM keyslot");
    let before = rows(d.path());
    assert_eq!(failed(v.start(&s)), VaultError::NoKeyPossible);
    assert_eq!(rows(d.path()), before);
    assert!(s.keys.borrow().is_empty());
}

#[test]
fn v6_a_foreign_key_is_a_mismatch_even_when_the_journal_is_empty() {
    let (d, s) = (dir(), Memory::default());
    let v = vault(d.path());
    let (typed, o) = create(&v, &s);
    drop(o);
    let right = s.only();
    s.corrupt();
    assert_eq!(needs_code(v.start(&s)).0, Why::Mismatch);
    assert_ne!(s.only(), right, "start must not replace the entry");
    s.fault.set(Fault::Malformed);
    assert_eq!(needs_code(v.start(&s)).0, Why::Mismatch);
    s.fault.set(Fault::None);
    assert!(v.recover(&typed, &s).is_ok_and(|o| o.key_saved));
    assert_eq!(s.only(), right);
}

#[test]
fn v7_an_edited_record_is_damage_not_a_request_for_the_code() {
    let s = Memory::default();
    let (d, typed) = made(&s);
    let v = vault(d.path());
    sql(d.path(), "UPDATE journal SET sealed=zeroblob(length(sealed))");
    let before = rows(d.path());
    assert_eq!(failed(v.start(&s)), VaultError::Damaged);
    s.lose();
    assert_eq!(failed(v.recover(&typed, &s)), VaultError::Damaged);
    assert!(s.keys.borrow().is_empty(), "no key is saved for records that do not open");
    assert_eq!(rows(d.path()), before);
}

#[test]
fn v8_a_key_that_cannot_be_saved_and_an_altered_sheet() {
    for fault in [Fault::FailSave, Fault::ReadBackOther, Fault::ReadBackNothing, Fault::Refuse] {
        let (d, s) = (dir(), Memory::default());
        let v = vault(d.path());
        let p = v.begin().expect("begin");
        s.fault.set(fault);
        assert_eq!(failed(v.finish(&p, &words(&p), false, &s)), VaultError::Store(StoreError::Unavailable));
        assert_eq!(names(d.path()), ["harvest.lock"]);
        s.fault.set(Fault::None);
        assert!(v.finish(&p, &words(&p), false, &s).is_ok());
    }
    for fault in [Fault::FailSave, Fault::ReadBackOther, Fault::ReadBackNothing] {
        let s = Memory::default();
        let (d, typed) = made(&s);
        s.lose();
        s.saves.set(0);
        s.fault.set(fault);
        let o = vault(d.path()).recover(&typed, &s).expect("opens all the same");
        assert!(o.sheet_ok && !o.key_saved);
        assert!(o.records.export().unwrap().contains("91.37"));
    }
    let s = Memory::default();
    let (d, _) = made(&s);
    let mut body = slot_body(d.path());
    body[100] ^= 1;
    set_slot(d.path(), &body);
    let o = opened(vault(d.path()).start(&s));
    assert!(!o.sheet_ok && o.key_saved);
}

#[test]
fn v9_files_that_are_not_records_are_damaged_and_kept() {
    let s = Memory::default();
    let store_less = { let d = dir(); sql(d.path(), "CREATE TABLE other(x); INSERT INTO other VALUES(1);"); std::fs::read(d.path().join(DB)).unwrap() };
    for (name, bytes) in [(DB, vec![]), (DB, b"not a database at all ".repeat(400)), (DB, store_less), (WAL, b"left over".to_vec())] {
        let d = dir();
        std::fs::write(d.path().join(name), &bytes).unwrap();
        let v = vault(d.path());
        assert_eq!(failed(v.start(&s)), VaultError::Damaged, "{name}, {} bytes", bytes.len());
        assert_eq!(std::fs::read(d.path().join(name)).unwrap(), bytes);
        if name == DB {
            assert_eq!(failed(v.recover("x", &s)), VaultError::Damaged);
            assert_eq!(std::fs::read(d.path().join(name)).unwrap(), bytes);
        }
    }
}

#[test]
fn v9_a_damaged_database_does_not_cost_its_log() {
    let s = Memory::default();
    let d = dir();
    let v = vault(d.path());
    let (typed, mut o) = create(&v, &s);
    // A commit empties the log, unless a reader holds it or the program stops first.
    let reader = db(d.path());
    reader.execute_batch("BEGIN; SELECT count(*) FROM journal").unwrap();
    add(&mut o.records, "t1");
    // SQLite deletes the log of an empty database when it opens it, and the log may be all that is left.
    // The same must hold for a log beside a file that is no database at all.
    let real = std::fs::read(d.path().join(WAL)).unwrap();
    assert!(!real.is_empty());
    for (main, log) in [(Vec::new(), real), (b"not a database at all ".repeat(400), b"left over ".repeat(500))] {
        let lost = dir();
        std::fs::write(lost.path().join(DB), &main).unwrap();
        std::fs::write(lost.path().join(WAL), &log).unwrap();
        let w = vault(lost.path());
        for error in [failed(w.start(&s)), failed(w.recover(&typed, &s))] {
            assert_eq!(error, VaultError::Damaged, "{} bytes", main.len());
            assert_eq!(std::fs::read(lost.path().join(DB)).unwrap(), main);
            assert_eq!(std::fs::read(lost.path().join(WAL)).ok(), Some(log.clone()), "{} bytes", main.len());
        }
    }
}

#[test]
fn v9_missing_record_tables_are_damage_not_an_empty_store() {
    let s = Memory::default();
    for gone in ["DROP TABLE journal; DROP TABLE head;", "DROP TABLE journal;", "DROP TABLE head;"] {
        let (d, typed) = made(&s);
        sql(d.path(), gone);
        let v = vault(d.path());
        assert_eq!(failed(v.start(&s)), VaultError::Damaged, "{gone}");
        assert_eq!(failed(v.recover(&typed, &s)), VaultError::Damaged, "{gone}");
    }
}

#[test]
fn v9_a_name_in_other_letter_case_is_still_the_records() {
    // Windows and macOS usually ignore case in file names. Elsewhere the file cannot be opened,
    // but it must never look like an empty folder.
    let s = Memory::default();
    let (d, _) = made(&s);
    std::fs::rename(d.path().join(DB), d.path().join("Records.harvest")).unwrap();
    let v = vault(d.path());
    assert_eq!(failed(v.begin()), VaultError::WrongState);
    if d.path().join(DB).exists() {
        assert!(opened(v.start(&s)).records.export().unwrap().contains("91.37"));
    } else {
        assert_eq!(failed(v.start(&s)), VaultError::Io);
    }
}

#[test]
fn v10_one_holder_and_no_step_out_of_order() {
    let (d, s) = (dir(), Memory::default());
    let inside = d.path().join("made").join("here");
    let v = vault(&inside);
    assert_eq!(failed(Vault::acquire(&inside)), VaultError::Busy);
    assert_eq!(failed(v.recover("x", &s)), VaultError::WrongState);
    let p = v.begin().expect("begin");
    let o = v.finish(&p, &words(&p), false, &s).expect("finish");
    drop(o);
    assert_eq!(failed(v.begin()), VaultError::WrongState);
    assert_eq!(failed(v.finish(&p, &words(&p), false, &s)), VaultError::WrongState);
    // A newer version says so twice: the number and the first byte of the key row.
    sql(&inside, "PRAGMA user_version=99; UPDATE keyslot SET body=CAST(x'09' || substr(body,2) AS BLOB)");
    assert_eq!(failed(v.start(&s)), VaultError::Newer(99));
    assert_eq!(failed(v.recover(&words(&p), &s)), VaultError::Newer(99));
    drop(v);
    assert!(Vault::acquire(&inside).is_ok());
    // A log without its database is never built over.
    let lone = dir();
    let v = vault(lone.path());
    let p = v.begin().expect("begin");
    std::fs::write(lone.path().join(WAL), b"left over").unwrap();
    assert_eq!(failed(v.begin()), VaultError::WrongState);
    assert_eq!(failed(v.finish(&p, &words(&p), false, &s)), VaultError::WrongState);
    assert_eq!(std::fs::read(lone.path().join(WAL)).unwrap(), b"left over");
    // A file in the way of the folder.
    let file = lone.path().join("a-file");
    std::fs::write(&file, b"").unwrap();
    assert_eq!(failed(Vault::acquire(&file)), VaultError::Io);
}

#[test]
fn v11_no_secret_is_written_in_the_clear() {
    let (d, s) = (dir(), Memory::default());
    let v = vault(d.path());
    let (typed, mut o) = create(&v, &s);
    add(&mut o.records, "t1");
    let words: Vec<&str> = typed.split(' ').collect();
    let entropy = words[..8].iter().fold(0u128, |n, w| (n << 11) | LIST.lines().position(|l| l == *w).unwrap() as u128).to_be_bytes()[5..15].to_vec();
    let mut secrets = vec![s.only().to_vec(), entropy];
    for pair in words.chunks(2) {
        for text in [pair.join(" "), pair.join("")] { secrets.push(text.clone().into_bytes()); secrets.push(text.to_uppercase().into_bytes()); }
    }
    let check = || for (name, bytes) in files(d.path()) {
        for secret in &secrets { assert!(!bytes.windows(secret.len()).any(|w| w == secret), "{name}"); }
    };
    check();
    drop((o, v));
    check();
}

#[test]
fn v12_an_unfinished_set_up_is_swept_and_the_log_is_kept() {
    let (d, s) = (dir(), Memory::default());
    let v = vault(d.path());
    let (_, mut o) = create(&v, &s);
    add(&mut o.records, "t1");
    let image = crash_image(d.path());
    let new = ["records.harvest.new", "records.harvest.new-wal", "records.harvest.new-shm", "records.harvest.new-journal"];
    let kept = ["records.harvest.new.bak", "records.harvest.newer", "records.harvest-old"];
    for n in new.iter().chain(&kept) { std::fs::write(image.path().join(n), b"x").unwrap(); }
    let again = opened(vault(image.path()).start(&s));
    assert!(again.records.export().unwrap().contains("91.37"));
    let left = names(image.path());
    for n in new { assert!(!left.iter().any(|l| l == n), "{n}"); }
    for n in kept.iter().chain(&[DB, "harvest.lock"]) { assert!(left.iter().any(|l| l == n), "{n}"); }
}

#[test]
fn v13_the_finished_store_writes_to_its_own_log() {
    let (d, s) = (dir(), Memory::default());
    let v = vault(d.path());
    let (_, mut o) = create(&v, &s);
    add(&mut o.records, "t1");
    assert!(!names(d.path()).iter().any(|n| n.starts_with("records.harvest.new")), "{:?}", names(d.path()));
    let image = crash_image(d.path());
    assert!(opened(vault(image.path()).start(&s)).records.export().unwrap().contains("91.37"));
}

#[test]
fn v14_a_crash_before_the_file_had_its_name_starts_over() {
    let (d, s) = (dir(), Memory::default());
    let v = vault(d.path());
    let first = v.begin().expect("begin");
    s.put(&"ab".repeat(16), [5; 32]);
    std::fs::write(d.path().join("records.harvest.new"), b"half").unwrap();
    assert!(matches!(v.start(&s), Ok(Start::FirstRun)));
    assert_eq!(s.only(), [5; 32]);
    assert_eq!(names(d.path()), ["harvest.lock"]);
    assert_ne!(v.begin().expect("begin").sheet(), first.sheet());
}

#[test]
fn v15_a_missing_sheet_slot_is_reported_not_fatal() {
    let s = Memory::default();
    let (d, typed) = made(&s);
    let v = vault(d.path());
    for gone in ["DELETE FROM keyslot", "DROP TABLE keyslot"] {
        sql(d.path(), gone);
        let o = opened(v.start(&s));
        assert!(!o.sheet_ok && o.key_saved, "{gone}");
        assert!(o.records.export().unwrap().contains("91.37"));
    }
    s.lose();
    assert_eq!(failed(v.start(&s)), VaultError::NoKeyPossible);
    assert_eq!(failed(v.recover(&typed, &s)), VaultError::NoKeyPossible);
}

#[test]
fn v16_set_up_writes_the_version_1_tables() {
    let d = dir();
    drop(create(&vault(d.path()), &Memory::default()));
    let c = db(d.path());
    for (name, column) in [("store", "id   BLOB NOT NULL"), ("keyslot", "body BLOB NOT NULL")] {
        let made = table(&c, &format!("SELECT sql FROM sqlite_schema WHERE name='{name}'"));
        let Value::Text(sql) = &made[0][0] else { panic!("no table {name}") };
        let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").replace(" (", "(");
        assert_eq!(plain(sql), plain(&format!("CREATE TABLE {name}(one INTEGER PRIMARY KEY CHECK(one=1), {column}, nonce BLOB NOT NULL, proof BLOB NOT NULL) STRICT")));
    }
    assert_eq!(table(&c, "PRAGMA user_version"), vec![vec![Value::Integer(1)]]);
}

#[test]
fn v16_version_1_bytes_made_by_hand_open_both_ways() {
    let d = dir();
    let body = "01".to_string() + &"11".repeat(16) + "000100000000000300000004" + &"22".repeat(16) + &"33".repeat(24)
        + "c9061735163c449fa1aefc0009e7965f4918c624535cc552c5b3a917864cca8111d3a404e8b38843d0e2e575752315da";
    sql(d.path(), &format!(
        "CREATE TABLE store  (one INTEGER PRIMARY KEY CHECK(one=1), id   BLOB NOT NULL, nonce BLOB NOT NULL, proof BLOB NOT NULL) STRICT;
         CREATE TABLE keyslot(one INTEGER PRIMARY KEY CHECK(one=1), body BLOB NOT NULL, nonce BLOB NOT NULL, proof BLOB NOT NULL) STRICT;
         INSERT INTO store VALUES(1, x'{}', x'{n}', x'45e5c41833db60eedbff829adb16a0b0');
         INSERT INTO keyslot VALUES(1, x'{body}', x'{n}', x'36ea968d528716462bb0e3582c47fa6c');",
        "11".repeat(16), n = "55".repeat(24)));
    drop(Journal::open(&d.path().join(DB), &DataKey::from_bytes([0x44; 32])).unwrap());
    let v = vault(d.path());
    let s = Memory::default();
    s.put(&"11".repeat(16), [0x44; 32]);
    let o = opened(v.start(&s));
    assert!(o.sheet_ok && o.key_saved);
    drop(o);
    let empty = Memory::default();
    assert_eq!(needs_code(v.start(&empty)), (Why::Missing, "1111-1111".to_string()));
    let o = v.recover("abandon amount liar amount expire adjust cage coach", &empty).expect("recover");
    assert!(o.sheet_ok && o.key_saved);
    assert_eq!(empty.only(), [0x44; 32]);
}

#[test]
fn v18_what_has_to_be_typed_back() {
    let (d, s) = (dir(), Memory::default());
    let v = vault(d.path());
    let p = v.begin().expect("begin");
    let at = usize::from(p.ask() - 1) * 2;
    let pair = p.words()[at..at + 2].join(" ");
    assert_eq!(failed(v.finish(&p, &pair, false, &s)), VaultError::Code(CodeError::Count(2)));
    let other = RecoveryCode::from_entropy([3; 10]).words().join(" ");
    assert_eq!(failed(v.finish(&p, &other, false, &s)), VaultError::SheetWrong);
    let mut typo = p.words();
    typo[5] = "qqqq";
    assert_eq!(failed(v.finish(&p, &typo.join(" "), false, &s)), VaultError::Code(CodeError::Word(6)));
    // After a print only the pair asked for counts.
    assert_eq!(failed(v.finish(&p, &words(&p), true, &s)), VaultError::SheetWrong);
    for wrong in (0..4).filter(|w| *w != at / 2) {
        let text = p.words()[wrong * 2..wrong * 2 + 2].join(" ");
        assert_eq!(failed(v.finish(&p, &text, true, &s)), VaultError::SheetWrong);
    }
    assert_eq!(names(d.path()), ["harvest.lock"]);
    assert!(v.finish(&p, &pair.to_uppercase(), true, &s).is_ok());
    // Without a print all eight words are what counts.
    let second = dir();
    let v2 = vault(second.path());
    let p = v2.begin().expect("begin");
    assert!(v2.finish(&p, &words(&p), false, &s).is_ok());
}

#[test]
fn v19_the_other_ways_recovery_and_start_can_end() {
    let s = Memory::default();
    let (d, typed) = made(&s);
    let v = vault(d.path());
    let good = slot_body(d.path());
    let key = s.only();

    // Visibly damaged slot 2.
    s.lose();
    for body in damaged_slots(&good) {
        set_slot(d.path(), &body);
        assert_eq!(failed(v.recover(&typed, &s)), VaultError::NoKeyPossible);
        assert_eq!(failed(v.start(&s)), VaultError::NoKeyPossible);
        s.fault.set(Fault::Refuse);
        assert_eq!(needs_code(v.start(&s)).0, Why::Unavailable);
        s.fault.set(Fault::None);
    }
    // A slot 2 that alone says it is newer is a damaged one: fine while slot 1 opens the records.
    let mut newer = good.clone();
    newer[0] = 2;
    set_slot(d.path(), &newer);
    assert_eq!(failed(v.recover(&typed, &s)), VaultError::NoKeyPossible);
    assert_eq!(failed(v.start(&s)), VaultError::NoKeyPossible);
    s.fault.set(Fault::Refuse);
    assert_eq!(needs_code(v.start(&s)).0, Why::Unavailable);
    s.fault.set(Fault::None);
    // With the version number saying so too, it needs the newer program.
    sql(d.path(), "PRAGMA user_version=2");
    assert_eq!(failed(v.recover(&typed, &s)), VaultError::Newer(2));
    assert_eq!(failed(v.start(&s)), VaultError::Newer(2));
    sql(d.path(), "PRAGMA user_version=1");
    let id: [u8; 16] = good[1..17].try_into().unwrap();
    let id = StoreId::from_bytes(id);
    s.put(&id.hex(), [8; 32]);
    assert_eq!(needs_code(v.start(&s)).0, Why::Mismatch);
    s.put(&id.hex(), key);
    assert!(!opened(v.start(&s)).sheet_ok);
    s.lose();

    // A mistyped code is named before anything is derived.
    set_slot(d.path(), &good);
    assert_eq!(failed(v.recover("abandon", &s)), VaultError::Code(CodeError::Count(1)));

    // The code opens slot 2, but to a key that is not this store's.
    let code = RecoveryCode::parse(&typed).unwrap();
    set_slot(d.path(), &slot::seal(&id, &DataKey::from_bytes([6; 32]), &code).unwrap());
    assert_eq!(failed(v.recover(&typed, &s)), VaultError::Damaged);
    assert!(s.keys.borrow().is_empty());
    // Only the slot proof fails: a freshly sealed slot under the right key.
    set_slot(d.path(), &slot::seal(&id, &DataKey::from_bytes(key), &code).unwrap());
    let o = v.recover(&typed, &s).expect("recover");
    assert!(!o.sheet_ok && o.key_saved);
    drop(o);
    set_slot(d.path(), &good);
    s.lose();

    // A change that is not a change.
    let (bad, bad_typed) = made(&s);
    Journal::open(&bad.path().join(DB), &DataKey::from_bytes(s.only())).unwrap().append(b"short").unwrap();
    let w = vault(bad.path());
    assert_eq!(failed(w.start(&s)), VaultError::Damaged);
    assert_eq!(failed(w.recover(&bad_typed, &s)), VaultError::Damaged);
    s.lose();

    // A journal row is missing.
    let (cut, cut_typed) = made(&s);
    sql(cut.path(), "DELETE FROM journal");
    let w = vault(cut.path());
    assert_eq!(failed(w.start(&s)), VaultError::Damaged);
    assert_eq!(failed(w.recover(&cut_typed, &s)), VaultError::Damaged);
    s.lose();

    // No store table or row, or an id that is not 16 bytes.
    for breakage in [
        "UPDATE store SET id=x'0102'",
        "DELETE FROM store",
        "DROP TABLE store",
        "CREATE TABLE store(one, id, nonce, proof); INSERT INTO store VALUES(1,'sixteen letters!',x'00',x'00')",
    ] {
        sql(d.path(), breakage);
        assert_eq!(failed(v.start(&s)), VaultError::Damaged, "{breakage}");
        assert_eq!(failed(v.recover(&typed, &s)), VaultError::Damaged, "{breakage}");
    }

    // A slot row of the wrong type is as good as none.
    let (odd, _) = made(&s);
    sql(odd.path(), "DROP TABLE keyslot; CREATE TABLE keyslot(one, body, nonce, proof); INSERT INTO keyslot VALUES(1,'text','text','text')");
    let o = opened(vault(odd.path()).start(&s));
    assert!(!o.sheet_ok);
}

#[test]
fn v19_a_locked_file_is_not_called_damaged() {
    let s = Memory::default();
    let (d, typed) = made(&s);
    let holder = db(d.path());
    holder.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE; UPDATE store SET one=1; COMMIT;").unwrap();
    let v = vault(d.path());
    // The start waits three seconds for a file that is held, then says so in its own error.
    let began = std::time::Instant::now();
    assert_eq!(failed(v.start(&s)), VaultError::InUse);
    assert!(began.elapsed() >= std::time::Duration::from_secs(2), "it waited");
    assert_eq!(failed(v.recover(&typed, &s)), VaultError::InUse);
    drop(holder);
    assert!(opened(v.start(&s)).sheet_ok);
}
