//! The documents, one sealed file each: `documents/<name>.sealed` in the records folder. The name
//! comes from the data key and the file's hash, so whoever has the same file learns nothing from it.
//!
//! Bytes, version 1: `01 || nonce (24) || tag (16) || ciphertext`, where the plain text is the
//! file, then its note (time added, name), then the note's length. Nothing is ever deleted here.
use crate::journal::DataKey;
use crate::vault::{retry, WAITS};
use chacha20poly1305::{aead::{AeadInPlace, KeyInit}, Tag, XChaCha20Poly1305, XNonce};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, ffi::OsString, fs::{self, File}, io::{self, Read, Write}, path::{Path, PathBuf}, sync::{atomic::{AtomicU32, Ordering}, OnceLock}, time::Duration};

/// The largest file that is taken in.
pub const LIMIT: usize = 100_000_000;
/// A longer name is not a file name.
const NAME_LIMIT: usize = 65_536;
const VERSION: u8 = 1;
const HEAD: usize = 1 + 24 + 16;
/// The largest sealed file that can be right.
pub(crate) const SEALED_LIMIT: u64 = (HEAD + LIMIT + 8 + NAME_LIMIT + 4) as u64;
pub(crate) const FOLDER: &str = "documents";

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DocError {
    #[error("the document is not there")]
    Missing,
    #[error("the document is damaged or belongs to other records")]
    Damaged,
    #[error("the file is too large")]
    TooBig,
    #[error("there is no room left on the disk")]
    Full,
    #[error("the document could not be read or written")]
    Io,
}
pub(crate) fn doc_error(e: io::Error) -> DocError {
    match e.kind() {
        io::ErrorKind::NotFound => DocError::Missing,
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => DocError::Full,
        _ => DocError::Io,
    }
}

/// What a sealed file holds.
pub struct Sealed {
    pub bytes: Vec<u8>,
    pub name: String,
    /// Seconds since 1970, UTC.
    pub added: i64,
}

/// A sealed file that no record names.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Orphan(pub(crate) [u8; 32]);

#[derive(Default)]
pub struct Look {
    pub orphans: Vec<Orphan>,
    /// Hashes of known documents that have no sealed file.
    pub missing: Vec<[u8; 32]>,
}

/// The small sealed files of the records folder.
/// `Page`: what the page keeps over a restart, as it gave it (W3 section 11, A9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Small { Settings, Seen, Reading, Page }
impl Small {
    fn file(self) -> &'static str {
        match self { Small::Settings => "settings.sealed", Small::Seen => "seen.sealed", Small::Reading => "reading.sealed", Small::Page => "page.sealed" }
    }
    fn aad(self) -> &'static [u8] {
        match self { Small::Settings => b"harvest-settings-1", Small::Seen => b"harvest-seen-1", Small::Reading => b"harvest-reading-1", Small::Page => b"harvest-page-1" }
    }
}

/// Where a copy failed: a disk that takes nothing is not a file that cannot be read.
#[derive(Debug)]
pub(crate) enum Cut { From(io::Error), To(io::Error) }

fn filled(file: &mut File, buffer: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buffer.len() {
        match file.read(&mut buffer[n..])? {
            0 => break,
            more => n += more,
        }
    }
    Ok(n)
}
const PIECE: usize = 64 * 1024;

