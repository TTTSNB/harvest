//! Where the records live: one holder at a time, first run, the normal start and recovery.
//!
//! The data key sits in two slots. Slot 1 is the raw key in the system credential store
//! (`SecretStore`). Slot 2 is in the records file, wrapped by the recovery code. A records file
//! only gets its name once both slots are written and slot 2 has been proved to open it.
use crate::graph::{self, Records};
use crate::journal::{self, DataKey, Journal};
use crate::recovery::{CodeError, RecoveryCode};
use crate::slot::{self, SlotError, StoreId};
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};
use rusqlite::{config::DbConfig, ffi::ErrorCode, params, Connection, OpenFlags, OptionalExtension};
use std::{ffi::OsString, fs::{self, File, TryLockError}, io, path::{Path, PathBuf}, time::Duration};

const DB: &str = "records.harvest";
const WAL: &str = "records.harvest-wal";
const NEW: &str = "records.harvest.new";
const NEW_WAL: &str = "records.harvest.new-wal";
/// What an unfinished set-up can leave. Matched exactly: `records.harvest-wal` holds committed changes.
const UNFINISHED: [&str; 4] = [NEW, NEW_WAL, "records.harvest.new-shm", "records.harvest.new-journal"];
const FORMAT: i64 = 1;
const WAITS: u32 = 15;
const WAIT: Duration = Duration::from_millis(200);

pub trait SecretStore {
    /// `Ok(None)` only for "no such entry".
    fn load(&self, id: &StoreId) -> Result<Option<DataKey>, StoreError>;
    fn save(&self, id: &StoreId, key: &DataKey) -> Result<(), StoreError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    #[error("the credential store is locked or refused")]
    Unavailable,
    #[error("the stored key has the wrong length")]
    Malformed,
}

/// Why the recovery code is needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why { Missing, Mismatch, Unavailable }

// Boxing `Opened` would change the interface to spare a few bytes on a value made once per start.
#[allow(clippy::large_enum_variant)]
pub enum Start { FirstRun, NeedsCode { why: Why, sheet: String }, Open(Opened) }

pub struct Opened {
    pub records: Records,
    /// False when the recovery sheet can no longer open these records.
    pub sheet_ok: bool,
    /// False when the key could not be put back in the credential store.
    pub key_saved: bool,
}

