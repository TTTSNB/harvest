//! Backup and restore. Every value here is invented.
mod common;
use common::*;
use harvest_core::backup::{Backup, BackupError, Found, Good, Live};
use harvest_core::docs::Docs;
use harvest_core::graph::{Change, Records};
use harvest_core::journal::{DataKey, SlotRow};
use harvest_core::model::{check, ids::DocumentId, lit, Account, CategoryKind, Context, Decision, Filing, Intake, Model, Use, Answer, File};
use harvest_core::slot::StoreId;
use harvest_core::vault::{History, Opened, Passed, Restored, SecretStore, Shown, Side, Start, StoreError, Vault, VaultError};
use oxigraph::model::{GraphName, NamedNode, Quad};
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

const DB: &str = "records.harvest";
/// 2026-01-15 12:00 UTC.
const T0: i64 = 1_768_478_400;
const DAY: i64 = 86_400;

/// The credential store, in memory.
#[derive(Default)]
struct Memory(RefCell<BTreeMap<String, [u8; 32]>>);
impl SecretStore for Memory {
    fn load(&self, id: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(self.0.borrow().get(&id.hex()).map(|k| DataKey::from_bytes(*k))) }
    fn save(&self, id: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        self.0.borrow_mut().insert(id.hex(), *key.expose());
        Ok(())
    }
}

fn hash(bytes: &[u8]) -> [u8; 32] { Sha256::digest(bytes).into() }

/// A set-up computer: its records folder, its credential store and the words on the sheet.
struct Home {
    dir: tempfile::TempDir,
    vault: Vault,
    store: Memory,
    words: String,
    id: StoreId,
    model: RefCell<Model>,
    docs: Arc<Docs>,
    mint: RefCell<Counted>,
}

impl Live for Home {
    fn head_at(&self, length: i64) -> Option<[u8; 32]> { self.model.borrow().head_at(length) }
    fn documents(&self) -> Vec<[u8; 32]> { self.model.borrow().documents().iter().map(|d| d.id.sha256()).collect() }
    fn mend_slot(&self, row: SlotRow) -> bool { self.model.borrow_mut().mend_slot(&row).is_ok() }
}

/// The sheet number names the backup folder; the id itself is what names the store.
fn id_of(dir: &Path) -> StoreId {
    let db = Connection::open(dir.join(DB)).expect("opens");
    let id: Vec<u8> = db.query_row("SELECT id FROM store", [], |r| r.get(0)).expect("an id");
    db.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true).expect("set");
    StoreId::from_bytes(id.try_into().expect("16 bytes"))
}

impl Home {
    fn new() -> Home { Home::in_folder(tempfile::tempdir().expect("a folder")) }
    fn in_folder(dir: tempfile::TempDir) -> Home {
        let vault = Vault::acquire(dir.path()).expect("lock");
        let store = Memory::default();
        let pending = vault.begin().expect("begin");
        let words = pending.words().join(" ");
        let opened = vault.finish(&pending, &words, false, &store).expect("finish");
        let id = id_of(dir.path());
        Home { dir, vault, store, words, id, model: RefCell::new(Model::open(opened.records).expect("a model")), docs: opened.docs, mint: RefCell::new(Counted::default()) }
    }
    fn records(&self) -> PathBuf { self.dir.path().join(DB) }
    fn export(&self) -> String { self.model.borrow().records().export().expect("exports") }
    /// A sealed file and its record; returns the hash.
    fn image(&self, n: u32) -> [u8; 32] {
        let bytes = format!("an invented picture, number {n:06}").into_bytes();
        let sha256 = hash(&bytes);
        let name = format!("picture {n}.jpg");
        self.docs.put(&sha256, bytes, &name, NOW.0).expect("sealed");
        let file = File { sha256, name: &name, bytes: 34, media_type: "image/jpeg", pages: None };
        let built = harvest_core::model::store_change(&self.model.borrow(), &file, &mut Context { now: NOW, mint: &mut *self.mint.borrow_mut() }).expect("builds").expect("new");
        self.model.borrow_mut().commit(built).expect("commits");
        sha256
    }
    fn statement(&self, n: u8) -> [u8; 32] {
        let month = 1 + n % 12;
        let year = 2023 + i32::from(n / 12);
        let reading = card("1111", Some((year, month, 1)), (year, month, 20), &[on(1_000 + i64::from(n), (year, month, 2))]);
        let bytes = format!("%PDF-1.4 invented statement {n}").into_bytes();
        let sha256 = hash(&bytes);
        let name = format!("statement {n}.pdf");
        self.docs.put(&sha256, bytes, &name, NOW.0).expect("sealed");
        let file = File { sha256, name: &name, bytes: 30, media_type: "application/pdf", pages: Some(1) };
        let intake = Intake { file, reading: &reading, account: Account::ByRule, pairs: &[], accepted: None, click: None };
        let built = harvest_core::model::statement_change(&self.model.borrow(), &intake, &mut Context { now: NOW, mint: &mut *self.mint.borrow_mut() }).expect("builds").expect("new");
        self.model.borrow_mut().commit(built).expect("commits");
        sha256
    }
    /// One row that changes what the records say.
    fn category(&self, label: &str) {
        let (_, built) = harvest_core::model::category_change(&self.model.borrow(), label, CategoryKind::Expense, &mut Context { now: NOW, mint: &mut *self.mint.borrow_mut() }).expect("builds");
        self.model.borrow_mut().commit(built).expect("commits");
    }
    fn answer_first(&self, count: usize) {
        let rows: Vec<_> = (2023..2027).flat_map(|y| self.model.borrow().transactions(y).expect("rows")).take(count).collect();
        assert_eq!(rows.len(), count);
        for row in rows {
            let answers = [Answer { decision: Decision::File(row.id, Filing::Whole(Use::Personal)), reason: Some("mine".into()) }];
            let built = harvest_core::model::answer_change(&self.model.borrow(), &answers, &mut Context { now: NOW, mint: &mut *self.mint.borrow_mut() }).expect("answers");
            self.model.borrow_mut().commit(built).expect("commits");
        }
    }
    fn backup(&self, place: &Path) -> Backup { Backup::at(place, &self.id) }
    fn make(&self, place: &Path, now: i64) -> Result<Good, BackupError> {
        self.backup(place).make(&self.records(), &self.docs, self, "", now, &|| true)
    }
    fn good(&self, place: &Path, now: i64) -> Good { self.make(place, now).expect("a good backup") }
    fn damage_slot(&self) {
        let db = Connection::open(self.records()).expect("opens");
        db.execute("UPDATE keyslot SET body=zeroblob(117)", []).expect("damaged");
    }
}

/// Another computer, or this one emptied.
struct Fresh { dir: tempfile::TempDir, vault: Vault, store: Memory }
impl Fresh {
    fn new() -> Fresh {
        let dir = tempfile::tempdir().expect("a folder");
        let vault = Vault::acquire(dir.path()).expect("lock");
        Fresh { dir, vault, store: Memory::default() }
    }
    fn restore(&self, from: &[Found], words: &str) -> Result<Restored, VaultError> {
        self.vault.restore(from, words, &self.store, &|_, _| true)
    }
}

fn find(place: &Path) -> Vec<Found> { Backup::find(place).expect("finds") }
fn restored(from: &[Found], words: &str) -> (Fresh, Restored) {
    let fresh = Fresh::new();
    let done = fresh.restore(from, words).expect("restores");
    (fresh, done)
}
/// What the restored records hold. A restore that cannot know the highest number given leaps over
/// it (W3-help section 5): one more statement, which says nothing of what the backup held.
fn export_of(opened: &Opened) -> String {
    let text = opened.records.export().expect("exports");
    text.lines().filter(|l| !l.contains("#papersAbove>") && !l.contains("#exportsAbove>")).collect::<Vec<_>>().join("\n")
}
/// The rows of the file the records came from: the leap is a row of its own.
fn rows_of(opened: &Opened) -> i64 {
    opened.records.len() - i64::from(opened.records.export().expect("exports").contains("#papersAbove>"))
}

