//! Append-only sealed journal. Each row is one change, encrypted, and bound to its position
//! and to the row before it, so an edited, moved, swapped or missing row is always detected.
//!
//! What is sealed is a payload, and its first byte says its form: 0, the change itself, as long as
//! it starts with that byte; 1, the change's length (u32, big-endian) and one zstd frame.
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, io::Read, path::Path, time::Duration};
use zeroize::Zeroizing;

const FORMAT: i64 = 1;
/// The largest change that is saved, and the largest length a compressed row may state.
const LIMIT: usize = 64 << 20;
const LEVEL: i32 = 3;
/// How long a statement waits for another connection.
const WAIT: Duration = Duration::from_secs(5);
type Hash = [u8; 32];

pub struct DataKey(Zeroizing<[u8; 32]>);
impl DataKey {
    pub fn random() -> Result<Self, Error> {
        let mut k = Zeroizing::new([0u8; 32]);
        getrandom::fill(k.as_mut()).map_err(|_| Error::Random)?;
        Ok(DataKey(k))
    }
    pub fn from_bytes(bytes: [u8; 32]) -> Self { DataKey(Zeroizing::new(bytes)) }
    /// The raw key, for the two key slots only.
    pub fn expose(&self) -> &[u8; 32] { &self.0 }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the records file could not be read or written: {0}")]
    Storage(#[from] rusqlite::Error),
    #[error("record {0} does not open: the key is wrong or the record was changed")]
    Sealed(i64),
    #[error("record {0} is missing or out of order")]
    Order(i64),
    #[error("these records were made by a newer version of HARVEST (format {0})")]
    Newer(i64),
    #[error("the system could not supply random numbers")]
    Random,
    #[error("record {0} is damaged")]
    Damaged(i64),
    #[error("the change is too large to be saved")]
    TooBig,
}

impl Error {
    /// Whether the disk had no room.
    pub fn is_full(&self) -> bool {
        matches!(self, Error::Storage(e) if e.sqlite_error_code() == Some(rusqlite::ffi::ErrorCode::DiskFull))
    }
}

/// The key row that the recovery code opens, with its proof under the data key.
#[derive(Clone)]
pub struct SlotRow {
    pub(crate) body: Vec<u8>,
    pub(crate) nonce: Vec<u8>,
    pub(crate) proof: Vec<u8>,
}
/// What a proof of the key row is bound to.
pub(crate) fn slot_aad(body: &[u8]) -> Vec<u8> { [b"harvest-keyslot-1".as_slice(), body].concat() }

pub struct Journal {
    db: Connection, cipher: XChaCha20Poly1305, seq: i64, head: Hash,
    /// The head after each row, so that a copy can be compared at its length.
    heads: Vec<Hash>,
    /// The busy timeout that was in force when the log was last emptied.
    #[cfg(test)]
    waited: Option<i64>,
}

/// A connection that can write. When SQLite cannot get a file for writing (another program holds it)
/// it opens it read-only without an error (`winOpen` on Windows, `unixOpen` elsewhere), and the first
/// write fails with READONLY. Asking here, at the open, names that cause where it happens, before
/// anything is read through the connection, and does not leave it to whichever statement writes first.
fn writing(path: &Path) -> Result<Connection, Error> {
    let db = Connection::open(path)?;
    if db.is_readonly(rusqlite::MAIN_DB)? {
        return Err(rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_READONLY), None).into());
    }
    Ok(db)
}
/// How a connection that writes is set, and the tables it writes to.
fn set_up(db: &Connection) -> Result<(), Error> {
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA fullfsync=ON;
            CREATE TABLE IF NOT EXISTS journal(seq INTEGER PRIMARY KEY, nonce BLOB NOT NULL, sealed BLOB NOT NULL) STRICT;
            CREATE TABLE IF NOT EXISTS head(one INTEGER PRIMARY KEY CHECK(one=1), seq INTEGER NOT NULL, nonce BLOB NOT NULL, sealed BLOB NOT NULL) STRICT;")?;
    db.pragma_update(None, "user_version", FORMAT)?;
    Ok(())
}
/// The shorter form of a change. Uncompressed only if it can be told from a compressed one.
fn pack(change: &[u8]) -> Result<Cow<'_, [u8]>, Error> {
    let length = u32::try_from(change.len()).ok().filter(|_| change.len() <= LIMIT).ok_or(Error::TooBig)?;
    let plain = change.first() == Some(&0);
    match zstd::bulk::compress(change, LEVEL) {
        Ok(frame) if !plain || frame.len() + 5 < change.len() => Ok([&[1][..], &length.to_be_bytes(), &frame].concat().into()),
        _ if plain => Ok(change.into()),
        // Only a lack of memory stops the compressor.
        _ => Err(Error::TooBig),
    }
}
/// The change that a payload holds.
pub(crate) fn unpack(seq: i64, payload: &[u8]) -> Result<Cow<'_, [u8]>, Error> {
    match payload.split_first() {
        Some((0, _)) => Ok(payload.into()),
        Some((1, rest)) => inflate(rest).map(Cow::Owned).ok_or(Error::Damaged(seq)),
        _ => Err(Error::Damaged(seq)),
    }
}
/// Exactly one frame of exactly the stated length. Memory grows with what comes out of the frame,
/// never with what the length claims.
fn inflate(stated: &[u8]) -> Option<Vec<u8>> {
    let (length, frame) = stated.split_first_chunk::<4>()?;
    let length = usize::try_from(u32::from_be_bytes(*length)).ok().filter(|n| *n <= LIMIT)?;
    let mut decoder = zstd::stream::read::Decoder::with_buffer(frame).ok()?.single_frame();
    let mut out = Vec::new();
    (&mut decoder).take(length as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() == length && decoder.finish().is_empty()).then_some(out)
}