/// A set-up that has not been typed back yet. In memory only.
pub struct Pending { key: DataKey, code: RecoveryCode, id: StoreId, ask: u8 }
impl Pending {
    pub fn words(&self) -> [&'static str; 8] { self.code.words() }
    pub fn sheet(&self) -> String { self.id.sheet() }
    /// The pair to type back after printing, 1 to 4.
    pub fn ask(&self) -> u8 { self.ask }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VaultError {
    #[error("the records are already open elsewhere")]
    Busy,
    #[error("the records were made by a newer version (format {0})")]
    Newer(i64),
    #[error("the records file is damaged")]
    Damaged,
    #[error("nothing on this computer can open the records")]
    NoKeyPossible,
    #[error("what was typed does not match the sheet")]
    SheetWrong,
    #[error(transparent)]
    Code(CodeError),
    #[error("the recovery code does not open these records")]
    WrongCode,
    #[error(transparent)]
    Store(StoreError),
    #[error("that step does not fit the state of the folder")]
    WrongState,
    #[error("the records could not be read or written")]
    Io,
}

/// Every file step of `start` and `finish`, so that tests can make one fail.
#[derive(Clone, Copy)]
struct Steps {
    list: fn(&Path) -> io::Result<Vec<OsString>>,
    build: fn(&Path, &Pending) -> Result<(), VaultError>,
    flush: fn(&Path) -> io::Result<()>,
    link: fn(&Path, &Path) -> io::Result<()>,
    rename: fn(&Path, &Path) -> io::Result<()>,
    remove: fn(&Path) -> io::Result<()>,
    flush_dir: fn(&Path) -> io::Result<()>,
    wait: fn(Duration),
}
const REAL: Steps = Steps {
    list: |dir| fs::read_dir(dir)?.map(|entry| entry.map(|e| e.file_name())).collect(),
    build,
    // Windows flushes only through a handle that may write.
    flush: |path| File::options().write(true).open(path)?.sync_all(),
    link: |from, to| fs::hard_link(from, to),
    rename: |from, to| fs::rename(from, to),
    remove: |path| fs::remove_file(path),
    // Windows does not open a folder as a file.
    flush_dir: |dir| if cfg!(windows) { Ok(()) } else { File::open(dir)?.sync_all() },
    wait: std::thread::sleep,
};

/// Windows ERROR_SHARING_VIOLATION: a virus scanner may hold a file that was just closed.
fn sharing(e: &io::Error) -> bool { e.raw_os_error() == Some(32) }

fn sql_error(e: rusqlite::Error) -> VaultError {
    match e {
        rusqlite::Error::InvalidColumnType(..) => VaultError::Damaged,
        e if matches!(e.sqlite_error_code(), Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)) => VaultError::Damaged,
        _ => VaultError::Io,
    }
}
fn journal_error(e: journal::Error) -> VaultError {
    match e {
        journal::Error::Storage(e) => sql_error(e),
        journal::Error::Sealed(_) | journal::Error::Order(_) | journal::Error::Damaged(_) => VaultError::Damaged,
        journal::Error::Newer(n) => VaultError::Newer(n),
        journal::Error::Random | journal::Error::TooBig => VaultError::Io,
    }
}
fn open_records(path: &Path, key: &DataKey) -> Result<Records, VaultError> {
    let journal = Journal::open(path, key).map_err(journal_error)?;
    Records::load(journal).map_err(|e| match e {
        graph::Error::Journal(e) => journal_error(e),
        graph::Error::Change(_) => VaultError::Damaged,
        graph::Error::Graph(_) => VaultError::Io,
    })
}

// A proof is an empty message sealed under the data key: only that key and those bytes pass.
fn store_aad(id: &StoreId) -> Vec<u8> { [b"harvest-store-1".as_slice(), id.bytes()].concat() }
fn slot_aad(body: &[u8]) -> Vec<u8> { [b"harvest-keyslot-1".as_slice(), body].concat() }
fn prove_key(key: &DataKey, aad: &[u8]) -> Result<([u8; 24], Vec<u8>), VaultError> {
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut nonce).map_err(|_| VaultError::Io)?;
    let proof = XChaCha20Poly1305::new(key.expose().into()).encrypt(XNonce::from_slice(&nonce), Payload { msg: &[], aad }).map_err(|_| VaultError::Io)?;
    Ok((nonce, proof))
}
fn holds(key: &DataKey, aad: &[u8], nonce: &[u8], proof: &[u8]) -> bool {
    nonce.len() == 24 && XChaCha20Poly1305::new(key.expose().into()).decrypt(XNonce::from_slice(nonce), Payload { msg: proof, aad }).is_ok_and(|p| p.is_empty())
}

struct SlotRow { body: Vec<u8>, nonce: Vec<u8>, proof: Vec<u8> }
/// The two key rows of a records file.
struct Rows { id: StoreId, nonce: Vec<u8>, proof: Vec<u8>, slot: Option<SlotRow> }
impl Rows {
    fn store_proof_holds(&self, key: &DataKey) -> bool { holds(key, &store_aad(&self.id), &self.nonce, &self.proof) }
    fn slot_proof_holds(&self, key: &DataKey) -> bool { self.slot.as_ref().is_some_and(|s| holds(key, &slot_aad(&s.body), &s.nonce, &s.proof)) }
    /// Slot 2, if it looks like one that a code could open.
    fn usable_slot(&self) -> Result<&[u8], VaultError> {
        let body = &self.slot.as_ref().ok_or(VaultError::NoKeyPossible)?.body;
        match slot::inspect(body) {
            Ok(id) if id == self.id => Ok(body),
            Err(SlotError::Newer(v)) => Err(VaultError::Newer(v.into())),
            _ => Err(VaultError::NoKeyPossible),
        }
    }
}

