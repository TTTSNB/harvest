//! Taking a file in: sealed file first, then the record, then `seen`.
use super::{places::Look, settings::{Folder, Outcome, SeenFile}, locked, write, Code, Failure, Shared};
use harvest_core::{
    docs::{DocError, LIMIT},
    kind::{self, Class, NotTaken},
    read,
    model,
    sweep::{self, Settling, Stamp},
};
use sha2::{Digest, Sha256};
use std::{collections::{HashMap, HashSet}, io::Read, panic::{catch_unwind, AssertUnwindSafe}, sync::Mutex};

/// How one file ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    Stored([u8; 32]),
    /// Already in, under this or another name.
    Here([u8; 32]),
    /// Stays where it is, with the reason.
    Not(Code),
    /// Still being written, or changed while it was read: at the next sweep.
    Later,
    /// It cannot be read or written now.
    Unread,
    /// Nothing can be stored: the disk is full, or the records are broken.
    Halt(Code),
}

/// After this many sweeps in which what the listing and the open file say never agree (possible on
/// Google's drive), two equal readings of the whole file are trusted instead.
const MISSES: u32 = 3;

struct Odd {
    listed: Stamp,
    misses: u32,
    /// The hash of the last reading made on trust, and when.
    read: Option<([u8; 32], i64)>,
}

/// What earlier sweeps of one folder keep in mind.
#[derive(Default)]
pub struct Waits {
    settling: Settling,
    odd: HashMap<String, Odd>,
}

/// What a sweep found to do.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub due: Vec<(String, Stamp)>,
    /// `folder_missing` or `too_many_files`.
    pub state: Option<Code>,
    /// Files seen that have not stood still long enough.
    pub waiting: u32,
    /// Names that are not text, with replacement characters.
    pub unnamed: Vec<String>,
    /// Every file there is, when the whole folder could be listed: what is not in it is gone.
    pub listed: Option<HashSet<String>>,
}

/// What a sweep of one folder did.
#[cfg(test)]
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Swept {
    pub taken: Vec<(String, Taken)>,
    pub state: Option<Code>,
}

/// A document for a file that is sealed and has no record yet.
fn record(shared: &Shared, sha256: [u8; 32], name: String, bytes: u64, media_type: &'static str, added: i64) -> Result<bool, Failure> {
    let commit = shared.commit;
    let done = shared.desk.ask(move |m| {
        let file = model::File { sha256, name: &name, bytes, media_type, pages: None };
        write(m, added, commit, |m, cx| model::store_change(m, &file, cx)).map(|new| new.is_some())
    });
    done.unwrap_or(Err(Failure::Broken))
}
fn halt(shared: &Shared, code: Code) -> Taken {
    shared.set_trouble(Some(code));
    Taken::Halt(code)
}

/// The whole file. `agree`: only if it stood still while it was read, and is what was listed.
/// A packet HARVEST made is told by the first bytes of the file alone (`read::book::mark`), before its size is
/// asked and before any more of it is read: one of several gigabytes is no "too large", it is HARVEST's own.
pub(super) fn contents(folder: &dyn Look, path: &str, listed: Option<Stamp>, agree: bool) -> Result<Vec<u8>, Taken> {
    let unread = |_| Taken::Unread;
    let mut file = folder.open(path).map_err(unread)?;
    let mut bytes = Vec::new();
    let head = read::book::mark::HEAD as u64;
    (&mut file).take(head).read_to_end(&mut bytes).map_err(unread)?;
    if read::book::mark::made_by_harvest(&bytes).is_some() {
        return Err(Taken::Not(Code::OwnPacket));
    }
    // The listed values may not be current; these are asked of the open file.
    let before = file.stamp().map_err(unread)?;
    if before.size > LIMIT as u64 {
        return Err(Taken::Not(Code::TooBig));
    }
    bytes.try_reserve_exact((before.size as usize + 1).saturating_sub(bytes.len())).map_err(|_| Taken::Unread)?;
    (&mut file).take(LIMIT as u64 + 1 - bytes.len() as u64).read_to_end(&mut bytes).map_err(unread)?;
    if bytes.len() > LIMIT {
        return Err(Taken::Not(Code::TooBig));
    }
    let after = file.stamp().map_err(unread)?;
    if agree && (after != before || bytes.len() as u64 != before.size || listed.is_some_and(|l| l != before)) {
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
        NotTaken::OwnPacket => Code::OwnPacket,
    }
}