/// Every file under a folder, with its bytes and time.
fn tree(dir: &Path) -> BTreeMap<String, (Vec<u8>, SystemTime)> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, (Vec<u8>, SystemTime)>) {
        for entry in std::fs::read_dir(dir).expect("lists") {
            let path = entry.expect("an entry").path();
            let own = path.file_name().expect("a name").to_string_lossy().into_owned();
            if path.is_dir() {
                // A disk has folders of its own, which are not ours and may not be read.
                if own.starts_with("HARVEST backup ") || own == "documents" || own.len() == 2 {
                    walk(root, &path, out);
                }
            } else if own == "harvest.lock" || own.ends_with("-shm") {
                // Windows refuses to read a locked file: the name is enough.
                out.insert(path.strip_prefix(root).expect("under").to_string_lossy().replace('\\', "/"), (Vec::new(), SystemTime::UNIX_EPOCH));
            } else {
                let name = path.strip_prefix(root).expect("under").to_string_lossy().replace('\\', "/");
                let time = std::fs::metadata(&path).expect("metadata").modified().expect("a time");
                out.insert(name, (std::fs::read(&path).expect("reads"), time));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}
fn record_files(place: &Path) -> Vec<String> {
    tree(place).into_keys().filter(|n| n.ends_with(".harvest")).map(|n| n.rsplit('/').next().unwrap().to_owned()).collect()
}
fn sealed_files(place: &Path) -> Vec<PathBuf> {
    tree(place).into_keys().filter(|n| n.ends_with(".sealed")).map(|n| place.join(n)).collect()
}
fn place() -> tempfile::TempDir { tempfile::tempdir().expect("a place") }

#[test]
fn b1_a_backup_and_the_words_give_everything_back() {
    let home = Home::new();
    let mut hashes: Vec<[u8; 32]> = (0..30).map(|n| home.statement(n)).collect();
    home.answer_first(5);
    hashes.push(home.image(1));
    let target = place();
    let good = home.good(target.path(), T0);
    assert_eq!((good.at, good.length, good.copied, good.missing), (T0, home.model.borrow().records().len(), 31, 0));
    assert_eq!(Some(good.head), home.model.borrow().head_at(good.length));
    // The names say the time, the length and the head, and the sheet number.
    let files = record_files(target.path());
    let head: String = good.head[..4].iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(files, [format!("records 2026-01-15 120000 {:08} {head}.harvest", good.length)]);
    assert!(target.path().join(format!("HARVEST backup {}", home.id.sheet())).join(&files[0]).is_file());
    for file in sealed_files(target.path()) {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(file.parent().unwrap().file_name().unwrap().to_string_lossy(), name[..2]);
        assert_eq!(std::fs::read(&file).unwrap(), std::fs::read(home.dir.path().join("documents").join(&name)).unwrap());
    }
    assert!(!home.dir.path().join("backup.new").exists());

    let found = find(target.path());
    assert_eq!((found.len(), found[0].made, found[0].sheet.clone()), (1, T0, home.id.sheet()));
    assert_eq!(find(&target.path().join(format!("HARVEST backup {}", home.id.sheet()))), found, "the backup folder itself");
    let steps = RefCell::new(Vec::new());
    let fresh = Fresh::new();
    let done = fresh.vault.restore(&found, &home.words, &fresh.store, &|i, n| { steps.borrow_mut().push((i, n)); true }).expect("restores");
    assert!(!done.kept_live && !done.fault && done.missing == 0 && done.opened.sheet_ok && done.opened.key_saved);
    assert_eq!(steps.borrow().last(), Some(&(31, 31)));
    assert_eq!(export_of(&done.opened), home.export());
    for sha in hashes {
        assert!(done.opened.docs.get(&sha).expect("there").bytes == home.docs.get(&sha).expect("here").bytes);
    }
    assert!(check::all(&Model::open(done.opened.records).expect("opens")).expect("checks").is_empty());
    assert!(matches!(fresh.vault.start(&fresh.store), Ok(Start::Open(o)) if o.sheet_ok));
    assert!(fresh.vault.recover(&home.words, &Memory::default()).is_ok());
}

#[test]
fn b2_a_second_backup_copies_only_what_is_new() {
    let home = Home::new();
    for n in 0..5 { home.image(n); }
    let target = place();
    home.good(target.path(), T0);
    let before = tree(target.path());
    home.image(5);
    std::thread::sleep(std::time::Duration::from_millis(20));
    let good = home.good(target.path(), T0 + 60);
    assert_eq!(good.copied, 1);
    let after = tree(target.path());
    assert_eq!(after.len(), before.len() + 2);
    for (name, was) in &before {
        assert!(after.get(name) == Some(was), "{name} was touched");
    }
}

#[test]
fn b2_a_change_between_any_two_steps_does_no_harm() {
    let home = Home::new();
    for n in 0..4 { home.image(n); }
    let target = place();
    let seen = RefCell::new(BTreeMap::new());
    let steps = Cell::new(0);
    seen.borrow_mut().insert(home.model.borrow().records().len(), home.export());
    let go_on = || {
        steps.set(steps.get() + 1);
        home.category(&format!("made during the backup {}", steps.get()));
        seen.borrow_mut().insert(home.model.borrow().records().len(), home.export());
        true
    };
    let good = home.backup(target.path()).make(&home.records(), &home.docs, &home, "", T0, &go_on).expect("good");
    assert!(steps.get() >= 8, "{}", steps.get());
    let (_fresh, done) = restored(&find(target.path()), &home.words);
    assert_eq!(rows_of(&done.opened), good.length);
    assert!(seen.borrow()[&good.length] == export_of(&done.opened));
    assert_eq!(done.missing, 0);
}

#[test]
fn a_backup_that_is_stopped_at_any_step_says_so() {
    let home = Home::new();
    for n in 0..3 { home.image(n); }
    for stop in 0u32.. {
        let target = place();
        let left = Cell::new(stop);
        let go_on = || {
            let go = left.get() > 0;
            left.set(left.get().saturating_sub(1));
            go
        };
        match home.backup(target.path()).make(&home.records(), &home.docs, &home, "", T0, &go_on) {
            Ok(_) => {
                assert!(stop >= 8, "{stop}");
                break;
            }
            Err(e) => assert_eq!(e, BackupError::Stopped),
        }
        assert!(record_files(target.path()).is_empty(), "stop {stop}");
    }
}

#[test]
fn b5_a_lost_document_blocks_nothing() {
    let home = Home::new();
    let lost = home.image(1);
    for n in 2..5 { home.image(n); }
    // Gone here before the backup ever had it.
    let sealed_here: Vec<PathBuf> = std::fs::read_dir(home.dir.path().join("documents")).unwrap().map(|e| e.unwrap().path()).collect();
    let target = place();
    for path in &sealed_here {
        let bytes = std::fs::read(path).unwrap();
        std::fs::remove_file(path).unwrap();
        let is_it = home.docs.get(&lost).is_err();
        if is_it { break; }
        std::fs::write(path, bytes).unwrap();
    }
    let first = home.good(target.path(), T0);
    assert_eq!((first.copied, first.missing), (3, 1));
    for n in 1..4 {
        let good = home.good(target.path(), T0 + n);
        assert_eq!((good.copied, good.missing), (0, 1));
    }
    let (_fresh, done) = restored(&find(target.path()), &home.words);
    assert_eq!(done.missing, 1);
    assert_eq!(rows_of(&done.opened), first.length);
}

#[test]
fn a_document_lost_here_comes_back_from_the_backup() {
    let home = Home::new();
    let sha = home.image(1);
    let target = place();
    home.good(target.path(), T0);
    let backup = home.backup(target.path());
    assert!(backup.holds(&home.docs, &sha) && !backup.holds(&home.docs, &hash(b"never")));
    let here = std::fs::read_dir(home.dir.path().join("documents")).unwrap().next().unwrap().unwrap().path();
    // Fetched when asked for.
    std::fs::write(&here, b"spoiled").unwrap();
    assert_eq!(backup.fetch(&home.docs, &sha), Ok(true));
    assert!(home.docs.get(&sha).is_ok());
    assert_eq!(backup.fetch(&home.docs, &sha), Ok(true), "already good");
    assert_eq!(backup.fetch(&home.docs, &hash(b"never")), Ok(false));
    // And by the next backup when the file is gone.
    std::fs::remove_file(&here).unwrap();
    assert_eq!(home.good(target.path(), T0 + 1).missing, 0);
    assert!(home.docs.get(&sha).is_ok());
    // A damaged one here never replaces a good one there.
    std::fs::write(&here, b"spoiled, another size").unwrap();
    let there = sealed_files(target.path()).remove(0);
    let good_bytes = std::fs::read(&there).unwrap();
    assert_eq!(home.good(target.path(), T0 + 2).missing, 0);
    assert_eq!(std::fs::read(&there).unwrap(), good_bytes);
}

#[test]
fn b5_the_next_older_file_is_taken_when_the_newest_is_damaged() {
    let home = Home::new();
    home.image(1);
    let target = place();
    home.good(target.path(), T0);
    let older = home.export();
    home.category("Fuel");
    home.good(target.path(), T0 + DAY);
    let found = find(target.path());
    assert!(found.len() == 2 && found[0].made == T0 + DAY);
    let newest = std::fs::read(found[0].path()).unwrap();
    for spoiled in [Vec::new(), b"not a database".to_vec(), newest[..newest.len() / 2].to_vec()] {
        std::fs::write(found[0].path(), spoiled).unwrap();
        // The order given does not matter: the time in the name does.
        let back: Vec<Found> = found.iter().rev().cloned().collect();
        let (_fresh, done) = restored(&back, &home.words);
        assert!(export_of(&done.opened) == older && !done.fault);
    }
    // A damaged journal under good key rows: the words still come from it, the records from the older.
    std::fs::write(found[0].path(), &newest).unwrap();
    Connection::open(found[0].path()).unwrap().execute("UPDATE journal SET sealed=zeroblob(length(sealed)) WHERE seq=1", []).unwrap();
    let (_fresh, done) = restored(&found, &home.words);
    assert!(export_of(&done.opened) == older);
}

#[test]
fn b5_records_that_fail_their_check_are_restored_with_a_word_about_it() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::acquire(dir.path()).unwrap();
    let store = Memory::default();
    let pending = vault.begin().unwrap();
    let words = pending.words().join(" ");
    let opened = vault.finish(&pending, &words, false, &store).unwrap();
    let (mut records, docs) = (opened.records, opened.docs);
    // A category without a name and a kind.
    let node = |iri: &str| NamedNode::new(iri).unwrap();
    let nameless = |n: u8| Quad::new(
        node(&format!("https://github.com/TTTSNB/harvest/id/c/{}", "a".repeat(31) + &n.to_string())),
        node("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"),
        node("https://github.com/TTTSNB/harvest/ns#Category"),
        GraphName::from(node("https://github.com/TTTSNB/harvest/id/g/shared")),
    );
    let version = Quad::new(
        node("https://github.com/TTTSNB/harvest/id/records"),
        node("https://github.com/TTTSNB/harvest/ns#modelVersion"),
        lit::int(1),
        GraphName::from(node("https://github.com/TTTSNB/harvest/id/g/shared")),
    );
    records.commit(&Change { add: vec![version, nameless(1)], ..Default::default() }).unwrap();
    struct Still<'a>(&'a Records);
    impl Live for Still<'_> {
        fn head_at(&self, n: i64) -> Option<[u8; 32]> { self.0.head_at(n) }
        fn documents(&self) -> Vec<[u8; 32]> { Vec::new() }
        fn mend_slot(&self, _: SlotRow) -> bool { false }
    }
    let target = place();
    let id = id_of(dir.path());
    let path = dir.path().join(DB);
    let backup = Backup::at(target.path(), &id);
    backup.make(&path, &docs, &Still(&records), "", T0, &|| true).unwrap();
    records.commit(&Change { add: vec![nameless(2)], ..Default::default() }).unwrap();
    backup.make(&path, &docs, &Still(&records), "", T0 + 1, &|| true).unwrap();
    assert!(!backup.check(&path, &docs, &Still(&records), &|| true).unwrap().findings.is_empty());
    let (_fresh, done) = restored(&find(target.path()), &words);
    assert!(done.fault);
    assert_eq!(rows_of(&done.opened), 2, "the newest");
}