/// Reads the key rows of an existing file, without creating one and without adding tables.
fn read_rows(path: &Path) -> Result<Rows, VaultError> {
    // SQLite deletes the log of an empty database when it opens it, and the log may hold records.
    if fs::metadata(path).map_err(|_| VaultError::Io)?.len() == 0 { return Err(VaultError::Damaged); }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(sql_error)?;
    // Looking must not rewrite the file or remove its log, above all when it turns out to be damaged.
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true).map_err(sql_error)?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(sql_error)?;
    if version > FORMAT { return Err(VaultError::Newer(version)); }
    let has_table = |name: &str| db.query_row("SELECT count(*) FROM sqlite_schema WHERE type='table' AND name=?", [name], |r| r.get::<_, i64>(0)).map(|n| n > 0).map_err(sql_error);
    // Opening the journal creates tables that are missing, and lost records would look like none.
    for name in ["store", "journal", "head"] {
        if !has_table(name)? { return Err(VaultError::Damaged); }
    }
    let (id, nonce, proof): (Vec<u8>, Vec<u8>, Vec<u8>) = db
        .query_row("SELECT id,nonce,proof FROM store", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional().map_err(sql_error)?.ok_or(VaultError::Damaged)?;
    let id = StoreId::from_bytes(id.try_into().map_err(|_| VaultError::Damaged)?);
    let slot = if has_table("keyslot")? {
        match db.query_row("SELECT body,nonce,proof FROM keyslot", [], |r| Ok(SlotRow { body: r.get(0)?, nonce: r.get(1)?, proof: r.get(2)? })).optional() {
            Ok(row) => row,
            Err(rusqlite::Error::InvalidColumnType(..)) => None,
            Err(e) => return Err(sql_error(e)),
        }
    } else {
        None
    };
    Ok(Rows { id, nonce, proof, slot })
}

