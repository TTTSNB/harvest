//! The backup folder `HARVEST backup <sheet number>`: the sealed documents, and complete copies of
//! the records named by time, journal length and head. Nothing in it is ever opened with SQLite;
//! a records file is first copied into the records folder. Times come from the caller.
use crate::docs::{self, hex32, Cut, Docs, Files, FILES};
use crate::graph::Records;
use crate::journal::{Journal, SlotRow};
use crate::model::{self, check::Finding, Model};
use crate::slot::StoreId;
use crate::vault::{self, retry, WAITS};
use rusqlite::{backup::StepResult, ffi::ErrorCode, Connection, OpenFlags};
use std::{collections::{BTreeSet, HashSet}, io, path::{Path, PathBuf}, time::Duration};

const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];
/// How many records files are kept, newest first, and for how many months the newest of each.
const KEEP: usize = 10;
const KEEP_MONTHS: usize = 12;
/// Documents opened by each run.
const ROLLING: usize = 20;
const DAY: Duration = Duration::from_secs(86_400);
const LAST_SECOND: i64 = 253_402_300_799;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BackupError {
    #[error("the backup place is not there")]
    PlaceMissing,
    #[error("there is no room left on the disk")]
    Full,
    #[error("nothing holds a key row that the recovery sheet opens")]
    NoSheet,
    #[error("the records could not be copied or do not prove good")]
    Records,
    #[error("the backup was stopped")]
    Stopped,
    #[error("the backup could not be read or written")]
    Io,
    #[error("a file could not be read now: try again")]
    Unread,
}

/// A backup that succeeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Good {
    pub at: i64,
    pub length: i64,
    pub head: [u8; 32],
    /// Documents written to the backup or mended by this run.
    pub copied: u32,
    /// Documents that are missing or damaged both here and in the backup.
    pub missing: u32,
    /// Documents that could not be read now: the backup may lack them, so try again.
    pub unread: u32,
    /// Where the rolling check goes on.
    pub next: String,
}

/// What "Check backup" found.
#[derive(Debug)]
pub struct Checked {
    /// Documents copied again, to the backup or from it.
    pub mended: u32,
    pub missing: u32,
    pub unread: u32,
    pub findings: Vec<Finding>,
    /// Records files, newest first, that did not open before the one that was checked.
    pub damaged: Vec<Found>,
}

/// A records file in a backup folder, known by its name alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The sheet number in the folder's name.
    pub sheet: String,
    /// Seconds since 1970, UTC, from the file's name.
    pub made: i64,
    pub(crate) path: PathBuf,
    /// Marked to stay: made before he started over or went back, and never thinned (`Backup::keep`).
    pub kept: bool,
}
impl Found {
    pub fn path(&self) -> &Path { &self.path }
}

/// What backup asks of the worker, which holds the open records.
pub trait Live {
    fn head_at(&self, length: i64) -> Option<[u8; 32]>;
    /// The hashes of the documents the records name.
    fn documents(&self) -> Vec<[u8; 32]>;
    fn mend_slot(&self, row: SlotRow) -> bool;
}

/// Days since 1970 to a date of the calendar.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * shifted + 2) / 5 + 1, if shifted < 10 { shifted + 3 } else { shifted - 9 });
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}
/// And back.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let (era, year_of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + of_year - 719_468
}

/// What the note beside a kept backup says to anyone who tidies the folder.
const KEPT_NOTE: &str = "HARVEST keeps this backup. Please do not delete it.\n";
/// The note that marks a records file as one to keep: its name and `.keep`. It is not a records
/// file itself, so every reader of the folder that goes by exact names passes it by.
fn keep_name(records: &str) -> String { format!("{records}.keep") }

/// `records 2026-12-22 140233 00001234 9f3a21c7.harvest`
fn records_name(time: i64, length: i64, head: &str) -> String {
    let (year, month, day) = civil(time.div_euclid(86_400));
    let second = time.rem_euclid(86_400);
    format!("records {year:04}-{month:02}-{day:02} {:02}{:02}{:02} {length:08} {head}.harvest", second / 3_600, second / 60 % 60, second % 60)
}
/// The time in a name of exactly that form.
fn records_time(name: &str) -> Option<i64> {
    let parts: Vec<&str> = name.strip_prefix("records ")?.strip_suffix(".harvest")?.split(' ').collect();
    let [date, clock, length, head] = parts[..] else { return None };
    let number = |text: Option<&str>| text?.parse::<i64>().ok().filter(|n| (0..=LAST_SECOND).contains(n));
    let (year, month, day) = (number(date.get(..4))?, number(date.get(5..7))?, number(date.get(8..))?);
    let (h, m, s) = (number(clock.get(..2))?, number(clock.get(2..4))?, number(clock.get(4..))?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || head.len() != 8 || !head.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let time = days(year, month, day) * 86_400 + h * 3_600 + m * 60 + s;
    // The one way of writing it: no other spelling, and no 31 February.
    (records_name(time, length.parse().ok()?, head) == name).then_some(time)
}
/// The numbers of the sheets that have a backup folder in `place`, sorted: `HARVEST backup 3F9A-C1B2` gives `3F9A-C1B2`.
/// Reads names only; a place that is not there has none.
///
/// # Errors
/// The place cannot be listed.
pub fn sheets_in(place: &Path) -> io::Result<Vec<String>> {
    let mut found = Vec::new();
    for name in names(&FILES, place)? {
        // A name that is no sheet's is not looked at. One that is, and cannot be told from a folder, is an error: never "no backup".
        if let Some(sheet) = sheet_of(&name) {
            if std::fs::metadata(place.join(&name))?.is_dir() { found.push(sheet.to_owned()); }
        }
    }
    found.sort_unstable();
    Ok(found)
}
/// The sheet number in `HARVEST backup 3F9A-C1B2`.
fn sheet_of(folder: &str) -> Option<&str> {
    let sheet = folder.strip_prefix("HARVEST backup ")?;
    let form = sheet.len() == 9 && sheet.bytes().enumerate().all(|(i, b)| if i == 4 { b == b'-' } else { b.is_ascii_hexdigit() });
    form.then_some(sheet)
}

fn with(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    name.into()
}
/// Removes a working copy and what SQLite may have left beside it.
pub(crate) fn clear(files: &Files, copy: &Path) -> io::Result<()> {
    let mut result = Ok(());
    for path in SIDECARS.iter().map(|ending| with(copy, ending)).chain([copy.to_path_buf()]) {
        match retry(files.wait, WAITS, || (files.remove)(&path)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => result = Err(e),
            _ => {}
        }
    }
    result
}

fn copy_error(e: rusqlite::Error) -> io::Error {
    match e.sqlite_error_code() {
        Some(ErrorCode::DiskFull) => io::Error::from(io::ErrorKind::StorageFull),
        _ => io::Error::other(e),
    }
}
/// A copy of the records made by SQLite's online backup, all pages in one step, left as one file.
fn snapshot(from: &Path, to: &Path) -> io::Result<()> {
    let failed = copy_error;
    let from = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(failed)?;
    from.busy_timeout(Duration::from_secs(5)).map_err(failed)?;
    let mut to = Connection::open(to).map_err(failed)?;
    {
        let copy = rusqlite::backup::Backup::new(&from, &mut to).map_err(failed)?;
        // The connection waits for a busy file by itself; what is still busy then is tried later.
        if copy.step(-1).map_err(failed)? != StepResult::Done { return Err(io::Error::other("the records stayed busy")); }
    }
    to.query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(())).map_err(failed)?;
    to.close().map_err(|(_, e)| failed(e))
}