#[test]
fn b5_wrong_words_change_nothing() {
    let home = Home::new();
    home.image(1);
    let target = place();
    home.good(target.path(), T0);
    let found = find(target.path());
    let before = tree(target.path());
    let other = Home::new();
    let fresh = Fresh::new();
    assert_eq!(fresh.restore(&found, &other.words).err(), Some(VaultError::WrongCode));
    assert!(matches!(fresh.restore(&found, "one two").err(), Some(VaultError::Code(_))));
    assert_eq!(fresh.restore(&[], &home.words).err(), Some(VaultError::NoBackup));
    assert!(tree(target.path()) == before);
    assert_eq!(tree(fresh.dir.path()).into_keys().collect::<Vec<_>>(), ["harvest.lock"]);
    assert!(fresh.store.0.borrow().is_empty());
}

#[test]
fn b6_find_and_restore_change_nothing_and_need_no_right_to_write() {
    let home = Home::new();
    for n in 0..3 { home.image(n); }
    let target = place();
    home.good(target.path(), T0);
    let before = tree(target.path());
    let protect = |read_only: bool| {
        fn each(dir: &Path, read_only: bool) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() { each(&path, read_only); }
                let mut p = std::fs::metadata(&path).unwrap().permissions();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    p.set_mode(match (path.is_dir(), read_only) { (true, true) => 0o500, (true, false) => 0o700, (false, true) => 0o400, (false, false) => 0o600 });
                }
                #[cfg(not(unix))]
                p.set_readonly(read_only);
                std::fs::set_permissions(&path, p).unwrap();
            }
        }
        each(target.path(), read_only);
    };
    for read_only in [false, true] {
        if read_only { protect(true); }
        let found = find(target.path());
        let fresh = Fresh::new();
        let other = Home::new();
        assert_eq!(fresh.restore(&found, &other.words).err(), Some(VaultError::WrongCode));
        assert!(fresh.restore(&found, &home.words).is_ok());
        assert!(tree(target.path()) == before, "read only: {read_only}");
    }
    protect(false);
}

#[test]
fn b6_a_place_that_is_gone_or_goes_is_named_and_the_records_stay() {
    let home = Home::new();
    for n in 0..3 { home.image(n); }
    let parent = place();
    let gone = parent.path().join("not plugged in");
    assert_eq!(home.make(&gone, T0).err(), Some(BackupError::PlaceMissing));
    assert!(!gone.exists(), "a missing drive is never made on this disk");
    assert_eq!(Backup::find(&gone).err(), Some(BackupError::PlaceMissing));
    assert_eq!(home.backup(&gone).check(&home.records(), &home.docs, &home, &|| true).err(), Some(BackupError::PlaceMissing));
    let before = std::fs::read(home.records()).unwrap();
    for stop in 1..8u32 {
        let target = parent.path().join(format!("drive {stop}"));
        std::fs::create_dir(&target).unwrap();
        let left = Cell::new(stop);
        let go_on = || {
            left.set(left.get().saturating_sub(1));
            if left.get() == 0 && target.exists() { std::fs::remove_dir_all(&target).unwrap(); }
            true
        };
        let done = home.backup(&target).make(&home.records(), &home.docs, &home, "", T0, &go_on);
        assert_eq!(done.err(), Some(BackupError::PlaceMissing), "stop {stop}");
        assert!(!target.exists(), "stop {stop}");
        assert!(std::fs::read(home.records()).unwrap() == before);
    }
}

fn month_of(name: &str) -> String { name["records ".len()..][..7].to_owned() }

#[test]
fn b7_old_records_files_are_thinned_and_nothing_else() {
    let home = Home::new();
    home.image(1);
    let target = place();
    let folder = target.path().join(format!("HARVEST backup {}", home.id.sheet()));
    std::fs::create_dir(&folder).unwrap();
    let foreign = ["notes.txt", "records.harvest", "records 2020-01-01 000000 00000001 0000000.harvest", "records 2020-01-01 000000 00000001 00000000 (1).harvest", "records 2020-13-01 000000 00000001 00000000.harvest"];
    for name in foreign {
        std::fs::write(folder.join(name), b"not ours").unwrap();
    }
    let mut all = Vec::new();
    for i in 0..40 {
        home.good(target.path(), T0 + i * 11 * DAY);
        let new: Vec<String> = record_files(target.path()).into_iter().filter(|n| !foreign.contains(&n.as_str()) && !all.contains(n)).collect();
        assert_eq!(new.len(), 1, "backup {i}");
        all.extend(new);
    }
    all.sort();
    all.reverse();
    let mut expected: Vec<String> = all.iter().take(10).cloned().collect();
    let mut months: Vec<String> = Vec::new();
    for name in &all {
        if !months.contains(&month_of(name)) && months.len() < 12 {
            months.push(month_of(name));
            if !expected.contains(name) { expected.push(name.clone()); }
        }
    }
    expected.sort();
    let kept: Vec<String> = record_files(target.path()).into_iter().filter(|n| !foreign.contains(&n.as_str())).collect();
    assert_eq!(kept, expected);
    assert!(months.len() == 12 && expected.len() > 12);
    for name in foreign {
        assert_eq!(std::fs::read(folder.join(name)).unwrap(), b"not ours", "{name}");
    }
    assert_eq!(sealed_files(target.path()).len(), 1);
    // The clock a year back: the new file is still first, and is kept.
    let newest = find(target.path())[0].made;
    let good = home.good(target.path(), T0 - 365 * DAY);
    assert_eq!(good.at, newest + 1);
    assert_eq!(find(target.path())[0].made, newest + 1);
}

#[test]
fn b8_a_damaged_key_row_is_mended_before_the_copy() {
    let home = Home::new();
    home.image(1);
    let target = place();
    home.good(target.path(), T0);
    home.category("Fuel");
    home.damage_slot();
    home.good(target.path(), T0 + 1);
    assert!(home.vault.recover(&home.words, &Memory::default()).expect("the sheet works again").sheet_ok);
    let newest = find(target.path())[..1].to_vec();
    let (_fresh, done) = restored(&newest, &home.words);
    assert!(export_of(&done.opened) == home.export());
}

#[test]
fn b8_without_a_good_row_anywhere_no_file_is_written() {
    let home = Home::new();
    home.image(1);
    home.damage_slot();
    let target = place();
    assert_eq!(home.make(target.path(), T0).err(), Some(BackupError::NoSheet));
    assert!(tree(target.path()).is_empty());
    assert!(!home.dir.path().join("backup.new").exists());
}

#[test]
fn b9_a_restored_history_is_not_taken_for_the_old_one() {
    let home = Home::new();
    for n in 0..3 { home.category(&format!("first {n}")); }
    let target = place();
    let early = home.good(target.path(), T0);
    for n in 0..3 { home.category(&format!("then {n}")); }
    let late = home.good(target.path(), T0 + DAY);
    let found = find(target.path());
    let (fresh, done) = restored(&found[1..], &home.words);
    assert_eq!(rows_of(&done.opened), early.length);
    let other = Home { dir: fresh.dir, vault: fresh.vault, store: fresh.store, words: home.words.clone(), id: home.id, model: RefCell::new(Model::open(done.opened.records).unwrap()), docs: done.opened.docs, mint: RefCell::new(Counted(1 << 40)) };
    for n in 0..3 { other.category(&format!("new {n}")); }
    // The computer had nothing to look at, so its numbers leapt: one row more than the file.
    assert_eq!(other.model.borrow().records().len(), late.length + 1);
    assert_ne!(other.model.borrow().head_at(late.length), Some(late.head), "not backed up");
    // Made with a clock that lags.
    let new = other.good(target.path(), T0);
    assert_eq!(other.model.borrow().head_at(new.length), Some(new.head));
    let found = find(target.path());
    assert!(found.len() == 3 && found[0].made == new.at && new.at > late.at);
}