/// The type a stored file is recorded with. A table is told from other text, by the headings of
/// an export or by its name, so that it is read and its refusal is worded for a table.
pub(super) fn media_type(name: &str, bytes: &[u8]) -> &'static str {
    let named = name.to_lowercase().ends_with(".csv");
    match kind::of(bytes).media_type {
        // A layout check that panics on a text says nothing about it: it is stored as text.
        // A text that has the mark of an export (the index of a packet) is read too, so that it is told for what it is.
        "text/plain" if named || catch_unwind(|| read::layout_of(bytes).is_some() || read::book::mark::in_table(bytes).is_some()).unwrap_or(false) => "text/csv",
        other => other,
    }
}

/// Seals the bytes and records them.
fn store(shared: &Shared, name: &str, bytes: Vec<u8>) -> Taken {
    if let Class::NotTaken(why) = kind::of(&bytes).class {
        return Taken::Not(refused(why));
    }
    let sha256: [u8; 32] = Sha256::digest(&bytes).into();
    let (length, now, media_type) = (bytes.len() as u64, shared.now(), media_type(name, &bytes));
    match shared.docs.put(&sha256, bytes, name, now) {
        Ok(()) => {}
        Err(DocError::Full) => return halt(shared, Code::DiskFull),
        Err(DocError::TooBig) => return Taken::Not(Code::TooBig),
        Err(_) => return Taken::Unread,
    }
    match record(shared, sha256, name.to_owned(), length, media_type, now) {
        Ok(new) => {
            locked(&shared.missing).remove(&sha256);
            if new { Taken::Stored(sha256) } else { Taken::Here(sha256) }
        }
        Err(Failure::Full) => halt(shared, Code::DiskFull),
        // A record of a file alone passes every check, or HARVEST is at fault.
        Err(_) => halt(shared, Code::Io),
    }
}

/// Takes the file at `path` below the folder; `listed`: what the listing said of it.
pub fn take(shared: &Shared, folder: &dyn Look, path: &str, listed: Option<Stamp>, waits: &Mutex<Waits>) -> Taken {
    // A panic is the file's: it is not taken, and the thread goes on to the next.
    catch_unwind(AssertUnwindSafe(|| taking(shared, folder, path, listed, waits))).unwrap_or(Taken::Not(Code::ReaderStopped))
}

fn taking(shared: &Shared, folder: &dyn Look, path: &str, listed: Option<Stamp>, waits: &Mutex<Waits>) -> Taken {
    let name = path.rsplit('/').next().unwrap_or(path);
    // Decided by name, before it is opened.
    if let Some(Class::NotTaken(why)) = kind::of_name(name).map(|k| k.class) {
        return Taken::Not(refused(why));
    }
    if folder.writing(path) {
        return Taken::Not(Code::InUse);
    }
    *locked(&shared.in_hand) = Some(name.to_owned());
    let trusting = listed.is_some_and(|l| locked(waits).odd.get(path).is_some_and(|o| o.listed == l && o.misses >= MISSES));
    let bytes = match contents(folder, path, listed, !trusting) {
        Ok(bytes) => bytes,
        Err(end) => {
            if let (Taken::Later, Some(listed)) = (end, listed) {
                let mut waits = locked(waits);
                let odd = waits.odd.entry(path.to_owned()).or_insert(Odd { listed, misses: 0, read: None });
                if odd.listed != listed {
                    *odd = Odd { listed, misses: 0, read: None };
                }
                odd.misses += 1;
            }
            return end;
        }
    };
    if trusting {
        let (hash, now): ([u8; 32], i64) = (Sha256::digest(&bytes).into(), shared.now());
        let mut waits = locked(waits);
        let Some(odd) = waits.odd.get_mut(path) else { return Taken::Later };
        match odd.read {
            Some((then, at)) if then == hash && now - at >= sweep::STILL => {}
            Some((then, _)) if then == hash => return Taken::Later,
            _ => {
                odd.read = Some((hash, now));
                return Taken::Later;
            }
        }
    }
    locked(waits).odd.remove(path);
    store(shared, name, bytes)
}