/// Every file step of the store and of backup, so that tests can make one fail.
#[derive(Clone, Copy)]
pub(crate) struct Files {
    pub list: fn(&Path) -> io::Result<Vec<OsString>>,
    /// Refuses, without reading it, a file longer than the limit.
    pub read: fn(&Path, u64) -> io::Result<Vec<u8>>,
    /// One level; a folder that is there already is fine.
    pub mkdir: fn(&Path) -> io::Result<()>,
    pub write: fn(&Path, &[&[u8]]) -> io::Result<()>,
    pub flush: fn(&Path) -> io::Result<()>,
    pub rename: fn(&Path, &Path) -> io::Result<()>,
    pub remove: fn(&Path) -> io::Result<()>,
    pub flush_dir: fn(&Path) -> io::Result<()>,
    pub wait: fn(Duration),
    /// A file into a new one, a piece at a time.
    pub copy: fn(&Path, &Path) -> Result<(), Cut>,
    /// Whether two files hold the same bytes, a piece at a time.
    pub same: fn(&Path, &Path) -> io::Result<bool>,
    /// Reads a whole file, a piece at a time, and keeps nothing.
    pub through: fn(&Path) -> io::Result<()>,
}
pub(crate) const FILES: Files = Files {
    list: |dir| fs::read_dir(dir)?.map(|entry| entry.map(|e| e.file_name())).collect(),
    read: |path, limit| {
        let file = File::open(path)?;
        let length = file.metadata()?.len();
        if length > limit { return Err(io::ErrorKind::InvalidData.into()); }
        let mut out = Vec::new();
        out.try_reserve_exact(length as usize + 1).map_err(|_| io::ErrorKind::OutOfMemory)?;
        file.take(limit + 1).read_to_end(&mut out)?;
        Ok(out)
    },
    mkdir: |dir| match fs::create_dir(dir) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && dir.is_dir() => Ok(()),
        done => done,
    },
    write: |path, parts| {
        let mut file = File::create(path)?;
        parts.iter().try_for_each(|part| file.write_all(part))
    },
    // Windows flushes only through a handle that may write.
    flush: |path| File::options().write(true).open(path)?.sync_all(),
    rename: |from, to| fs::rename(from, to),
    remove: |path| fs::remove_file(path),
    // Windows does not open a folder as a file.
    flush_dir: |dir| if cfg!(windows) { Ok(()) } else { File::open(dir)?.sync_all() },
    wait: std::thread::sleep,
    copy: |from, to| {
        let mut from = File::open(from).map_err(Cut::From)?;
        let mut to = File::create(to).map_err(Cut::To)?;
        let mut piece = vec![0; PIECE];
        loop {
            match filled(&mut from, &mut piece).map_err(Cut::From)? {
                0 => return Ok(()),
                n => to.write_all(&piece[..n]).map_err(Cut::To)?,
            }
        }
    },
    through: |path| {
        let mut file = File::open(path)?;
        let mut piece = vec![0; PIECE];
        while filled(&mut file, &mut piece)? > 0 {}
        Ok(())
    },
    same: |a, b| {
        let (mut a, mut b) = (File::open(a)?, File::open(b)?);
        let (mut one, mut two) = (vec![0; PIECE], vec![0; PIECE]);
        loop {
            let n = filled(&mut a, &mut one)?;
            if filled(&mut b, &mut two)? != n || one[..n] != two[..n] { return Ok(false); }
            if n == 0 { return Ok(true); }
        }
    },
};

/// What tells the unfinished files of this run of the program from any other's.
fn run() -> &'static str {
    static RUN: OnceLock<String> = OnceLock::new();
    RUN.get_or_init(|| {
        let mut bytes = [0u8; 8];
        // Without random numbers nothing is sealed either; the id of the process still differs.
        if getrandom::fill(&mut bytes).is_err() { bytes[..4].copy_from_slice(&std::process::id().to_be_bytes()); }
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    })
}
/// A name of its own for each writer: no two write one file.
pub(crate) fn writer() -> String {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    format!("{}{:08x}", run(), COUNT.fetch_add(1, Ordering::Relaxed))
}
/// The unfinished form of a file: `<stem>.<writer>.new`.
pub(crate) fn new_name(path: &Path) -> PathBuf { path.with_extension(format!("{}.new", writer())) }
/// Whether a writer's mark is one that nothing running can own.
pub(crate) fn abandoned(mark: &str) -> bool { !mark.starts_with(run()) }
pub(crate) fn is_mark(text: &str) -> bool { text.len() == 24 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) }
/// The stem of an unfinished file that no writer of this run can own, `<stem>.new` included.
pub(crate) fn unfinished(name: &str) -> Option<&str> {
    let rest = name.strip_suffix(".new")?;
    match rest.rsplit_once('.') {
        Some((stem, mark)) if is_mark(mark) => abandoned(mark).then_some(stem),
        _ => Some(rest),
    }
}
/// For tests: gives unfinished files the mark of another run, as the next start would see them.
#[cfg(test)]
pub(crate) fn as_after_a_restart(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() { as_after_a_restart(&path); continue; }
        let name = entry.file_name().to_string_lossy().replace(&format!(".{}", run()), ".0000000000000000");
        if name != entry.file_name().to_string_lossy() { fs::rename(path, folder.join(name)).unwrap(); }
    }
}
/// Reads a file, again while it is busy.
pub(crate) fn read(files: &Files, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    retry(files.wait, WAITS, || (files.read)(path, limit))
}
/// Copies, again while either file is busy.
pub(crate) fn copy(files: &Files, from: &Path, to: &Path) -> Result<(), Cut> {
    let mut at_source = false;
    retry(files.wait, WAITS, || (files.copy)(from, to).map_err(|cut| match cut {
        Cut::From(e) => { at_source = true; e }
        Cut::To(e) => { at_source = false; e }
    }))
    .map_err(|e| if at_source { Cut::From(e) } else { Cut::To(e) })
}
/// Writes an unfinished file, flushes it, gives it the name, and flushes it and its folder again. On a
/// failure no `.new` file is left behind, as far as it can be removed.
pub(crate) fn place(files: &Files, path: &Path, parts: &[&[u8]]) -> io::Result<()> {
    let new = new_name(path);
    let done = (|| {
        retry(files.wait, WAITS, || (files.write)(&new, parts))?;
        retry(files.wait, WAITS, || (files.flush)(&new))?;
        retry(files.wait, WAITS, || (files.rename)(&new, path))
    })();
    if let Err(e) = done {
        let _ = retry(files.wait, WAITS, || (files.remove)(&new));
        return Err(e);
    }
    settle(files, path)
}
/// A named file counts as written only when it and its folder have been flushed.
pub(crate) fn settle(files: &Files, path: &Path) -> io::Result<()> {
    retry(files.wait, WAITS, || (files.flush)(path))?;
    path.parent().map_or(Ok(()), |dir| (files.flush_dir)(dir))
}