fn bound(seq: i64, previous: &Hash) -> Vec<u8> {
    let mut a = b"harvest-journal-1".to_vec();
    a.extend(seq.to_be_bytes());
    a.extend(previous);
    a
}
fn link(aad: &[u8], nonce: &[u8], sealed: &[u8]) -> Hash {
    let mut h = Sha256::new();
    h.update(aad); h.update(nonce); h.update(sealed);
    h.finalize().into()
}

impl Journal {
    /// Opens or creates the file and checks every row before returning.
    pub fn open(path: &Path, key: &DataKey) -> Result<Self, Error> {
        let db = writing(path)?;
        let found: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if found > FORMAT { return Err(Error::Newer(found)); }
        set_up(&db)?;
        Journal::verified(db, key)
    }
    /// For the tests of long walks only: the same without the flushes, which cost most of their
    /// time and prove nothing there. Not in the app: it is there for the tests of this crate alone.
    #[cfg(test)]
    pub(crate) fn open_unflushed(path: &Path, key: &DataKey) -> Result<Self, Error> {
        let db = Connection::open(path)?;
        set_up(&db)?;
        db.execute_batch("PRAGMA synchronous=OFF; PRAGMA fullfsync=OFF;")?;
        Journal::verified(db, key)
    }
    /// How many of the last rows `only` is true of, counting back from the end. Each row is read on
    /// its own, since the head before it is known: a row that cannot be read ends the count.
    pub(crate) fn trailing(&self, only: impl Fn(&[u8]) -> bool) -> i64 {
        let mut count = 0;
        while count < self.seq {
            let seq = self.seq - count;
            let previous = match usize::try_from(seq - 2).ok().and_then(|at| self.heads.get(at)) {
                Some(head) => *head,
                None if seq == 1 => [0; 32],
                None => break,
            };
            let row = self.db.query_row("SELECT nonce,sealed FROM journal WHERE seq=?", [seq], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?)));
            let Ok((nonce, sealed)) = row else { break };
            let Ok(payload) = self.unseal(seq, &bound(seq, &previous), &nonce, &sealed) else { break };
            let Ok(change) = unpack(seq, &payload) else { break };
            if !only(&change) { break; }
            count += 1;
        }
        count
    }
    /// Opens an existing file and checks every row, writing nothing to it.
    pub(crate) fn read_only(path: &Path, key: &DataKey) -> Result<Self, Error> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        db.busy_timeout(WAIT)?;
        let found: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if found > FORMAT { return Err(Error::Newer(found)); }
        Journal::verified(db, key)
    }
    /// Takes a connection that can write, for a file that `read_only` has just checked.
    pub(crate) fn writable(&mut self, path: &Path) -> Result<(), Error> {
        let db = writing(path)?;
        set_up(&db)?;
        self.db = db;
        Ok(())
    }
    fn verified(db: Connection, key: &DataKey) -> Result<Self, Error> {
        let mut j = Journal {
            db, cipher: XChaCha20Poly1305::new(key.0.as_ref().into()), seq: 0, head: [0; 32], heads: Vec::new(),
            #[cfg(test)]
            waited: None,
        };
        j.verify()?;
        Ok(j)
    }
    /// The head when the journal had `length` rows.
    pub fn head_at(&self, length: i64) -> Option<[u8; 32]> {
        match usize::try_from(length).ok()? {
            0 => Some([0; 32]),
            n => self.heads.get(n - 1).copied(),
        }
    }
    /// Puts the key row back, through the one connection that writes. A row whose proof does not
    /// hold under this key is refused.
    pub fn mend_slot(&mut self, row: &SlotRow) -> Result<(), Error> {
        if row.nonce.len() != 24 { return Err(Error::Sealed(0)); }
        self.unseal(0, &slot_aad(&row.body), &row.nonce, &row.proof)?;
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS keyslot(one INTEGER PRIMARY KEY CHECK(one=1), body BLOB NOT NULL, nonce BLOB NOT NULL, proof BLOB NOT NULL) STRICT")?;
        let done = tx.execute("INSERT OR REPLACE INTO keyslot(one,body,nonce,proof) VALUES(1,?,?,?)", params![row.body, row.nonce, row.proof])?;
        if done != 1 { return Err(rusqlite::Error::StatementChangedRows(done).into()); }
        tx.commit()?;
        self.empty_log();
        Ok(())
    }
    /// Which store the key row names. Not secret.
    pub fn store_id(&self) -> Option<crate::slot::StoreId> {
        let body = self.db.query_row("SELECT body FROM keyslot", [], |r| r.get::<_, Vec<u8>>(0)).ok()?;
        crate::slot::inspect(&body).ok()
    }
    pub fn len(&self) -> i64 { self.seq }
    pub fn is_empty(&self) -> bool { self.seq == 0 }

    fn seal(&self, aad: &[u8], plain: &[u8]) -> Result<([u8; 24], Vec<u8>), Error> {
        let mut nonce = [0u8; 24];
        getrandom::fill(&mut nonce).map_err(|_| Error::Random)?;
        let sealed = self.cipher.encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad }).map_err(|_| Error::Sealed(self.seq + 1))?;
        Ok((nonce, sealed))
    }
    fn unseal(&self, seq: i64, aad: &[u8], nonce: &[u8], sealed: &[u8]) -> Result<Vec<u8>, Error> {
        if nonce.len() != 24 { return Err(Error::Sealed(seq)); }
        self.cipher.decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad }).map_err(|_| Error::Sealed(seq))
    }

    /// Commits one change. When this returns, the change is on disk. A change over 64 MiB is
    /// refused before anything is written.
    pub fn append(&mut self, change: &[u8]) -> Result<i64, Error> {
        let seq = self.seq + 1;
        let aad = bound(seq, &self.head);
        let (nonce, sealed) = self.seal(&aad, &pack(change)?)?;
        let head = link(&aad, &nonce, &sealed);
        // The sealed head records how long the journal is, so rows cut from the end are noticed.
        let (hn, hs) = self.seal(b"harvest-head-1", &[&seq.to_be_bytes()[..], &head].concat())?;
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row = tx.execute("INSERT INTO journal(seq,nonce,sealed) VALUES(?,?,?)", params![seq, nonce, sealed])?;
        let end = tx.execute("INSERT INTO head(one,seq,nonce,sealed) VALUES(1,?,?,?) ON CONFLICT(one) DO UPDATE SET seq=excluded.seq,nonce=excluded.nonce,sealed=excluded.sealed", params![seq, hn, hs])?;
        // A file can be made to drop a row without an error.
        if (row, end) != (1, 1) { return Err(rusqlite::Error::StatementChangedRows(row.min(end)).into()); }
        tx.commit()?;
        (self.seq, self.head) = (seq, head);
        self.heads.push(head);
        self.empty_log();
        Ok(seq)
    }

    /// Copies the log into the records file and cuts it to nothing, so that the file alone is
    /// complete. The change is already safe in the log, so a failure here is not one: the next
    /// commit tries again.
    fn empty_log(&mut self) {
        // No waiting: while a backup reads, every answer would wait the whole timeout.
        let _ = self.db.busy_timeout(Duration::ZERO);
        #[cfg(test)]
        { self.waited = self.db.query_row("PRAGMA busy_timeout", [], |r| r.get(0)).ok(); }
        let _ = self.db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        let _ = self.db.busy_timeout(WAIT);
    }

    /// Hands every change to `each`, oldest first, checking the chain on the way.
    pub fn replay(&self, mut each: impl FnMut(i64, &[u8])) -> Result<(i64, Hash), Error> {
        self.payloads(|seq, payload| {
            each(seq, &unpack(seq, &payload)?);
            Ok(())
        })
    }
    /// The same, with each row's payload as it is stored, for `unpack`.
    pub(crate) fn payloads<E: From<Error>>(&self, mut each: impl FnMut(i64, Vec<u8>) -> Result<(), E>) -> Result<(i64, Hash), E> {
        self.walk(|seq, payload, _| each(seq, payload))
    }
    /// Each row's payload and the head after it.
    fn walk<E: From<Error>>(&self, mut each: impl FnMut(i64, Vec<u8>, Hash) -> Result<(), E>) -> Result<(i64, Hash), E> {
        let mut q = self.db.prepare("SELECT seq,nonce,sealed FROM journal ORDER BY seq").map_err(Error::from)?;
        let mut rows = q.query([]).map_err(Error::from)?;
        let (mut at, mut head) = (0i64, [0u8; 32]);
        while let Some(r) = rows.next().map_err(Error::from)? {
            let row: rusqlite::Result<(i64, Vec<u8>, Vec<u8>)> = (|| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))();
            let (seq, nonce, sealed) = row.map_err(Error::from)?;
            if seq != at + 1 { return Err(Error::Order(at + 1).into()); }
            let aad = bound(seq, &head);
            let payload = self.unseal(seq, &aad, &nonce, &sealed)?;
            head = link(&aad, &nonce, &sealed);
            each(seq, payload, head)?;
            at = seq;
        }
        Ok((at, head))
    }

    fn verify(&mut self) -> Result<(), Error> {
        let mut heads = Vec::new();
        let (at, head) = self.walk(|seq, payload, head| {
            unpack(seq, &payload)?;
            heads.push(head);
            Ok::<_, Error>(())
        })?;
        let stored: Option<(Vec<u8>, Vec<u8>)> = self.db.query_row("SELECT nonce,sealed FROM head", [], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        match stored {
            None if at == 0 => {}
            None => return Err(Error::Order(at)),
            Some((n, s)) => {
                if self.unseal(at, b"harvest-head-1", &n, &s)? != [&at.to_be_bytes()[..], &head].concat() { return Err(Error::Order(at + 1)); }
            }
        }
        (self.seq, self.head, self.heads) = (at, head, heads);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// J4: the log is emptied without waiting, and the usual wait is back afterwards.
    #[test]
    fn j4_the_log_is_emptied_without_waiting() {
        let dir = tempfile::tempdir().expect("a folder");
        let mut j = Journal::open(&dir.path().join("j"), &DataKey::from_bytes([1; 32])).expect("opens");
        j.append(b"one").expect("saved");
        assert_eq!(j.waited, Some(0), "the busy timeout while the log was emptied");
        let after: i64 = j.db.query_row("PRAGMA busy_timeout", [], |r| r.get(0)).expect("read back");
        assert_eq!(after, 5000);
    }

    /// A change counts as saved only when it has reached the disk, not the system's cache.
    #[test]
    fn a_commit_waits_for_the_disk() {
        let dir = tempfile::tempdir().expect("a folder");
        let mut j = Journal::open(&dir.path().join("j"), &DataKey::from_bytes([1; 32])).expect("opens");
        for _ in 0..2 {
            let mode: String = j.db.query_row("PRAGMA journal_mode", [], |r| r.get(0)).expect("mode");
            let number = |name: &str| j.db.query_row(&format!("PRAGMA {name}"), [], |r| r.get::<_, i64>(0)).expect("number");
            assert_eq!((mode.as_str(), number("synchronous"), number("fullfsync")), ("wal", 2, 1));
            j.append(b"one").expect("saved");
        }
    }
}

#[cfg(test)]
mod full_disk {
    use super::Error;
    use rusqlite::ffi;

    #[test]
    fn only_a_disk_without_room_is_full() {
        let said = |code| Error::Storage(rusqlite::Error::SqliteFailure(ffi::Error::new(code), None));
        assert!(said(ffi::SQLITE_FULL).is_full());
        assert!(!said(ffi::SQLITE_IOERR).is_full());
        assert!(!Error::TooBig.is_full());
    }
}
