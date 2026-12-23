//! The backup folder `HARVEST backup <sheet number>`: the sealed documents, and complete copies of
//! the records named by time, journal length and head. Nothing in it is ever opened with SQLite;
//! a records file is first copied into the records folder. Times come from the caller.
use crate::docs::{self, hex32, Docs, Files, FILES};
use crate::graph::Records;
use crate::journal::{Journal, SlotRow};
use crate::model::{self, check::Finding, Model};
use crate::slot::StoreId;
use crate::vault::{self, retry, WAITS};
use rusqlite::{backup::StepResult, ffi::ErrorCode, Connection, OpenFlags};
use std::{collections::{BTreeSet, HashSet}, io, path::{Path, PathBuf}, time::Duration};

const COPY: &str = "backup.new";
/// The copy that a check or a restore opens.
pub(crate) const RESTORE: &str = "restore.new";
const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];
/// More than any records file can be.
pub(crate) const RECORDS_LIMIT: u64 = 8 << 30;
/// How many records files are kept, newest first, and for how many months the newest of each.
const KEEP: usize = 10;
const KEEP_MONTHS: usize = 12;
/// Documents opened by each run.
const ROLLING: usize = 20;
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
    /// Where the rolling check goes on.
    pub next: String,
}

/// What "Check backup" found.
#[derive(Debug)]
pub struct Checked {
    /// Documents copied again, to the backup or from it.
    pub mended: u32,
    pub missing: u32,
    pub findings: Vec<Finding>,
}

/// A records file in a backup folder, known by its name alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The sheet number in the folder's name.
    pub sheet: String,
    /// Seconds since 1970, UTC, from the file's name.
    pub made: i64,
    pub(crate) path: PathBuf,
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
/// The bytes of a sealed file, if key, name and hash all fit.
pub(crate) fn proved(files: &Files, docs: &Docs, path: &Path, name: &[u8; 32]) -> Option<Vec<u8>> {
    let bytes = (files.read)(path, docs::SEALED_LIMIT).ok()?;
    docs.unsealed(name, bytes.clone()).map(|_| bytes)
}
fn size(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file).map(|m| m.len())
}

/// The documents of one run: what was copied, and what is nowhere.
#[derive(Default)]
struct Tally {
    copied: u32,
    missing: HashSet<[u8; 32]>,
}

impl Backup {
    pub fn at(place: &Path, id: &StoreId) -> Backup {
        Backup { place: place.to_path_buf(), folder: place.join(format!("HARVEST backup {}", id.sheet())), id: *id, steps: REAL }
    }

    /// The records files in the chosen place or backup folder, newest first. Reads names only.
    pub fn find(chosen: &Path) -> Result<Vec<Found>, BackupError> {
        let failed = |_| if chosen.is_dir() { BackupError::Io } else { BackupError::PlaceMissing };
        if !chosen.is_dir() { return Err(BackupError::PlaceMissing); }
        let entries = names(&FILES, chosen).map_err(failed)?;
        let of = |folder: &Path, sheet: &str, names: &[String]| -> Vec<Found> {
            names.iter().filter_map(|n| records_time(n).map(|made| Found { sheet: sheet.to_owned(), made, path: folder.join(n) })).collect()
        };
        let own = chosen.file_name().and_then(|n| n.to_str()).and_then(sheet_of).unwrap_or_default();
        let mut found = of(chosen, own, &entries);
        for name in &entries {
            let folder = chosen.join(name);
            if let Some(sheet) = sheet_of(name).filter(|_| folder.is_dir()) {
                found.extend(of(&folder, sheet, &names(&FILES, &folder).map_err(failed)?));
            }
        }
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
    /// Writes a file of the backup: `.new`, flush, rename, read back, compare.
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), BackupError> {
        let files = &self.steps.files;
        docs::place(files, path, &[bytes]).map_err(|e| self.failed(&e))?;
        let back = (files.read)(path, bytes.len() as u64).map_err(|e| self.failed(&e))?;
        if back != bytes {
            // What was just written is wrong, and must not be counted as there.
            let _ = (files.remove)(path);
            return Err(BackupError::Io);
        }
        Ok(())
    }
    fn write_document(&self, path: &Path, bytes: &[u8]) -> Result<(), BackupError> {
        self.folder_made(&self.folder)?;
        self.folder_made(&self.folder.join(docs::FOLDER))?;
        path.parent().map_or(Ok(()), |dir| self.folder_made(dir))?;
        self.write(path, bytes)
    }
    /// Writes a document back into the store.
    fn fetch_into(&self, docs: &Docs, name: &[u8; 32], bytes: &[u8]) -> Result<(), BackupError> {
        let files = &self.steps.files;
        let folder = docs.dir().join(docs::FOLDER);
        (files.mkdir)(&folder).map_err(|e| self.failed(&e))?;
        docs::place(files, &folder.join(format!("{}.sealed", hex32(name))), &[bytes]).map_err(|e| self.failed(&e))
    }