type Proof = ([u8; 24], Vec<u8>);
fn write_rows(path: &Path, id: &StoreId, body: &[u8], store: Proof, keyslot: Proof) -> Result<(), rusqlite::Error> {
    let db = Connection::open(path)?;
    db.execute_batch("PRAGMA synchronous=FULL; PRAGMA fullfsync=ON; BEGIN;
        CREATE TABLE store  (one INTEGER PRIMARY KEY CHECK(one=1), id   BLOB NOT NULL, nonce BLOB NOT NULL, proof BLOB NOT NULL) STRICT;
        CREATE TABLE keyslot(one INTEGER PRIMARY KEY CHECK(one=1), body BLOB NOT NULL, nonce BLOB NOT NULL, proof BLOB NOT NULL) STRICT;")?;
    db.execute("INSERT INTO store(one,id,nonce,proof) VALUES(1,?,?,?)", params![id.bytes(), store.0, store.1])?;
    db.execute("INSERT INTO keyslot(one,body,nonce,proof) VALUES(1,?,?,?)", params![body, keyslot.0, keyslot.1])?;
    db.execute_batch("COMMIT")?;
    db.close().map_err(|(_, e)| e)
}

/// The new file is complete by itself only if closing it left nothing in its log.
fn closed(dir: &Path) -> Result<(), VaultError> {
    match fs::metadata(dir.join(NEW_WAL)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Ok(m) if m.len() == 0 => Ok(()),
        _ => Err(VaultError::Io),
    }
}
/// Reopens the new file and shows that the code, both proofs and the journal all work.
fn prove(dir: &Path, p: &Pending) -> Result<(), VaultError> {
    let new = dir.join(NEW);
    let rows = read_rows(&new).map_err(|_| VaultError::Io)?;
    let (id, key) = slot::open(rows.usable_slot().map_err(|_| VaultError::Io)?, &p.code).map_err(|_| VaultError::Io)?;
    if id != p.id || key.expose() != p.key.expose() || !rows.store_proof_holds(&key) || !rows.slot_proof_holds(&key) {
        return Err(VaultError::Io);
    }
    open_records(&new, &key).map(drop).map_err(|_| VaultError::Io)
}
fn build(dir: &Path, p: &Pending) -> Result<(), VaultError> {
    let new = dir.join(NEW);
    drop(Journal::open(&new, &p.key).map_err(|_| VaultError::Io)?);
    let body = slot::seal(&p.id, &p.key, &p.code).map_err(|_| VaultError::Io)?;
    let (store, keyslot) = (prove_key(&p.key, &store_aad(&p.id))?, prove_key(&p.key, &slot_aad(&body))?);
    write_rows(&new, &p.id, &body, store, keyslot).map_err(|_| VaultError::Io)?;
    closed(dir)?;
    prove(dir, p)?;
    closed(dir)
}

/// Saves slot 1 and reads it back. A different or missing value is a failed save.
fn save_key(s: &dyn SecretStore, id: &StoreId, key: &DataKey) -> bool {
    s.save(id, key).is_ok() && matches!(s.load(id), Ok(Some(back)) if back.expose() == key.expose())
}

pub struct Vault {
    dir: PathBuf,
    /// Held for the life of the vault; the system frees it after a crash.
    _lock: File,
    steps: Steps,
}

impl Vault {
    /// Makes the folder and takes the lock.
    pub fn acquire(dir: &Path) -> Result<Vault, VaultError> {
        fs::create_dir_all(dir).map_err(|_| VaultError::Io)?;
        let lock = File::options().read(true).write(true).create(true).truncate(false).open(dir.join("harvest.lock")).map_err(|_| VaultError::Io)?;
        match lock.try_lock() {
            Ok(()) => Ok(Vault { dir: dir.to_path_buf(), _lock: lock, steps: REAL }),
            Err(TryLockError::WouldBlock) => Err(VaultError::Busy),
            Err(TryLockError::Error(_)) => Err(VaultError::Io),
        }
    }

    fn has(&self, name: &str) -> Result<bool, VaultError> {
        let names = (self.steps.list)(&self.dir).map_err(|_| VaultError::Io)?;
        // Windows and macOS usually ignore case, so another spelling can be the same file.
        Ok(names.iter().any(|n| n.to_str().is_some_and(|n| n.eq_ignore_ascii_case(name))))
    }
    /// Tries again for up to three seconds while the file is busy.
    fn retry(&self, mut step: impl FnMut() -> io::Result<()>) -> io::Result<()> {
        for _ in 0..WAITS {
            match step() {
                Err(e) if sharing(&e) || e.kind() == io::ErrorKind::PermissionDenied => (self.steps.wait)(WAIT),
                done => return done,
            }
        }
        step()
    }
    fn remove(&self, name: &str) -> io::Result<()> {
        let path = self.dir.join(name);
        match self.retry(|| (self.steps.remove)(&path)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }
    /// Removes what an unfinished set-up left, as far as it can. True if nothing is left.
    fn sweep(&self) -> bool {
        UNFINISHED.iter().filter(|name| self.remove(name).is_err()).count() == 0
    }

    pub fn start(&self, s: &dyn SecretStore) -> Result<Start, VaultError> {
        // A removal that fails here is tried again by `finish`.
        self.sweep();
        if !self.has(DB)? {
            return if self.has(WAL)? { Err(VaultError::Damaged) } else { Ok(Start::FirstRun) };
        }
        let path = self.dir.join(DB);
        let rows = read_rows(&path)?;
        let why = match s.load(&rows.id) {
            Ok(Some(key)) if rows.store_proof_holds(&key) => {
                let records = open_records(&path, &key)?;
                return Ok(Start::Open(Opened { records, sheet_ok: rows.slot_proof_holds(&key), key_saved: true }));
            }
            Ok(Some(_)) | Err(StoreError::Malformed) => Why::Mismatch,
            Ok(None) => Why::Missing,
            Err(StoreError::Unavailable) => Why::Unavailable,
        };
        match rows.usable_slot() {
            Err(e @ VaultError::Newer(_)) => Err(e),
            Err(e) if why == Why::Missing => Err(e),
            _ => Ok(Start::NeedsCode { why, sheet: rows.id.sheet() }),
        }
    }

    pub fn begin(&self) -> Result<Pending, VaultError> {
        self.nothing_here()?;
        let mut pick = [0u8; 1];
        getrandom::fill(&mut pick).map_err(|_| VaultError::Io)?;
        Ok(Pending {
            key: DataKey::random().map_err(|_| VaultError::Io)?,
            code: RecoveryCode::random().map_err(|_| VaultError::Io)?,
            id: StoreId::random().map_err(|_| VaultError::Io)?,
            ask: pick[0] % 4 + 1,
        })
    }
    /// Set-up never goes over records, nor over a log whose database is missing.
    fn nothing_here(&self) -> Result<(), VaultError> {
        if self.has(DB)? || self.has(WAL)? { Err(VaultError::WrongState) } else { Ok(()) }
    }

    /// `printed`: only the pair `p.ask()` is typed back; otherwise all eight words.
    pub fn finish(&self, p: &Pending, typed: &str, printed: bool, s: &dyn SecretStore) -> Result<Opened, VaultError> {
        self.nothing_here()?;
        let matches = if printed {
            p.code.pair_matches(p.ask, typed)
        } else {
            RecoveryCode::parse(typed).map_err(VaultError::Code)?.entropy() == p.code.entropy()
        };
        if !matches { return Err(VaultError::SheetWrong); }
        if let Err(e) = self.build_and_name(p, s) {
            // Nothing has the records' name yet, so the unfinished files can go.
            self.sweep();
            return Err(e);
        }
        // From here on nothing is undone. A name that cannot be removed is left for the next start.
        let _ = self.remove(NEW);
        (self.steps.flush_dir)(&self.dir).map_err(|_| VaultError::Io)?;
        // A new connection: one made under the old name would write its log under that name.
        let records = open_records(&self.dir.join(DB), &p.key).map_err(|_| VaultError::Io)?;
        Ok(Opened { records, sheet_ok: true, key_saved: true })
    }
    fn build_and_name(&self, p: &Pending, s: &dyn SecretStore) -> Result<(), VaultError> {
        if !self.sweep() { return Err(VaultError::Io); }
        (self.steps.build)(&self.dir, p)?;
        if !save_key(s, &p.id, &p.key) { return Err(VaultError::Store(StoreError::Unavailable)); }
        let (new, path) = (self.dir.join(NEW), self.dir.join(DB));
        self.retry(|| (self.steps.flush)(&new)).map_err(|_| VaultError::Io)?;
        // A hard link fails if the name is taken, so records are never replaced.
        match self.retry(|| (self.steps.link)(&new, &path)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(VaultError::WrongState),
            Err(e) if sharing(&e) => Err(VaultError::Io),
            // No hard links on this file system: rename replaces, so look first.
            Err(_) => {
                if self.has(DB)? || fs::symlink_metadata(&path).is_ok() { return Err(VaultError::WrongState); }
                self.retry(|| (self.steps.rename)(&new, &path)).map_err(|_| VaultError::Io)
            }
        }
    }

    /// Opens the records with the code and puts the key back. Deletes nothing and makes no key.
    pub fn recover(&self, typed: &str, s: &dyn SecretStore) -> Result<Opened, VaultError> {
        if !self.has(DB)? { return Err(VaultError::WrongState); }
        let path = self.dir.join(DB);
        let rows = read_rows(&path)?;
        let body = rows.usable_slot()?;
        let code = RecoveryCode::parse(typed).map_err(VaultError::Code)?;
        let (_, key) = slot::open(body, &code).map_err(|e| match e {
            SlotError::WrongCode => VaultError::WrongCode,
            SlotError::Newer(v) => VaultError::Newer(v.into()),
            SlotError::Damaged => VaultError::NoKeyPossible,
            SlotError::Random => VaultError::Io,
        })?;
        if !rows.store_proof_holds(&key) { return Err(VaultError::Damaged); }
        let records = open_records(&path, &key)?;
        Ok(Opened { records, sheet_ok: rows.slot_proof_holds(&key), key_saved: save_key(s, &rows.id, &key) })
    }
}

#[cfg(test)]
mod tests {
    //! V17 and V20: each file step of `finish` is made to fail.
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    struct One(RefCell<Option<[u8; 32]>>);
    impl SecretStore for One {
        fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(self.0.borrow().map(DataKey::from_bytes)) }
        fn save(&self, _: &StoreId, key: &DataKey) -> Result<(), StoreError> { *self.0.borrow_mut() = Some(*key.expose()); Ok(()) }
    }

    thread_local! {
        static CALLS: Cell<u32> = const { Cell::new(0) };
        static WAITS: Cell<u32> = const { Cell::new(0) };
        static RENAMES: Cell<u32> = const { Cell::new(0) };
    }
    fn count(c: &'static std::thread::LocalKey<Cell<u32>>) -> u32 { c.with(|c| { c.set(c.get() + 1); c.get() }) }
    fn seen(c: &'static std::thread::LocalKey<Cell<u32>>) -> u32 { c.with(Cell::get) }
    fn reset() { for c in [&CALLS, &WAITS, &RENAMES] { c.with(|c| c.set(0)); } }
    fn wait(d: Duration) { assert_eq!(d, Duration::from_millis(200)); count(&WAITS); }
    fn broken<T>() -> io::Result<T> { Err(io::Error::other("made to fail")) }
    /// Windows ERROR_SHARING_VIOLATION.
    fn sharing<T>() -> io::Result<T> { Err(io::Error::from_raw_os_error(32)) }
    fn unsupported(_: &Path, _: &Path) -> io::Result<()> { Err(io::ErrorKind::Unsupported.into()) }
    fn counted_rename(a: &Path, b: &Path) -> io::Result<()> { count(&RENAMES); (REAL.rename)(a, b) }
    fn theirs_appears(to: &Path) { std::fs::write(to, b"theirs").unwrap(); }

    struct Run { dir: tempfile::TempDir, vault: Vault, pending: Pending, store: One }
    impl Run {
        fn new() -> Run {
            reset();
            let dir = tempfile::tempdir().unwrap();
            let mut vault = Vault::acquire(dir.path()).expect("lock");
            vault.steps.wait = wait;
            let pending = vault.begin().expect("begin");
            Run { dir, vault, pending, store: One::default() }
        }
        fn finish(&self) -> Result<(), VaultError> {
            let typed = self.pending.words().join(" ");
            self.vault.finish(&self.pending, &typed, false, &self.store).map(|_| ())
        }
        fn has(&self, name: &str) -> bool { self.dir.path().join(name).exists() }
        fn no_new(&self) -> bool {
            std::fs::read_dir(self.dir.path()).unwrap().all(|f| !f.unwrap().file_name().to_string_lossy().starts_with("records.harvest.new"))
        }
        fn repaired(mut self) {
            self.vault.steps = REAL;
            assert_eq!(self.finish(), Ok(()), "the same pending set-up works once the step does");
            assert!(self.has("records.harvest") && self.no_new());
        }
        fn starts_open(&self) -> bool { matches!(self.vault.start(&self.store), Ok(Start::Open(o)) if o.sheet_ok) }
    }

    type Break = fn(&mut Steps);

    #[test]
    fn v17_a_failure_before_the_link_leaves_nothing_and_can_be_retried() {
        let cases: [(&str, Break); 4] = [
            ("list", |s| s.list = |_| broken()),
            ("build", |s| s.build = |d, p| { (REAL.build)(d, p)?; Err(VaultError::Io) }),
            ("flush", |s| s.flush = |_| broken()),
            ("link", |s| { s.link = |_, _| broken(); s.rename = |_, _| broken(); }),
        ];
        for (name, break_it) in cases {
            let mut r = Run::new();
            break_it(&mut r.vault.steps);
            assert_eq!(r.finish(), Err(VaultError::Io), "{name}");
            assert!(!r.has("records.harvest") && r.no_new(), "{name}");
            r.repaired();
        }
    }

    #[test]
    fn v17_a_leftover_that_cannot_be_removed_stops_the_build() {
        let mut r = Run::new();
        std::fs::write(r.dir.path().join("records.harvest.new-wal"), b"old").unwrap();
        r.vault.steps.remove = |p| if p.exists() { broken() } else { (REAL.remove)(p) };
        assert_eq!(r.finish(), Err(VaultError::Io));
        assert!(!r.has("records.harvest") && !r.has("records.harvest.new"));
        assert!(r.has("records.harvest.new-wal"));
        assert!(r.store.0.borrow().is_none());
        // Start goes on when it cannot remove them.
        assert!(matches!(r.vault.start(&r.store), Ok(Start::FirstRun)));
        r.repaired();
    }

    #[test]
    fn v17_one_leftover_that_stays_does_not_save_the_others() {
        let mut r = Run::new();
        for name in UNFINISHED { std::fs::write(r.dir.path().join(name), b"old").unwrap(); }
        r.vault.steps.remove = |p| if p.ends_with("records.harvest.new") { broken() } else { (REAL.remove)(p) };
        assert!(matches!(r.vault.start(&r.store), Ok(Start::FirstRun)));
        assert_eq!(UNFINISHED.map(|name| r.has(name)), [true, false, false, false]);
    }

    #[test]
    fn v17_after_the_link_nothing_is_undone() {
        // The old name cannot be removed: left for the next start.
        let mut r = Run::new();
        r.vault.steps.remove = |p| if p.ends_with("records.harvest.new") && p.exists() { broken() } else { (REAL.remove)(p) };
        assert_eq!(r.finish(), Ok(()));
        assert!(r.has("records.harvest") && r.has("records.harvest.new"));
        r.vault.steps = REAL;
        assert!(r.starts_open() && r.no_new());

        let mut r = Run::new();
        r.vault.steps.flush_dir = |_| broken();
        assert_eq!(r.finish(), Err(VaultError::Io));
        assert!(r.has("records.harvest"));
        r.vault.steps = REAL;
        assert_eq!(r.finish(), Err(VaultError::WrongState));
        assert!(r.starts_open());

        // The finished file cannot be opened this time.
        let mut r = Run::new();
        r.vault.steps.flush_dir = |d| std::fs::create_dir(d.join("records.harvest-wal"));
        assert_eq!(r.finish(), Err(VaultError::Io));
        std::fs::remove_dir(r.dir.path().join("records.harvest-wal")).unwrap();
        assert!(r.starts_open());
    }

    #[test]
    fn v17_a_new_file_is_proved_before_it_gets_its_name() {
        let r = Run::new();
        let d = r.dir.path();
        assert_eq!((REAL.build)(d, &r.pending), Ok(()));
        assert_eq!(prove(d, &r.pending), Ok(()));
        let other = r.vault.begin().expect("begin");
        assert_eq!(prove(d, &other), Err(VaultError::Io));
        // A log still holding data means the file is not complete by itself.
        assert_eq!(closed(d), Ok(()));
        std::fs::write(d.join("records.harvest.new-wal"), b"frames").unwrap();
        assert_eq!(closed(d), Err(VaultError::Io));
    }

    #[test]
    fn v20_a_busy_file_is_tried_again() {
        let mut r = Run::new();
        r.vault.steps.link = |a, b| if count(&CALLS) <= 2 { sharing() } else { (REAL.link)(a, b) };
        assert_eq!(r.finish(), Ok(()));
        assert_eq!((seen(&CALLS), seen(&WAITS)), (3, 2));
        assert!(r.has("records.harvest") && r.no_new());

        // Removal of an unfinished file is tried again too.
        let mut r = Run::new();
        std::fs::write(r.dir.path().join("records.harvest.new"), b"old").unwrap();
        r.vault.steps.remove = |p| if p.exists() && count(&CALLS) == 1 { Err(io::ErrorKind::PermissionDenied.into()) } else { (REAL.remove)(p) };
        assert_eq!(r.finish(), Ok(()));
        assert_eq!(seen(&WAITS), 1);

        // So is the flush, the first step after the new file was closed.
        let mut r = Run::new();
        r.vault.steps.flush = |p| if count(&CALLS) <= 2 { sharing() } else { (REAL.flush)(p) };
        assert_eq!(r.finish(), Ok(()));
        assert_eq!((seen(&CALLS), seen(&WAITS)), (3, 2));

        // For three seconds, and no longer.
        let mut r = Run::new();
        r.vault.steps.link = |_, _| sharing();
        r.vault.steps.rename = counted_rename;
        assert_eq!(r.finish(), Err(VaultError::Io));
        assert_eq!((seen(&WAITS), seen(&RENAMES)), (15, 0));
        assert!(!r.has("records.harvest") && r.no_new());
        r.repaired();
    }

    #[test]
    fn v20_a_file_that_appears_is_never_replaced() {
        let mut r = Run::new();
        r.vault.steps.link = |a, b| { theirs_appears(b); (REAL.link)(a, b) };
        r.vault.steps.rename = counted_rename;
        assert_eq!(r.finish(), Err(VaultError::WrongState));
        assert_eq!(std::fs::read(r.dir.path().join("records.harvest")).unwrap(), b"theirs");
        assert_eq!(seen(&RENAMES), 0);
        assert!(r.no_new());
    }

    #[test]
    fn v20_without_hard_links_rename_is_used_only_onto_nothing() {
        let mut r = Run::new();
        r.vault.steps.link = unsupported;
        r.vault.steps.rename = counted_rename;
        assert_eq!(r.finish(), Ok(()));
        assert_eq!(seen(&RENAMES), 1);
        assert!(r.has("records.harvest") && r.no_new() && r.starts_open());

        let mut r = Run::new();
        r.vault.steps.link = |a, b| { theirs_appears(b); unsupported(a, b) };
        r.vault.steps.rename = counted_rename;
        assert_eq!(r.finish(), Err(VaultError::WrongState));
        assert_eq!(std::fs::read(r.dir.path().join("records.harvest")).unwrap(), b"theirs");
        assert_eq!(seen(&RENAMES), 0);

        // Records under a name in other letter case are the same file on Windows and macOS.
        let mut r = Run::new();
        r.vault.steps.link = |a, b| { std::fs::write(b.with_file_name("Records.harvest"), b"theirs").unwrap(); unsupported(a, b) };
        r.vault.steps.rename = counted_rename;
        assert_eq!(r.finish(), Err(VaultError::WrongState));
        assert_eq!(std::fs::read(r.dir.path().join("Records.harvest")).unwrap(), b"theirs");
        assert_eq!(seen(&RENAMES), 0);

        // The folder cannot be read to make sure: do not rename.
        let mut r = Run::new();
        r.vault.steps.link = unsupported;
        r.vault.steps.list = |d| if d.join("records.harvest.new").exists() { broken() } else { (REAL.list)(d) };
        r.vault.steps.rename = counted_rename;
        assert_eq!(r.finish(), Err(VaultError::Io));
        assert_eq!(seen(&RENAMES), 0);
        assert!(!r.has("records.harvest"));
    }
}