pub(crate) fn hex32(bytes: &[u8; 32]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }
/// Exactly 64 lower-case hexadecimal digits.
pub(crate) fn unhex32(text: &str) -> Option<[u8; 32]> {
    let digit = |b: u8| match b { b'0'..=b'9' => Some(b - b'0'), b'a'..=b'f' => Some(b - b'a' + 10), _ => None };
    if text.len() != 64 { return None; }
    let mut out = [0u8; 32];
    for (byte, pair) in out.iter_mut().zip(text.as_bytes().as_chunks::<2>().0) {
        *byte = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(out)
}
/// The hash in `<64 hex><ending>`, for exactly that form.
pub(crate) fn named(file: &str, ending: &str) -> Option<[u8; 32]> {
    unhex32(file.strip_suffix(ending)?)
}

/// `01 || nonce || tag` and the ciphertext, sealed in the one buffer given.
fn seal(key: &DataKey, aad: &[u8], nonce: [u8; 24], mut plain: Vec<u8>) -> Result<([u8; HEAD], Vec<u8>), DocError> {
    let tag = XChaCha20Poly1305::new(key.expose().into())
        .encrypt_in_place_detached(XNonce::from_slice(&nonce), aad, &mut plain)
        .map_err(|_| DocError::TooBig)?;
    let mut head = [VERSION; HEAD];
    head[1..25].copy_from_slice(&nonce);
    head[25..].copy_from_slice(&tag);
    Ok((head, plain))
}
/// What `seal` took, or nothing: never bytes that were changed.
fn unseal(key: &DataKey, aad: &[u8], mut file: Vec<u8>) -> Option<Vec<u8>> {
    let head: [u8; HEAD] = *file.first_chunk::<HEAD>()?;
    if head[0] != VERSION { return None; }
    file.drain(..HEAD);
    XChaCha20Poly1305::new(key.expose().into())
        .decrypt_in_place_detached(XNonce::from_slice(&head[1..25]), aad, &mut file, Tag::from_slice(&head[25..]))
        .ok()?;
    Some(file)
}
fn nonce() -> Result<[u8; 24], DocError> {
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut nonce).map_err(|_| DocError::Io)?;
    Ok(nonce)
}
fn document_aad(name: &[u8; 32]) -> Vec<u8> { [b"harvest-document-1".as_slice(), name].concat() }

pub struct Docs {
    /// The records folder.
    dir: PathBuf,
    key: DataKey,
    pub(crate) files: Files,
}

impl Docs {
    pub(crate) fn new(dir: &Path, key: &DataKey) -> Docs {
        Docs { dir: dir.to_path_buf(), key: DataKey::from_bytes(*key.expose()), files: FILES }
    }
    pub(crate) fn key(&self) -> &DataKey { &self.key }
    pub(crate) fn dir(&self) -> &Path { &self.dir }

    /// The sealed file's name. A plain hash would let anyone who has the same file show that he holds it.
    pub(crate) fn name(&self, sha256: &[u8; 32]) -> [u8; 32] {
        Sha256::new().chain_update(b"harvest-document-name-1").chain_update(self.key.expose()).chain_update(sha256).finalize().into()
    }
    fn path(&self, name: &[u8; 32]) -> PathBuf { self.dir.join(FOLDER).join(format!("{}.sealed", hex32(name))) }