    /// Step 4 for one document.
    fn document(&self, docs: &Docs, name: [u8; 32], tally: &mut Tally) -> Result<(), BackupError> {
        let files = &self.steps.files;
        let here = docs.dir().join(docs::FOLDER).join(format!("{}.sealed", hex32(&name)));
        let there = document_path(&self.folder, &name);
        let (local, away) = (size(&here), size(&there));
        if local.is_some() && local == away { return Ok(()); }
        if let Some(bytes) = local.and_then(|_| proved(files, docs, &here, &name)) {
            self.write_document(&there, &bytes)?;
            tally.copied += 1;
        } else if let Some(bytes) = away.and_then(|_| proved(files, docs, &there, &name)) {
            // Only a file that is gone is put back unasked.
            if local.is_none() { self.fetch_into(docs, &name, &bytes)?; }
        } else {
            tally.missing.insert(name);
        }
        Ok(())
    }

    /// The sealed files of the backup, by name.
    fn held(&self) -> Result<BTreeSet<[u8; 32]>, BackupError> {
        let mut out = BTreeSet::new();
        let documents = self.folder.join(docs::FOLDER);
        for part in names(&self.steps.files, &documents).map_err(|e| self.failed(&e))? {
            let folder = documents.join(&part);
            if part.len() != 2 || !folder.is_dir() { continue; }
            let files = names(&self.steps.files, &folder).map_err(|e| self.failed(&e))?;
            out.extend(files.iter().filter(|f| f.starts_with(&part)).filter_map(|f| docs::named(f, ".sealed")));
        }
        Ok(out)
    }

