//! Taking a file in: sealed file first, then the record, then `seen`.
use super::{places::Look, settings::{Folder, Outcome, SeenFile}, locked, write, Code, Failure, Shared};
use harvest_core::{
    docs::{DocError, LIMIT},
    kind::{self, Class, NotTaken},
    model,
    sweep::{self, Settling, Stamp},
};
use sha2::{Digest, Sha256};
use std::io::Read;

/// How one file ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    Stored([u8; 32]),
    /// Already in, under this or another name.
    Here([u8; 32]),
    /// Stays where it is, with the reason.
    Not(Code),
    /// Still being written, changed while it was read, or not readable now: at the next sweep.
    Later,
    /// Nothing can be stored: the disk is full, or the records are broken.
    Halt(Code),
}

/// What a sweep of one folder did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Swept {
    pub taken: Vec<(String, Taken)>,
    /// `folder_missing` or `too_many_files`.
    pub state: Option<Code>,
}

/// A document for a file that is sealed and has no record yet.
fn record(shared: &Shared, sha256: [u8; 32], name: String, bytes: u64, media_type: &'static str, added: i64) -> Result<bool, Failure> {
    let commit = shared.commit;
    let done = shared.desk.ask(move |m| {
        let file = model::File { sha256, name: &name, bytes, media_type, pages: None };
        write(m, added, commit, |m, cx| model::store_change(m, &file, cx))
    });
    done.unwrap_or(Err(Failure::Broken))
}
fn halt(shared: &Shared, code: Code) -> Taken {
    shared.set_trouble(Some(code));
    Taken::Halt(code)
}

/// The whole file, if it stood still while it was read.
fn contents(folder: &dyn Look, path: &str) -> Result<Vec<u8>, Taken> {
    let later = |_| Taken::Later;
    let mut file = folder.open(path).map_err(later)?;
    // The listed values may not be current; these are asked of the open file.
    let before = file.stamp().map_err(later)?;
    if before.size > LIMIT as u64 {
        return Err(Taken::Not(Code::TooBig));
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(before.size as usize + 1).map_err(|_| Taken::Later)?;
    (&mut file).take(LIMIT as u64 + 1).read_to_end(&mut bytes).map_err(later)?;
    let after = file.stamp().map_err(later)?;
    if after != before || bytes.len() as u64 != before.size {
        return Err(Taken::Later);
    }
    Ok(bytes)
}

fn refused(why: NotTaken) -> Code {
    match why {
        NotTaken::Empty => Code::Empty,
        NotTaken::Archive => Code::Archive,
        NotTaken::Program => Code::Program,
        NotTaken::Shortcut => Code::Shortcut,
        NotTaken::GoogleLink => Code::GoogleLink,
    }
}

/// Takes the file at `path` below the folder.
pub fn take(shared: &Shared, folder: &dyn Look, path: &str) -> Taken {
    let name = path.rsplit('/').next().unwrap_or(path);
    // Decided by name, before it is opened.
    if let Some(Class::NotTaken(why)) = kind::of_name(name).map(|k| k.class) {
        return Taken::Not(refused(why));
    }
    if folder.writing(path) {
        return Taken::Not(Code::InUse);
    }
    let bytes = match contents(folder, path) {
        Ok(bytes) => bytes,
        Err(end) => return end,
    };
    let kind = kind::of(&bytes);
    if let Class::NotTaken(why) = kind.class {
        return Taken::Not(refused(why));
    }
    let sha256: [u8; 32] = Sha256::digest(&bytes).into();
    let (length, now) = (bytes.len() as u64, shared.now());
    match shared.docs.put(&sha256, bytes, name, now) {
        Ok(()) => {}
        Err(DocError::Full) => return halt(shared, Code::DiskFull),
        Err(DocError::TooBig) => return Taken::Not(Code::TooBig),
        Err(_) => return Taken::Later,
    }
    match record(shared, sha256, name.to_owned(), length, kind.media_type, now) {
        Ok(new) => {
            locked(&shared.missing).remove(&sha256);
            if new { Taken::Stored(sha256) } else { Taken::Here(sha256) }
        }
        Err(Failure::Full) => halt(shared, Code::DiskFull),
        // A record of a file alone passes every check, or HARVEST is at fault.
        Err(_) => halt(shared, Code::Io),
    }
}

/// One sweep of the inbox or the watched folder.
pub fn sweep(shared: &Shared, which: Folder, folder: &dyn Look, settling: &mut Settling) -> Swept {
    let Ok(listing) = sweep::walk(|at| folder.list(at)) else {
        return Swept { state: Some(Code::FolderMissing), ..Swept::default() };
    };
    let mut out = Swept { state: listing.too_many.then_some(Code::TooManyFiles), ..Swept::default() };
    let due = {
        let (seen, missing) = (locked(&shared.seen), locked(&shared.missing));
        let held = seen.folder(which);
        // A file whose document is missing counts as not seen, so that it is stored again.
        let known = |path: &str| held.get(path).filter(|f| !matches!(f.outcome, Outcome::Document(d) if missing.contains(&d))).map(SeenFile::stamp);
        sweep::due(&listing, known, settling, shared.now())
    };
    for (path, stamp) in due {
        let taken = take(shared, folder, &path);
        note(shared, which, &path, stamp, taken);
        out.taken.push((path, taken));
        if matches!(taken, Taken::Halt(_)) {
            break;
        }
    }
    let mut seen = locked(&shared.seen);
    let held = seen.folder_mut(which);
    let gone: Vec<String> = sweep::gone(&listing, held.keys().map(String::as_str)).into_iter().map(str::to_owned).collect();
    for path in &gone {
        held.remove(path);
    }
    // `seen` only saves reading: a failure costs a second look.
    if !out.taken.is_empty() || !gone.is_empty() {
        let _ = super::settings::save_seen(&shared.docs, &seen);
    }
    out
}

/// Records in `seen` how a file ended; what is to be tried again is left out.
fn note(shared: &Shared, which: Folder, path: &str, stamp: Stamp, taken: Taken) {
    let outcome = match taken {
        Taken::Stored(d) | Taken::Here(d) => Outcome::Document(d),
        Taken::Not(code) if code != Code::InUse => Outcome::NotTaken(code),
        _ => return,
    };
    locked(&shared.seen).folder_mut(which).insert(path.to_owned(), SeenFile::new(stamp, outcome));
}

/// The first thing after the records open: sealed files without a record get one, and missing
/// ones are noted.
pub fn start(shared: &Shared) {
    let known = shared.desk.ask(|m| m.documents().iter().map(|d| d.id.sha256()).collect::<Vec<_>>());
    let Some(Ok(look)) = known.map(|known| shared.docs.look(&known)) else { return };
    locked(&shared.missing).extend(look.missing);
    for orphan in look.orphans {
        // One that does not open may belong to other records; it stays.
        let Ok((sha256, sealed)) = shared.docs.adopt(&orphan) else { continue };
        let media_type = kind::of(&sealed.bytes).media_type;
        match record(shared, sha256, sealed.name, sealed.bytes.len() as u64, media_type, sealed.added) {
            Ok(_) => {}
            Err(Failure::Full) => return shared.set_trouble(Some(Code::DiskFull)),
            Err(_) => return shared.set_trouble(Some(Code::Io)),
        }
    }
}

/// Whether the records know this file.
#[cfg(test)]
pub fn known(shared: &Shared, sha256: [u8; 32]) -> bool {
    shared.desk.ask(move |m| m.document(&model::ids::DocumentId::of(&sha256)).is_ok()) == Some(true)
}