    /// What a sealed file of this name holds, and its hash, if key, name and hash all fit.
    pub(crate) fn unsealed(&self, name: &[u8; 32], file: Vec<u8>) -> Option<([u8; 32], Sealed)> {
        let mut bytes = unseal(&self.key, &document_aad(name), file)?;
        let (rest, length) = bytes.split_last_chunk::<4>()?;
        let start = rest.len().checked_sub(u32::from_be_bytes(*length) as usize)?;
        let (added, text) = rest[start..].split_first_chunk::<8>()?;
        let (added, text) = (i64::from_be_bytes(*added), String::from_utf8(text.to_vec()).ok()?);
        bytes.truncate(start);
        let sha256: [u8; 32] = Sha256::digest(&bytes).into();
        (self.name(&sha256) == *name).then_some((sha256, Sealed { bytes, name: text, added }))
    }
    fn open(&self, name: &[u8; 32]) -> Result<([u8; 32], Sealed), DocError> {
        let path = self.path(name);
        let file = read(&self.files, &path, SEALED_LIMIT).map_err(|e| match e.kind() {
            io::ErrorKind::InvalidData => DocError::Damaged,
            _ => doc_error(e),
        })?;
        self.unsealed(name, file).ok_or(DocError::Damaged)
    }

    /// Stores the file. When this returns, it is on disk and a record may name it.
    pub fn put(&self, sha256: &[u8; 32], bytes: Vec<u8>, name: &str, added: i64) -> Result<(), DocError> {
        self.put_with(nonce()?, sha256, bytes, name, added)
    }
    fn put_with(&self, nonce: [u8; 24], sha256: &[u8; 32], mut bytes: Vec<u8>, name: &str, added: i64) -> Result<(), DocError> {
        if bytes.len() > LIMIT || name.len() > NAME_LIMIT { return Err(DocError::TooBig); }
        // A file under a hash it does not have would never open.
        if <[u8; 32]>::from(Sha256::digest(&bytes)) != *sha256 { return Err(DocError::Damaged); }
        let sealed_name = self.name(sha256);
        let path = self.path(&sealed_name);
        if self.open(&sealed_name).is_ok() {
            // It may have been named by a put that stopped before its flush.
            return settle(&self.files, &path).map_err(doc_error);
        }
        let folder = self.dir.join(FOLDER);
        (self.files.mkdir)(&folder).map_err(doc_error)?;
        (self.files.flush_dir)(&self.dir).map_err(doc_error)?;
        let length = 8 + name.len();
        bytes.try_reserve_exact(length + 4).map_err(|_| DocError::Io)?;
        bytes.extend(added.to_be_bytes());
        bytes.extend(name.as_bytes());
        bytes.extend((length as u32).to_be_bytes());
        {
            // Dropped before the file is read back: one copy in memory at a time.
            let (head, body) = seal(&self.key, &document_aad(&sealed_name), nonce, bytes)?;
            place(&self.files, &path, &[&head, &body]).map_err(doc_error)?;
        }
        // Stored only when the file under the name opens.
        self.open(&sealed_name).map(drop).map_err(|e| if e == DocError::Damaged { DocError::Io } else { e })
    }

    /// Key, name and hash all checked.
    pub fn get(&self, sha256: &[u8; 32]) -> Result<Sealed, DocError> {
        let (found, sealed) = self.open(&self.name(sha256))?;
        if found != *sha256 { return Err(DocError::Damaged); }
        Ok(sealed)
    }

    /// Compares names only, and removes unfinished files. `known`: the hashes the records name.
    /// The size of the stored file of a document, as it lies on the disk.
    pub fn stored_len(&self, sha256: &[u8; 32]) -> Option<u64> { fs::metadata(self.path(&self.name(sha256))).ok().map(|m| m.len()) }

    pub fn look(&self, known: &[[u8; 32]]) -> Result<Look, DocError> {
        let folder = self.dir.join(FOLDER);
        let files = match (self.files.list)(&folder) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            found => found.map_err(doc_error)?,
        };
        let names: HashSet<[u8; 32]> = known.iter().map(|sha| self.name(sha)).collect();
        let mut here = HashSet::new();
        let mut orphans = Vec::new();
        for file in files.iter().filter_map(|f| f.to_str()) {
            if unfinished(file).is_some_and(|stem| unhex32(stem).is_some()) {
                let _ = (self.files.remove)(&folder.join(file));
            } else if let Some(name) = named(file, ".sealed") {
                here.insert(name);
                if !names.contains(&name) { orphans.push(Orphan(name)); }
            }
        }
        orphans.sort_by_key(|o| o.0);
        let missing = known.iter().filter(|sha| !here.contains(&self.name(sha))).copied().collect();
        Ok(Look { orphans, missing })
    }

    /// Opens a file that no record names: its hash, and what it holds.
    pub fn adopt(&self, orphan: &Orphan) -> Result<([u8; 32], Sealed), DocError> {
        self.open(&orphan.0)
    }

    /// Keeps a small file sealed in the records folder.
    pub fn keep(&self, what: Small, plain: &[u8]) -> Result<(), DocError> {
        if plain.len() > LIMIT { return Err(DocError::TooBig); }
        let (head, body) = seal(&self.key, what.aad(), nonce()?, plain.to_vec())?;
        place(&self.files, &self.dir.join(what.file()), &[&head, &body]).map_err(doc_error)
    }
    /// Removes a small file, and the folder is flushed. None kept is as good as removed.
    pub fn forget(&self, what: Small) -> Result<(), DocError> {
        let path = self.dir.join(what.file());
        match retry(self.files.wait, WAITS, || (self.files.remove)(&path)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(doc_error(e)),
            Ok(()) => (self.files.flush_dir)(&self.dir).map_err(doc_error),
        }
    }
    /// `None` if none was kept.
    pub fn kept(&self, what: Small) -> Result<Option<Vec<u8>>, DocError> {
        let file = match read(&self.files, &self.dir.join(what.file()), SEALED_LIMIT) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Err(DocError::Damaged),
            Err(e) => return Err(doc_error(e)),
        };
        unseal(&self.key, what.aad(), file).map(Some).ok_or(DocError::Damaged)
    }
}

