//! Where the records live: one holder at a time, first run, the normal start and recovery.
//!
//! The data key sits in two slots. Slot 1 is the raw key in the system credential store
//! (`SecretStore`). Slot 2 is in the records file, wrapped by the recovery code. A records file
//! only gets its name once both slots are written and slot 2 has been proved to open it.
use crate::backup::{self, Found};
use crate::docs::{self, Cut, Docs, Files, FILES};
use crate::graph::{self, Records};
use crate::model::{self, Model, Numbers, OpenError};
use crate::journal::{self, slot_aad, DataKey, Journal, SlotRow};
use crate::recovery::{CodeError, RecoveryCode};
use crate::slot::{self, SlotError, StoreId};
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};
use rusqlite::{config::DbConfig, ffi::ErrorCode, params, Connection, OpenFlags, OptionalExtension};
use std::{ffi::OsString, fs::{self, File, TryLockError}, io, path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};

mod again;
pub use again::{Exchanged, Gave, Left, Wanted, NOTE_NAME};

const DB: &str = "records.harvest";
const WAL: &str = "records.harvest-wal";
/// The start of an unfinished set-up's file; each writer adds its mark.
const NEW: &str = "records.harvest.new";
/// What a set-up of an earlier build can leave. Matched exactly: `records.harvest-wal` holds committed changes.
const UNFINISHED: [&str; 4] = [NEW, "records.harvest.new-wal", "records.harvest.new-shm", "records.harvest.new-journal"];
/// Working copies and small files whose unfinished forms are removed at start.
/// `again` is the other set of an exchange (W3-help 4.3), `start-over` the note that asks for it.
const WORKING: [&str; 8] = ["backup", "restore", "settings", "seen", "reading", "page", "again", "start-over"];
const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];
/// Records that a restore moved out of the way, followed by their number.
const ASIDE: &str = "records.harvest set aside ";
/// The records file and what SQLite keeps beside it, in the order they are set aside: the file
/// alone would open without its log as an older state.
const LIVE: [&str; 4] = [DB, WAL, "records.harvest-shm", "records.harvest-journal"];
const FORMAT: i64 = 1;
pub(crate) const WAITS: u32 = 15;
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
    /// The sealed documents of this store.
    pub docs: Arc<Docs>,
}

/// One side of two records that have gone different ways.
/// Two sides are the same one by their rows, head and time; the other figures are only shown.
#[derive(Debug, Clone, Copy, Eq)]
pub struct History {
    pub rows: i64,
    /// The head of the journal at that many rows.
    pub head: [u8; 32],
    /// The latest time written in the records, in seconds since 1970.
    pub last: Option<i64>,
    /// How many documents the records name.
    pub documents: Option<u32>,
    /// For a side from the backup: when its file was made.
    pub made: Option<i64>,
}
impl PartialEq for History {
    fn eq(&self, other: &History) -> bool { (self.rows, self.head, self.last) == (other.rows, other.head, other.last) }
}

/// What he was shown when he was asked to choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// `None`: the records here could not be read.
    pub here: Option<History>,
    pub backup: History,
}

/// His choice between the records here and those of the backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side { Backup, Here }

/// Why a restore did not use a file newer than the one it used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passed {
    Damaged,
    /// It says it is of a newer version, and nothing else says so.
    Newer,
    /// Its records fail the check.
    Faulty,
}

/// What a restore did.
pub struct Restored {
    pub opened: Opened,
    /// Listed documents that neither this computer nor the backup still has.
    pub missing: u32,
    /// Only the keys were lost: the records here were kept.
    pub kept_live: bool,
    /// Every copy fails a check of the records; the newest was taken.
    pub fault: bool,
    /// Listed documents that could not be read now; restoring again may bring them.
    pub unread: u32,
    /// The backup file the records came from; `None`: the records here.
    pub used: Option<Found>,
    /// Files newer than that one, and why they were not used.
    pub passed_over: Vec<(Found, Passed)>,
    /// The number the next new paper gets, when the numbers leapt because what was given elsewhere
    /// could not be known (W3-help section 5). A mere raise of the floors says nothing.
    pub leapt: Option<u32>,
}

/// What a restore that keeps the records here learns of the numbers given elsewhere.
enum Carry<'a> {
    /// Nothing: they are the same history as the backup.
    No,
    /// The files of the backup, and these newer ones.
    Files(&'a [&'a Found]),
    /// The numbers of the one file that was looked at already.
    Known(Option<Numbers>),
}

/// One file of the backup, looked at.
enum Peek { Unread, Damaged, Newer(i64), Rows(Rows) }
struct Loaded { model: Model, sound: bool }
enum Candidate { Loads(Box<Loaded>), Not(Passed), Newer(i64), Other }
/// The file to restore from, with its place among the files, and those passed over.
struct Choice { loaded: Option<(usize, Model)>, passed: Vec<(usize, Passed)>, fault: bool, newer: Option<i64> }

/// What the words have opened.
struct Keys { id: StoreId, key: DataKey, row: SlotRow, docs: Arc<Docs> }

fn history(records: &Records) -> History {
    let rows = records.len();
    let documents = model::hashes(records).ok().and_then(|d| u32::try_from(d.len()).ok());
    History { rows, head: records.head_at(rows).unwrap_or_default(), last: model::last_time(records), documents, made: None }
}

/// How many things in a file say it is of a newer version, and the number to say: the version
/// number, which nothing seals, and the first byte of the key row.
fn claims(path: &Path) -> (u32, i64) {
    let Ok(db) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) else { return (0, 0) };
    let number = db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).unwrap_or(0);
    let row = db.query_row("SELECT body FROM keyslot", [], |r| r.get::<_, Vec<u8>>(0)).ok().and_then(|body| match slot::inspect(&body) {
        Err(SlotError::Newer(v)) => Some(i64::from(v)),
        _ => None,
    });
    let said = u32::from(number > FORMAT) + u32::from(row.is_some());
    (said, if number > FORMAT { number } else { row.unwrap_or(0) })
}