/// The file steps, so that tests can make one fail.
#[derive(Clone, Copy)]
struct Steps {
    files: Files,
    snapshot: fn(&Path, &Path) -> io::Result<()>,
}
const REAL: Steps = Steps { files: FILES, snapshot };

pub struct Backup {
    place: PathBuf,
    folder: PathBuf,
    id: StoreId,
    steps: Steps,
}

/// The names in a folder, sorted; a folder that is not there has none.
fn names(files: &Files, folder: &Path) -> io::Result<Vec<String>> {
    let mut out: Vec<String> = match (files.list)(folder) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        found => found?.into_iter().filter_map(|n| n.into_string().ok()).collect(),
    };
    out.sort_unstable();
    Ok(out)
}

/// The documents folder of a backup: `documents/<first 2 hex>/<64 hex>.sealed`.
pub(crate) fn document_path(folder: &Path, name: &[u8; 32]) -> PathBuf {
    let hex = hex32(name);
    folder.join(docs::FOLDER).join(&hex[..2]).join(format!("{hex}.sealed"))
}
/// Whether a sealed file is there and key, name and hash all fit. An error: it could not be read
/// now, which says nothing about it.
pub(crate) fn proved(files: &Files, docs: &Docs, path: &Path, name: &[u8; 32]) -> io::Result<bool> {
    match docs::read(files, path, docs::SEALED_LIMIT) {
        Ok(bytes) => Ok(docs.unsealed(name, bytes).is_some()),
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::InvalidData) => Ok(false),
        Err(e) => Err(e),
    }
}
/// Copies a sealed file through an unfinished one of its own, proved before it gets the name and
/// read back after. One copy is in memory at a time.
pub(crate) fn copy_proved(files: &Files, docs: &Docs, from: &Path, to: &Path, name: &[u8; 32]) -> Result<(), Cut> {
    let new = docs::new_name(to);
    let done = (|| {
        docs::copy(files, from, &new)?;
        if !proved(files, docs, &new, name).map_err(Cut::To)? { return Err(Cut::To(io::Error::other("the copy does not open"))); }
        retry(files.wait, WAITS, || (files.flush)(&new)).map_err(Cut::To)?;
        retry(files.wait, WAITS, || (files.rename)(&new, to)).map_err(Cut::To)
    })();
    if let Err(cut) = done {
        let _ = retry(files.wait, WAITS, || (files.remove)(&new));
        return Err(cut);
    }
    docs::settle(files, to).map_err(Cut::To)?;
    match proved(files, docs, to, name) {
        Ok(true) => Ok(()),
        // Only what this call has just named, and only when it is bad.
        Ok(false) => {
            let _ = (files.remove)(to);
            Err(Cut::To(io::Error::other("the file does not open")))
        }
        Err(e) => Err(Cut::From(e)),
    }
}
/// The size of a file; `None`: there is none.
fn size(path: &Path) -> io::Result<Option<u64>> {
    match std::fs::metadata(path) {
        Ok(m) => Ok(m.is_file().then_some(m.len())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// The findings of the whole check on a records file, and the documents it names.
type LookedInto = (Vec<Finding>, Vec<[u8; 32]>);

/// The documents of one run: what was copied, and what is nowhere.
#[derive(Default)]
struct Tally {
    copied: u32,
    missing: HashSet<[u8; 32]>,
    unread: HashSet<[u8; 32]>,
}
fn count(set: &HashSet<[u8; 32]>) -> u32 { u32::try_from(set.len()).unwrap_or(u32::MAX) }

impl Backup {
    pub fn at(place: &Path, id: &StoreId) -> Backup {
        Backup { place: place.to_path_buf(), folder: place.join(format!("HARVEST backup {}", id.sheet())), id: *id, steps: REAL }
    }

    /// The records files in the chosen place or backup folder, newest first. Reads names only, and
    /// only in folders that have our name.
    pub fn find(chosen: &Path) -> Result<Vec<Found>, BackupError> {
        let failed = |_| if chosen.is_dir() { BackupError::Io } else { BackupError::PlaceMissing };
        if !chosen.is_dir() { return Err(BackupError::PlaceMissing); }
        let entries = names(&FILES, chosen).map_err(failed)?;
        let of = |folder: &Path, sheet: &str, names: &[String]| -> Vec<Found> {
            let kept = |n: &String| names.binary_search(&keep_name(n)).is_ok();
            names.iter().filter_map(|n| records_time(n).map(|made| Found { sheet: sheet.to_owned(), made, path: folder.join(n), kept: kept(n) })).collect()
        };
        let own = chosen.file_name().and_then(|n| n.to_str()).and_then(sheet_of).unwrap_or_default();
        let mut found = of(chosen, own, &entries);
        let mut closed = false;
        for name in &entries {
            let folder = chosen.join(name);
            if let Some(sheet) = sheet_of(name).filter(|_| folder.is_dir()) {
                // One that cannot be listed stops nothing while another gives files.
                match names(&FILES, &folder) {
                    Ok(names) => found.extend(of(&folder, sheet, &names)),
                    Err(_) => closed = true,
                }
            }
        }
        if found.is_empty() && closed { return Err(BackupError::Unread); }
        found.sort_by(|a, b| (b.made, &b.path).cmp(&(a.made, &a.path)));
        Ok(found)
    }

    /// The error a failed file step means.
    fn failed(&self, e: &io::Error) -> BackupError {
        if !self.place.is_dir() {
            BackupError::PlaceMissing
        } else if matches!(e.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded) {
            BackupError::Full
        } else {
            BackupError::Io
        }
    }
    /// Between two steps: stop if asked to, or if the place has gone.
    fn step(&self, go_on: &dyn Fn() -> bool) -> Result<(), BackupError> {
        if !go_on() { return Err(BackupError::Stopped); }
        if !self.place.is_dir() { return Err(BackupError::PlaceMissing); }
        Ok(())
    }
    /// Makes a folder of the backup. Never the place itself: a drive that is not there must not
    /// be made on this disk.
    fn folder_made(&self, folder: &Path) -> Result<(), BackupError> {
        if folder.is_dir() { return Ok(()); }
        (self.steps.files.mkdir)(folder).map_err(|e| self.failed(&e))?;
        folder.parent().map_or(Ok(()), |up| (self.steps.files.flush_dir)(up)).map_err(|e| self.failed(&e))
    }
    /// What a failed copy means: a source that cannot be read now, or a disk that takes nothing.
    fn cut(&self, cut: &Cut) -> BackupError {
        match cut {
            Cut::From(e) => match self.failed(e) {
                BackupError::Io => BackupError::Unread,
                other => other,
            },
            Cut::To(e) => self.failed(e),
        }
    }
    /// Writes the records file: an unfinished one, compared, flushed, renamed, read back and
    /// compared again, a piece at a time.
    fn write_records(&self, from: &Path, to: &Path) -> Result<(), BackupError> {
        let files = &self.steps.files;
        let new = docs::new_name(to);
        let same = |path: &Path| match retry(files.wait, WAITS, || (files.same)(from, path)) {
            Ok(true) => Ok(()),
            Ok(false) => Err(BackupError::Io),
            Err(e) => Err(self.cut(&Cut::From(e))),
        };
        let done = docs::copy(files, from, &new)
            .map_err(|c| self.cut(&c))
            .and_then(|()| same(&new))
            .and_then(|()| retry(files.wait, WAITS, || (files.flush)(&new)).map_err(|e| self.failed(&e)))
            .and_then(|()| retry(files.wait, WAITS, || (files.rename)(&new, to)).map_err(|e| self.failed(&e)));
        if done.is_err() {
            let _ = retry(files.wait, WAITS, || (files.remove)(&new));
            return done;
        }
        docs::settle(files, to).map_err(|e| self.failed(&e))?;
        same(to).inspect_err(|_| {
            // Not proved to be what was copied, so it is not offered.
            let _ = (files.remove)(to);
        })
    }
    /// Copies a document into the backup.
    fn write_document(&self, docs: &Docs, from: &Path, name: &[u8; 32]) -> Result<(), BackupError> {
        let to = document_path(&self.folder, name);
        self.folder_made(&self.folder)?;
        self.folder_made(&self.folder.join(docs::FOLDER))?;
        to.parent().map_or(Ok(()), |dir| self.folder_made(dir))?;
        copy_proved(&self.steps.files, docs, from, &to, name).map_err(|c| self.cut(&c))
    }
    /// Writes a document back into the store.
    fn fetch_into(&self, docs: &Docs, name: &[u8; 32]) -> Result<(), BackupError> {
        let files = &self.steps.files;
        let folder = docs.dir().join(docs::FOLDER);
        (files.mkdir)(&folder).map_err(|e| self.failed(&e))?;
        let to = folder.join(format!("{}.sealed", hex32(name)));
        copy_proved(files, docs, &document_path(&self.folder, name), &to, name).map_err(|c| self.cut(&c))
    }

    /// A local file that stays unreadable while the backup has a good one: it is renamed, never
    /// replaced, and the good one put in its place.
    fn replace_unread(&self, docs: &Docs, name: &[u8; 32]) -> Result<(), BackupError> {
        let files = &self.steps.files;
        let here = docs.dir().join(docs::FOLDER).join(format!("{}.sealed", hex32(name)));
        let aside = here.with_extension(format!("{}.aside", docs::writer()));
        retry(files.wait, WAITS, || (files.rename)(&here, &aside)).map_err(|_| BackupError::Unread)?;
        self.fetch_into(docs, name).inspect_err(|_| {
            if !here.exists() { let _ = retry(files.wait, WAITS, || (files.rename)(&aside, &here)); }
        })
    }

    /// Step 4 for one document.
    fn document(&self, docs: &Docs, name: [u8; 32], tally: &mut Tally) -> Result<(), BackupError> {
        let files = &self.steps.files;
        let here = docs.dir().join(docs::FOLDER).join(format!("{}.sealed", hex32(&name)));
        let there = document_path(&self.folder, &name);
        let (Ok(local), Ok(away)) = (size(&here), size(&there)) else {
            tally.unread.insert(name);
            return Ok(());
        };
        if local.is_some() && local == away {
            // Read through, so that a file that cannot be read here is never passed in silence.
            if retry(files.wait, WAITS, || (files.through)(&here)).is_err() { tally.unread.insert(name); }
            return Ok(());
        }
        let mut busy = false;
        if local.is_some() {
            match proved(files, docs, &here, &name) {
                Ok(true) => {
                    self.write_document(docs, &here, &name)?;
                    tally.copied += 1;
                    return Ok(());
                }
                Ok(false) => {}
                Err(_) => busy = true,
            }
        }
        if away.is_some() {
            match proved(files, docs, &there, &name) {
                Ok(true) => {
                    // Only a file that is gone is put back unasked.
                    if local.is_none() { self.fetch_into(docs, &name)?; }
                    if busy { tally.unread.insert(name); }
                    return Ok(());
                }
                Ok(false) => {}
                Err(_) => busy = true,
            }
        }
        if busy { tally.unread.insert(name); } else { tally.missing.insert(name); }
        Ok(())
    }

    /// The sealed files of the backup, by name.
    fn held(&self) -> Result<BTreeSet<[u8; 32]>, BackupError> {
        let mut out = BTreeSet::new();
        let documents = self.folder.join(docs::FOLDER);
        for part in self.parts()? {
            let folder = documents.join(&part);
            let files = names(&self.steps.files, &folder).map_err(|e| self.failed(&e))?;
            out.extend(files.iter().filter(|f| f.starts_with(&part)).filter_map(|f| docs::named(f, ".sealed")));
        }
        Ok(out)
    }

    /// The folders of `documents` that are ours: two hexadecimal digits.
    fn parts(&self) -> Result<Vec<String>, BackupError> {
        let documents = self.folder.join(docs::FOLDER);
        let mut parts = names(&self.steps.files, &documents).map_err(|e| self.failed(&e))?;
        parts.retain(|p| p.len() == 2 && p.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) && documents.join(p).is_dir());
        Ok(parts)
    }

    /// Unfinished files of an earlier run, or of another computer that writes here: only our two
    /// forms, and only those more than a day older than `written`, which this run has just
    /// written here. The time is the place's own.
    fn remove_unfinished(&self, written: &Path) -> Result<(), BackupError> {
        let files = &self.steps.files;
        let time = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified());
        let Ok(now) = time(written) else { return Ok(()) };
        let old = |path: &Path| time(path).is_ok_and(|then| now.duration_since(then).is_ok_and(|age| age > DAY));
        let documents = self.folder.join(docs::FOLDER);
        for name in names(files, &self.folder).map_err(|e| self.failed(&e))? {
            let path = self.folder.join(&name);
            if docs::unfinished(&name).is_some_and(|stem| records_time(&format!("{stem}.harvest")).is_some()) && old(&path) {
                let _ = (files.remove)(&path);
            }
        }
        for part in self.parts()? {
            let folder = documents.join(part);
            for name in names(files, &folder).map_err(|e| self.failed(&e))? {
                let path = folder.join(&name);
                if docs::unfinished(&name).is_some_and(|stem| docs::named(stem, "").is_some()) && old(&path) { let _ = (files.remove)(&path); }
            }
        }
        Ok(())
    }

    /// Opens twenty documents of the backup, going on by name, and copies bad ones again.
    fn rolling(&self, docs: &Docs, from: &str, listed: &HashSet<[u8; 32]>, tally: &mut Tally, go_on: &dyn Fn() -> bool) -> Result<String, BackupError> {
        let files = &self.steps.files;
        let held: Vec<[u8; 32]> = self.held()?.into_iter().collect();
        let start = held.iter().position(|n| hex32(n).as_str() > from).unwrap_or(0);
        let mut next = String::new();
        for name in held.iter().cycle().skip(start).take(ROLLING.min(held.len())) {
            self.step(go_on)?;
            let there = document_path(&self.folder, name);
            match proved(files, docs, &there, name) {
                Ok(true) => {}
                Err(_) => { tally.unread.insert(*name); }
                Ok(false) => {
                    let here = docs.dir().join(docs::FOLDER).join(format!("{}.sealed", hex32(name)));
                    match proved(files, docs, &here, name) {
                        Ok(true) => {
                            self.write_document(docs, &here, name)?;
                            tally.copied += 1;
                        }
                        Ok(false) => if listed.contains(name) { tally.missing.insert(*name); },
                        Err(_) => { tally.unread.insert(*name); }
                    }
                }
            }
            next = hex32(name);
        }
        Ok(next)
    }

    /// The first key row in a records file of this backup that is proven under the data key,
    /// newest first. The files are copied here and opened here.
    fn good_slot(&self, docs: &Docs) -> Option<SlotRow> {
        let copy = docs::new_name(&docs.dir().join("backup"));
        let found = Backup::find(&self.folder).ok()?;
        let row = found.iter().find_map(|f| {
            self.copy_here(&f.path, &copy).ok()?;
            let rows = vault::look_at(&copy).ok()?;
            let good = rows.id == self.id && rows.store_proof_holds(docs.key()) && rows.slot_proof_holds(docs.key());
            rows.slot.filter(|_| good)
        });
        let _ = clear(&self.steps.files, &copy);
        row
    }
    /// A records file of the backup, copied into the records folder.
    fn copy_here(&self, from: &Path, to: &Path) -> Result<(), BackupError> {
        let files = &self.steps.files;
        clear(files, to).map_err(|_| BackupError::Io)?;
        docs::copy(files, from, to).map_err(|c| self.cut(&c))
    }

    /// Step 3: the copy opens, its chain is whole, it is the live records at that length, and the
    /// sheet opens it.
    fn proven_copy(&self, copy: &Path, docs: &Docs, live: &dyn Live) -> Result<(i64, [u8; 32]), BackupError> {
        let rows = vault::look_at(copy).map_err(|_| BackupError::Records)?;
        if rows.id != self.id || !rows.store_proof_holds(docs.key()) { return Err(BackupError::Records); }
        if !rows.slot_proof_holds(docs.key()) { return Err(BackupError::NoSheet); }
        let journal = Journal::read_only(copy, docs.key()).map_err(|_| BackupError::Records)?;
        let length = journal.len();
        let head = journal.head_at(length).ok_or(BackupError::Records)?;
        if live.head_at(length) != Some(head) { return Err(BackupError::Records); }
        Ok((length, head))
    }

    /// One backup. `from` is `Good::next` of the last one; `now` is in seconds since 1970.
    pub fn make(&self, records: &Path, docs: &Docs, live: &dyn Live, from: &str, now: i64, go_on: &dyn Fn() -> bool) -> Result<Good, BackupError> {
        let copy = docs::new_name(&docs.dir().join("backup"));
        let done = self.run(records, &copy, docs, live, from, now, go_on);
        let _ = clear(&self.steps.files, &copy);
        done
    }

    #[allow(clippy::too_many_arguments)]
    fn run(&self, records: &Path, copy: &Path, docs: &Docs, live: &dyn Live, from: &str, now: i64, go_on: &dyn Fn() -> bool) -> Result<Good, BackupError> {
        let files = &self.steps.files;
        self.step(go_on)?;
        // 1. The sheet first: every records file that is written can be opened by it.
        let rows = vault::look_at(records).map_err(|_| BackupError::Records)?;
        if rows.id != self.id || !rows.store_proof_holds(docs.key()) { return Err(BackupError::Records); }
        if !rows.slot_proof_holds(docs.key()) {
            let row = self.good_slot(docs).ok_or(BackupError::NoSheet)?;
            if !live.mend_slot(row) { return Err(BackupError::NoSheet); }
        }
        self.step(go_on)?;
        // 2. and 3.
        clear(files, copy).map_err(|_| BackupError::Io)?;
        (self.steps.snapshot)(records, copy).map_err(|e| self.failed(&e))?;
        self.step(go_on)?;
        let (length, head) = self.proven_copy(copy, docs, live)?;
        self.step(go_on)?;
        // 4. The list is asked for after the copy, so it can only hold more.
        let listed: HashSet<[u8; 32]> = live.documents().iter().map(|sha| docs.name(sha)).collect();
        self.folder_made(&self.folder)?;
        let mut tally = Tally::default();
        let mut order: Vec<&[u8; 32]> = listed.iter().collect();
        order.sort_unstable();
        for name in &order {
            self.step(go_on)?;
            self.document(docs, **name, &mut tally)?;
        }
        self.step(go_on)?;
        for name in &order {
            if !tally.missing.contains(*name) && !tally.unread.contains(*name) && !matches!(size(&document_path(&self.folder, name)), Ok(Some(_))) {
                return Err(self.failed(&io::ErrorKind::NotFound.into()));
            }
        }
        // 5.
        let next = self.rolling(docs, from, &listed, &mut tally, go_on)?;
        self.step(go_on)?;
        // 6. The records last. Names go on from the newest even when the clock is behind it.
        let newest = Backup::find(&self.folder)?.first().map(|f| f.made);
        let at = newest.map_or(now, |n| now.max(n + 1)).clamp(0, LAST_SECOND);
        let short: String = head[..4].iter().map(|b| format!("{b:02x}")).collect();
        let name = records_name(at, length, &short);
        let written = self.folder.join(&name);
        self.write_records(copy, &written)?;
        self.remove_unfinished(&written)?;
        self.thin(&name)?;
        Ok(Good { at, length, head, copied: tally.copied, missing: count(&tally.missing), unread: count(&tally.unread), next })
    }

    /// Marks the records file of a backup that was just made so that `thin` never removes it and
    /// never counts it among its ten: for the backup made before he starts over or goes back.
    ///
    /// # Errors
    /// The file is not there, or the note could not be written.
    pub fn keep(&self, good: &Good) -> Result<(), BackupError> {
        let short: String = good.head[..4].iter().map(|b| format!("{b:02x}")).collect();
        let name = records_name(good.at, good.length, &short);
        if !matches!(size(&self.folder.join(&name)), Ok(Some(_))) { return Err(BackupError::Records); }
        let note = self.folder.join(keep_name(&name));
        std::fs::write(&note, KEPT_NOTE).map_err(|e| self.failed(&e))?;
        docs::settle(&self.steps.files, &note).map_err(|e| self.failed(&e))
    }

    /// Marks a records file that was found in the folder of a sheet, as `keep` does the one just made. A file that is not in such a
    /// folder, or is not there, is refused; a note that is there already is fine.
    ///
    /// # Errors
    /// `Records` for a file that is not in the folder of a sheet or not there; `Full` or `Io` if the note could not be written.
    pub fn keep_found(found: &Found) -> Result<(), BackupError> {
        let name = found.path.file_name().and_then(|n| n.to_str());
        let (Some(name), Ok(Some(_)), false) = (name, size(&found.path), found.sheet.is_empty()) else { return Err(BackupError::Records) };
        let note = found.path.with_file_name(keep_name(name));
        if note.exists() { return Ok(()); }
        let failed = |e: io::Error| if matches!(e.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded) { BackupError::Full } else { BackupError::Io };
        std::fs::write(&note, KEPT_NOTE).map_err(failed)?;
        docs::settle(&REAL.files, &note).map_err(failed)
    }

    /// Keeps the newest ten records files and the newest of each of the last twelve months.
    fn thin(&self, just_written: &str) -> Result<(), BackupError> {
        let mut found = Backup::find(&self.folder)?;
        // Only files of this folder itself count: a copy of a backup folder inside it is not ours.
        // A kept one is neither counted nor removed, or one busy evening would push out the
        // backup he was promised.
        found.retain(|f| f.path.parent() == Some(self.folder.as_path()) && !f.kept);
        let mut months: Vec<(i64, i64)> = Vec::new();
        for (i, file) in found.iter().enumerate() {
            let (year, month, _) = civil(file.made.div_euclid(86_400));
            let newest_of_month = !months.contains(&(year, month)) && months.len() < KEEP_MONTHS;
            if newest_of_month { months.push((year, month)); }
            if i < KEEP || newest_of_month || file.path.file_name().is_some_and(|n| n == just_written) { continue; }
            let _ = (self.steps.files.remove)(&file.path);
        }
        Ok(())
    }

    /// Opens every sealed file and mends bad ones, and loads the newest records file that opens
    /// here to run the whole check on it.
    pub fn check(&self, records: &Path, docs: &Docs, live: &dyn Live, go_on: &dyn Fn() -> bool) -> Result<Checked, BackupError> {
        let copy = docs::new_name(&records.with_file_name("restore"));
        let done = self.checked(&copy, docs, live, go_on);
        let _ = clear(&self.steps.files, &copy);
        done
    }

    /// The findings of the whole check on one records file, and the documents it names. `None`:
    /// the file does not open.
    fn looked_into(&self, found: &Found, copy: &Path, docs: &Docs) -> Result<Option<LookedInto>, BackupError> {
        self.copy_here(&found.path, copy)?;
        let Ok(rows) = vault::look_at(copy) else { return Ok(None) };
        if rows.id != self.id || !rows.store_proof_holds(docs.key()) || !rows.slot_proof_holds(docs.key()) { return Ok(None); }
        let Ok(journal) = Journal::read_only(copy, docs.key()) else { return Ok(None) };
        let Ok(records) = Records::load(journal) else { return Ok(None) };
        let Ok(loaded) = Model::open(records) else { return Ok(None) };
        let findings = model::check::all(&loaded).map_err(|_| BackupError::Records)?;
        let listed = model::hashes(loaded.records()).map_err(|_| BackupError::Records)?;
        Ok(Some((findings, listed)))
    }

    fn checked(&self, copy: &Path, docs: &Docs, live: &dyn Live, go_on: &dyn Fn() -> bool) -> Result<Checked, BackupError> {
        let files = &self.steps.files;
        self.step(go_on)?;
        let mut damaged = Vec::new();
        let mut loaded = None;
        for found in Backup::find(&self.folder)? {
            self.step(go_on)?;
            match self.looked_into(&found, copy, docs) {
                Ok(Some(result)) => {
                    loaded = Some(result);
                    break;
                }
                Ok(None) | Err(BackupError::Unread) => damaged.push(found),
                Err(e) => return Err(e),
            }
        }
        let named = loaded.iter().flat_map(|l| l.1.iter().copied());
        let listed: HashSet<[u8; 32]> = live.documents().into_iter().chain(named).map(|sha| docs.name(&sha)).collect();
        let mut all = self.held()?;
        all.extend(&listed);
        let mut tally = Tally::default();
        for name in &all {
            self.step(go_on)?;
            let here = docs.dir().join(docs::FOLDER).join(format!("{}.sealed", hex32(name)));
            let there = document_path(&self.folder, name);
            match (proved(files, docs, &here, name), proved(files, docs, &there, name)) {
                (Ok(true), Ok(true)) => {}
                (Ok(true), Ok(false)) => {
                    self.write_document(docs, &here, name)?;
                    tally.copied += 1;
                }
                (Ok(false), Ok(true)) => {
                    self.fetch_into(docs, name)?;
                    tally.copied += 1;
                }
                (Ok(false), Ok(false)) => {
                    if listed.contains(name) { tally.missing.insert(*name); }
                }
                (Err(_), Ok(true)) => match self.replace_unread(docs, name) {
                    Ok(()) => tally.copied += 1,
                    Err(_) => { tally.unread.insert(*name); }
                },
                _ => { tally.unread.insert(*name); }
            }
        }
        // The documents are mended whether or not a records file opens.
        let findings = loaded.ok_or(BackupError::Records)?.0;
        Ok(Checked { mended: tally.copied, missing: count(&tally.missing), unread: count(&tally.unread), findings, damaged })
    }

    /// Whether the backup has this document, opening it now.
    pub fn holds(&self, docs: &Docs, sha256: &[u8; 32]) -> bool {
        let name = docs.name(sha256);
        matches!(proved(&self.steps.files, docs, &document_path(&self.folder, &name), &name), Ok(true))
    }

    /// Puts a lost or damaged document back from the backup. `false`: the backup has no good one.
    pub fn fetch(&self, docs: &Docs, sha256: &[u8; 32]) -> Result<bool, BackupError> {
        let unreadable = match docs.get(sha256) {
            Ok(_) => return Ok(true),
            Err(e) => e == docs::DocError::Io,
        };
        let name = docs.name(sha256);
        let away = proved(&self.steps.files, docs, &document_path(&self.folder, &name), &name);
        // It is there and may well be good: it moves only for a copy that is proved.
        if unreadable {
            return match away {
                Ok(true) => self.replace_unread(docs, &name).map(|()| true).map_err(|_| BackupError::Unread),
                _ => Err(BackupError::Unread),
            };
        }
        match away {
            Ok(true) => self.fetch_into(docs, &name).map(|()| true),
            Ok(false) => Ok(false),
            Err(_) => Err(BackupError::Unread),
        }
    }
}

#[cfg(test)]
/// Makes a file or folder unreadable, or readable again. Moving it stays possible, as in life.
pub(crate) fn shut(path: &Path, closed: bool) {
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

#[cfg(test)]
mod tests {
    //! B3: each step of `make` is made to fail, as if the program had stopped there.
    use super::*;

    /// W5-first-start 5.4 step 2: only folders that are named like a sheet's, with the number of the sheet, are told of.
    #[test]
    fn the_sheets_in_a_place_are_named_by_their_folders_and_by_nothing_else() {
        let place = tempfile::tempdir().unwrap();
        assert_eq!(sheets_in(&place.path().join("gone")).unwrap(), Vec::<String>::new(), "no folder is none");
        for name in ["HARVEST backup 3F9A-C1B2", "HARVEST backup 1111-1111", "HARVEST backup 3F9AC1B2", "HARVEST backup 3F9A-C1BZ", "HARVEST backup", "Other 3F9A-C1B2"] {
            std::fs::create_dir(place.path().join(name)).unwrap();
        }
        std::fs::write(place.path().join("HARVEST backup 2222-2222"), b"a file").unwrap();
        assert_eq!(sheets_in(place.path()).unwrap(), ["1111-1111", "3F9A-C1B2"]);
    }

    /// An entry that cannot be told from a folder is an error, never "not a folder": the answer of a place that cannot be read is no answer.
    #[cfg(unix)]
    #[test]
    fn a_sheet_folder_that_cannot_be_looked_at_is_an_error() {
        let place = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(place.path().join("nowhere"), place.path().join("HARVEST backup 1111-1111")).unwrap();
        assert!(sheets_in(place.path()).is_err());
        // A name that is no sheet's is not looked at: a link that leads nowhere, under another name, is passed by.
        let other = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(other.path().join("nowhere"), other.path().join("Other")).unwrap();
        assert_eq!(sheets_in(other.path()).unwrap(), Vec::<String>::new());
    }

    use crate::model::{store_change, Context, File as Doc, Random};
    use crate::vault::{Pending, SecretStore, StoreError, Vault};
    use crate::journal::DataKey;
    use sha2::{Digest, Sha256};
    use std::cell::{Cell, RefCell};

    struct Nothing;
    impl SecretStore for Nothing {
        fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(None) }
        fn save(&self, _: &StoreId, _: &DataKey) -> Result<(), StoreError> { Ok(()) }
    }
    /// The store of this test always answers with what it was told.
    #[derive(Default)]
    struct One(RefCell<Option<[u8; 32]>>);
    impl SecretStore for One {
        fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(self.0.borrow().map(DataKey::from_bytes)) }
        fn save(&self, _: &StoreId, key: &DataKey) -> Result<(), StoreError> { *self.0.borrow_mut() = Some(*key.expose()); Ok(()) }
    }

    struct Held(RefCell<Model>);
    impl Live for Held {
        fn head_at(&self, n: i64) -> Option<[u8; 32]> { self.0.borrow().head_at(n) }
        fn documents(&self) -> Vec<[u8; 32]> { self.0.borrow().documents().iter().map(|d| d.id.sha256()).collect() }
        fn mend_slot(&self, row: SlotRow) -> bool { self.0.borrow_mut().mend_slot(&row).is_ok() }
    }
    struct Home { dir: tempfile::TempDir, live: Held, docs: std::sync::Arc<Docs>, words: String, id: StoreId }
    fn home(pending: Option<Pending>) -> Home {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::acquire(dir.path()).unwrap();
        let pending = pending.unwrap_or_else(|| vault.begin().unwrap());
        let words = pending.words().join(" ");
        let store = One::default();
        let opened = vault.finish(&pending, &words, false, &store).unwrap();
        let id = vault::look_at(&dir.path().join("records.harvest")).unwrap().id;
        Home { dir, live: Held(RefCell::new(Model::open(opened.records).unwrap())), docs: opened.docs, words, id }
    }
    impl Home {
        fn add(&self, bytes: &[u8], name: &str, media_type: &str) {
            let sha256: [u8; 32] = Sha256::digest(bytes).into();
            self.docs.put(&sha256, bytes.to_vec(), name, 1_767_607_200).unwrap();
            let file = Doc { sha256, name, bytes: bytes.len() as u64, media_type, pages: None };
            let mut model = self.live.0.borrow_mut();
            let built = store_change(&model, &file, &mut Context { now: model::lit::Time(1_767_607_200), mint: &mut Random }).unwrap().unwrap();
            model.commit(built).unwrap();
        }
        fn records(&self) -> PathBuf { self.dir.path().join("records.harvest") }
        fn make(&self, backup: &Backup, now: i64) -> Result<Good, BackupError> {
            backup.make(&self.records(), &self.docs, &self.live, "", now, &|| true)
        }
    }

    thread_local! { static LEFT: Cell<u32> = const { Cell::new(u32::MAX) }; }
    fn alive() -> bool { LEFT.with(|l| { let n = l.get(); l.set(n.saturating_sub(1)); n > 0 }) }
    fn step<T>(run: impl FnOnce() -> io::Result<T>) -> io::Result<T> { if alive() { run() } else { Err(io::Error::other("stopped")) } }
    const STOPPING: Steps = Steps {
        files: Files {
            list: |p| step(|| (FILES.list)(p)),
            read: |p, n| step(|| (FILES.read)(p, n)),
            mkdir: |p| step(|| (FILES.mkdir)(p)),
            write: |p, parts| {
                if alive() { return (FILES.write)(p, parts); }
                // Half a file, as a pulled plug leaves it.
                let all = parts.concat();
                fs::write(p, &all[..all.len() / 2])?;
                Err(io::Error::other("stopped"))
            },
            flush: |p| step(|| (FILES.flush)(p)),
            rename: |a, b| step(|| (FILES.rename)(a, b)),
            remove: |p| step(|| (FILES.remove)(p)),
            flush_dir: |p| step(|| (FILES.flush_dir)(p)),
            wait: |_| {},
            copy: |a, b| {
                if alive() { return (FILES.copy)(a, b); }
                let all = fs::read(a).map_err(Cut::From)?;
                fs::write(b, &all[..all.len() / 2]).map_err(Cut::To)?;
                Err(Cut::To(io::Error::other("stopped")))
            },
            same: |a, b| step(|| (FILES.same)(a, b)),
            through: |p| step(|| (FILES.through)(p)),
        },
        snapshot: |a, b| step(|| snapshot(a, b)),
    };

    #[test]
    fn b3_a_backup_stopped_at_any_step_offers_only_whole_backups() {
        let home = home(None);
        home.add(b"the first invented picture", "1.jpg", "image/jpeg");
        let held_first = home.live.documents();
        let first_length = home.live.0.borrow().records().len();
        let base = tempfile::tempdir().unwrap();
        let mut reached = false;
        let mut lengths = vec![(first_length, held_first)];
        home.make(&Backup::at(base.path(), &home.id), 100).unwrap();
        home.add(b"the second invented picture", "2.jpg", "image/jpeg");
        home.add(b"the third invented picture", "3.jpg", "image/jpeg");
        lengths.push((home.live.0.borrow().records().len(), home.live.documents()));
        let start = tree(base.path());
        for stop in 0..300 {
            let target = tempfile::tempdir().unwrap();
            for (name, bytes) in &start {
                fs::create_dir_all(target.path().join(name).parent().unwrap()).unwrap();
                fs::write(target.path().join(name), bytes).unwrap();
            }
            let mut backup = Backup::at(target.path(), &home.id);
            backup.steps = STOPPING;
            LEFT.with(|l| l.set(stop));
            let done = home.make(&backup, 200);
            LEFT.with(|l| l.set(u32::MAX));
            for found in Backup::find(target.path()).unwrap() {
                let fresh = tempfile::tempdir().unwrap();
                let vault = Vault::acquire(fresh.path()).unwrap();
                let restored = vault.restore(std::slice::from_ref(&found), &home.words, &Nothing, &|_, _| true);
                // Nothing keeps the key in this store, so only the save can fail.
                assert_eq!(restored.err(), Some(crate::vault::VaultError::Store(StoreError::Unavailable)), "stop {stop}");
                let restored = vault.restore(&[found], &home.words, &One::default(), &|_, _| true).unwrap();
                // A computer with no records leaps the numbers: one row more than the file it came from.
                let (_, held) = lengths.iter().find(|l| l.0 + 1 == restored.opened.records.len()).expect("a length it had");
                assert_eq!(restored.missing, 0, "stop {stop}");
                assert!(held.iter().all(|sha| restored.opened.docs.get(sha).is_ok()), "stop {stop}");
            }
            docs::as_after_a_restart(target.path());
            // And days later.
            for (name, _) in tree(target.path()).iter().filter(|f| f.0.ends_with(".new")) {
                let then = std::time::SystemTime::now() - Duration::from_secs(48 * 3_600);
                fs::File::options().write(true).open(target.path().join(name)).unwrap().set_modified(then).unwrap();
            }
            home.make(&Backup::at(target.path(), &home.id), 300).unwrap_or_else(|e| panic!("stop {stop}: {e:?}"));
            let unfinished = tree(target.path()).into_iter().any(|(n, _)| n.ends_with(".new"));
            assert!(!unfinished, "stop {stop}");
            if done.is_ok() {
                reached = true;
                break;
            }
        }
        assert!(reached);
    }

    fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
        fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() { walk(root, &path, out); } else {
                    out.push((path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), fs::read(&path).unwrap()));
                }
            }
        }
        let mut out = Vec::new();
        walk(dir, dir, &mut out);
        out.sort();
        out
    }
    use std::fs;

    #[test]
    fn b6_a_full_disk_is_named_and_the_records_stay() {
        let home = home(None);
        home.add(b"an invented picture", "1.jpg", "image/jpeg");
        let before = fs::read(home.records()).unwrap();
        let target = tempfile::tempdir().unwrap();
        let mut backup = Backup::at(target.path(), &home.id);
        backup.steps.files.copy = |_, to| {
            fs::write(to, b"part").map_err(Cut::To)?;
            Err(Cut::To(io::ErrorKind::StorageFull.into()))
        };
        assert_eq!(home.make(&backup, 100), Err(BackupError::Full));
        assert!(tree(target.path()).is_empty());
        backup.steps = REAL;
        backup.steps.snapshot = |_, _| Err(io::ErrorKind::StorageFull.into());
        assert_eq!(home.make(&backup, 100), Err(BackupError::Full));
        backup.steps.snapshot = |_, to| fs::write(to, b"not the records");
        assert_eq!(home.make(&backup, 100), Err(BackupError::Records));
        assert!(Backup::find(target.path()).unwrap().is_empty());
        assert_eq!(fs::read(home.records()).unwrap(), before);
    }

    #[test]
    fn b6_a_place_that_goes_during_a_write_is_named() {
        let home = home(None);
        home.add(b"an invented picture", "1.jpg", "image/jpeg");
        let parent = tempfile::tempdir().unwrap();
        let target = parent.path().join("drive");
        fs::create_dir(&target).unwrap();
        let mut backup = Backup::at(&target, &home.id);
        backup.steps.files.copy = |_, to| {
            let drive = to.ancestors().find(|a| a.ends_with("drive")).unwrap();
            fs::remove_dir_all(drive).unwrap();
            Err(Cut::To(io::Error::other("unplugged")))
        };
        assert_eq!(home.make(&backup, 100), Err(BackupError::PlaceMissing));
        let full = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
        assert_eq!(copy_error(full).kind(), io::ErrorKind::StorageFull);
        assert_eq!(copy_error(rusqlite::Error::InvalidQuery).kind(), io::ErrorKind::Other);
    }

    #[test]
    fn a_file_that_reads_back_wrong_is_not_counted() {
        let home = home(None);
        home.add(b"an invented picture", "1.jpg", "image/jpeg");
        let target = tempfile::tempdir().unwrap();
        let mut backup = Backup::at(target.path(), &home.id);
        backup.steps.files.read = |p, n| {
            let mut bytes = (FILES.read)(p, n)?;
            if p.to_string_lossy().contains("HARVEST backup") { bytes.push(0); bytes.remove(0); }
            Ok(bytes)
        };
        assert_eq!(home.make(&backup, 100), Err(BackupError::Io));
        assert!(Backup::find(target.path()).unwrap().is_empty());
        assert!(tree(target.path()).iter().all(|(n, _)| !n.ends_with(".sealed")), "removed");
    }

    /// A good file of the backup that differs in size is written again: a full disk must not cost it.
    #[test]
    fn a_full_disk_never_costs_a_good_document_in_the_backup() {
        let home = home(None);
        home.add(b"the first invented picture", "1.jpg", "image/jpeg");
        let target = tempfile::tempdir().unwrap();
        home.make(&Backup::at(target.path(), &home.id), 100).unwrap();
        let name = home.docs.name(&home.live.documents()[0]);
        let there = document_path(&Backup::at(target.path(), &home.id).folder, &name);
        // The same document, sealed under another name: good, and of another length.
        let sha = home.live.documents()[0];
        let here = home.dir.path().join("documents").join(format!("{}.sealed", hex32(&name)));
        fs::remove_file(&here).unwrap();
        home.docs.put(&sha, b"the first invented picture".to_vec(), "a much longer name.jpg", 1).unwrap();
        let good = fs::read(&there).unwrap();
        let mut backup = Backup::at(target.path(), &home.id);
        backup.steps.files.copy = |_, _| Err(Cut::To(io::ErrorKind::StorageFull.into()));
        assert_eq!(home.make(&backup, 200).err(), Some(BackupError::Full));
        assert!(fs::read(&there).is_ok_and(|now| now == good));
    }

    /// The good copy cannot be written here: the unreadable file keeps its name.
    #[test]
    fn a_document_that_cannot_be_replaced_stays_unread_under_its_name() {
        let home = home(None);
        home.add(b"the first invented picture", "1.jpg", "image/jpeg");
        let target = tempfile::tempdir().unwrap();
        home.make(&Backup::at(target.path(), &home.id), 100).unwrap();
        let sha = home.live.documents()[0];
        let folder = home.dir.path().join("documents");
        let here = folder.join(format!("{}.sealed", hex32(&home.docs.name(&sha))));
        shut(&here, true);
        let mut backup = Backup::at(target.path(), &home.id);
        backup.steps.files.wait = |_| {};
        // No room for a document; the records can still be copied here to be checked.
        backup.steps.files.copy = |a, b| if a.extension().is_some_and(|e| e == "sealed") { Err(Cut::To(io::ErrorKind::StorageFull.into())) } else { (FILES.copy)(a, b) };
        assert_eq!(backup.fetch(&home.docs, &sha), Err(BackupError::Unread));
        let checked = backup.check(&home.records(), &home.docs, &home.live, &|| true);
        assert_eq!(checked.map(|c| (c.mended, c.unread)).ok(), Some((0, 1)));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        assert!(here.exists());
    }

    fn busy() -> io::Error { io::Error::from_raw_os_error(33) }

    #[test]
    fn a_read_that_fails_for_a_moment_is_tried_again() {
        thread_local! { static FAILS: Cell<u32> = const { Cell::new(0) }; }
        let home = home(None);
        home.add(b"an invented picture", "1.jpg", "image/jpeg");
        let target = tempfile::tempdir().unwrap();
        let mut backup = Backup::at(target.path(), &home.id);
        backup.steps.files.wait = |_| {};
        backup.steps.files.read = |p, n| {
            let fail = p.extension().is_some_and(|e| e == "sealed") && FAILS.with(|f| { f.set(f.get() + 1); f.get() % 3 != 0 });
            if fail { Err(busy()) } else { (FILES.read)(p, n) }
        };
        let good = home.make(&backup, 100).unwrap();
        assert_eq!((good.copied, good.missing, good.unread), (1, 0, 0));
        assert!(FAILS.with(Cell::get) >= 3);
    }

    #[test]
    fn a_file_that_cannot_be_read_now_is_not_missing_nor_damaged() {
        let home = home(None);
        home.add(b"an invented picture", "1.jpg", "image/jpeg");
        let sha = home.live.documents()[0];
        let target = tempfile::tempdir().unwrap();
        let mut backup = Backup::at(target.path(), &home.id);
        backup.steps.files.wait = |_| {};
        backup.steps.files.read = |p, n| if p.extension().is_some_and(|e| e == "sealed") { Err(busy()) } else { (FILES.read)(p, n) };
        let good = home.make(&backup, 100).unwrap();
        assert_eq!((good.copied, good.missing, good.unread), (0, 0, 1));
        // Once it is there, a fetch and a check say so too, and leave it.
        let good = home.make(&Backup::at(target.path(), &home.id), 101).unwrap();
        assert_eq!((good.copied, good.unread), (1, 0));
        let held = tree(target.path());
        let checked = backup.check(&home.records(), &home.docs, &home.live, &|| true).unwrap();
        assert_eq!((checked.mended, checked.missing, checked.unread), (0, 0, 1));
        let here = home.dir.path().join("documents");
        let file = fs::read_dir(&here).unwrap().next().unwrap().unwrap().path();
        fs::write(&file, b"spoiled").unwrap();
        assert_eq!(backup.fetch(&home.docs, &sha), Err(BackupError::Unread));
        assert_eq!(fs::read(&file).unwrap(), b"spoiled");
        assert_eq!(tree(target.path()), held);
    }

    #[test]
    fn a_name_says_its_time_in_one_way_only() {
        for time in [0, 951_782_400, 1_735_689_599, 1_767_607_200, 4_107_542_399, LAST_SECOND] {
            assert_eq!(records_time(&records_name(time, 7, "0123abcd")), Some(time));
        }
        assert_eq!(records_name(1_766_412_153, 1_234, "9f3a21c7"), "records 2025-12-22 140233 00001234 9f3a21c7.harvest");
        assert_eq!(records_name(951_782_400, 100_000_000, "9f3a21c7"), "records 2000-02-29 000000 100000000 9f3a21c7.harvest");
        for name in [
            "records 2025-02-29 000000 00000001 9f3a21c7.harvest", "records 2025-12-22 240000 00000001 9f3a21c7.harvest",
            "records 2025-12-22 140233 1 9f3a21c7.harvest", "records 2025-12-22 140233 00000001 9F3A21C7.harvest",
            "records 2025-12-22 140233 00000001.harvest", "records é-12-22 140233 00000001 9f3a21c7.harvest", "records .harvest",
        ] {
            assert_eq!(records_time(name), None, "{name}");
        }
    }

    /// What made `fixtures/backup-1`. With `HARVEST_WRITE_FIXTURE` set it writes there, once: no
    /// later version may change it. Else it writes beside nothing that is kept.
    #[test]
    fn the_committed_backup_can_be_made() {
        use crate::read::{prove, Date, Draft, Kind, Label, Line, Proof, Rules};
        use crate::rows::{Region, Traced};
        let scratch = tempfile::tempdir().unwrap();
        let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/backup-1");
        let out = std::env::var_os("HARVEST_WRITE_FIXTURE").map_or_else(|| scratch.path().join("backup"), |_| committed);
        assert!(!out.exists(), "a new form gets backup-2 beside it");
        fs::create_dir_all(&out).unwrap();
        let home = home(Some(Pending::known()));
        fn traced<T>(value: T, text: &str) -> Traced<T> {
            Traced { value, text: text.to_owned(), region: Region { page: 1, left: 100, top: 100, right: 900, bottom: 900 } }
        }
        let day = |day| Date { year: 2025, month: 6, day };
        let amount = || traced(crate::money::Money::from_cents(1_250), "12.50");
        let draft = Draft {
            lines: vec![Line { kind: Kind::Purchase, made: None, posted: Some(traced(day(2), "06/02")), description: vec![], amount: amount(), reference: None, merchant_code: None, card: None, fee: None, through: None }],
            totals: vec![(Kind::Purchase, amount())],
            previous: Some(traced(crate::money::Money::ZERO, "0.00")),
            new: Some(amount()),
            closing: Some(traced(day(20), "06/20")),
            account: Some(traced("1111".to_owned(), "1111")),
            ..Draft::default()
        };
        let reading = prove("invented", &Rules { proof: Proof::Balanced, required: &[Label::Closing], signed_totals: true }, draft).unwrap();
        let statement = b"%PDF-1.4 invented statement".to_vec();
        let sha256: [u8; 32] = Sha256::digest(&statement).into();
        home.docs.put(&sha256, statement, "card 2025-06.pdf", 1_767_607_200).unwrap();
        {
            let mut model = home.live.0.borrow_mut();
            let file = Doc { sha256, name: "card 2025-06.pdf", bytes: 27, media_type: "application/pdf", pages: Some(1) };
            let intake = model::Intake { file, reading: &reading, account: model::Account::ByRule, pairs: &[], accepted: None, click: None };
            let built = model::statement_change(&model, &intake, &mut Context { now: model::lit::Time(1_767_607_200), mint: &mut Random }).unwrap().unwrap();
            model.commit(built).unwrap();
        }
        home.add(b"\xff\xd8\xff an invented picture", "receipt.jpg", "image/jpeg");
        home.add(b"%PDF-1.4 invented form", "form.pdf", "application/pdf");
        home.make(&Backup::at(&out, &home.id), 1_767_607_200).unwrap();
        let hex = |bytes: &[u8]| Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
        let export = home.live.0.borrow().records().export().unwrap();
        let mut documents: Vec<String> = home.live.documents().iter().map(|sha| format!("document {}", hex(&home.docs.get(sha).unwrap().bytes))).collect();
        documents.sort();
        fs::write(out.join("expected.txt"), format!("graph {}\n{}\n", hex(export.as_bytes()), documents.join("\n"))).unwrap();
    }
}