#[cfg(test)]
mod tests {
    //! D1 to D4.
    use super::*;
    use std::cell::Cell;
    use std::collections::BTreeMap;

    fn key(b: u8) -> DataKey { DataKey::from_bytes([b; 32]) }
    fn hash(bytes: &[u8]) -> [u8; 32] { Sha256::digest(bytes).into() }
    fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }
    fn store(dir: &Path) -> Docs { Docs::new(dir, &key(0x44)) }
    fn path(d: &Docs, bytes: &[u8]) -> PathBuf { d.dir.join(FOLDER).join(format!("{}.sealed", hex(&d.name(&hash(bytes))))) }
    fn put(d: &Docs, bytes: &[u8]) -> Result<(), DocError> { d.put(&hash(bytes), bytes.to_vec(), "a name.pdf", 7) }
    fn names(dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(dir.join(FOLDER)).map(|d| d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        out.sort();
        out
    }

    const PDF: &[u8] = b"%PDF-1.4 invented";

    #[test]
    fn d1_the_known_answer() {
        let dir = tempfile::tempdir().unwrap();
        let d = store(dir.path());
        assert_eq!(hex(&hash(PDF)), "d3dd4eff6b51659883754487ab7a122ab89ccecc30afad6c7e34947decefbb3f");
        assert_eq!(hex(&d.name(&hash(PDF))), "54a2c0c844d367585adfb9294644b4ac61741f6b44a24fdc2d1cc945805fbfd3");
        d.put_with([0x33; 24], &hash(PDF), PDF.to_vec(), "card 2025-01.pdf", 1_767_607_200).unwrap();
        let file = fs::read(dir.path().join("documents/54a2c0c844d367585adfb9294644b4ac61741f6b44a24fdc2d1cc945805fbfd3.sealed")).unwrap();
        let expected = format!("01{}a520c1bb2331e779d5d7b041827b9fcce746765cc59c40011197e2fff3ab3d3e4260d3e54876df7fe4ffaaa160d8c553c0c9816bda699f5e326260ac4d", "33".repeat(24));
        assert_eq!(hex(&file), expected);
        // The other way.
        let back = d.get(&hash(PDF)).unwrap();
        assert_eq!((back.bytes.as_slice(), back.name.as_str(), back.added), (PDF, "card 2025-01.pdf", 1_767_607_200));
    }

    /// Would fail if the size of a stored file were not the size of the sealed file on the disk, or one that is not there had one.
    #[test]
    fn the_size_of_a_stored_file_is_the_size_on_the_disk() {
        let dir = tempfile::tempdir().unwrap();
        let d = store(dir.path());
        d.put(&hash(PDF), PDF.to_vec(), "card.pdf", 1_767_607_200).unwrap();
        let on_disk = fs::metadata(dir.path().join(FOLDER).join(format!("{}.sealed", hex(&d.name(&hash(PDF)))))).unwrap().len();
        assert_eq!(d.stored_len(&hash(PDF)), Some(on_disk));
        assert!(on_disk > PDF.len() as u64, "sealed, with its head and tag");
        assert_eq!(d.stored_len(&hash(b"another")), None);
    }

    #[test]
    fn d1_what_goes_in_comes_out_and_nothing_readable_is_left() {
        let dir = tempfile::tempdir().unwrap();
        let d = store(dir.path());
        let mut x = 1u64;
        let mut next = move || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
        let letters = ['a', 'é', '漢', '🧾', ' ', '.', '\u{202e}', '"', '\n'];
        for i in 0..500 {
            // Mostly small, now and then up to 3 MB.
            let size = if i % 100 == 0 { 3_000_000 - i } else { 16 + next() as usize % 2_000 };
            let bytes: Vec<u8> = (0..size).map(|_| next() as u8).collect();
            let name: String = (0..1 + next() % 30).map(|_| letters[next() as usize % letters.len()]).chain("-plain-name".chars()).collect();
            let added = next() as i64;
            d.put(&hash(&bytes), bytes.clone(), &name, added).unwrap();
            let back = d.get(&hash(&bytes)).unwrap();
            assert!(back.bytes == bytes && back.name == name && back.added == added, "file {i}");
            let sealed = fs::read(path(&d, &bytes)).unwrap();
            let file_name = path(&d, &bytes).file_name().unwrap().to_string_lossy().into_owned();
            let has = |needle: &[u8]| sealed.windows(needle.len()).any(|w| w == needle);
            assert!(!file_name.contains(&hex(&hash(&bytes))) && !has(name.as_bytes()) && !has(&hash(&bytes)) && !has(hex(&hash(&bytes)).as_bytes()), "file {i}");
            let pieces: HashSet<&[u8]> = bytes.windows(16).step_by(1 + size / 4_000).collect();
            assert!(!sealed.windows(16).any(|w| pieces.contains(w)), "file {i}");
        }
    }

    #[test]
    fn d2_a_changed_file_gives_no_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let d = store(dir.path());
        let (one, two) = (b"the first invented file".as_slice(), b"the other invented file".as_slice());
        put(&d, one).unwrap();
        put(&d, two).unwrap();
        let good = fs::read(path(&d, one)).unwrap();
        let damaged = |d: &Docs| assert_eq!(d.get(&hash(one)).err(), Some(DocError::Damaged));
        // Version, nonce, tag, ciphertext, the note at its end.
        for at in [0, 1, 24, 25, 40, 41, good.len() - 1] {
            let mut bad = good.clone();
            bad[at] ^= 1;
            fs::write(path(&d, one), &bad).unwrap();
            damaged(&d);
        }
        for length in [0, 1, HEAD - 1, HEAD, HEAD + 3, good.len() - 1] {
            fs::write(path(&d, one), &good[..length]).unwrap();
            damaged(&d);
        }
        // Two files swapped.
        fs::write(path(&d, one), fs::read(path(&d, two)).unwrap()).unwrap();
        damaged(&d);
        // Another key, under the name this one would use.
        fs::write(path(&d, one), &good).unwrap();
        let other = Docs::new(dir.path(), &key(0x45));
        fs::copy(path(&d, one), path(&other, one)).unwrap();
        assert_eq!(other.get(&hash(one)).err(), Some(DocError::Damaged));
        // A file far too long is refused before it is read.
        File::create(path(&d, one)).unwrap().set_len(SEALED_LIMIT + 1).unwrap();
        damaged(&d);
        assert_eq!(d.get(&hash(b"never stored")).err(), Some(DocError::Missing));
        // A folder where the file belongs is not a missing file.
        fs::remove_file(path(&d, one)).unwrap();
        fs::create_dir(path(&d, one)).unwrap();
        assert_eq!(d.get(&hash(one)).err(), Some(DocError::Io));
    }

    #[test]
    fn d2_a_file_that_was_sealed_wrongly_is_damaged() {
        let dir = tempfile::tempdir().unwrap();
        let d = store(dir.path());
        put(&d, PDF).unwrap();
        let name = d.name(&hash(PDF));
        let aad = [b"harvest-document-1".as_slice(), &name].concat();
        // Sealed properly, but what is inside does not make sense.
        let good_note = [&7i64.to_be_bytes()[..], b"x"].concat();
        for plain in [
            vec![],
            vec![0, 0],
            [PDF, &9u32.to_be_bytes()].concat(),
            [PDF, &7u32.to_be_bytes()].concat(),
            [PDF, &[0; 8], &[0xff], &9u32.to_be_bytes()].concat(),
            [b"another file".as_slice(), &good_note, &9u32.to_be_bytes()].concat(),
        ] {
            let (head, body) = seal(&d.key, &aad, [1; 24], plain).unwrap();
            fs::write(path(&d, PDF), [&head[..], &body].concat()).unwrap();
            assert_eq!(d.get(&hash(PDF)).err(), Some(DocError::Damaged));
            assert!(d.adopt(&Orphan(name)).is_err());
        }
    }

    thread_local! { static LEFT: Cell<u32> = const { Cell::new(u32::MAX) }; }
    /// False from the moment the steps run out: as if the program had stopped there.
    fn alive() -> bool { LEFT.with(|l| { let n = l.get(); l.set(n.saturating_sub(1)); n > 0 }) }
    fn step<T>(run: impl FnOnce() -> io::Result<T>) -> io::Result<T> { if alive() { run() } else { Err(io::Error::other("stopped")) } }
    const STOPPING: Files = Files {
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
    };

    #[test]
    fn d3_a_put_stopped_anywhere_leaves_nothing_or_one_whole_file() {
        let mut reached_the_end = false;
        for stop in 0..20 {
            let dir = tempfile::tempdir().unwrap();
            let mut d = store(dir.path());
            d.files = STOPPING;
            LEFT.with(|l| l.set(stop));
            let done = put(&d, PDF);
            LEFT.with(|l| l.set(u32::MAX));
            d.files = FILES;
            as_after_a_restart(dir.path());
            let look = d.look(&[]).unwrap();
            assert!(names(dir.path()).iter().all(|n| n.ends_with(".sealed")), "stop {stop}: {:?}", names(dir.path()));
            assert!(look.orphans.len() <= 1, "stop {stop}");
            for orphan in &look.orphans {
                let (sha, sealed) = d.adopt(orphan).unwrap();
                assert_eq!((sha, sealed.name.as_str(), sealed.added, sealed.bytes.as_slice()), (hash(PDF), "a name.pdf", 7, PDF));
            }
            assert!(done.is_err() || look.orphans.len() == 1, "stop {stop}: said done without the file");
            put(&d, PDF).unwrap();
            assert_eq!(names(dir.path()).len(), 1, "stop {stop}");
            if done.is_ok() {
                reached_the_end = true;
                break;
            }
        }
        assert!(reached_the_end);
    }

    #[test]
    fn a_busy_file_is_read_again() {
        thread_local! { static READS: Cell<u32> = const { Cell::new(0) }; }
        let dir = tempfile::tempdir().unwrap();
        let mut d = store(dir.path());
        put(&d, PDF).unwrap();
        d.keep(Small::Seen, b"x").unwrap();
        d.files.wait = |_| {};
        d.files.read = |p, n| if READS.with(|r| { r.set(r.get() + 1); r.get() % 3 != 0 }) { Err(io::Error::from_raw_os_error(33)) } else { (FILES.read)(p, n) };
        assert_eq!(d.get(&hash(PDF)).map(|s| s.bytes), Ok(PDF.to_vec()));
        assert_eq!(d.kept(Small::Seen), Ok(Some(b"x".to_vec())));
    }

    #[test]
    fn put_says_stored_only_after_the_file_was_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = store(dir.path());
        // Written, and not what was meant.
        d.files.write = |p, parts| {
            let mut all = parts.concat();
            *all.last_mut().unwrap() ^= 1;
            fs::write(p, all)
        };
        assert!(put(&d, PDF).is_err());
    }

    #[test]
    fn only_the_unfinished_files_of_an_earlier_run_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let d = store(dir.path());
        put(&d, PDF).unwrap();
        let folder = dir.path().join(FOLDER);
        let ours = new_name(&folder.join(format!("{}.sealed", "a".repeat(64))));
        let another = new_name(&folder.join(format!("{}.sealed", "a".repeat(64))));
        assert_ne!(ours, another, "every writer has its own");
        let earlier = folder.join(format!("{}.{}.new", "a".repeat(64), "0".repeat(24)));
        for file in [&ours, &earlier] {
            fs::write(file, b"x").unwrap();
        }
        d.look(&[]).unwrap();
        assert!(ours.exists() && !earlier.exists());
    }

    #[test]
    fn d3_a_file_that_is_there_is_flushed_before_it_counts() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = store(dir.path());
        put(&d, PDF).unwrap();
        d.files.flush = |_| Err(io::Error::other("made to fail"));
        assert_eq!(put(&d, PDF), Err(DocError::Io));
    }

    #[test]
    fn d4_the_same_content_is_one_file_and_a_damaged_one_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let d = store(dir.path());
        put(&d, PDF).unwrap();
        let first = fs::read(path(&d, PDF)).unwrap();
        d.put(&hash(PDF), PDF.to_vec(), "another name.pdf", 8).unwrap();
        assert_eq!((fs::read(path(&d, PDF)).unwrap(), names(dir.path()).len()), (first.clone(), 1));
        fs::write(path(&d, PDF), &first[..20]).unwrap();
        put(&d, PDF).unwrap();
        assert_eq!(d.get(&hash(PDF)).unwrap().bytes, PDF);
        // Bytes that do not fit the hash are not stored: they would never open.
        assert_eq!(d.put(&hash(b"other"), PDF.to_vec(), "x", 0), Err(DocError::Damaged));
        assert_eq!(d.put(&hash(PDF), PDF.to_vec(), &"n".repeat(NAME_LIMIT + 1), 0), Err(DocError::TooBig));
    }

    #[test]
    fn d4_look_finds_orphans_and_missing_and_removes_only_our_unfinished_files() {
        let dir = tempfile::tempdir().unwrap();
        let d = store(dir.path());
        assert!(d.look(&[hash(PDF)]).unwrap().missing == [hash(PDF)], "no folder yet");
        put(&d, PDF).unwrap();
        let other = Docs::new(dir.path(), &key(0x45));
        put(&other, b"of other records").unwrap();
        let folder = dir.path().join(FOLDER);
        let unfinished = format!("{}.new", "a".repeat(64));
        let kept = ["notes.new".to_owned(), format!("{}.new", "A".repeat(64)), format!("{}.new", "a".repeat(63)), "readme.txt".to_owned()];
        for name in kept.iter().chain([&unfinished]) {
            fs::write(folder.join(name), b"x").unwrap();
        }
        let look = d.look(&[hash(PDF), hash(b"lost")]).unwrap();
        assert!(look.missing == [hash(b"lost")]);
        assert_eq!(look.orphans.len(), 1);
        assert!(d.adopt(&look.orphans[0]).err() == Some(DocError::Damaged), "another key");
        let left = names(dir.path());
        assert!(!left.contains(&unfinished) && kept.iter().all(|k| left.contains(k)) && left.len() == 6, "{left:?}");
        let mut broken = store(dir.path());
        broken.files.list = |_| Err(io::Error::other("made to fail"));
        assert_eq!(broken.look(&[]).err(), Some(DocError::Io), "not: everything is missing");
    }

    #[test]
    fn d4_the_largest_file_passes_and_one_byte_more_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let d = store(dir.path());
        let mut bytes = vec![5u8; LIMIT];
        let sha = hash(&bytes);
        d.put(&sha, bytes.clone(), "large.pdf", 0).unwrap();
        assert_eq!(d.get(&sha).unwrap().bytes.len(), LIMIT);
        bytes.push(5);
        assert_eq!(d.put(&hash(&bytes), bytes, "larger.pdf", 0), Err(DocError::TooBig));
    }

    #[test]
    fn d4_no_room_is_said_and_nothing_is_left() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = store(dir.path());
        d.files.write = |p, _| {
            fs::write(p, b"part")?;
            Err(io::ErrorKind::StorageFull.into())
        };
        assert_eq!(put(&d, PDF), Err(DocError::Full));
        assert_eq!(d.keep(Small::Seen, b"x"), Err(DocError::Full));
        assert!(names(dir.path()).is_empty());
        assert!(!dir.path().join("seen.new").exists());
    }

    /// Would fail if a file that could not be read were taken for none, and so written over.
    #[test]
    fn a_small_file_that_cannot_be_read_is_never_none() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = store(dir.path());
        d.keep(Small::Page, b"invented").unwrap();
        d.files.read = |_, _| Err(io::ErrorKind::PermissionDenied.into());
        assert_eq!(d.kept(Small::Page), Err(DocError::Io));
        d.files = FILES;
        assert_eq!(d.kept(Small::Page), Ok(Some(b"invented".to_vec())));
    }

    #[test]
    fn the_small_files_are_sealed_each_for_its_own_use() {
        let dir = tempfile::tempdir().unwrap();
        let d = store(dir.path());
        let all = BTreeMap::from([("settings.sealed", Small::Settings), ("seen.sealed", Small::Seen), ("reading.sealed", Small::Reading), ("page.sealed", Small::Page)]);
        for (file, what) in &all {
            assert_eq!(d.kept(*what).unwrap(), None);
            d.keep(*what, b"invented old").unwrap();
            d.keep(*what, file.as_bytes()).unwrap();
            assert_eq!(d.kept(*what).unwrap().as_deref(), Some(file.as_bytes()));
            assert!(!fs::read(dir.path().join(file)).unwrap().windows(file.len()).any(|w| w == file.as_bytes()));
        }
        // One put under another's name does not open.
        fs::copy(dir.path().join("seen.sealed"), dir.path().join("settings.sealed")).unwrap();
        assert_eq!(d.kept(Small::Settings), Err(DocError::Damaged));
        assert_eq!(Docs::new(dir.path(), &key(1)).kept(Small::Seen), Err(DocError::Damaged));
        fs::remove_file(dir.path().join("seen.sealed")).unwrap();
        fs::create_dir(dir.path().join("seen.sealed")).unwrap();
        assert_eq!(d.kept(Small::Seen), Err(DocError::Io));
    }
}