/// A set-up that has not been typed back yet. In memory only.
pub struct Pending { key: DataKey, code: RecoveryCode, id: StoreId, ask: u8 }
#[cfg(test)]
impl Pending {
    /// The values of the known answer in `W0-shell` section 8, for the committed backup.
    pub(crate) fn known() -> Pending {
        let code = RecoveryCode::from_entropy([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        Pending { key: DataKey::from_bytes([0x44; 32]), code, id: StoreId::from_bytes([0x11; 16]), ask: 1 }
    }
}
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
    #[error("documents or set-aside records are here, but the records file is not")]
    RecordsGone,
    #[error("there is no backup to restore from")]
    NoBackup,
    #[error("the restore was stopped")]
    Stopped,
    #[error("a file could not be read now: try again")]
    Unread,
    #[error("the records here and in the backup have gone different ways")]
    Parted { here: History, backup: History },
    #[error("the records here cannot be read")]
    LiveUnread { backup: History },
    #[error("a file of the backup could not be read now")]
    FileUnread { file: Found },
    #[error("the records could not be read or written")]
    Io,
    #[error("there is no room on the disk")]
    Full,
    #[error("another program holds a file; nothing is lost: try again")]
    Held,
    /// The records or their lock file stayed in the hands of another program for the whole wait
    /// of the start (a scanner, an indexer, a backup program). The same words as `Held`, for the
    /// other place: nothing was being put in order.
    #[error("another program is using a file of the records; nothing is lost: try again")]
    InUse,
}

/// Every file step of `start` and `finish`, so that tests can make one fail.
#[derive(Clone, Copy)]
struct Steps {
    list: fn(&Path) -> io::Result<Vec<OsString>>,
    /// Builds the new file at the path given.
    build: fn(&Path, &Pending) -> Result<(), VaultError>,
    flush: fn(&Path) -> io::Result<()>,
    link: fn(&Path, &Path) -> io::Result<()>,
    rename: fn(&Path, &Path) -> io::Result<()>,
    remove: fn(&Path) -> io::Result<()>,
    flush_dir: fn(&Path) -> io::Result<()>,
    wait: fn(Duration),
    /// Opens (or makes) the lock file.
    lock_open: fn(&Path) -> io::Result<File>,
    /// Builds the other set of an exchange in the file given: one step, as a stop in it is the same as one before it.
    other: fn(&Path, &again::Make<'_>, &mut model::Context<'_>) -> Result<(), VaultError>,
    /// The sealed documents and the copies out of a backup.
    files: Files,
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
    lock_open: |path| File::options().read(true).write(true).create(true).truncate(false).open(path),
    other: again::make,
    files: FILES,
};

/// Windows ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION: a virus scanner or a sync program may
/// hold a file that was just closed.
fn sharing(e: &io::Error) -> bool { matches!(e.raw_os_error(), Some(32 | 33)) }
/// Tries a step again, `waits` times at most, while the file is busy.
pub(crate) fn retry<T>(wait: fn(Duration), waits: u32, mut step: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..waits {
        match step() {
            Err(e) if sharing(&e) || e.kind() == io::ErrorKind::PermissionDenied => wait(WAIT),
            done => return done,
        }
    }
    step()
}

/// What a file that another program has open looks like to one that wants to write it.
fn held(e: &io::Error) -> bool { sharing(e) || e.kind() == io::ErrorKind::PermissionDenied }

fn sql_error(e: rusqlite::Error) -> VaultError {
    match e {
        rusqlite::Error::InvalidColumnType(..) => VaultError::Damaged,
        e if matches!(e.sqlite_error_code(), Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)) => VaultError::Damaged,
        // What another program's hold on the file looks like from here. On Windows SQLite has already
        // tried ten times over 1.4 s to get the file (`winRetryIoerr`) before it says CANTOPEN; a hold
        // that lets others read makes it open the file read-only without a word, and the first write
        // then says READONLY (`writing` in journal.rs asks for that at the open). A full disk (FULL)
        // and every other fault stay `Io`.
        e if matches!(e.sqlite_error_code(), Some(ErrorCode::CannotOpen | ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked | ErrorCode::ReadOnly)) => VaultError::InUse,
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
fn graph_error(e: graph::Error) -> VaultError {
    match e {
        graph::Error::Journal(e) => journal_error(e),
        graph::Error::Change(_) => VaultError::Damaged,
        graph::Error::Graph(_) => VaultError::Io,
    }
}
/// A rollback journal is left only by a crash, and SQLite must be let to undo it.
fn hot(path: &Path) -> bool { beside(path, "-journal").exists() }
fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    name.into()
}
/// Checks and loads the file on a connection that cannot write, and only then takes one that can.
/// A damaged file is never opened for writing.
fn open_records(path: &Path, key: &DataKey) -> Result<Records, VaultError> {
    if hot(path) {
        return Records::load(Journal::open(path, key).map_err(journal_error)?).map_err(graph_error);
    }
    let mut records = Records::load(Journal::read_only(path, key).map_err(journal_error)?).map_err(graph_error)?;
    records.writable(path).map_err(journal_error)?;
    Ok(records)
}

// A proof is an empty message sealed under the data key: only that key and those bytes pass.
fn store_aad(id: &StoreId) -> Vec<u8> { [b"harvest-store-1".as_slice(), id.bytes()].concat() }
fn prove_key(key: &DataKey, aad: &[u8]) -> Result<([u8; 24], Vec<u8>), VaultError> {
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut nonce).map_err(|_| VaultError::Io)?;
    let proof = XChaCha20Poly1305::new(key.expose().into()).encrypt(XNonce::from_slice(&nonce), Payload { msg: &[], aad }).map_err(|_| VaultError::Io)?;
    Ok((nonce, proof))
}
fn holds(key: &DataKey, aad: &[u8], nonce: &[u8], proof: &[u8]) -> bool {
    nonce.len() == 24 && XChaCha20Poly1305::new(key.expose().into()).decrypt(XNonce::from_slice(nonce), Payload { msg: proof, aad }).is_ok_and(|p| p.is_empty())
}

/// The two key rows of a records file.
pub(crate) struct Rows { pub(crate) id: StoreId, nonce: Vec<u8>, proof: Vec<u8>, pub(crate) slot: Option<SlotRow> }
impl Rows {
    pub(crate) fn store_proof_holds(&self, key: &DataKey) -> bool { holds(key, &store_aad(&self.id), &self.nonce, &self.proof) }
    pub(crate) fn slot_proof_holds(&self, key: &DataKey) -> bool { self.slot.as_ref().is_some_and(|s| holds(key, &slot_aad(&s.body), &s.nonce, &s.proof)) }
    /// Slot 2, if it looks like one that a code could open.
    fn usable_slot(&self) -> Result<&[u8], VaultError> {
        let body = &self.slot.as_ref().ok_or(VaultError::NoKeyPossible)?.body;
        match slot::inspect(body) {
            Ok(id) if id == self.id => Ok(body),
            // Also a row that alone says it is newer: a really newer file says it twice.
            _ => Err(VaultError::NoKeyPossible),
        }
    }
}