#[test]
fn b10_lost_keys_alone_cost_nothing_newer() {
    let home = Home::new();
    for n in 0..6 { home.statement(n); }
    let target = place();
    home.good(target.path(), T0);
    home.answer_first(5);
    let newer = home.export();
    home.damage_slot();
    home.store.0.borrow_mut().clear();
    let Home { dir, vault, model, words, docs, .. } = home;
    drop((model, docs));
    let store = Memory::default();
    let done = vault.restore(&find(target.path()), &words, &store, &|_, _| true).expect("restores");
    assert!(done.kept_live && !done.fault && done.missing == 0 && done.opened.sheet_ok && done.opened.key_saved);
    assert!(export_of(&done.opened) == newer);
    drop(done);
    assert!(matches!(vault.start(&store), Ok(Start::Open(o)) if o.sheet_ok));
    assert!(vault.recover(&words, &Memory::default()).expect("the sheet").sheet_ok);
    assert!(!tree(dir.path()).keys().any(|n| n.contains("set aside")));
}

#[test]
fn records_of_another_store_are_set_aside_not_lost() {
    let old = Home::new();
    old.category("old");
    let target = place();
    old.good(target.path(), T0);
    let here = Home::new();
    here.category("here");
    let kept = std::fs::read(here.records()).unwrap();
    let Home { dir, vault, model, docs, .. } = here;
    drop((model, docs));
    let done = vault.restore(&find(target.path()), &old.words, &Memory::default(), &|_, _| true).expect("restores");
    assert!(!done.kept_live && export_of(&done.opened) == old.export());
    assert!(std::fs::read(dir.path().join("records.harvest set aside 1")).unwrap() == kept);
}

#[test]
fn a_restore_can_be_stopped_and_taken_up_again() {
    let home = Home::new();
    for n in 0..3 { home.image(n); }
    let target = place();
    home.good(target.path(), T0);
    let fresh = Fresh::new();
    let found = find(target.path());
    let stopped = fresh.vault.restore(&found, &home.words, &fresh.store, &|i, _| i < 2);
    assert_eq!(stopped.err(), Some(VaultError::Stopped));
    assert_eq!(fresh.vault.start(&fresh.store).err(), Some(VaultError::RecordsGone));
    assert_eq!(fresh.vault.begin().err(), Some(VaultError::WrongState));
    let done = fresh.restore(&found, &home.words).expect("goes on");
    assert_eq!(done.missing, 0);
}

#[test]
fn a_set_aside_file_alone_is_not_a_first_run() {
    let fresh = Fresh::new();
    std::fs::write(fresh.dir.path().join("Records.harvest set aside 3"), b"x").unwrap();
    assert_eq!(fresh.vault.start(&fresh.store).err(), Some(VaultError::RecordsGone));
    assert_eq!(fresh.vault.begin().err(), Some(VaultError::WrongState));
    std::fs::remove_file(fresh.dir.path().join("Records.harvest set aside 3")).unwrap();
    // Copies that a crash left are removed.
    for name in ["backup.new", "restore.new"] {
        for ending in ["", "-wal", "-shm", "-journal"] {
            std::fs::write(fresh.dir.path().join(format!("{name}{ending}")), b"x").unwrap();
        }
    }
    assert!(matches!(fresh.vault.start(&fresh.store), Ok(Start::FirstRun)));
    assert_eq!(tree(fresh.dir.path()).into_keys().collect::<Vec<_>>(), ["harvest.lock"]);
}

#[test]
fn b11_a_bad_document_in_the_backup_is_found_and_mended() {
    let home = Home::new();
    for n in 0..45 { home.image(n); }
    let target = place();
    let mut good = home.good(target.path(), T0);
    let spoil = |path: &Path| {
        let time = std::fs::metadata(path).unwrap().modified().unwrap();
        let mut bytes = std::fs::read(path).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        std::fs::write(path, bytes).unwrap();
        std::fs::File::options().write(true).open(path).unwrap().set_modified(time).unwrap();
    };
    let files = sealed_files(target.path());
    for bad in [&files[0], &files[22], &files[44]] {
        let right = std::fs::read(bad).unwrap();
        spoil(bad);
        let mut mended = false;
        for run in 0..45 / 20 + 1 {
            good = home.backup(target.path()).make(&home.records(), &home.docs, &home, &good.next, T0 + 1 + i64::from(run), &|| true).unwrap();
            assert_eq!(good.missing, 0);
            mended |= std::fs::read(bad).unwrap() == right;
        }
        assert!(mended, "{}", bad.display());
        spoil(bad);
        let checked = home.backup(target.path()).check(&home.records(), &home.docs, &home, &|| true).unwrap();
        assert_eq!((checked.mended, checked.missing, checked.findings.len()), (1, 0, 0));
        assert_eq!(std::fs::read(bad).unwrap(), right);
    }
    // Lost in both places: the check says so.
    spoil(&files[3]);
    let name = files[3].file_name().unwrap();
    std::fs::remove_file(home.dir.path().join("documents").join(name)).unwrap();
    let checked = home.backup(target.path()).check(&home.records(), &home.docs, &home, &|| true).unwrap();
    assert_eq!((checked.mended, checked.missing), (0, 1));
    let stopped = home.backup(target.path()).check(&home.records(), &home.docs, &home, &|| false);
    assert_eq!(stopped.err(), Some(BackupError::Stopped));
}

#[test]
fn a_document_lost_here_is_fetched_by_the_check() {
    let home = Home::new();
    let sha = home.image(1);
    let target = place();
    home.good(target.path(), T0);
    for entry in std::fs::read_dir(home.dir.path().join("documents")).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap();
    }
    let checked = home.backup(target.path()).check(&home.records(), &home.docs, &home, &|| true).unwrap();
    assert_eq!((checked.mended, checked.missing), (1, 0));
    assert!(home.docs.get(&sha).is_ok());
}

#[test]
fn a_document_that_vanishes_from_the_backup_fails_it() {
    let home = Home::new();
    for n in 0..3 { home.image(n); }
    let target = place();
    let go_on = || {
        sealed_files(target.path()).iter().for_each(|f| std::fs::remove_file(f).unwrap());
        true
    };
    let done = home.backup(target.path()).make(&home.records(), &home.docs, &home, "", T0, &go_on);
    assert_eq!(done.err(), Some(BackupError::Io));
    assert!(record_files(target.path()).is_empty());
}

/// The newest records file is changed by `sql`, and restored from with the older one beside it.
fn restore_with_newest(sql: &str) -> (Home, Result<Restored, VaultError>, Fresh, tempfile::TempDir) {
    let home = Home::new();
    home.image(1);
    let target = place();
    home.good(target.path(), T0);
    home.category("Fuel");
    home.good(target.path(), T0 + DAY);
    let found = find(target.path());
    Connection::open(found[0].path()).unwrap().execute_batch(sql).unwrap();
    let fresh = Fresh::new();
    let done = fresh.restore(&found, &home.words);
    (home, done, fresh, target)
}

#[test]
fn a_damaged_key_row_in_the_newest_file_costs_nothing() {
    for sql in [
        "UPDATE keyslot SET body=zeroblob(117)",
        "DELETE FROM keyslot",
        // The row opens nothing, but looks like one that could.
        "UPDATE keyslot SET body=CAST(substr(body,1,116) || x'00' AS BLOB)",
        "UPDATE keyslot SET proof=zeroblob(16)",
    ] {
        let (home, done, fresh, _target) = restore_with_newest(sql);
        let done = done.unwrap_or_else(|e| panic!("{sql}: {e:?}"));
        assert!(export_of(&done.opened) == home.export(), "{sql}: the newest records");
        drop(done);
        assert!(fresh.vault.recover(&home.words, &Memory::default()).expect("the sheet").sheet_ok, "{sql}");
    }
}

#[test]
fn one_word_for_a_newer_version_is_a_damaged_file_and_is_named() {
    for sql in ["PRAGMA user_version=7", "UPDATE keyslot SET body=CAST(x'02' || substr(body,2) AS BLOB)"] {
        let (home, done, _fresh, target) = restore_with_newest(sql);
        let done = done.unwrap_or_else(|e| panic!("{sql}: {e:?}"));
        let found = find(target.path());
        assert_eq!(done.passed_over, [(found[0].clone(), Passed::Newer)], "{sql}");
        assert_eq!(done.used.as_ref(), Some(&found[1]), "{sql}");
        assert!(export_of(&done.opened) != home.export());
    }
}

#[test]
fn a_newer_version_that_two_things_say_is_believed() {
    let both = "PRAGMA user_version=7; UPDATE keyslot SET body=CAST(x'02' || substr(body,2) AS BLOB)";
    let (_home, done, fresh, _target) = restore_with_newest(both);
    assert_eq!(done.err(), Some(VaultError::Newer(7)));
    assert_eq!(tree(fresh.dir.path()).into_keys().collect::<Vec<_>>(), ["harvest.lock"]);
    // Two files that say it.
    let home = Home::new();
    home.image(1);
    let target = place();
    for n in 0..3 {
        home.good(target.path(), T0 + n * DAY);
    }
    let found = find(target.path());
    let claim = |f: &Found| Connection::open(f.path()).unwrap().execute_batch("PRAGMA user_version=7").unwrap();
    claim(&found[0]);
    claim(&found[1]);
    assert_eq!(Fresh::new().restore(&found, &home.words).err(), Some(VaultError::Newer(7)));
    // And when it is the only file, there is nothing else to take.
    assert_eq!(Fresh::new().restore(&found[..1], &home.words).err(), Some(VaultError::Newer(7)));
}