    /// Unfinished files of an earlier run. Only our two forms.
    fn remove_unfinished(&self) -> Result<(), BackupError> {
        let files = &self.steps.files;
        let documents = self.folder.join(docs::FOLDER);
        for name in names(files, &self.folder).map_err(|e| self.failed(&e))? {
            if name.strip_suffix(".new").is_some_and(|stem| records_time(&format!("{stem}.harvest")).is_some()) {
                let _ = (files.remove)(&self.folder.join(name));
            }
        }
        for part in names(files, &documents).map_err(|e| self.failed(&e))? {
            let folder = documents.join(part);
            if !folder.is_dir() { continue; }
            for name in names(files, &folder).map_err(|e| self.failed(&e))? {
                if docs::named(&name, ".new").is_some() { let _ = (files.remove)(&folder.join(name)); }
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
            if proved(files, docs, &there, name).is_none() {
                let here = docs.dir().join(docs::FOLDER).join(format!("{}.sealed", hex32(name)));
                if let Some(bytes) = proved(files, docs, &here, name) {
                    self.write_document(&there, &bytes)?;
                    tally.copied += 1;
                } else if listed.contains(name) {
                    tally.missing.insert(*name);
                }
            }
            next = hex32(name);
        }
        Ok(next)
    }

    /// The first key row in a records file of this backup that is proven under the data key,
    /// newest first. The files are copied here and opened here.
    fn good_slot(&self, docs: &Docs) -> Option<SlotRow> {
        let copy = docs.dir().join(COPY);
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
        let bytes = (files.read)(from, RECORDS_LIMIT).map_err(|e| self.failed(&e))?;
        (files.write)(to, &[&bytes]).map_err(|e| self.failed(&e))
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
        let copy = docs.dir().join(COPY);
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
        self.remove_unfinished()?;
        let mut tally = Tally::default();
        let mut order: Vec<&[u8; 32]> = listed.iter().collect();
        order.sort_unstable();
        for name in &order {
            self.step(go_on)?;
            self.document(docs, **name, &mut tally)?;
        }
        self.step(go_on)?;
        for name in &order {
            if !tally.missing.contains(*name) && size(&document_path(&self.folder, name)).is_none() {
                return Err(self.failed(&io::ErrorKind::NotFound.into()));
            }
        }
        // 5.
        let next = self.rolling(docs, from, &listed, &mut tally, go_on)?;
        self.step(go_on)?;
        // 6. The records last. Names go on from the newest even when the clock is behind it.
        let newest = Backup::find(&self.folder)?.first().map(|f| f.made);
        let at = newest.map_or(now, |n| now.max(n + 1)).clamp(0, LAST_SECOND);
        let bytes = (files.read)(copy, RECORDS_LIMIT).map_err(|e| self.failed(&e))?;
        let short: String = head[..4].iter().map(|b| format!("{b:02x}")).collect();
        let name = records_name(at, length, &short);
        self.write(&self.folder.join(&name), &bytes)?;
        self.thin(&name)?;
        Ok(Good { at, length, head, copied: tally.copied, missing: u32::try_from(tally.missing.len()).unwrap_or(u32::MAX), next })
    }

    /// Keeps the newest ten records files and the newest of each of the last twelve months.
    fn thin(&self, just_written: &str) -> Result<(), BackupError> {
        let found = Backup::find(&self.folder)?;
        let mut months: Vec<(i64, i64)> = Vec::new();
        for (i, file) in found.iter().enumerate() {
            let (year, month, _) = civil(file.made.div_euclid(86_400));
            let newest_of_month = !months.contains(&(year, month)) && months.len() < KEEP_MONTHS;
            if newest_of_month { months.push((year, month)); }
            // Only files of this folder itself: a copy of a backup folder inside it is not ours.
            let ours = file.path.parent() == Some(self.folder.as_path());
            if i < KEEP || newest_of_month || !ours || file.path.file_name().is_some_and(|n| n == just_written) { continue; }
            let _ = (self.steps.files.remove)(&file.path);
        }
        Ok(())
    }

    /// Opens every sealed file and mends bad ones, then loads the newest records file here and
    /// runs the whole check on it.
    pub fn check(&self, records: &Path, docs: &Docs, live: &dyn Live, go_on: &dyn Fn() -> bool) -> Result<Checked, BackupError> {
        let copy = records.with_file_name(RESTORE);
        let done = self.checked(&copy, docs, live, go_on);
        let _ = clear(&self.steps.files, &copy);
        done
    }

    fn checked(&self, copy: &Path, docs: &Docs, live: &dyn Live, go_on: &dyn Fn() -> bool) -> Result<Checked, BackupError> {
        let files = &self.steps.files;
        self.step(go_on)?;
        let newest = Backup::find(&self.folder)?.into_iter().next().ok_or(BackupError::Records)?;
        self.copy_here(&newest.path, copy)?;
        let rows = vault::look_at(copy).map_err(|_| BackupError::Records)?;
        if rows.id != self.id || !rows.store_proof_holds(docs.key()) { return Err(BackupError::Records); }
        if !rows.slot_proof_holds(docs.key()) { return Err(BackupError::NoSheet); }
        let journal = Journal::read_only(copy, docs.key()).map_err(|_| BackupError::Records)?;
        let loaded = Model::open(Records::load(journal).map_err(|_| BackupError::Records)?).map_err(|_| BackupError::Records)?;
        let findings = model::check::all(&loaded).map_err(|_| BackupError::Records)?;
        let shas = live.documents().into_iter().chain(model::hashes(loaded.records()));
        let listed: HashSet<[u8; 32]> = shas.map(|sha| docs.name(&sha)).collect();
        drop(loaded);
        let mut all = self.held()?;
        all.extend(&listed);
        let mut tally = Tally::default();
        for name in &all {
            self.step(go_on)?;
            let here = docs.dir().join(docs::FOLDER).join(format!("{}.sealed", hex32(name)));
            let there = document_path(&self.folder, name);
            match (proved(files, docs, &here, name), proved(files, docs, &there, name)) {
                (Some(_), Some(_)) => {}
                (Some(bytes), None) => {
                    self.write_document(&there, &bytes)?;
                    tally.copied += 1;
                }
                (None, Some(bytes)) => {
                    self.fetch_into(docs, name, &bytes)?;
                    tally.copied += 1;
                }
                (None, None) => {
                    if listed.contains(name) { tally.missing.insert(*name); }
                }
            }
        }
        Ok(Checked { mended: tally.copied, missing: u32::try_from(tally.missing.len()).unwrap_or(u32::MAX), findings })
    }

    /// Whether the backup has this document, opening it now.
    pub fn holds(&self, docs: &Docs, sha256: &[u8; 32]) -> bool {
        let name = docs.name(sha256);
        proved(&self.steps.files, docs, &document_path(&self.folder, &name), &name).is_some()
    }

    /// Puts a lost or damaged document back from the backup. `false`: the backup has no good one.
    pub fn fetch(&self, docs: &Docs, sha256: &[u8; 32]) -> Result<bool, BackupError> {
        if docs.get(sha256).is_ok() { return Ok(true); }
        let name = docs.name(sha256);
        match proved(&self.steps.files, docs, &document_path(&self.folder, &name), &name) {
            Some(bytes) => self.fetch_into(docs, &name, &bytes).map(|()| true),
            None => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    //! B3: each step of `make` is made to fail, as if the program had stopped there.
    use super::*;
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
            write: |p, parts| step(|| {
                // Half a file, as a pulled plug leaves it.
                (FILES.write)(p, parts)
            }),
            flush: |p| step(|| (FILES.flush)(p)),
            rename: |a, b| step(|| (FILES.rename)(a, b)),
            remove: |p| step(|| (FILES.remove)(p)),
            flush_dir: |p| step(|| (FILES.flush_dir)(p)),
            wait: |_| {},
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
                let (_, held) = lengths.iter().find(|l| l.0 == restored.opened.records.len()).expect("a length it had");
                assert_eq!(restored.missing, 0, "stop {stop}");
                assert!(held.iter().all(|sha| restored.opened.docs.get(sha).is_ok()), "stop {stop}");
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
        backup.steps.files.write = |p, _| {
            fs::write(p, b"part")?;
            Err(io::ErrorKind::StorageFull.into())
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
        backup.steps.files.write = |p, _| {
            let drive = p.ancestors().find(|a| a.ends_with("drive")).unwrap();
            fs::remove_dir_all(drive).unwrap();
            Err(io::Error::other("unplugged"))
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
            lines: vec![Line { kind: Kind::Purchase, made: None, posted: Some(traced(day(2), "06/02")), description: vec![], amount: amount(), reference: None, merchant_code: None, card: None }],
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
            let intake = model::Intake { file, reading: &reading, account: model::Account::ByRule, pairs: &[] };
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