/// Reads the key rows of an existing file, without creating one and without adding tables.
fn read_rows(path: &Path) -> Result<Rows, VaultError> { rows_of(path, OpenFlags::SQLITE_OPEN_READ_WRITE) }
/// The same on a connection that cannot write, for a backup.
pub(crate) fn look_at(path: &Path) -> Result<Rows, VaultError> { rows_of(path, OpenFlags::SQLITE_OPEN_READ_ONLY) }
fn rows_of(path: &Path, access: OpenFlags) -> Result<Rows, VaultError> {
    // SQLite deletes the log of an empty database when it opens it, and the log may hold records.
    if fs::metadata(path).map_err(|_| VaultError::Io)?.len() == 0 { return Err(VaultError::Damaged); }
    let db = Connection::open_with_flags(path, access | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(sql_error)?;
    // Looking must not rewrite the file or remove its log, above all when it turns out to be damaged.
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true).map_err(sql_error)?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(sql_error)?;
    // Nothing seals the number, so it is believed only when the key row says newer too.
    if version > FORMAT {
        let row = db.query_row("SELECT body FROM keyslot", [], |r| r.get::<_, Vec<u8>>(0));
        let said = row.is_ok_and(|body| matches!(slot::inspect(&body), Err(SlotError::Newer(_))));
        return Err(if said { VaultError::Newer(version) } else { VaultError::Damaged });
    }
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
fn closed(new: &Path) -> Result<(), VaultError> {
    match fs::metadata(beside(new, "-wal")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Ok(m) if m.len() == 0 => Ok(()),
        _ => Err(VaultError::Io),
    }
}
/// Reopens the new file and shows that the code, both proofs and the journal all work.
fn prove(new: &Path, p: &Pending) -> Result<(), VaultError> {
    let rows = read_rows(new).map_err(|_| VaultError::Io)?;
    let (id, key) = slot::open(rows.usable_slot().map_err(|_| VaultError::Io)?, &p.code).map_err(|_| VaultError::Io)?;
    if id != p.id || key.expose() != p.key.expose() || !rows.store_proof_holds(&key) || !rows.slot_proof_holds(&key) {
        return Err(VaultError::Io);
    }
    open_records(new, &key).map(drop).map_err(|_| VaultError::Io)
}
fn build(new: &Path, p: &Pending) -> Result<(), VaultError> {
    drop(Journal::open(new, &p.key).map_err(|_| VaultError::Io)?);
    let body = slot::seal(&p.id, &p.key, &p.code).map_err(|_| VaultError::Io)?;
    let (store, keyslot) = (prove_key(&p.key, &store_aad(&p.id))?, prove_key(&p.key, &slot_aad(&body))?);
    write_rows(new, &p.id, &body, store, keyslot).map_err(|_| VaultError::Io)?;
    closed(new)?;
    prove(new, p)?;
    closed(new)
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
    pub fn acquire(dir: &Path) -> Result<Vault, VaultError> { Vault::acquire_with(dir, REAL) }
    fn acquire_with(dir: &Path, steps: Steps) -> Result<Vault, VaultError> {
        fs::create_dir_all(dir).map_err(|_| VaultError::Io)?;
        // A scanner may hold the lock file for a moment; another HARVEST holds its lock, which is `Busy` below.
        let path = dir.join("harvest.lock");
        let lock = retry(steps.wait, WAITS, || (steps.lock_open)(&path)).map_err(|e| if held(&e) { VaultError::InUse } else { VaultError::Io })?;
        match lock.try_lock() {
            Ok(()) => Ok(Vault { dir: dir.to_path_buf(), _lock: lock, steps }),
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
    fn retry<T>(&self, step: impl FnMut() -> io::Result<T>) -> io::Result<T> {
        retry(self.steps.wait, WAITS, step)
    }
    fn remove(&self, name: &str) -> io::Result<()> {
        let path = self.dir.join(name);
        match self.retry(|| (self.steps.remove)(&path)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }
    /// Removes what an unfinished set-up left, as far as it can. True if nothing is left that
    /// could spoil a new one.
    fn sweep(&self) -> bool {
        let old = UNFINISHED.iter().filter(|name| self.remove(name).is_err()).count() == 0;
        // Those of an earlier run have names of their own and are in no one's way.
        for name in self.names(&self.dir).unwrap_or_default() {
            let base = SIDECARS.iter().find_map(|s| name.strip_suffix(s)).unwrap_or(&name);
            let set_up = base.strip_prefix(NEW).and_then(|rest| rest.strip_prefix('.')).is_some_and(|mark| docs::is_mark(mark) && docs::abandoned(mark));
            let working = docs::unfinished(base).is_some_and(|stem| WORKING.contains(&stem));
            if set_up || working { let _ = self.remove(&name); }
        }
        old
    }
    /// Removes one writer's own unfinished set-up.
    fn discard(&self, new: &Path) {
        let _ = backup::clear(&self.files(), new);
    }
    /// The copy steps, with the wait of this vault.
    fn files(&self) -> Files {
        Files { wait: self.steps.wait, ..self.steps.files }
    }

    /// Runs `step` again while it says `InUse`, which only a file held by another program gives:
    /// `WAITS` times `WAIT` (three seconds), and not past that on the clock either, since on
    /// Windows SQLite itself tries for 1.4 s at every look. Every other answer comes at once.
    fn waiting<T>(&self, mut step: impl FnMut() -> Result<T, VaultError>) -> Result<T, VaultError> {
        let began = Instant::now();
        for _ in 0..WAITS {
            match step() {
                Err(VaultError::InUse) if began.elapsed() < WAIT * WAITS => (self.steps.wait)(WAIT),
                done => return done,
            }
        }
        step()
    }

    /// Looks at the folder and opens what is in it, waiting for a held file (`waiting`). Nothing
    /// else waits: damage, a wrong key, a newer version, missing records and a full disk are
    /// answered at once. It runs on the session's own thread, never on the window's; the page shows
    /// one line ("HARVEST is opening your records.") when the answer takes more than a second.
    pub fn start(&self, s: &dyn SecretStore) -> Result<Start, VaultError> {
        // A removal that fails here is tried again by `finish`.
        self.sweep();
        self.waiting(|| self.look(s))
    }

    fn look(&self, s: &dyn SecretStore) -> Result<Start, VaultError> {
        if !self.has(DB)? {
            if self.has(WAL)? { return Err(VaultError::Damaged); }
            return if self.left_behind()? { Err(VaultError::RecordsGone) } else { Ok(Start::FirstRun) };
        }
        let path = self.dir.join(DB);
        let rows = if hot(&path) { read_rows(&path)? } else { look_at(&path)? };
        let why = match s.load(&rows.id) {
            Ok(Some(key)) if rows.store_proof_holds(&key) => {
                let records = open_records(&path, &key)?;
                let docs = Arc::new(Docs::new(&self.dir, &key));
                return Ok(Start::Open(Opened { records, sheet_ok: rows.slot_proof_holds(&key), key_saved: true, docs }));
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
    /// Set-up never goes over records, nor over a log whose database is missing, nor over what
    /// is left of earlier records.
    fn nothing_here(&self) -> Result<(), VaultError> {
        if self.has(DB)? || self.has(WAL)? || self.left_behind()? { Err(VaultError::WrongState) } else { Ok(()) }
    }
    /// The names in a folder; one that is not there has none.
    fn names(&self, dir: &Path) -> Result<Vec<String>, VaultError> {
        match (self.steps.list)(dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            found => Ok(found.map_err(|_| VaultError::Io)?.iter().filter_map(|n| n.to_str().map(str::to_owned)).collect()),
        }
    }
    /// A sealed document or a set-aside records file: there were records here.
    fn left_behind(&self) -> Result<bool, VaultError> {
        let aside = self.names(&self.dir)?.iter().any(|n| n.to_ascii_lowercase().starts_with(ASIDE));
        Ok(aside || self.names(&self.dir.join(docs::FOLDER))?.iter().any(|n| docs::named(n, ".sealed").is_some()))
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
        let new = self.dir.join(format!("{NEW}.{}", docs::writer()));
        if let Err(e) = self.build_and_name(&new, p, s) {
            // Nothing has the records' name yet, so the unfinished files can go.
            self.discard(&new);
            return Err(e);
        }
        // From here on nothing is undone. A name that cannot be removed is left for the next start.
        let _ = self.retry(|| (self.steps.remove)(&new));
        (self.steps.flush_dir)(&self.dir).map_err(|_| VaultError::Io)?;
        // A new connection: one made under the old name would write its log under that name.
        let records = open_records(&self.dir.join(DB), &p.key).map_err(|_| VaultError::Io)?;
        Ok(Opened { records, sheet_ok: true, key_saved: true, docs: Arc::new(Docs::new(&self.dir, &p.key)) })
    }
    fn build_and_name(&self, new: &Path, p: &Pending, s: &dyn SecretStore) -> Result<(), VaultError> {
        if !self.sweep() { return Err(VaultError::Io); }
        (self.steps.build)(new, p)?;
        if !save_key(s, &p.id, &p.key) { return Err(VaultError::Store(StoreError::Unavailable)); }
        self.name_it(new)
    }
    /// Gives a finished file the records' name, never over another.
    fn name_it(&self, new: &Path) -> Result<(), VaultError> {
        self.name_as(new, &self.dir.join(DB))
    }
    /// Gives a finished file another name, never over a file.
    fn name_as(&self, new: &Path, path: &Path) -> Result<(), VaultError> {
        self.retry(|| (self.steps.flush)(new)).map_err(|_| VaultError::Io)?;
        // A hard link fails if the name is taken, so records are never replaced.
        match self.retry(|| (self.steps.link)(new, path)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(VaultError::WrongState),
            Err(e) if sharing(&e) => Err(VaultError::Io),
            // No hard links on this file system: rename replaces, so look first.
            Err(_) => {
                let taken = path.file_name().and_then(|n| n.to_str()).map_or(Ok(true), |n| self.has(n))?;
                if taken || fs::symlink_metadata(path).is_ok() { return Err(VaultError::WrongState); }
                self.retry(|| (self.steps.rename)(new, path)).map_err(|_| VaultError::Io)
            }
        }
    }

    /// Restores from a backup with the eight words. `from` is what `Backup::find` gave; `step` is
    /// told of each document and can stop. Nothing here is deleted and the backup is not touched.
    /// The caller has dropped any open records of this folder.
    pub fn restore(&self, from: &[Found], typed: &str, s: &dyn SecretStore, step: &dyn Fn(u32, u32) -> bool) -> Result<Restored, VaultError> {
        self.restore_with(&[], from, typed, s, step)
    }
    /// As `restore`, with the files of the backup that are newer than the ones in `from`: the
    /// numbers they carry are brought along, or, where one cannot be read, the numbers leap.
    pub fn restore_with(&self, newer: &[Found], from: &[Found], typed: &str, s: &dyn SecretStore, step: &dyn Fn(u32, u32) -> bool) -> Result<Restored, VaultError> {
        self.restore_as(None, newer, from, typed, s, step)
    }
    /// His answer after `Parted` or `LiveUnread`, with the figures he was shown. `Here` keeps the
    /// records here. `Backup` sets them aside and restores; if either side is no longer what was
    /// shown, nothing changes and the answer is `Parted` or `LiveUnread` with the new figures.
    pub fn restore_parted(&self, side: Side, shown: &Shown, from: &[Found], typed: &str, s: &dyn SecretStore, step: &dyn Fn(u32, u32) -> bool) -> Result<Restored, VaultError> {
        self.restore_parted_with(&[], side, shown, from, typed, s, step)
    }
    /// `restore_parted`, with the newer files of `restore_with`.
    #[allow(clippy::too_many_arguments)]
    pub fn restore_parted_with(&self, newer: &[Found], side: Side, shown: &Shown, from: &[Found], typed: &str, s: &dyn SecretStore, step: &dyn Fn(u32, u32) -> bool) -> Result<Restored, VaultError> {
        self.restore_as(Some((side, shown)), newer, from, typed, s, step)
    }
    fn restore_as(&self, answer: Option<(Side, &Shown)>, newer: &[Found], from: &[Found], typed: &str, s: &dyn SecretStore, step: &dyn Fn(u32, u32) -> bool) -> Result<Restored, VaultError> {
        let code = RecoveryCode::parse(typed).map_err(VaultError::Code)?;
        let mut from: Vec<&Found> = from.iter().collect();
        from.sort_by(|a, b| (b.made, &b.path).cmp(&(a.made, &a.path)));
        if from.is_empty() { return Err(VaultError::NoBackup); }
        let later: Vec<&Found> = newer.iter().collect();
        let copy = docs::new_name(&self.dir.join("restore"));
        let done = self.restoring(answer, &later, &from, &code, &copy, s, step);
        self.discard(&copy);
        done
    }

    /// A records file of the backup as the working copy. `false`: it cannot be read now.
    fn bring(&self, from: &Path, copy: &Path) -> Result<bool, VaultError> {
        let files = self.files();
        backup::clear(&files, copy).map_err(|_| VaultError::Io)?;
        match docs::copy(&files, from, copy) {
            Ok(()) => Ok(true),
            Err(Cut::From(_)) => Ok(false),
            // A disk here that takes no file is not a reason to take an older one.
            Err(Cut::To(_)) => Err(VaultError::Io),
        }
    }

    /// Looks at one file of the backup. A newer version is believed when two things say it: the
    /// version number and the key row of one file, or two files. One alone may be a flipped bit.
    fn peek(&self, from: &[&Found], i: usize, copy: &Path) -> Result<Peek, VaultError> {
        if !self.bring(&from[i].path, copy)? { return Ok(Peek::Unread); }
        let (mut said, version) = claims(copy);
        if said > 0 {
            if said < 2 && i + 1 < from.len() && self.bring(&from[i + 1].path, copy)? && claims(copy).0 > 0 { said += 1; }
            return if said >= 2 { Err(VaultError::Newer(version)) } else { Ok(Peek::Newer(version)) };
        }
        Ok(read_rows(copy).map_or(Peek::Damaged, Peek::Rows))
    }

    /// The newest file the words open: the store, its data key and the key row.
    fn key_from(&self, from: &[&Found], code: &RecoveryCode, copy: &Path) -> Result<(StoreId, DataKey, Vec<u8>), VaultError> {
        let (mut wrong, mut newer) = (false, None);
        let mut tried: Vec<Vec<u8>> = Vec::new();
        for i in 0..from.len() {
            let rows = match self.peek(from, i, copy)? {
                Peek::Rows(rows) => rows,
                Peek::Unread => return Err(VaultError::FileUnread { file: from[i].clone() }),
                Peek::Newer(v) => { newer = newer.or(Some(v)); continue; }
                Peek::Damaged => continue,
            };
            let Ok(body) = rows.usable_slot().map(<[u8]>::to_vec) else { continue };
            // Each try costs a key derivation, and the same row gives the same answer.
            if tried.contains(&body) { continue; }
            match slot::open(&body, code) {
                Ok((_, key)) if rows.store_proof_holds(&key) => return Ok((rows.id, key, body)),
                Ok(_) => {}
                Err(SlotError::WrongCode) => wrong = true,
                Err(SlotError::Random) => return Err(VaultError::Io),
                Err(SlotError::Damaged | SlotError::Newer(_)) => {}
            }
            tried.push(body);
        }
        Err(match newer {
            _ if wrong => VaultError::WrongCode,
            Some(v) => VaultError::Newer(v),
            None => VaultError::Damaged,
        })
    }

    /// The journal of the records here, if they are this store's and whole. Nothing is written
    /// while looking. An error that may pass is returned, never taken for damage.
    fn sound(&self, id: &StoreId, key: &DataKey) -> Result<Option<Journal>, VaultError> {
        let path = self.dir.join(DB);
        let looked = (if hot(&path) { read_rows(&path) } else { look_at(&path) }).and_then(|rows| {
            if rows.id != *id || !rows.store_proof_holds(key) { return Ok(None); }
            let journal = Journal::read_only(&path, key).map_err(journal_error)?;
            Records::load(journal).map(|r| Some(r.into_journal())).map_err(graph_error)
        });
        match looked {
            Err(VaultError::Damaged) => Ok(None),
            other => other,
        }
    }

    /// `sound`, again while the records here cannot be read.
    fn sound_in_time(&self, id: &StoreId, key: &DataKey) -> Result<Option<Journal>, VaultError> {
        for _ in 0..WAITS {
            match self.sound(id, key) {
                Err(VaultError::Io | VaultError::InUse) => (self.steps.wait)(WAIT),
                done => return done,
            }
        }
        self.sound(id, key)
    }

    /// The records of one backup file, loaded from the copy without writing to it.
    fn candidate(&self, from: &[&Found], i: usize, id: &StoreId, key: &DataKey, copy: &Path) -> Result<Candidate, VaultError> {
        let rows = match self.peek(from, i, copy)? {
            Peek::Rows(rows) => rows,
            // An older file is never taken in its place without a word.
            Peek::Unread => return Err(VaultError::FileUnread { file: from[i].clone() }),
            Peek::Newer(v) => return Ok(Candidate::Newer(v)),
            Peek::Damaged => return Ok(Candidate::Not(Passed::Damaged)),
        };
        // A file of another store is not one of his backups passed over.
        if rows.id != *id { return Ok(Candidate::Other); }
        if !rows.store_proof_holds(key) { return Ok(Candidate::Not(Passed::Damaged)); }
        let journal = match Journal::read_only(copy, key) {
            Err(journal::Error::Newer(n)) => return Err(VaultError::Newer(n)),
            Err(_) => return Ok(Candidate::Not(Passed::Damaged)),
            Ok(journal) => journal,
        };
        let Ok(records) = Records::load(journal) else { return Ok(Candidate::Not(Passed::Damaged)) };
        // The model's version is sealed with the records, so it is believed.
        let model = match Model::open(records) {
            Err(OpenError::Newer(n)) => return Err(VaultError::Newer(n)),
            Err(_) => return Ok(Candidate::Not(Passed::Damaged)),
            Ok(model) => model,
        };
        let sound = model::check::all(&model).is_ok_and(|found| found.is_empty());
        Ok(Candidate::Loads(Box::new(Loaded { model, sound })))
    }

    /// The newest file whose records pass the check, else the newest that loads at all.
    fn choose(&self, from: &[&Found], id: &StoreId, key: &DataKey, copy: &Path) -> Result<Choice, VaultError> {
        let (mut passed, mut faulty, mut newer) = (Vec::new(), None, None);
        for i in 0..from.len() {
            match self.candidate(from, i, id, key, copy)? {
                Candidate::Loads(loaded) if loaded.sound => return Ok(Choice { loaded: Some((i, loaded.model)), passed, fault: false, newer }),
                Candidate::Loads(_) => {
                    faulty = faulty.or(Some(i));
                    passed.push((i, Passed::Faulty));
                }
                Candidate::Not(why) => passed.push((i, why)),
                Candidate::Newer(v) => {
                    newer = newer.or(Some(v));
                    passed.push((i, Passed::Newer));
                }
                Candidate::Other => {}
            }
        }
        let loaded = match faulty {
            Some(i) => match self.candidate(from, i, id, key, copy)? {
                Candidate::Loads(loaded) => {
                    passed.retain(|p| p.0 < i);
                    Some((i, loaded.model))
                }
                _ => return Err(VaultError::Unread),
            },
            None => None,
        };
        Ok(Choice { loaded, passed, fault: faulty.is_some(), newer })
    }

    #[allow(clippy::too_many_arguments)]
    fn restoring(&self, answer: Option<(Side, &Shown)>, later: &[&Found], from: &[&Found], code: &RecoveryCode, copy: &Path, s: &dyn SecretStore, step: &dyn Fn(u32, u32) -> bool) -> Result<Restored, VaultError> {
        let (id, key, body) = self.key_from(from, code, copy)?;
        // The row the words have just opened, with a fresh proof.
        let (nonce, proof) = prove_key(&key, &slot_aad(&body))?;
        let keys = Keys { id, row: SlotRow { body, nonce: nonce.to_vec(), proof }, docs: Arc::new(self.docs(&key)), key };
        let (here, unreadable) = match if self.has(DB)? { self.sound_in_time(&id, &keys.key) } else { Ok(None) } {
            Ok(here) => (here, false),
            Err(VaultError::Io | VaultError::InUse) => (None, true),
            Err(e) => return Err(e),
        };
        if matches!(answer, Some((Side::Here, _))) {
            return match here {
                Some(here) => {
                    drop(here);
                    // The two have gone different ways: what the backup holds is carried too.
                    self.keep_here(keys, Carry::Files(later), from, s, step, Vec::new())
                }
                None if unreadable => Err(VaultError::Unread),
                None => Err(VaultError::Damaged),
            };
        }
        let Choice { loaded, passed, fault, newer } = self.choose(from, &id, &keys.key, copy)?;
        let passed_over: Vec<(Found, Passed)> = passed.iter().map(|(i, why)| (from[*i].clone(), *why)).collect();

        // What he was shown, or nothing for a restore that has not asked yet.
        let shown = answer.map(|a| *a.1);
        let here = match (here, &loaded, shown) {
            (Some(here), None, None) => {
                drop(here);
                return self.keep_here(keys, Carry::No, from, s, step, passed_over);
            }
            // Which holds more of the same history: the records here, or the copy?
            (Some(here), Some((at, there)), None) => {
                // Rows that only set a floor of the numbers are not a way of their own: a restore
                // that could not know the highest number writes one, and so may a backup of such.
                let mine = here.len() - here.trailing(graph::is_floor_row);
                let theirs = there.records().len() - there.records().trailing_floor_rows();
                if theirs > mine && there.head_at(mine) == here.head_at(mine) {
                    Some(here)
                } else if theirs <= mine && here.head_at(theirs) == there.head_at(theirs) {
                    // What the copy knows of the numbers is kept, however little of it is shown.
                    let known = Numbers::of_records(there.records()).ok();
                    drop(loaded);
                    drop(here);
                    return self.keep_here(keys, Carry::Known(known), from, s, step, passed_over);
                } else {
                    let backup = History { made: Some(from[*at].made), ..history(there.records()) };
                    drop(loaded);
                    let records = Records::load(here).map_err(graph_error)?;
                    return Err(VaultError::Parted { here: history(&records), backup });
                }
            }
            (here, ..) => here,
        };

        let Some((used, model)) = loaded else {
            return Err(newer.map_or(VaultError::Damaged, VaultError::Newer));
        };
        let backup = History { made: Some(from[used].made), ..history(model.records()) };
        let listed = model::hashes(model.records()).map_err(|_| VaultError::Io)?;
        // The model in hand is what is restored: its highest numbers are read once, here.
        let target = Numbers::of_records(model.records()).ok();
        drop(model);
        // One graph at a time: that of the backup is gone before the one here is loaded.
        let here = match (here, shown) {
            (here, Some(shown)) => {
                let records = here.map(|h| Records::load(h).map_err(graph_error)).transpose()?;
                let seen = records.as_ref().map(history);
                if (Shown { here: seen, backup }) != shown {
                    return Err(match seen {
                        Some(here) => VaultError::Parted { here, backup },
                        None => VaultError::LiveUnread { backup },
                    });
                }
                records
            }
            (None, None) if unreadable => return Err(VaultError::LiveUnread { backup }),
            // The records here are behind the backup, or there are none that open. What cannot be
            // loaded now is not a reason to fail: its numbers are then unknown.
            (here, None) => here.and_then(|h| Records::load(h).ok()),
        };
        // What the records here hold of the numbers, and no handle on them: they are set aside below.
        let mut sources = vec![here.and_then(|r| Numbers::of_records(&r).ok())];
        let Keys { id, key, row, docs } = keys;
        let path = self.dir.join(DB);
        let newer_files: Vec<&Found> = from[..used].iter().chain(later).copied().collect();
        sources.extend(self.numbers_of(&newer_files, &id, &key, step)?);
        // A restore brings no paper and no export. It raises the floors over what is known, and
        // only if it must, before the copy has its name: a stop leaves the records as they were.
        if target.is_none() { sources.push(None); }
        let plan = model::restore_floors(&target.unwrap_or_default(), &sources);
        if !plan.is_empty() { self.write_floors(copy, &key, &plan)?; }
        let (missing, unread) = self.bring_documents(&docs, &listed, from, step)?;
        // The file must be complete by itself before it gets the records' name.
        if !self.log_empty(copy) { return Err(VaultError::Io); }
        // He has named records: an exchange that was waiting has nothing left to do with them. It ends before
        // anything is changed, the key in the credential store included, so that a note that cannot go stops the
        // restore with his old records opening as they did.
        self.end_note()?;
        if !save_key(s, &id, &key) { return Err(VaultError::Store(StoreError::Unavailable)); }
        self.set_aside()?;
        for name in LIVE {
            if self.has(name)? { return Err(VaultError::Io); }
        }
        self.name_it(copy)?;
        self.discard(copy);
        (self.steps.flush_dir)(&self.dir).map_err(|_| VaultError::Io)?;
        let mut records = self.waiting(|| open_records(&path, &key))?;
        if !read_rows(&path)?.slot_proof_holds(&key) {
            records.mend_slot(&row).map_err(journal_error)?;
        }
        let opened = Opened { records, sheet_ok: true, key_saved: true, docs };
        Ok(Restored { opened, missing, unread, kept_live: false, fault, used: Some(from[used].clone()), passed_over, leapt: plan.leapt.and_then(|n| u32::try_from(n).ok()) })
    }

    /// Only the keys were lost: the records here are kept, their key saved and key row mended.
    ///
    /// `carry` says what is learned of the numbers given elsewhere: the floors are raised over
    /// them, never more.
    fn keep_here(&self, keys: Keys, carry: Carry<'_>, from: &[&Found], s: &dyn SecretStore, step: &dyn Fn(u32, u32) -> bool, passed_over: Vec<(Found, Passed)>) -> Result<Restored, VaultError> {
        let Keys { id, key, row, docs } = keys;
        let path = self.dir.join(DB);
        let mut records = self.waiting(|| open_records(&path, &key))?;
        if !read_rows(&path)?.slot_proof_holds(&key) {
            records.mend_slot(&row).map_err(journal_error)?;
        }
        let sources = match carry {
            Carry::No => vec![],
            Carry::Known(known) => vec![known],
            Carry::Files(later) => {
                let files: Vec<&Found> = from.iter().chain(later).copied().collect();
                self.numbers_of(&files, &id, &key, step)?
            }
        };
        let mut leapt = None;
        if !sources.is_empty() {
            (records, leapt) = self.floors_live(records, &path, &key, &sources)?;
        }
        let key_saved = save_key(s, &id, &key);
        let listed = model::hashes(&records).map_err(|_| VaultError::Io)?;
        let (missing, unread) = self.bring_documents(&docs, &listed, from, step)?;
        let opened = Opened { records, sheet_ok: true, key_saved, docs };
        Ok(Restored { opened, missing, unread, kept_live: true, fault: false, used: None, passed_over, leapt })
    }


    /// The highest numbers of each of these files, read in a scratch copy and between files told
    /// to `step`, which may stop it. `None`: the file cannot be read now, or is slow or gone, or
    /// says nothing a key opens: what was given there is not known. A file of another store is none
    /// of his. A slow file never holds a restore up: it is not waited for.
    fn numbers_of(&self, files: &[&Found], id: &StoreId, key: &DataKey, step: &dyn Fn(u32, u32) -> bool) -> Result<Vec<Option<Numbers>>, VaultError> {
        let scratch = docs::new_name(&self.dir.join("restore"));
        let total = u32::try_from(files.len()).unwrap_or(u32::MAX);
        let mut out = Vec::new();
        for (done, file) in (0u32..).zip(files) {
            if !step(done, total) {
                self.discard(&scratch);
                return Err(VaultError::Stopped);
            }
            out.extend(self.numbers_in(file, id, key, &scratch));
        }
        self.discard(&scratch);
        Ok(out)
    }
    /// `None`: not one of his files. `Some(None)`: his, and not known.
    fn numbers_in(&self, file: &Found, id: &StoreId, key: &DataKey, scratch: &Path) -> Option<Option<Numbers>> {
        // No waiting: a file that is busy now is unknown, and so are a disk that takes no copy, a
        // file that cannot be read and a version of another time. None stops a restore.
        let quick = Files { wait: |_| {}, ..self.files() };
        if backup::clear(&quick, scratch).is_err() || docs::copy(&quick, &file.path, scratch).is_err() { return Some(None); }
        let Ok(rows) = read_rows(scratch) else { return Some(None) };
        if rows.id != *id { return None; }
        if !rows.store_proof_holds(key) { return Some(None); }
        Some(Journal::read_only(scratch, key).ok()
            .and_then(|journal| Records::load(journal).ok())
            .and_then(|records| Numbers::of_records(&records).ok()))
    }

    /// Writes the floors into the copy of a restore, which has no name yet. If they cannot be
    /// written the restore fails the ordinary way, before anything here was replaced.
    fn write_floors(&self, copy: &Path, key: &DataKey, plan: &model::Plan) -> Result<(), VaultError> {
        let mut model = Model::open(open_records(copy, key)?).map_err(|_| VaultError::Io)?;
        model::apply_floors(&mut model, plan.papers, plan.exports).map_err(|_| VaultError::Io)
    }

    /// The same for the records here, which he kept: a model over them, and the records back.
    fn floors_live(&self, records: Records, path: &Path, key: &DataKey, sources: &[Option<Numbers>]) -> Result<(Records, Option<u32>), VaultError> {
        let Ok(mut model) = Model::open(records) else { return Ok((open_records(path, key)?, None)) };
        let target = Numbers::of(&model).ok();
        let mut sources = sources.to_vec();
        if target.is_none() { sources.push(None); }
        let plan = model::restore_floors(&target.unwrap_or_default(), &sources);
        model::apply_floors(&mut model, plan.papers, plan.exports).map_err(|_| VaultError::Io)?;
        Ok((model.into_records(), plan.leapt.and_then(|n| u32::try_from(n).ok())))
    }

    /// Whether the log of the copy is gone, waiting as the other file steps do: a program that
    /// scans a file may hold it for a moment after it was closed.
    fn log_empty(&self, copy: &Path) -> bool {
        let wal = beside(copy, "-wal");
        let held = || fs::metadata(&wal).is_ok_and(|m| m.len() > 0);
        for _ in 0..WAITS {
            if !held() { return true; }
            (self.steps.wait)(WAIT);
        }
        !held()
    }

    /// Copies each listed document into the store, proved. Good ones already there stay, so an
    /// interrupted restore goes on. Returns how many are in neither, and how many could not be
    /// read now.
    fn bring_documents(&self, docs: &Docs, listed: &[[u8; 32]], from: &[&Found], step: &dyn Fn(u32, u32) -> bool) -> Result<(u32, u32), VaultError> {
        let mut folders: Vec<&Path> = Vec::new();
        for folder in from.iter().filter_map(|f| f.path.parent()) {
            if !folders.contains(&folder) { folders.push(folder); }
        }
        let files = self.files();
        let store = self.dir.join(docs::FOLDER);
        if !listed.is_empty() { (files.mkdir)(&store).map_err(|_| VaultError::Io)?; }
        let total = u32::try_from(listed.len()).unwrap_or(u32::MAX);
        let (mut missing, mut unread) = (0, 0);
        for (done, sha256) in (0u32..).zip(listed) {
            if !step(done, total) { return Err(VaultError::Stopped); }
            let mut busy = match docs.get(sha256) {
                Ok(_) => continue,
                // It is there and may well be good: it is left as it is.
                Err(docs::DocError::Io) => { unread += 1; continue; }
                Err(_) => false,
            };
            let name = docs.name(sha256);
            let to = store.join(format!("{}.sealed", docs::hex32(&name)));
            let mut got = false;
            for folder in &folders {
                let there = backup::document_path(folder, &name);
                match backup::proved(&files, docs, &there, &name) {
                    Err(_) => busy = true,
                    Ok(false) => {}
                    Ok(true) => match backup::copy_proved(&files, docs, &there, &to, &name) {
                        Ok(()) => { got = true; break; }
                        Err(Cut::From(_)) => busy = true,
                        Err(Cut::To(_)) => return Err(VaultError::Io),
                    },
                }
            }
            if got { continue; }
            // A backup that has gone is not a backup that lacks the document.
            if folders.iter().any(|f| !f.is_dir()) { return Err(VaultError::Io); }
            if busy { unread += 1 } else { missing += 1 }
        }
        if !step(total, total) { return Err(VaultError::Stopped); }
        Ok((missing, unread))
    }

    /// Moves the records here out of the way, under the next free number. Nothing is deleted.
    fn set_aside(&self) -> Result<(), VaultError> {
        let number = |n: &String| n.to_ascii_lowercase().strip_prefix(ASIDE).and_then(|rest| rest.split('-').next()?.parse::<u32>().ok());
        let last = self.names(&self.dir)?.iter().filter_map(number).max().unwrap_or(0);
        // A log found alone belongs to the last file set aside.
        let mut n = if self.has(DB)? { last.saturating_add(1) } else { last.max(1) };
        for name in LIVE {
            if !self.has(name)? { continue; }
            let ending = &name[DB.len()..];
            while self.has(&format!("{ASIDE}{n}{ending}"))? { n = n.checked_add(1).ok_or(VaultError::Io)?; }
            let (from, to) = (self.dir.join(name), self.dir.join(format!("{ASIDE}{n}{ending}")));
            self.retry(|| (self.steps.rename)(&from, &to)).map_err(|_| VaultError::Io)?;
        }
        (self.steps.flush_dir)(&self.dir).map_err(|_| VaultError::Io)
    }

    fn docs(&self, key: &DataKey) -> Docs {
        let mut docs = Docs::new(&self.dir, key);
        docs.files = self.steps.files;
        docs
    }

    /// Opens the records with the code and puts the key back. Deletes nothing and makes no key.
    pub fn recover(&self, typed: &str, s: &dyn SecretStore) -> Result<Opened, VaultError> {
        if !self.has(DB)? { return Err(VaultError::WrongState); }
        let path = self.dir.join(DB);
        let rows = if hot(&path) { read_rows(&path)? } else { look_at(&path)? };
        let body = rows.usable_slot()?;
        let code = RecoveryCode::parse(typed).map_err(VaultError::Code)?;
        let (_, key) = slot::open(body, &code).map_err(|e| match e {
            SlotError::WrongCode => VaultError::WrongCode,
            SlotError::Newer(v) => VaultError::Newer(v.into()),
            SlotError::Damaged => VaultError::NoKeyPossible,
            SlotError::Random => VaultError::Io,
        })?;
        if !rows.store_proof_holds(&key) { return Err(VaultError::Damaged); }
        let records = self.waiting(|| open_records(&path, &key))?;
        let docs = Arc::new(Docs::new(&self.dir, &key));
        Ok(Opened { records, sheet_ok: rows.slot_proof_holds(&key), key_saved: save_key(s, &rows.id, &key), docs })
    }
}

#[cfg(test)]
#[path = "vault/again_tests.rs"]
mod again_tests;

#[cfg(test)]
#[path = "vault/start_tests.rs"]
mod start_tests;

#[cfg(test)]
mod tests {
    //! V17 and V20: each file step of `finish` is made to fail.
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    pub(super) struct One(pub(super) RefCell<Option<[u8; 32]>>);
    impl SecretStore for One {
        fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(self.0.borrow().map(DataKey::from_bytes)) }
        fn save(&self, _: &StoreId, key: &DataKey) -> Result<(), StoreError> { *self.0.borrow_mut() = Some(*key.expose()); Ok(()) }
    }

    const WAITS_LIMIT: u32 = super::WAITS;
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
            ("build", |s| s.build = |new, p| { (REAL.build)(new, p)?; Err(VaultError::Io) }),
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
        r.vault.steps.remove = |p| if p.to_string_lossy().contains("records.harvest.new.") && p.exists() { broken() } else { (REAL.remove)(p) };
        assert_eq!(r.finish(), Ok(()));
        assert!(r.has("records.harvest") && !r.no_new());
        r.vault.steps = REAL;
        // A name of this run is left alone while it runs; the next run removes it.
        assert!(r.starts_open() && !r.no_new());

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
        let new = r.dir.path().join("records.harvest.new");
        assert_eq!((REAL.build)(&new, &r.pending), Ok(()));
        assert_eq!(prove(&new, &r.pending), Ok(()));
        let other = r.vault.begin().expect("begin");
        assert_eq!(prove(&new, &other), Err(VaultError::Io));
        // A log still holding data means the file is not complete by itself.
        assert_eq!(closed(&new), Ok(()));
        std::fs::write(r.dir.path().join("records.harvest.new-wal"), b"frames").unwrap();
        assert_eq!(closed(&new), Err(VaultError::Io));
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
        r.vault.steps.list = |d| {
            let built = (REAL.list)(d)?.iter().any(|n| n.to_string_lossy().starts_with("records.harvest.new"));
            if built { broken() } else { (REAL.list)(d) }
        };
        r.vault.steps.rename = counted_rename;
        assert_eq!(r.finish(), Err(VaultError::Io));
        assert_eq!(seen(&RENAMES), 0);
        assert!(!r.has("records.harvest"));
    }

    // ---- B4: a restore stopped at any step ----

    use crate::backup::{Backup, Live};
    use crate::model::{store_change, Context, File as Doc, Random};
    use sha2::{Digest, Sha256};

    thread_local! { pub(super) static LEFT: Cell<u32> = const { Cell::new(u32::MAX) }; }
    /// False from the moment the steps run out: as if the program had stopped there.
    fn alive() -> bool { LEFT.with(|l| { let n = l.get(); l.set(n.saturating_sub(1)); n > 0 }) }
    fn step<T>(run: impl FnOnce() -> io::Result<T>) -> io::Result<T> { if alive() { run() } else { Err(io::Error::other("stopped")) } }
    pub(super) const STOPPING: Steps = Steps {
        list: |p| step(|| (REAL.list)(p)),
        build,
        flush: |p| step(|| (REAL.flush)(p)),
        link: |a, b| step(|| (REAL.link)(a, b)),
        rename: |a, b| step(|| (REAL.rename)(a, b)),
        remove: |p| step(|| (REAL.remove)(p)),
        flush_dir: |p| step(|| (REAL.flush_dir)(p)),
        wait: |_| {},
        lock_open: |p| (REAL.lock_open)(p),
        other: |new, make, cx| if alive() { (REAL.other)(new, make, cx) } else { Err(VaultError::Io) },
        files: Files {
            list: |p| step(|| (FILES.list)(p)),
            read: |p, n| step(|| (FILES.read)(p, n)),
            mkdir: |p| step(|| (FILES.mkdir)(p)),
            write: |p, parts| step(|| (FILES.write)(p, parts)),
            flush: |p| step(|| (FILES.flush)(p)),
            rename: |a, b| step(|| (FILES.rename)(a, b)),
            remove: |p| step(|| (FILES.remove)(p)),
            flush_dir: |p| step(|| (FILES.flush_dir)(p)),
            wait: |_| {},
            copy: |a, b| if alive() { (FILES.copy)(a, b) } else { Err(Cut::To(io::Error::other("stopped"))) },
            same: |a, b| step(|| (FILES.same)(a, b)),
            through: |p| step(|| (FILES.through)(p)),
        },
    };

    struct Held<'a>(std::cell::RefCell<&'a mut Model>);
    impl Live for Held<'_> {
        fn head_at(&self, n: i64) -> Option<[u8; 32]> { self.0.borrow().head_at(n) }
        fn documents(&self) -> Vec<[u8; 32]> { self.0.borrow().documents().iter().map(|d| d.id.sha256()).collect() }
        fn mend_slot(&self, row: SlotRow) -> bool { self.0.borrow_mut().mend_slot(&row).is_ok() }
    }

    /// A backup of three documents, the words, and the graph it holds.
    pub(super) fn backed_up() -> (tempfile::TempDir, String, String) {
        let (dir, target) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let vault = Vault::acquire(dir.path()).unwrap();
        let pending = vault.begin().unwrap();
        let words = pending.words().join(" ");
        let opened = vault.finish(&pending, &words, false, &One::default()).unwrap();
        let mut model = Model::open(opened.records).unwrap();
        for n in 0..3 {
            let bytes = format!("an invented picture {n}").into_bytes();
            let sha256: [u8; 32] = Sha256::digest(&bytes).into();
            opened.docs.put(&sha256, bytes, "p.jpg", 0).unwrap();
            let file = Doc { sha256, name: "p.jpg", bytes: 1, media_type: "image/jpeg", pages: None };
            let built = store_change(&model, &file, &mut Context { now: model::lit::Time(0), mint: &mut Random }).unwrap().unwrap();
            model.commit(built).unwrap();
        }
        let export = model.records().export().unwrap();
        Backup::at(target.path(), &pending.id).make(&dir.path().join(DB), &opened.docs, &Held(std::cell::RefCell::new(&mut model)), "", 1_000, &|| true).unwrap();
        (target, words, export)
    }

    /// The statements of records without the floor of the numbers, which a restore that cannot
    /// know the highest number given adds: it leaps over it (W3-help section 5).
    pub(super) fn plain(records: &Records) -> String {
        records.export().unwrap().lines().filter(|l| !l.contains("#papersAbove>") && !l.contains("#exportsAbove>")).collect::<Vec<_>>().join("\n")
    }

    /// Our files and their bytes. Windows refuses to read the lock file while it is held.
    pub(super) fn contents(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let ours = |e: &fs::DirEntry| e.path().is_file() && e.file_name() != "harvest.lock";
        let mut out: Vec<(String, Vec<u8>)> = fs::read_dir(dir).unwrap().map(|e| e.unwrap()).filter(ours)
            .map(|e| (e.file_name().to_string_lossy().into_owned(), fs::read(e.path()).unwrap())).collect();
        out.sort();
        out
    }

    pub(super) fn sealed(dir: &Path) -> usize {
        fs::read_dir(dir.join("documents")).map_or(0, |d| d.filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".sealed")).count())
    }

    #[test]
    fn b4_a_restore_stopped_at_any_step_is_never_a_first_run_and_can_be_done_again() {
        let (target, words, export) = backed_up();
        let found = Backup::find(target.path()).unwrap();
        for damaged_first in [false, true] {
            let mut finished = false;
            for stop in 0..200 {
                let s = One::default();
                let dir = tempfile::tempdir().unwrap();
                if damaged_first {
                    let other = Vault::acquire(dir.path()).unwrap();
                    let pending = other.begin().unwrap();
                    let typed = pending.words().join(" ");
                    let mut opened = other.finish(&pending, &typed, false, &s).unwrap();
                    opened.records.commit(&Default::default()).unwrap();
                    drop(opened);
                    let db = Connection::open(dir.path().join(DB)).unwrap();
                    db.execute("UPDATE journal SET sealed=zeroblob(length(sealed))", []).unwrap();
                    drop(db);
                    fs::write(dir.path().join(WAL), b"an invented log").unwrap();
                }
                let was: Vec<Vec<u8>> = [DB, WAL].iter().filter_map(|n| fs::read(dir.path().join(n)).ok()).collect();
                let kept = |dir: &Path| {
                    let all = contents(dir);
                    was.iter().all(|bytes| all.iter().any(|(_, b)| b == bytes))
                };
                let mut vault = Vault::acquire(dir.path()).unwrap();
                vault.steps = STOPPING;
                LEFT.with(|l| l.set(stop));
                let done = vault.restore(&found, &words, &s, &|_, _| true).map(drop);
                LEFT.with(|l| l.set(u32::MAX));
                vault.steps = REAL;
                assert!(kept(dir.path()), "stop {stop}: the old bytes");
                match vault.start(&s) {
                    Ok(Start::Open(o)) => assert_eq!(plain(&o.records), export, "stop {stop}"),
                    Err(VaultError::Damaged | VaultError::RecordsGone) => {}
                    Ok(Start::NeedsCode { .. }) => assert!(damaged_first, "stop {stop}"),
                    // Nothing of the records had reached this folder yet.
                    Ok(Start::FirstRun) => assert!(!damaged_first && sealed(dir.path()) == 0, "stop {stop}"),
                    Err(e) => panic!("stop {stop}: {e:?}"),
                }
                // A normal start may write into a damaged file, so what is there now is what must stay.
                let done_already = matches!(vault.start(&s), Ok(Start::Open(_)));
                let before: Vec<Vec<u8>> = contents(dir.path()).into_iter().filter(|(n, _)| n == DB || n == WAL || n.contains("set aside")).map(|(_, b)| b).collect();
                let again = vault.restore(&found, &words, &s, &|_, _| true).unwrap_or_else(|e| panic!("stop {stop}: {e:?}"));
                assert_eq!((plain(&again.opened.records), again.missing), (export.clone(), 0), "stop {stop}");
                let after = contents(dir.path());
                if !done_already {
                    assert!(before.iter().all(|bytes| after.iter().any(|(_, b)| b == bytes)), "stop {stop}: the old bytes, after the second");
                }
                if done.is_ok() && stop > 0 {
                    finished = true;
                    break;
                }
            }
            assert!(finished);
        }
    }

    #[test]
    fn b4_a_log_found_alone_goes_with_the_last_file_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::acquire(dir.path()).unwrap();
        let names = || contents(dir.path()).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
        let put = |name: &str| fs::write(dir.path().join(name), name).unwrap();
        put(WAL);
        vault.set_aside().unwrap();
        assert_eq!(names(), ["records.harvest set aside 1-wal"]);
        put(DB);
        put(WAL);
        put("records.harvest-shm");
        put("records.harvest-journal");
        vault.set_aside().unwrap();
        put(WAL);
        vault.set_aside().unwrap();
        assert_eq!(names(), [
            "records.harvest set aside 1-wal", "records.harvest set aside 2", "records.harvest set aside 2-journal",
            "records.harvest set aside 2-shm", "records.harvest set aside 2-wal", "records.harvest set aside 3-wal",
        ]);
        assert_eq!(fs::read(dir.path().join("records.harvest set aside 2-wal")).unwrap(), WAL.as_bytes());
    }

    #[test]
    fn a_restore_names_nothing_while_the_old_names_are_taken() {
        let (target, words, _) = backed_up();
        let found = Backup::find(target.path()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(DB), b"not records").unwrap();
        let mut vault = Vault::acquire(dir.path()).unwrap();
        // A rename that only says it worked.
        vault.steps.rename = |_, _| Ok(());
        assert_eq!(vault.restore(&found, &words, &One::default(), &|_, _| true).err(), Some(VaultError::Io));
        assert_eq!(fs::read(dir.path().join(DB)).unwrap(), b"not records");
        vault.steps = REAL;
        vault.steps.files.copy = |_, _| Err(Cut::To(io::ErrorKind::StorageFull.into()));
        assert_eq!(vault.restore(&found, &words, &One::default(), &|_, _| true).err(), Some(VaultError::Io), "no older file is taken for a full disk here");
    }

    #[test]
    fn a_backup_file_that_cannot_be_read_is_not_a_wrong_word() {
        let (target, words, _) = backed_up();
        let found = Backup::find(target.path()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::acquire(dir.path()).unwrap();
        vault.steps.files.copy = |_, _| Err(Cut::From(io::Error::other("unplugged")));
        assert_eq!(vault.restore(&found, &words, &One::default(), &|_, _| true).err(), Some(VaultError::FileUnread { file: found[0].clone() }));
    }

    #[test]
    fn a_newest_file_that_cannot_be_read_now_is_named_and_not_passed_over() {
        let (target, words, export) = backed_up();
        let mut found = Backup::find(target.path()).unwrap();
        // A second file, newer by its name, that no one can read.
        let held = found[0].path().with_file_name("records 2099-01-01 000000 00000001 00000000.harvest");
        fs::copy(found[0].path(), &held).unwrap();
        found = Backup::find(target.path()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::acquire(dir.path()).unwrap();
        vault.steps.wait = |_| {};
        vault.steps.files.copy = |a, b| if a.to_string_lossy().contains("2099") { Err(Cut::From(io::Error::from_raw_os_error(33))) } else { (FILES.copy)(a, b) };
        let done = vault.restore(&found, &words, &One::default(), &|_, _| true);
        assert_eq!(done.err(), Some(VaultError::FileUnread { file: found[0].clone() }));
        assert!(!dir.path().join(DB).exists());
        // He leaves it out.
        let done = vault.restore(&found[1..], &words, &One::default(), &|_, _| true).unwrap();
        assert_eq!(plain(&done.opened.records), export);
        assert_eq!(done.used.as_ref(), Some(&found[1]));
    }

    #[test]
    fn r9_records_that_cannot_be_set_aside_leave_everything_as_it_was() {
        let (target, words, _) = backed_up();
        let found = Backup::find(target.path()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::acquire(dir.path()).unwrap();
        vault.steps.wait = |_| {};
        vault.restore(&found, &words, &One::default(), &|_, _| true).map(drop).unwrap();
        let db = dir.path().join(DB);
        let before = contents(dir.path());
        crate::backup::shut(&db, true);
        let Err(VaultError::LiveUnread { backup }) = vault.restore(&found, &words, &One::default(), &|_, _| true) else { panic!("expected LiveUnread") };
        vault.steps.rename = |_, _| Err(io::Error::other("made to fail"));
        let done = vault.restore_parted(Side::Backup, &Shown { here: None, backup }, &found, &words, &One::default(), &|_, _| true);
        crate::backup::shut(&db, false);
        assert_eq!(done.err(), Some(VaultError::Io));
        assert!(contents(dir.path()) == before);
    }

    // ---- numbers, and what a restore must not wait for ----

    /// The older file and a newer one that is busy: a copy of the real one under a name of 2099.
    fn with_a_busy_newer_file() -> (tempfile::TempDir, String, Vec<Found>) {
        let (target, words, _) = backed_up();
        let found = Backup::find(target.path()).unwrap();
        let held = found[0].path().with_file_name("records 2099-01-01 000000 00000001 00000000.harvest");
        fs::copy(found[0].path(), &held).unwrap();
        let found = Backup::find(target.path()).unwrap();
        (target, words, found)
    }

    #[test]
    fn a_newer_file_that_is_busy_is_unknown_and_is_not_waited_for() {
        let (_target, words, found) = with_a_busy_newer_file();
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::acquire(dir.path()).unwrap();
        vault.steps.wait = wait;
        vault.steps.files.copy = |a, b| if a.to_string_lossy().contains("2099") { Err(Cut::From(io::Error::from_raw_os_error(33))) } else { (FILES.copy)(a, b) };
        reset();
        let done = vault.restore_with(&found[..1], &found[1..], &words, &One::default(), &|_, _| true).unwrap();
        assert_eq!(seen(&WAITS), 0, "a file that is busy is not waited for");
        assert!(done.leapt.is_some(), "what was given there is not known");
    }

    #[test]
    fn a_stop_between_the_newer_files_changes_nothing() {
        let (_target, words, found) = with_a_busy_newer_file();
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::acquire(dir.path()).unwrap();
        let before = contents(dir.path());
        let done = vault.restore_with(&found[..1], &found[1..], &words, &One::default(), &|_, _| false);
        assert_eq!(done.err(), Some(VaultError::Stopped));
        assert!(contents(dir.path()) == before && !dir.path().join(DB).exists());
    }

    thread_local! { static LOG: RefCell<Option<PathBuf>> = const { RefCell::new(None) }; }
    fn log_goes_at_the_third_wait(_: Duration) {
        if count(&WAITS) == 3 {
            LOG.with(|l| fs::remove_file(l.borrow().as_ref().unwrap()).unwrap());
        }
    }

    #[test]
    fn a_log_that_is_held_a_moment_is_waited_for_and_one_that_stays_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("restore.x.new");
        let log = beside(&copy, "-wal");
        let mut vault = Vault::acquire(dir.path()).unwrap();
        assert!(vault.log_empty(&copy), "no log: nothing to wait for");
        fs::write(&log, b"held by a scanner").unwrap();
        LOG.with(|l| *l.borrow_mut() = Some(log.clone()));
        vault.steps.wait = log_goes_at_the_third_wait;
        reset();
        assert!(vault.log_empty(&copy));
        assert_eq!(seen(&WAITS), 3);
        fs::write(&log, b"held for good").unwrap();
        vault.steps.wait = wait;
        reset();
        assert!(!vault.log_empty(&copy));
        assert_eq!(seen(&WAITS), WAITS_LIMIT);
    }

    #[test]
    fn floors_that_cannot_be_written_are_an_error_before_anything_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::acquire(dir.path()).unwrap();
        let plan = model::Plan { papers: Some(5), exports: None, leapt: None };
        assert!(vault.write_floors(&dir.path().join("restore.none.new"), &DataKey::from_bytes([1; 32]), &plan).is_err());
        assert!(contents(dir.path()).is_empty());
    }
}