/// Review P2: one flipped bit in the header.
#[test]
fn review_p2_one_flipped_bit_in_the_newest_does_not_block_the_restore() {
    let home = Home::new();
    home.image(1);
    let target = place();
    home.good(target.path(), T0);
    let older = home.export();
    home.category("Fuel");
    home.good(target.path(), T0 + DAY);
    let found = find(target.path());
    let mut bytes = std::fs::read(found[0].path()).unwrap();
    bytes[63] ^= 0x02;
    std::fs::write(found[0].path(), &bytes).unwrap();
    let done = Fresh::new().restore(&found, &home.words).expect("the older one");
    assert!(export_of(&done.opened) == older);
    assert_eq!(done.passed_over, [(found[0].clone(), Passed::Newer)]);
}

/// The records file of `home` as it was after one change, with a backup made after three.
fn behind_the_backup() -> (Home, tempfile::TempDir, Vec<u8>) {
    let home = Home::new();
    home.image(1);
    let old = std::fs::read(home.records()).unwrap();
    home.image(2);
    home.image(3);
    let target = place();
    home.good(target.path(), T0);
    (home, target, old)
}
fn put_back(dir: &Path, records: &[u8]) {
    for ending in ["-wal", "-shm"] { let _ = std::fs::remove_file(dir.join(format!("{DB}{ending}"))); }
    std::fs::write(dir.join(DB), records).unwrap();
}

/// Review P1: records here that are whole but behind the backup.
#[test]
fn review_p1_records_here_that_are_behind_the_backup_give_way() {
    let (home, target, old) = behind_the_backup();
    let full = home.export();
    let Home { dir, vault, model, words, docs, .. } = home;
    drop((model, docs));
    put_back(dir.path(), &old);
    let store = Memory::default();
    let found = find(target.path());
    let done = vault.restore(&found, &words, &store, &|_, _| true).expect("restores");
    assert!(!done.kept_live && export_of(&done.opened) == full);
    assert_eq!(done.used.as_ref(), Some(&found[0]));
    assert!(std::fs::read(dir.path().join("records.harvest set aside 1")).unwrap() == old);
}

/// The two histories of one store: the words, the backup, and a folder that has gone its own way
/// from an older state. Here the records are longer and later than in the backup.
struct Apart { dir: tempfile::TempDir, vault: Vault, words: String, target: tempfile::TempDir, here: History, backup: History }

const LATER: i64 = 1_900_000_000;

/// One change, written an hour after the other records.
fn later(mut model: Model, label: &str, seed: u128, at: i64) -> Model {
    let mut mint = Counted(seed);
    let (_, built) = harvest_core::model::category_change(&model, label, CategoryKind::Expense, &mut Context { now: lit::Time(at), mint: &mut mint }).expect("builds");
    model.commit(built).expect("commits");
    model
}
fn history(records: &Records, last: i64) -> History {
    let rows = records.len();
    History { rows, head: records.head_at(rows).expect("a head"), last: Some(last), documents: None, made: None }
}
fn parted() -> Apart {
    let (home, target, old) = behind_the_backup();
    let backup = history(home.model.borrow().records(), NOW.0);
    let Home { dir, vault, model, words, docs, .. } = home;
    drop((model, docs));
    put_back(dir.path(), &old);
    let opened = vault.recover(&words, &Memory::default()).expect("opens");
    let model = Model::open(opened.records).expect("a model");
    let model = later(later(later(model, "one way", 1 << 40, LATER), "two ways", 1 << 41, LATER), "three", 1 << 42, LATER);
    let here = history(model.records(), NOW.0);
    drop(model);
    assert!(here.rows > backup.rows);
    Apart { dir, vault, words, target, here, backup }
}
fn without_logs(t: BTreeMap<String, (Vec<u8>, SystemTime)>) -> BTreeMap<String, (Vec<u8>, SystemTime)> {
    t.into_iter().filter(|(n, _)| !n.ends_with("-shm") && !n.ends_with("-wal")).collect()
}
impl Apart {
    fn answer(&self, side: Side, shown: &Shown, from: &[Found], store: &Memory) -> Result<Restored, VaultError> {
        self.vault.restore_parted(side, shown, from, &self.words, store, &|_, _| true)
    }
    fn shown(&self) -> Shown { Shown { here: Some(self.here), backup: self.backup } }
}

#[test]
fn records_that_have_gone_different_ways_are_left_for_him_to_choose() {
    let apart = parted();
    let before = without_logs(tree(apart.dir.path()));
    let store = Memory::default();
    let done = apart.vault.restore(&find(apart.target.path()), &apart.words, &store, &|_, _| true);
    let Some(VaultError::Parted { here, backup }) = done.err() else { panic!("expected Parted") };
    assert_eq!(here, apart.here);
    assert_eq!(backup, apart.backup);
    assert!(store.0.borrow().is_empty());
    assert!(without_logs(tree(apart.dir.path())) == before);
}

#[test]
fn r8_keeping_what_is_here_saves_the_key_and_mends_the_sheet() {
    let apart = parted();
    let db = Connection::open(apart.dir.path().join(DB)).expect("opens");
    db.execute("UPDATE keyslot SET proof=zeroblob(16)", []).expect("damaged");
    drop(db);
    let backup = tree(apart.target.path());
    let store = Memory::default();
    let done = apart.answer(Side::Here, &apart.shown(), &find(apart.target.path()), &store).expect("keeps");
    assert!(done.kept_live && done.used.is_none() && done.opened.sheet_ok && done.opened.key_saved);
    assert_eq!(history(&done.opened.records, NOW.0), apart.here);
    assert_eq!(store.0.borrow().len(), 1);
    assert!(tree(apart.target.path()) == backup);
    drop(done);
    // It opens with the saved key, and the sheet is whole again.
    let Ok(Start::Open(open)) = apart.vault.start(&store) else { panic!("opens") };
    assert!(open.sheet_ok);
}

#[test]
fn using_the_backup_sets_the_records_here_aside_and_deletes_nothing() {
    let apart = parted();
    let live = std::fs::read(apart.dir.path().join(DB)).unwrap();
    let backup = tree(apart.target.path());
    let found = find(apart.target.path());
    let done = apart.answer(Side::Backup, &apart.shown(), &found, &Memory::default()).expect("restores");
    assert!(!done.kept_live);
    assert_eq!(done.used.as_ref(), Some(&found[0]));
    assert_eq!(history(&done.opened.records, NOW.0), apart.backup);
    assert!(std::fs::read(apart.dir.path().join("records.harvest set aside 1")).unwrap() == live);
    assert!(tree(apart.target.path()) == backup);
}

#[test]
fn r7_figures_that_are_no_longer_true_are_asked_about_again() {
    let apart = parted();
    let before = without_logs(tree(apart.dir.path()));
    let found = find(apart.target.path());
    let now = VaultError::Parted { here: apart.here, backup: apart.backup };
    let other = |mut h: History| { h.head[0] ^= 1; h };
    let longer = |mut h: History| { h.rows += 1; h };
    for shown in [
        Shown { here: Some(other(apart.here)), backup: apart.backup },
        Shown { here: Some(longer(apart.here)), backup: apart.backup },
        Shown { here: Some(apart.here), backup: other(apart.backup) },
        Shown { here: Some(apart.here), backup: longer(apart.backup) },
        Shown { here: None, backup: apart.backup },
    ] {
        let store = Memory::default();
        assert_eq!(apart.answer(Side::Backup, &shown, &found, &store).err(), Some(now.clone()));
        assert!(store.0.borrow().is_empty());
        assert!(without_logs(tree(apart.dir.path())) == before);
    }
}

/// Makes a file or folder unreadable, or readable again. Moving it stays possible, as in life.
fn shut(path: &Path, closed: bool) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = match (closed, path.is_dir()) { (true, _) => 0o000, (_, true) => 0o700, _ => 0o600 };
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    #[cfg(windows)]
    {
        // Everyone, by number: the name depends on the language of Windows.
        let rule: &[&str] = if closed { &["/deny", "*S-1-1-0:(RD)"] } else { &["/remove:d", "*S-1-1-0"] };
        let done = std::process::Command::new("icacls").arg(path).args(rule).output().unwrap();
        assert!(done.status.success(), "icacls: {}", String::from_utf8_lossy(&done.stdout));
    }
}

/// The file he was shown cannot be read when he answers: no older state is put back instead.
#[test]
fn r7_the_shown_file_that_cannot_be_read_is_not_stood_in_for() {
    let home = Home::new();
    home.image(1);
    let target = place();
    home.good(target.path(), T0 - DAY);
    let old = std::fs::read(home.records()).unwrap();
    home.image(2);
    home.good(target.path(), T0);
    let Home { dir, vault, model, words, docs, .. } = home;
    drop((model, docs));
    put_back(dir.path(), &old);
    let opened = vault.recover(&words, &Memory::default()).expect("opens");
    drop(later(Model::open(opened.records).expect("a model"), "one way", 1 << 40, LATER));
    let found = find(target.path());
    let Some(VaultError::Parted { here, backup }) = vault.restore(&found, &words, &Memory::default(), &|_, _| true).err() else { panic!("expected Parted") };
    shut(found[0].path(), true);
    let before = without_logs(tree_of_records(dir.path()));
    let done = vault.restore_parted(Side::Backup, &Shown { here: Some(here), backup }, &found, &words, &Memory::default(), &|_, _| true);
    assert_eq!(done.err(), Some(VaultError::FileUnread { file: found[0].clone() }));
    assert!(without_logs(tree_of_records(dir.path())) == before);
    shut(found[0].path(), false);
}
/// The files of the records folder itself.
fn tree_of_records(dir: &Path) -> BTreeMap<String, (Vec<u8>, SystemTime)> {
    tree(dir).into_iter().filter(|(n, _)| n.starts_with(DB)).collect()
}

