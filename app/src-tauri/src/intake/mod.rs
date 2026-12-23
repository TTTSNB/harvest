//! From a file seen to a document stored and read (`docs/specs/W1-intake.md`, part B). No name,
//! path or content goes into a log or an error.
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod engine_tests;
#[cfg(test)]
mod contract_tests;
#[cfg(test)]
#[path = "../../../../crates/core/tests/common/mod.rs"]
mod common;
mod backups;
mod emptying;
pub mod engine;
pub mod listing;
mod places;
pub mod questions;
pub mod read;
mod settings;
mod take;

use harvest_core::{docs::Docs, model::{self, ids::ClickId, BuildError, Built, Context, Model, Rule, WriteError}};
use serde::{Deserialize, Serialize};
use settings::Seen;
use std::{collections::HashSet, sync::{atomic::AtomicBool, mpsc, Arc, Mutex, MutexGuard, PoisonError}};

/// What the page shows for a file or a folder. It holds the wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    Empty, TooBig, Program, Archive, Shortcut, GoogleLink,
    InUse, DiskFull, FolderMissing, TooManyFiles, PlaceOverlap, PlaceUnusable, SettingsLost,
    ReaderStuck, Io,
    BadName,
    /// Places.
    Watching, Paused, DriveWaiting, DriveSlow,
    /// A stored file's row.
    Filed, ToRead, Later, Export, NotReadable, DoesNotAddUp, Rule, Locked, DamagedFile, ReaderStopped, DocumentMissing,
    WhichAccount, MayRepeat, ReportDisagrees, Replaces, Overlaps, Out,
    /// The backup.
    BackupNone, BackupGood, BackupRunning, BackupLate, BackupPlaceMissing, BackupFull, BackupNoSheet, BackupFailed,
    RecordsFault, DocumentsMissing,
    /// An answer that was not taken.
    WrongState,
    /// Stored, but the Recycle Bin would not take the inbox copy.
    BinRefused,
    /// What "add files" and "choose a folder" did.
    Started, NothingChosen,
}

pub type Job = Box<dyn FnOnce(&mut Model) + Send>;
/// Who holds the open records: the worker. `false`: it is gone.
pub trait Books: Send + Sync {
    /// Runs an intake job; `false`: it was not taken.
    fn run(&self, job: Job) -> bool;
    /// Runs a job for something he asked: never held back.
    fn run_now(&self, job: Job) -> bool { self.run(job) }
    /// Whether intake may write yet: not while an update is unproved.
    fn ready(&self) -> bool { true }
    /// The records can no longer be written: the problem screen.
    fn broken(&self) {}
}

/// The way to the worker for all intake threads together. They have at most one job waiting
/// there, so a click waits for one commit at most.
pub struct Desk {
    books: Box<dyn Books>,
    one: Mutex<()>,
}
impl Desk {
    pub fn new(books: Box<dyn Books>) -> Desk { Desk { books, one: Mutex::new(()) } }
    /// Runs `job` on the records and waits. `None`: the worker is gone.
    pub fn ask<T: Send + 'static>(&self, job: impl FnOnce(&mut Model) -> T + Send + 'static) -> Option<T> {
        let _one = locked(&self.one);
        let (answer, answered) = mpsc::channel();
        if !self.books.run(Box::new(move |m| { let _ = answer.send(job(m)); })) { return None; }
        answered.recv().ok()
    }
    /// The same for something he asked: it does not wait behind intake's own turn.
    pub fn his<T: Send + 'static>(&self, job: impl FnOnce(&mut Model) -> T + Send + 'static) -> Option<T> {
        let (answer, answered) = mpsc::channel();
        if !self.books.run_now(Box::new(move |m| { let _ = answer.send(job(m)); })) { return None; }
        answered.recv().ok()
    }
    pub fn ready(&self) -> bool { self.books.ready() }
    pub fn broken(&self) { self.books.broken() }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the intake threads share.