/// Lists a folder, says which files are due, and forgets what has gone.
pub fn plan(shared: &Shared, which: Folder, folder: &dyn Look, waits: &Mutex<Waits>) -> Plan {
    let Ok(listing) = sweep::walk(|at| folder.list(at)) else {
        return Plan { state: Some(Code::FolderMissing), ..Plan::default() };
    };
    let (due, waiting) = {
        let (seen, missing) = (locked(&shared.seen), locked(&shared.missing));
        let held = seen.folder(which);
        // A file whose document is missing counts as not seen, so that it is stored again.
        let known = |path: &str| held.get(path).filter(|f| !f.recheck && !matches!(f.outcome, Outcome::Document(d) if missing.contains(&d))).map(SeenFile::stamp);
        let waits = &mut *locked(waits);
        let new = listing.files.iter().filter(|f| known(&f.0) != Some(f.1)).count();
        let due = sweep::due(&listing, known, &mut waits.settling, shared.now());
        let waiting = u32::try_from(new - due.len()).unwrap_or(u32::MAX);
        (due, waiting)
    };
    if listing.complete {
        locked(waits).odd.retain(|path, _| listing.files.iter().any(|f| &f.0 == path));
    }
    let mut seen = locked(&shared.seen);
    let held = seen.folder_mut(which);
    let gone: Vec<String> = sweep::gone(&listing, held.keys().map(String::as_str)).into_iter().map(str::to_owned).collect();
    for path in &gone {
        held.remove(path);
    }
    if !gone.is_empty() {
        shared.save_seen(&seen);
    }
    let listed = listing.complete.then(|| listing.files.iter().map(|f| f.0.clone()).collect());
    Plan { due, state: listing.too_many.then_some(Code::TooManyFiles), waiting, unnamed: listing.unnamed, listed }
}

/// Records in `seen` how a file ended; what is to be tried again is left out.
pub fn note(shared: &Shared, which: Folder, path: &str, stamp: Stamp, taken: Taken) {
    let outcome = match taken {
        Taken::Stored(d) | Taken::Here(d) => Outcome::Document(d),
        Taken::Not(code) if code != Code::InUse => Outcome::NotTaken(code),
        _ => return,
    };
    let mut seen = locked(&shared.seen);
    let mut file = SeenFile::new(stamp, outcome);
    // A look made again only because the program knows more now: what he dismissed stays dismissed if it still ends so.
    file.dismissed = seen.folder(which).get(path).is_some_and(|before| before.recheck && before.dismissed && before.outcome == file.outcome);
    seen.folder_mut(which).insert(path.to_owned(), file);
}

/// One sweep, taken in full: what the threads do in turns.
#[cfg(test)]
pub fn sweep(shared: &Shared, which: Folder, folder: &dyn Look, waits: &mut Waits) -> Swept {
    let held = Mutex::new(std::mem::take(waits));
    let plan = plan(shared, which, folder, &held);
    let mut out = Swept { state: plan.state, ..Swept::default() };
    for (path, stamp) in plan.due {
        let taken = take(shared, folder, &path, Some(stamp), &held);
        note(shared, which, &path, stamp, taken);
        out.taken.push((path, taken));
        if matches!(taken, Taken::Halt(_)) {
            break;
        }
    }
    if !out.taken.is_empty() {
        shared.save_seen(&locked(&shared.seen));
    }
    *waits = held.into_inner().expect("free");
    out
}

/// The first thing after the records open: sealed files without a record get one, and missing
/// ones are noted.
pub fn start(shared: &Shared) {
    let known = shared.desk.ask(|m| m.queue().iter().map(|d| d.id.sha256()).collect::<Vec<_>>());
    let Some(Ok(look)) = known.map(|known| shared.docs.look(&known)) else { return };
    locked(&shared.missing).extend(look.missing);
    for orphan in look.orphans {
        // One that makes the program panic stays as it is, and the others are still adopted.
        let adopted = catch_unwind(AssertUnwindSafe(|| {
            // One that does not open may belong to other records; it stays.
            let Ok((sha256, sealed)) = shared.docs.adopt(&orphan) else { return Ok(()) };
            let media_type = media_type(&sealed.name, &sealed.bytes);
            record(shared, sha256, sealed.name, sealed.bytes.len() as u64, media_type, sealed.added).map(drop)
        }));
        match adopted {
            Ok(Err(Failure::Full)) => return shared.set_trouble(Some(Code::DiskFull)),
            Ok(Err(_)) => return shared.set_trouble(Some(Code::Io)),
            _ => {}
        }
    }
}

/// Whether the records know this file.
#[cfg(test)]
pub fn known(shared: &Shared, sha256: [u8; 32]) -> bool {
    shared.desk.ask(move |m| m.document(&model::ids::DocumentId::of(&sha256)).is_ok()) == Some(true)
}