/// R10: `user_version` alone is damage.
#[test]
fn r10_one_flipped_version_bit_in_the_live_file_is_damage() {
    let (home, target, _old) = behind_the_backup();
    let full = home.export();
    let Home { dir, vault, model, words, docs, .. } = home;
    drop((model, docs));
    let mut bytes = std::fs::read(dir.path().join(DB)).unwrap();
    bytes[63] ^= 0x02;
    put_back(dir.path(), &bytes);
    let store = Memory::default();
    assert_eq!(vault.start(&store).err(), Some(VaultError::Damaged));
    assert_eq!(vault.recover(&words, &store).err(), Some(VaultError::Damaged));
    let done = vault.restore(&find(target.path()), &words, &store, &|_, _| true).expect("restores");
    assert!(!done.kept_live && export_of(&done.opened) == full);
    assert!(std::fs::read(dir.path().join("records.harvest set aside 1")).unwrap() == bytes);
}

#[test]
fn r10_a_newer_key_row_alone_is_damage_and_both_together_are_newer() {
    let (home, target, _old) = behind_the_backup();
    let Home { dir, vault, model, words, docs, .. } = home;
    drop((model, docs));
    let sql = |text: &str| {
        let db = Connection::open(dir.path().join(DB)).expect("opens");
        db.execute_batch(text).expect("changed");
    };
    sql("UPDATE keyslot SET body = CAST(x'09' || substr(body, 2) AS BLOB)");
    let store = Memory::default();
    assert_eq!(vault.start(&store).err(), Some(VaultError::NoKeyPossible));
    assert_eq!(vault.recover(&words, &store).err(), Some(VaultError::NoKeyPossible));
    sql("PRAGMA user_version = 3");
    assert_eq!(vault.start(&store).err(), Some(VaultError::Newer(3)));
    let found = find(target.path());
    assert_eq!(vault.restore(&found, &words, &store, &|_, _| true).err(), Some(VaultError::Newer(3)));
}

/// R9: records here that stay unreadable are set aside only when he says so.
#[test]
fn r9_unreadable_records_here_are_set_aside_only_on_his_word() {
    let (home, target, _old) = behind_the_backup();
    let held = history(home.model.borrow().records(), NOW.0);
    let full = home.export();
    let Home { dir, vault, model, words, docs, .. } = home;
    drop((model, docs));
    let live = std::fs::read(dir.path().join(DB)).unwrap();
    shut(&dir.path().join(DB), true);
    let found = find(target.path());
    let store = Memory::default();
    let done = vault.restore(&found, &words, &store, &|_, _| true);
    assert_eq!(done.err(), Some(VaultError::LiveUnread { backup: held }));
    assert!(store.0.borrow().is_empty());
    let shown = Shown { here: None, backup: held };
    let kept = vault.restore_parted(Side::Here, &shown, &found, &words, &store, &|_, _| true);
    assert_eq!(kept.err(), Some(VaultError::Unread));
    let done = vault.restore_parted(Side::Backup, &shown, &found, &words, &store, &|_, _| true).expect("restores");
    assert!(export_of(&done.opened) == full);
    let aside = dir.path().join("records.harvest set aside 1");
    shut(&aside, false);
    assert!(std::fs::read(aside).unwrap() == live);
}

/// R9: a document that stays unreadable here while the backup has a good one.
#[test]
fn r9_an_unreadable_document_is_set_aside_and_fetched() {
    for by_check in [false, true] {
        let home = Home::new();
        let sha = home.image(1);
        let target = place();
        home.good(target.path(), T0);
        let folder = home.dir.path().join("documents");
        let file = std::fs::read_dir(&folder).unwrap().next().unwrap().unwrap().path();
        let bytes = std::fs::read(&file).unwrap();
        shut(&file, true);
        // Never silent, though the sizes are the same.
        let good = home.good(target.path(), T0 + 60);
        assert_eq!((good.unread, good.missing), (1, 0));
        if by_check {
            let checked = home.backup(target.path()).check(&home.records(), &home.docs, &home, &|| true).expect("checks");
            assert_eq!((checked.mended, checked.missing, checked.unread), (1, 0, 0));
        } else {
            assert_eq!(home.backup(target.path()).fetch(&home.docs, &sha), Ok(true));
        }
        assert!(home.docs.get(&sha).is_ok());
        let others: Vec<PathBuf> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).filter(|p| *p != file).collect();
        assert_eq!(others.len(), 1, "the file that could not be read is kept");
        shut(&others[0], false);
        assert!(std::fs::read(&others[0]).unwrap() == bytes);
        assert_eq!(home.good(target.path(), T0 + 120).unread, 0);
    }
}

#[test]
fn r9_an_unreadable_document_the_backup_lacks_is_left_where_it_is() {
    let home = Home::new();
    let target = place();
    home.good(target.path(), T0);
    let sha = home.image(1);
    let folder = home.dir.path().join("documents");
    let file = std::fs::read_dir(&folder).unwrap().next().unwrap().unwrap().path();
    shut(&file, true);
    assert_eq!(home.backup(target.path()).fetch(&home.docs, &sha), Err(BackupError::Unread));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    assert!(file.exists());
    assert_eq!(home.good(target.path(), T0 + 60).unread, 1);
}

/// R11: another computer may be writing to the same backup folder now.
#[test]
fn r11_unfinished_files_of_others_are_removed_only_after_a_day() {
    let home = Home::new();
    home.image(1);
    let target = place();
    home.good(target.path(), T0);
    let folder = target.path().join(format!("HARVEST backup {}", home.id.sheet()));
    let part = folder.join("documents").join("ab");
    std::fs::create_dir_all(&part).unwrap();
    let mark = "0123456789abcdef00000000";
    let age = |path: &Path, hours: u64| {
        std::fs::write(path, b"half a file").unwrap();
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - std::time::Duration::from_secs(hours * 3_600)).unwrap();
    };
    let records = |hours: u32| folder.join(format!("records 2026-01-15 1200{hours} 00000001 00000000.{mark}.new"));
    let document = |first: &str| part.join(format!("ab{}.{mark}.new", first.repeat(62)));
    let (old, young) = ([records(25), document("1")], [records(23), document("2")]);
    for path in &old { age(path, 25); }
    for path in &young { age(path, 23); }
    home.good(target.path(), T0 + 60);
    assert!(old.iter().all(|p| !p.exists()));
    assert!(young.iter().all(|p| p.exists()));
    assert_eq!(tree(target.path()).keys().filter(|n| n.ends_with(".new")).count(), 2);
}

/// Review P3: the same file put by four threads at once.
#[test]
fn review_p3_puts_of_the_same_file_at_once() {
    let home = Home::new();
    let docs = home.docs.clone();
    for round in 0..30u32 {
        let bytes: Vec<u8> = (0..6_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761).wrapping_add(round) >> 13) as u8).collect();
        let sha = hash(&bytes);
        let barrier = Arc::new(std::sync::Barrier::new(4));
        let threads: Vec<_> = (0..4).map(|t| {
            let (docs, barrier, bytes) = (docs.clone(), barrier.clone(), bytes.clone());
            std::thread::spawn(move || {
                barrier.wait();
                docs.put(&sha, bytes, &format!("name {t}.pdf"), 1)
            })
        }).collect();
        for thread in threads {
            assert_eq!(thread.join().unwrap(), Ok(()), "round {round}");
        }
        assert!(docs.get(&sha).is_ok(), "round {round}");
    }
    let left = std::fs::read_dir(home.dir.path().join("documents")).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".new")).count();
    assert_eq!(left, 0);
}

/// A damaged file is looked at, never opened for writing.
#[test]
fn a_start_writes_nothing_to_damaged_records() {
    for damage in ["UPDATE journal SET sealed=zeroblob(length(sealed)) WHERE seq=2", "DELETE FROM journal WHERE seq=2", "PRAGMA journal_mode=DELETE; DELETE FROM head"] {
        let home = Home::new();
        home.category("one");
        home.category("two");
        let Home { dir, vault, store, model, docs, .. } = home;
        drop((model, docs));
        Connection::open(dir.path().join(DB)).unwrap().execute_batch(damage).unwrap();
        let state = || [DB, "records.harvest-wal"].map(|n| std::fs::read(dir.path().join(n)).ok().filter(|b| !b.is_empty()));
        let before = state();
        assert_eq!(vault.start(&store).err(), Some(VaultError::Damaged), "{damage}");
        assert!(state() == before, "{damage}");
        assert_eq!(vault.recover("abandon amount liar amount expire adjust cage coach", &store).err(), Some(VaultError::WrongCode));
    }
}