pub struct Shared {
    pub docs: Arc<Docs>,
    pub desk: Desk,
    /// Seconds since 1970. From outside in tests.
    pub clock: Box<dyn Fn() -> i64 + Send + Sync>,
    pub seen: Mutex<Seen>,
    /// Documents the records name whose sealed file is missing or damaged.
    pub missing: Mutex<HashSet<[u8; 32]>>,
    /// Something was filed, answered, undone or removed: questions are worth another try.
    pub changed: AtomicBool,
    /// Why nothing more can be written, and since when: `disk_full` passes, `io` does not.
    pub trouble: Mutex<Option<(Code, i64)>>,
    /// The name of the file in hand.
    pub in_hand: Mutex<Option<String>>,
    /// The read in hand.
    pub reading: Mutex<Option<read::InHand>>,
    /// `Model::commit`; tests make it fail.
    pub commit: Commit,
}
impl Shared {
    pub fn new(docs: Arc<Docs>, desk: Desk, clock: Box<dyn Fn() -> i64 + Send + Sync>) -> Shared {
        let seen = Mutex::new(settings::load_seen(&docs));
        Shared { docs, desk, clock, seen, missing: Mutex::default(), changed: AtomicBool::new(false), trouble: Mutex::default(), in_hand: Mutex::default(), reading: Mutex::default(), commit: Model::commit }
    }
    pub fn now(&self) -> i64 { (self.clock)() }
    /// A full disk is tried again each minute.
    pub fn trouble(&self) -> Option<Code> {
        let mut trouble = locked(&self.trouble);
        if trouble.is_some_and(|(code, since)| code == Code::DiskFull && self.now() - since >= 60) {
            *trouble = None;
        }
        trouble.map(|t| t.0)
    }
    pub fn set_trouble(&self, code: Option<Code>) {
        let now = self.now();
        let mut trouble = locked(&self.trouble);
        // What needs a restart is not forgotten.
        if trouble.is_some_and(|t| t.0 == Code::Io) { return; }
        *trouble = code.map(|c| (c, now));
        if code == Some(Code::Io) { self.desk.broken(); }
    }
}

/// Why a change was not written.
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The builder wants an answer first, or cannot build it.
    Asked(BuildError),
    /// It does not pass a check.
    Rejected(&'static str),
    Full,
    /// The records can no longer be written or shown: intake stops.
    Broken,
}

pub type Commit = fn(&mut Model, Built) -> Result<i64, WriteError>;

/// Builds one change and commits it; `None`: there was nothing new. Else the click to undo, if the
/// change holds his answer. A change that went stale is
/// built again, once.
pub fn write(
    m: &mut Model,
    now: i64,
    commit: Commit,
    build: impl Fn(&Model, &mut Context) -> Result<Option<Built>, BuildError>,
) -> Result<Option<Option<ClickId>>, Failure> {
    let mut again = true;
    loop {
        let mut mint = model::Random;
        let mut cx = Context { now: model::lit::Time(now), mint: &mut mint };
        let Some(built) = build(m, &mut cx).map_err(Failure::Asked)? else { return Ok(None) };
        let click = built.click().cloned();
        match commit(m, built) {
            Ok(_) => return Ok(Some(click)),
            Err(WriteError::Stale) if again => again = false,
            Err(WriteError::Rejected(breaches)) => {
                return Err(Failure::Rejected(breaches.first().map_or("Unknown", |b| match b.rule {
                    Rule::Shape(name) => name,
                    Rule::NotThere => "NotThere",
                    Rule::AlreadyThere => "AlreadyThere",
                    Rule::NotCanonical => "NotCanonical",
                    Rule::UnknownTerm => "UnknownTerm",
                    Rule::OneFact => "OneFact",
                    Rule::Placement => "Placement",
                })));
            }
            Err(WriteError::Journal(e)) if e.is_full() => return Err(Failure::Full),
            Err(_) => return Err(Failure::Broken),
        }
    }
}
