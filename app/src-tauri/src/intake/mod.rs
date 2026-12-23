//! From a file seen to a document stored and read (`docs/specs/W1-intake.md`, part B). No name,
//! path or content goes into a log or an error.
// Wired into the app by the last step of part B; until then only the tests call it.
#![cfg_attr(not(test), allow(dead_code))]
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod tests;
mod places;
mod read;
mod settings;
mod take;

use harvest_core::{docs::Docs, model::{self, BuildError, Built, Context, Model, Rule, WriteError}};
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
}

pub type Job = Box<dyn FnOnce(&mut Model) + Send>;
/// Who holds the open records: the worker. `false`: it is gone.
pub trait Books: Send + Sync {
    fn run(&self, job: Job) -> bool;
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
    /// Why nothing more can be written: `disk_full` passes, `io` does not.
    pub trouble: Mutex<Option<Code>>,
    /// The read in hand.
    pub reading: Mutex<Option<read::InHand>>,
    /// `Model::commit`; tests make it fail.
    pub commit: Commit,
}
impl Shared {
    pub fn new(docs: Arc<Docs>, desk: Desk, clock: Box<dyn Fn() -> i64 + Send + Sync>) -> Shared {
        let seen = Mutex::new(settings::load_seen(&docs));
        Shared { docs, desk, clock, seen, missing: Mutex::default(), changed: AtomicBool::new(false), trouble: Mutex::default(), reading: Mutex::default(), commit: Model::commit }
    }
    pub fn now(&self) -> i64 { (self.clock)() }
    pub fn trouble(&self) -> Option<Code> { *locked(&self.trouble) }
    pub fn set_trouble(&self, code: Option<Code>) {
        let mut trouble = locked(&self.trouble);
        // What needs a restart is not forgotten.
        if *trouble != Some(Code::Io) { *trouble = code; }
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

/// Builds one change and commits it; `false`: there was nothing new. A change that went stale is
/// built again, once.
pub fn write(
    m: &mut Model,
    now: i64,
    commit: Commit,
    build: impl Fn(&Model, &mut Context) -> Result<Option<Built>, BuildError>,
) -> Result<bool, Failure> {
    let mut again = true;
    loop {
        let mut mint = model::Random;
        let mut cx = Context { now: model::lit::Time(now), mint: &mut mint };
        let Some(built) = build(m, &mut cx).map_err(Failure::Asked)? else { return Ok(false) };
        match commit(m, built) {
            Ok(_) => return Ok(true),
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