#[test]
fn the_check_goes_past_a_damaged_records_file_and_says_so() {
    let home = Home::new();
    let sha = home.image(1);
    let target = place();
    home.good(target.path(), T0);
    home.good(target.path(), T0 + DAY);
    let found = find(target.path());
    std::fs::write(found[0].path(), b"not a database").unwrap();
    sealed_files(target.path()).iter().for_each(|f| std::fs::remove_file(f).unwrap());
    let checked = home.backup(target.path()).check(&home.records(), &home.docs, &home, &|| true).expect("checked");
    assert_eq!((checked.mended, checked.findings.len()), (1, 0));
    assert_eq!(checked.damaged, found[..1]);
    assert!(home.backup(target.path()).holds(&home.docs, &sha));
    // With no file that opens, the documents are mended all the same.
    std::fs::write(found[1].path(), b"not a database").unwrap();
    sealed_files(target.path()).iter().for_each(|f| std::fs::remove_file(f).unwrap());
    assert_eq!(home.backup(target.path()).check(&home.records(), &home.docs, &home, &|| true).err(), Some(BackupError::Records));
    assert!(home.backup(target.path()).holds(&home.docs, &sha));
}

#[test]
fn files_of_a_folder_copied_inside_do_not_count_against_his_own() {
    let home = Home::new();
    home.image(1);
    let target = place();
    let inner = target.path().join(format!("HARVEST backup {}", home.id.sheet())).join("HARVEST backup 0000-0000");
    std::fs::create_dir_all(&inner).unwrap();
    for i in 0..9 {
        home.good(target.path(), T0 + i * DAY);
    }
    for n in 0..10 {
        std::fs::write(inner.join(format!("records 2026-02-{:02} 000000 00000001 00000000.harvest", n + 1)), b"copied").unwrap();
    }
    home.good(target.path(), T0 + 9 * DAY);
    let own = record_files(target.path()).into_iter().filter(|n| !n.ends_with("00000001 00000000.harvest")).count();
    assert_eq!(own, 10);
}

/// Folders that may not be read, beside and inside the backup, stop nothing.
#[test]
fn what_is_not_ours_is_not_read_and_cannot_fail_anything() {
    let home = Home::new();
    for n in 0..3 { home.image(n); }
    let target = place();
    home.good(target.path(), T0);
    let folder = target.path().join(format!("HARVEST backup {}", home.id.sheet()));
    let closed = [
        target.path().join("System Volume Information"),
        target.path().join("HARVEST backup 0000-0000"),
        folder.join("private"),
        folder.join("documents").join("zz"),
    ];
    let all = |to: bool| closed.iter().for_each(|d| shut(d, to));
    closed.iter().for_each(|d| std::fs::create_dir(d).unwrap());
    all(true);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        assert_eq!(Backup::find(target.path()).expect("finds").len(), 1);
        for i in 1..12 {
            home.good(target.path(), T0 + i);
        }
        home.backup(target.path()).check(&home.records(), &home.docs, &home, &|| true).expect("checks");
        let found = find(target.path());
        assert_eq!(restored(&found, &home.words).1.missing, 0);
    }));
    all(false);
    outcome.expect("nothing fails");
}

/// Damages the journal of a records file and leaves its key rows.
fn spoil_journal(path: &Path) {
    Connection::open(path).unwrap().execute("UPDATE journal SET sealed=zeroblob(length(sealed)) WHERE seq=1", []).unwrap();
}

#[test]
fn a_backup_whose_records_all_fail_to_load_gives_keys_only() {
    let home = Home::new();
    home.image(1);
    let target = place();
    home.good(target.path(), T0);
    let found = find(target.path());
    spoil_journal(found[0].path());
    // Nothing to restore from on an empty computer.
    assert_eq!(Fresh::new().restore(&found, &home.words).err(), Some(VaultError::Damaged));
    // With the records still here, only the keys were lost.
    let here = home.export();
    let Home { dir: _dir, vault, model, words, docs, .. } = home;
    drop((model, docs));
    let done = vault.restore(&found, &words, &Memory::default(), &|_, _| true).expect("keeps them");
    assert!(done.kept_live && export_of(&done.opened) == here);
    assert_eq!(done.passed_over, [(found[0].clone(), Passed::Damaged)]);
}

#[test]
fn records_with_a_rollback_journal_beside_them_still_open() {
    let home = Home::new();
    home.category("one");
    let export = home.export();
    let Home { dir, vault, store, model, words, docs, .. } = home;
    drop((model, docs));
    std::fs::write(dir.path().join("records.harvest-journal"), b"").unwrap();
    let Ok(Start::Open(opened)) = vault.start(&store) else { panic!("open") };
    assert!(export_of(&opened) == export);
    drop(opened);
    std::fs::write(dir.path().join("records.harvest-journal"), b"").unwrap();
    assert!(export_of(&vault.recover(&words, &Memory::default()).expect("opens")) == export);
}

// ---- end of the review's cases ----

#[test]
fn a_backup_whose_records_are_of_a_newer_version_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::acquire(dir.path()).unwrap();
    let pending = vault.begin().unwrap();
    let words = pending.words().join(" ");
    let opened = vault.finish(&pending, &words, false, &Memory::default()).unwrap();
    let (mut records, docs) = (opened.records, opened.docs);
    let node = |iri: &str| NamedNode::new(iri).unwrap();
    let version = Quad::new(
        node("https://github.com/TTTSNB/harvest/id/records"),
        node("https://github.com/TTTSNB/harvest/ns#modelVersion"),
        lit::int(99),
        GraphName::from(node("https://github.com/TTTSNB/harvest/id/g/shared")),
    );
    records.commit(&Change { add: vec![version], ..Default::default() }).unwrap();
    struct Still<'a>(&'a Records);
    impl Live for Still<'_> {
        fn head_at(&self, n: i64) -> Option<[u8; 32]> { self.0.head_at(n) }
        fn documents(&self) -> Vec<[u8; 32]> { Vec::new() }
        fn mend_slot(&self, _: SlotRow) -> bool { false }
    }
    let target = place();
    Backup::at(target.path(), &id_of(dir.path())).make(&dir.path().join(DB), &docs, &Still(&records), "", T0, &|| true).unwrap();
    assert_eq!(Fresh::new().restore(&find(target.path()), &words).err(), Some(VaultError::Newer(99)));
}

// ---- the committed backup ----

/// The words of the known answer in `W0-shell` section 8.
const FIXTURE_WORDS: &str = "abandon amount liar amount expire adjust cage coach";
fn fixtures() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/backup-1") }

fn summary(opened: &Opened) -> String { summary_of(&export_of(opened), &opened.docs) }
fn summary_of(model_export: &str, docs: &Docs) -> String {
    let mut lines = vec![format!("graph {}", hex(&hash(model_export.as_bytes())))];
    let mut documents: Vec<String> = model_export
        .lines()
        .filter(|l| l.contains("ns#Document>"))
        .filter_map(|l| DocumentId::parse(l.strip_prefix('<')?.split_once('>')?.0))
        .map(|id| {
            let sealed = docs.get(&id.sha256()).expect("the document opens");
            format!("document {}", hex(&hash(&sealed.bytes)))
        })
        .collect();
    documents.sort();
    lines.extend(documents);
    lines.join("\n") + "\n"
}
fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }

/// B12: no later version may change what is committed; a new form gets `backup-2` beside it.
#[test]
fn b12_the_committed_backup_still_opens() {
    let found = find(&fixtures());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].sheet, "1111-1111");
    let (_fresh, done) = restored(&found, FIXTURE_WORDS);
    assert!(done.missing == 0 && !done.fault);
    let expected = std::fs::read_to_string(fixtures().join("expected.txt")).expect("the hashes");
    assert_eq!(summary(&done.opened), expected);
    assert_eq!(expected.lines().count(), 4);
}

/// Would fail if records stored by an earlier version showed no detail of a payment, or lost the
/// place of its values on the paper.
#[test]
fn every_payment_of_the_committed_backup_has_its_detail() {
    let (_fresh, done) = restored(&find(&fixtures()), FIXTURE_WORDS);
    let model = harvest_core::model::Model::open(done.opened.records).expect("opens");
    let today = harvest_core::read::Date { year: 2026, month: 1, day: 5 };
    let books = harvest_core::file::ledger::Books::open(model, today).expect("works out");
    let rows = books.ledger().rows(2025);
    assert_eq!(rows.len(), 1);
    for row in rows {
        let files = books.on_paper(&row.id).expect("the files");
        assert_eq!(files.len(), 1);
        assert!(files[0].whole.is_some() && files[0].amount_at.is_some() && files[0].read.is_some(), "{:?}", files[0]);
        assert!(books.history(&row.id).expect("the history").is_empty());
    }
}

// ---- run by name in CI: across systems, and the first steps on Windows ----

fn from_env(name: &str) -> PathBuf { PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("set {name}"))) }

/// A backup of invented data, with the words and hashes beside it, for the other system to open.
#[test]
#[ignore = "run by CI"]
fn ci_make_a_backup() {
    let out = from_env("HARVEST_BACKUP_OUT");
    std::fs::create_dir_all(&out).unwrap();
    let home = Home::new();
    for n in 0..6 { home.statement(n); }
    home.answer_first(3);
    for n in 0..3 { home.image(n); }
    home.good(&out, T0);
    std::fs::write(out.join("words.txt"), &home.words).unwrap();
    // From the records that were backed up, not from a restore by the same code.
    std::fs::write(out.join("expected.txt"), summary_of(&home.export(), &home.docs)).unwrap();
}

/// Also run on a write-protected disk: `find` and restore need no right to write there.
#[test]
#[ignore = "run by CI"]
fn ci_restore_a_backup() {
    let from = from_env("HARVEST_BACKUP_IN");
    if std::env::var_os("HARVEST_PROTECTED").is_some() {
        assert!(std::fs::write(from.join("probe"), b"x").is_err(), "the disk is not protected");
    }
    let words = std::fs::read_to_string(from.join("words.txt")).expect("the words");
    let before = tree(&from);
    let (_fresh, done) = restored(&find(&from), &words);
    assert!(done.missing == 0 && !done.fault);
    assert_eq!(summary(&done.opened), std::fs::read_to_string(from.join("expected.txt")).expect("the hashes"));
    assert!(tree(&from) == before);
}

