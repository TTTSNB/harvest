//! Append-only sealed journal. Each row is one change, encrypted, and bound to its position
//! and to the row before it, so an edited, moved, swapped or missing row is always detected.
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::path::Path;
use zeroize::Zeroizing;

const FORMAT: i64 = 1;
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
}

pub struct Journal { db: Connection, cipher: XChaCha20Poly1305, seq: i64, head: Hash }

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
        let db = Connection::open(path)?;
        let found: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if found > FORMAT { return Err(Error::Newer(found)); }
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA fullfsync=ON;
            CREATE TABLE IF NOT EXISTS journal(seq INTEGER PRIMARY KEY, nonce BLOB NOT NULL, sealed BLOB NOT NULL) STRICT;
            CREATE TABLE IF NOT EXISTS head(one INTEGER PRIMARY KEY CHECK(one=1), seq INTEGER NOT NULL, nonce BLOB NOT NULL, sealed BLOB NOT NULL) STRICT;")?;
        db.pragma_update(None, "user_version", FORMAT)?;
        let mut j = Journal { db, cipher: XChaCha20Poly1305::new(key.0.as_ref().into()), seq: 0, head: [0; 32] };
        j.verify()?;
        Ok(j)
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

    /// Commits one change. When this returns, the change is on disk.
    pub fn append(&mut self, change: &[u8]) -> Result<i64, Error> {
        let seq = self.seq + 1;
        let aad = bound(seq, &self.head);
        let (nonce, sealed) = self.seal(&aad, change)?;
        let head = link(&aad, &nonce, &sealed);
        // The sealed head records how long the journal is, so rows cut from the end are noticed.
        let (hn, hs) = self.seal(b"harvest-head-1", &[&seq.to_be_bytes()[..], &head].concat())?;
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("INSERT INTO journal(seq,nonce,sealed) VALUES(?,?,?)", params![seq, nonce, sealed])?;
        tx.execute("INSERT INTO head(one,seq,nonce,sealed) VALUES(1,?,?,?) ON CONFLICT(one) DO UPDATE SET seq=excluded.seq,nonce=excluded.nonce,sealed=excluded.sealed", params![seq, hn, hs])?;
        tx.commit()?;
        (self.seq, self.head) = (seq, head);
        Ok(seq)
    }

    /// Hands every change to `each`, oldest first, checking the chain on the way.
    pub fn replay(&self, mut each: impl FnMut(i64, &[u8])) -> Result<(i64, Hash), Error> {
        let mut q = self.db.prepare("SELECT seq,nonce,sealed FROM journal ORDER BY seq")?;
        let mut rows = q.query([])?;
        let (mut at, mut head) = (0i64, [0u8; 32]);
        while let Some(r) = rows.next()? {
            let (seq, nonce, sealed): (i64, Vec<u8>, Vec<u8>) = (r.get(0)?, r.get(1)?, r.get(2)?);
            if seq != at + 1 { return Err(Error::Order(at + 1)); }
            let aad = bound(seq, &head);
            each(seq, &self.unseal(seq, &aad, &nonce, &sealed)?);
            head = link(&aad, &nonce, &sealed);
            at = seq;
        }
        Ok((at, head))
    }

    fn verify(&mut self) -> Result<(), Error> {
        let (at, head) = self.replay(|_, _| {})?;
        let stored: Option<(Vec<u8>, Vec<u8>)> = self.db.query_row("SELECT nonce,sealed FROM head", [], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        match stored {
            None if at == 0 => {}
            None => return Err(Error::Order(at)),
            Some((n, s)) => {
                if self.unseal(at, b"harvest-head-1", &n, &s)? != [&at.to_be_bytes()[..], &head].concat() { return Err(Error::Order(at + 1)); }
            }
        }
        (self.seq, self.head) = (at, head);
        Ok(())
    }
}