fn memory_mb() -> Option<u64> {
    let id = std::process::id();
    let (program, args, unit) = if cfg!(windows) {
        ("powershell", vec!["-NoProfile".to_owned(), "-Command".to_owned(), format!("(Get-Process -Id {id}).PeakWorkingSet64")], 1 << 20)
    } else {
        ("ps", vec!["-o".to_owned(), "rss=".to_owned(), "-p".to_owned(), id.to_string()], 1 << 10)
    };
    let out = std::process::Command::new(program).args(args).output().ok()?;
    String::from_utf8(out.stdout).ok()?.trim().parse::<u64>().ok().map(|n| n / unit)
}

/// One backup at the S1 size while commits go on: time, memory, longest wait of a commit.
#[test]
#[ignore = "a measurement, run by hand in CI with --release"]
fn windows_a_backup_cycle_at_s1_size() {
    use oxigraph::model::Literal;
    use std::sync::{atomic::{AtomicBool, Ordering}, Mutex};
    use std::time::Instant;
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::acquire(dir.path()).unwrap();
    let pending = vault.begin().unwrap();
    let words = pending.words().join(" ");
    let opened = vault.finish(&pending, &words, false, &Memory::default()).unwrap();
    let (mut records, docs) = (opened.records, opened.docs);
    let change = |row: u32| Change {
        add: (0..70u32).map(|n| {
            // Hashes do not compress, as ids and figures hardly do.
            let part = |what: u64| hex(&hash(&(u64::from(row) * 70 + u64::from(n) + (what << 32)).to_be_bytes()));
            let subject = NamedNode::new(format!("https://example.org/{}", part(0))).unwrap();
            Quad::new(subject, NamedNode::new("https://example.org/says").unwrap(), Literal::from(part(1)), GraphName::DefaultGraph)
        }).collect(),
        ..Default::default()
    };
    for row in 0..7_143 { records.commit(&change(row)).unwrap(); }
    struct Shared<'a>(&'a Mutex<Records>);
    impl Live for Shared<'_> {
        fn head_at(&self, n: i64) -> Option<[u8; 32]> { self.0.lock().unwrap().head_at(n) }
        fn documents(&self) -> Vec<[u8; 32]> { Vec::new() }
        fn mend_slot(&self, _: SlotRow) -> bool { false }
    }
    let records = Mutex::new(records);
    let id = id_of(dir.path());
    let target = place();
    let done = AtomicBool::new(false);
    let size = std::fs::metadata(dir.path().join(DB)).unwrap().len();
    let (taken, commits, longest) = std::thread::scope(|scope| {
        let committer = scope.spawn(|| {
            let (mut commits, mut longest) = (0u32, std::time::Duration::ZERO);
            while !done.load(Ordering::Relaxed) {
                let start = Instant::now();
                records.lock().unwrap().commit(&change(10_000 + commits)).unwrap();
                longest = longest.max(start.elapsed());
                commits += 1;
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            (commits, longest)
        });
        let start = Instant::now();
        let good = Backup::at(target.path(), &id).make(&dir.path().join(DB), &docs, &Shared(&records), "", T0, &|| true);
        let taken = start.elapsed();
        done.store(true, Ordering::Relaxed);
        let (commits, longest) = committer.join().unwrap();
        good.expect("a good backup");
        (taken, commits, longest)
    });
    println!("S1 backup: records {} MB, {taken:?}, {commits} commits beside it, longest {longest:?}, memory {:?} MB", size >> 20, memory_mb());
}

/// A backup to a FAT32 or exFAT disk, with 10,000 sealed files; set-up there without hard links.
#[test]
#[ignore = "run by hand in CI on a virtual disk"]
fn windows_a_disk_without_hard_links() {
    let disk = from_env("HARVEST_DISK");
    let probe = disk.join("probe");
    std::fs::write(&probe, b"x").unwrap();
    assert!(std::fs::hard_link(&probe, disk.join("probe 2")).is_err(), "this disk has hard links");
    std::fs::remove_file(&probe).unwrap();
    let records = disk.join("records");
    std::fs::create_dir(&records).unwrap();
    let vault = Vault::acquire(&records).unwrap();
    let pending = vault.begin().unwrap();
    vault.finish(&pending, &pending.words().join(" "), false, &Memory::default()).expect("set up without hard links");
    let home = Home::new();
    for n in 0..10_000 { home.image(n); }
    let start = std::time::Instant::now();
    let good = home.good(&disk, T0);
    assert_eq!((good.copied, good.missing), (10_000, 0));
    println!("10,000 documents written in {:?}", start.elapsed());
    let again = home.good(&disk, T0 + 1);
    assert_eq!((again.copied, again.missing), (0, 0));
}

// ---- measurements, run by hand ----

/// What a normal start takes on 12,000 charges. `--release --ignored --nocapture`.
#[test]
#[ignore = "a measurement: builds 12,000 charges"]
fn measure_start_at_12000_charges() {
    let home = Home::new();
    for n in 0..200u32 {
        let (card_number, index) = (n / 50, n % 50);
        let (year, month) = (2015 + (index / 12) as i32, 1 + (index % 12) as u8);
        let opening = if month == 1 { (year - 1, 12, 21) } else { (year, month - 1, 21) };
        let lines: Vec<Ln> = (0..60u32).map(|i| {
            let mut line = on(i64::from(100 + (card_number * 977 + index * 131 + i * 37) % 4_000), (year, month, 1 + (i % 19) as u8));
            line.description = vec![format!("INVENTED MERCHANT {i}"), "SPRINGFIELD".into()];
            line.reference = Some(format!("{card_number:02}{index:05}{i:05}"));
            line
        }).collect();
        let reading = card(&format!("{}", 1111 * (card_number + 1)), Some(opening), (year, month, 20), &lines);
        let mut sha256 = [0; 32];
        sha256[..4].copy_from_slice(&n.to_be_bytes());
        let file = File { sha256, name: "statement.pdf", bytes: 90_000, media_type: "application/pdf", pages: Some(3) };
        let account = if index == 0 { Account::New } else { Account::ByRule };
        let intake = Intake { file, reading: &reading, account, pairs: &[], accepted: None, click: None };
        let built = harvest_core::model::statement_change(&home.model.borrow(), &intake, &mut Context { now: NOW, mint: &mut *home.mint.borrow_mut() }).expect("builds").expect("new");
        home.model.borrow_mut().commit(built).expect("commits");
    }
    let quads = home.model.borrow().records().store().len().expect("a length");
    let Home { dir, vault, store, model, docs, .. } = home;
    drop((model, docs));
    let mut times: Vec<std::time::Duration> = (0..11).map(|_| {
        let start = std::time::Instant::now();
        let started = vault.start(&store).expect("starts");
        let taken = start.elapsed();
        assert!(matches!(started, Start::Open(_)));
        taken
    }).collect();
    times.sort_unstable();
    let size = std::fs::metadata(dir.path().join(DB)).unwrap().len() >> 20;
    println!("start: {quads} quads, {size} MB, median {:?}, fastest {:?}", times[5], times[0]);
}

/// The memory a backup of one 100 MB document takes: run once to set up `HARVEST_MEMORY_DIR`,
/// then again under `/usr/bin/time -l`.
#[test]
#[ignore = "a measurement"]
fn measure_memory_of_one_large_document() {
    let at = from_env("HARVEST_MEMORY_DIR");
    let (records, target) = (at.join("records"), at.join("target"));
    if !at.join("words").exists() {
        std::fs::create_dir_all(&target).unwrap();
        let vault = Vault::acquire(&records).unwrap();
        let pending = vault.begin().unwrap();
        let words = pending.words().join(" ");
        let opened = vault.finish(&pending, &words, false, &Memory::default()).unwrap();
        let mut model = Model::open(opened.records).unwrap();
        let bytes = vec![7u8; 100_000_000];
        let sha256 = hash(&bytes);
        opened.docs.put(&sha256, bytes, "large.pdf", 0).unwrap();
        let file = File { sha256, name: "large.pdf", bytes: 100_000_000, media_type: "application/pdf", pages: None };
        let built = harvest_core::model::store_change(&model, &file, &mut Context { now: NOW, mint: &mut Counted::default() }).unwrap().unwrap();
        model.commit(built).unwrap();
        std::fs::write(at.join("words"), words).unwrap();
        return;
    }
    let vault = Vault::acquire(&records).unwrap();
    let opened = vault.recover(&std::fs::read_to_string(at.join("words")).unwrap(), &Memory::default()).unwrap();
    let model = RefCell::new(Model::open(opened.records).unwrap());
    struct Of<'a>(&'a RefCell<Model>);
    impl Live for Of<'_> {
        fn head_at(&self, n: i64) -> Option<[u8; 32]> { self.0.borrow().head_at(n) }
        fn documents(&self) -> Vec<[u8; 32]> { self.0.borrow().documents().iter().map(|d| d.id.sha256()).collect() }
        fn mend_slot(&self, _: SlotRow) -> bool { false }
    }
    let good = Backup::at(&target, &id_of(&records)).make(&records.join(DB), &opened.docs, &Of(&model), "", T0, &|| true).unwrap();
    assert_eq!(good.missing, 0);
}
