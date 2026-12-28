//! From a file seen to a document stored and read (`docs/specs/W1-intake.md`, part B). No name,
//! path or content goes into a log or an error.
#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod engine_tests;
#[cfg(test)]
mod inbox_tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod exports_tests;
#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod filing_calls_tests;
#[cfg(test)]
mod detail_tests;
#[cfg(test)]
pub(crate) mod pack_tests;
#[cfg(test)]
mod pictures_tests;
#[cfg(test)]
mod kept_tests;
#[cfg(test)]
mod keeper_tests;
#[cfg(test)]
mod family_tests;
#[cfg(test)]
mod back_tests;
#[cfg(test)]
mod book_tests;
#[cfg(test)]
mod past_tests;
#[cfg(test)]
#[path = "../../../../crates/core/tests/common/mod.rs"]
pub(crate) mod common;
mod backups;
#[cfg(test)]
mod before_update_tests;
mod emptying;
pub mod engine;
mod keeper;
pub mod listing;
mod places;
mod filing_calls;
pub mod pack;
pub mod pictures;
pub mod questions;
pub mod read;
mod again;
#[cfg(test)]
pub use again::Earlier;
pub use again::Look as AgainLook;
pub(crate) mod settings;
pub use settings::{after_exchange, forget_earlier};
mod take;

use harvest_core::{
    docs::{DocError, Docs, Small},
    file::ledger, journal,
    model::{self, ids::{ClickId, DocumentId}, BuildError, Built, Context, Model, Rule, WriteError},
};
use crate::filing;
use serde::{Deserialize, Serialize};
use settings::Seen;
use std::{collections::{BTreeSet, HashSet}, panic::{catch_unwind, AssertUnwindSafe}, sync::{atomic::{AtomicBool, AtomicU32, Ordering}, mpsc, Arc, Mutex, MutexGuard, PoisonError}, time::Duration};

/// What the page shows for a file or a folder. It holds the wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    Empty, TooBig, Program, Archive, Shortcut, GoogleLink,
    /// A packet of HARVEST's own (`read::book::mark`): not taken, and said so.
    OwnPacket,
    InUse, DiskFull, FolderMissing, TooManyFiles, PlaceOverlap, PlaceUnusable, SettingsLost,
    /// A folder he picked for the inbox is copied to the internet: he is asked first.
    PlaceSynced,
    /// Windows has put Documents in OneDrive after the inbox was made there.
    InboxMoved,
    ReaderStuck, Io,
    BadName,
    /// Places.
    Watching, Paused, DriveWaiting, DriveSlow,
    /// Making his two folders in Google Drive (W5-first-start 6): a backup of another sheet is there, a file has the name of a
    /// folder, the system would not make one, or the drive gave no answer in time.
    DriveOtherBackup, DriveNameTaken, DriveNoFolder, DriveNoAnswer,
    /// A stored file's row.
    Filed, ToRead, Later, Export, NotReadable,
    /// A statement whose layout was known and that could not be read all through: nothing in it is counted.
    StatementNotRead,
    DoesNotAddUp, Rule, Locked, DamagedFile, ReaderStopped, DocumentMissing,
    WhichAccount, MayRepeat, ReportDisagrees, Replaces, Overlaps, Out,
    /// What a spreadsheet turned out to be (`damaged_file` and `resaved` serve it too).
    PastWorkbook, BlankWorkbook, OtherSpreadsheet, OldWorkbook, WorkbookTooLarge,
    /// A file with the mark of an export of HARVEST: kept, nothing counted or learned.
    OwnExport,
    /// The backup.
    BackupNone, BackupGood, BackupRunning, BackupLate, BackupPlaceMissing, BackupFull, BackupNoSheet, BackupFailed,
    RecordsFault, DocumentsMissing,
    /// An answer that was not taken.
    WrongState,
    /// Stored, but the Recycle Bin would not take the inbox copy.
    BinRefused,
    /// What "add files" and "choose a folder" did.
    Started, NothingChosen,
    /// Dropped or chosen and not there; in the folder and not to be read.
    NotFound, Unreadable,
    /// The list of files seen, or the settings: not to be read now, or lost.
    ListUnread, ListLost,
    /// A part of intake failed and is not to be trusted until a restart.
    PartStopped,
    /// Why a table was not read, in the words for a table.
    Resaved, CutShort, BadRow, UnknownWord, TableSum, NoRows, TableTooLarge,
    /// A list without a total waits for his word; two accounts that look like one.
    NotProven, SameAccount, NotJoined, SameDays, ReadsAnew, ReadNewer,
    /// What a question is about is still being read; the question is no longer the one shown.
    StillReading, QuestionChanged,
    /// The records are closed while HARVEST is updated.
    Updating,
}

/// A job on the open records: they read as a `Model` does, and only `ledger::Books` writes.
pub type Job = Box<dyn FnOnce(&mut ledger::Books) + Send>;
/// Who holds the open records: the worker. `false`: it is gone.
pub trait Books: Send + Sync {
    /// Runs an intake job; `false`: it was not taken.
    fn run(&self, job: Job) -> bool;
    /// Runs a job for something he asked: never held back.
    fn run_now(&self, job: Job) -> bool { self.run(job) }
    /// Whether intake may write yet: not while an update is unproved.
    fn ready(&self) -> bool { true }
    /// The records are closed for an update: a job not taken is refused, nothing is broken.
    fn shut(&self) -> bool { false }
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
    pub fn ask<T: Send + 'static>(&self, job: impl FnOnce(&mut ledger::Books) -> T + Send + 'static) -> Option<T> {
        let _one = locked(&self.one);
        let (answer, answered) = mpsc::channel();
        if !self.books.run(contained(job, answer)) { return None; }
        answered.recv().ok()
    }
    /// The same for something he asked: it does not wait behind intake's own turn.
    pub fn his<T: Send + 'static>(&self, job: impl FnOnce(&mut ledger::Books) -> T + Send + 'static) -> Option<T> {
        let (answer, answered) = mpsc::channel();
        if !self.books.run_now(contained(job, answer)) { return None; }
        answered.recv().ok()
    }
    pub fn ready(&self) -> bool { self.books.ready() }
    pub fn shut(&self) -> bool { self.books.shut() }
    pub fn broken(&self) { self.books.broken() }
}

/// A job that panics answers nothing, and the thread that holds the records goes on.
fn contained<T: Send + 'static>(job: impl FnOnce(&mut ledger::Books) -> T + Send + 'static, answer: mpsc::Sender<T>) -> Job {
    Box::new(move |m| {
        if let Ok(done) = catch_unwind(AssertUnwindSafe(|| job(m))) { let _ = answer.send(done); }
    })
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
    /// `seen` could not be read: nothing is written over it until it has been.
    pub seen_unread: AtomicBool,
    /// What `seen` held is gone; the file has been kept aside.
    pub seen_lost: AtomicBool,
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
    /// `ledger::Books::commit`; tests make it fail.
    pub commit: Commit,
    /// What moved without a click of his, for him to be told. Kept until the app closes.
    pub told: Mutex<Vec<filing::Told>>,
    /// Past workbooks still to be read, the one in hand too: "Reading your workbooks".
    pub books_left: AtomicU32,
    /// The years the page has asked about in this run (empty at a start): a year he has looked at
    /// is asked about before his workbooks move anything of it, also after he looks elsewhere.
    pub looked: Mutex<BTreeSet<i32>>,
    /// What the records and the labels came to when his workbooks were last asked, and how many years he had looked at.
    pub due: Mutex<Option<(u64, usize)>>,
    /// The records, the labels or the years looked at moved since: his workbooks are asked again once nothing is left to read.
    pub due_again: AtomicBool,
    /// The page's text on its way to the disk.
    pub page: keeper::PageBox,
}
impl Shared {
    pub fn new(docs: Arc<Docs>, desk: Desk, clock: Box<dyn Fn() -> i64 + Send + Sync>) -> Shared {
        let (seen, unread, lost) = match settings::load_seen(&docs) {
            Ok(seen) => (seen, false, false),
            Err(settings::Kept::Unreadable) => (Seen::default(), true, false),
            Err(settings::Kept::Damaged) => (Seen::default(), false, true),
        };
        let theirs = Arc::clone(&docs);
        let write = move |text: &str| theirs.keep(Small::Page, text.as_bytes()).is_ok();
        let page = keeper::PageBox::new(write, AGAIN);
        let (seen, seen_unread, seen_lost) = (Mutex::new(seen), AtomicBool::new(unread), AtomicBool::new(lost));
        Shared { docs, desk, clock, seen, seen_unread, seen_lost, missing: Mutex::default(), changed: AtomicBool::new(false), trouble: Mutex::default(), in_hand: Mutex::default(), reading: Mutex::default(), commit, told: Mutex::default(), books_left: AtomicU32::new(0), looked: Mutex::default(), due: Mutex::default(), due_again: AtomicBool::new(true), page }
    }
    pub fn now(&self) -> i64 { (self.clock)() }
    /// Notes what moved in the background, to be told after: what a paper changed of the years it
    /// is not of, with what takes it back, or what waits since two accounts are asked about.
    pub fn tell(&self, told: Option<filing::Told>) {
        if let Some(told) = told {
            let mut all = locked(&self.told);
            // One line for each paper, one for each two accounts, and one for each year a workbook moved.
            let of = |t: &filing::Told| (t.document.clone(), t.because.as_ref().map(|b| (b.account.clone(), b.other.clone())), t.moved.as_ref().map(|m| m.year));
            all.retain(|t| of(t) != of(&told));
            all.push(told);
        }
    }
    /// Keeps `seen`. It only saves reading, except for the dropped files, which is why a list
    /// that has not been read is never written over.
    pub fn save_seen(&self, seen: &Seen) {
        if !self.seen_unread.load(Ordering::SeqCst) { let _ = settings::save_seen(&self.docs, seen); }
    }
    /// Another try at a list that could not be read; what was noted meanwhile is added to it.
    pub fn reload_seen(&self) {
        if !self.seen_unread.load(Ordering::SeqCst) { return; }
        match settings::load_seen(&self.docs) {
            Ok(kept) => {
                let mut seen = locked(&self.seen);
                seen.merge(kept);
                self.seen_unread.store(false, Ordering::SeqCst);
                self.save_seen(&seen);
            }
            Err(settings::Kept::Damaged) => {
                self.seen_lost.store(true, Ordering::SeqCst);
                self.seen_unread.store(false, Ordering::SeqCst);
            }
            Err(settings::Kept::Unreadable) => {}
        }
    }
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

/// The most the page may have kept (W3 section 11, A9).
pub const PAGE_LIMIT: usize = 256 * 1024;

/// Before a text that could not be written is tried again.
const AGAIN: Duration = Duration::from_secs(2);
/// How long closing waits for the page's text to be on disk, such as while a scanner holds it.
const CLOSE: Duration = Duration::from_secs(3);
/// How long an update waits for the write in hand: longer than all its tries of a busy file take.
const IN_HAND: Duration = Duration::from_secs(20);

impl engine::Intake {
    /// Takes what the page holds of where he was, to be sealed beside the settings. It does not
    /// wait for the disk, and it does not go through the worker.
    ///
    /// # Errors
    /// `too_big` over 256 KB; the text taken before stands.
    pub fn remember_page(&self, text: &str) -> Result<(), Code> {
        if text.len() > PAGE_LIMIT {
            return Err(Code::TooBig);
        }
        self.shared.page.put(text);
        Ok(())
    }
    /// What was taken last; nothing if there is none, or it is not what was sealed.
    ///
    /// # Errors
    /// `io`: it is there and could not be read now, so it must not be written over.
    pub fn remembered_page(&self) -> Result<Option<String>, Code> {
        if let Some(text) = self.shared.page.waiting() {
            return Ok(Some(text));
        }
        match self.shared.docs.kept(Small::Page) {
            Ok(bytes) => Ok(bytes.and_then(|b| String::from_utf8(b).ok())),
            Err(DocError::Damaged) => Ok(None),
            Err(_) => Err(Code::Io),
        }
    }
    /// Writes the page's text out, as far as that goes in a few seconds.
    pub fn write_out(&self) {
        let _ = self.shared.page.drain(CLOSE);
    }
    /// Before the records folder is let go of: writes the text out, and then nothing more until
    /// `resume`.
    pub fn give_up_page(&self) {
        self.write_out();
        let _ = self.shared.page.hold(IN_HAND);
    }
    /// For tests of an update: whether nothing is left in the box once it has had time.
    #[cfg(test)]
    pub fn shared_page_is_written(&self) -> bool { self.shared.page.drain(Duration::from_secs(10)) }
}

/// Why a change was not written.
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The builder wants an answer first, or cannot build it.
    Asked(BuildError),
    /// It does not pass a check.
    Rejected(&'static str),
    Full,
    /// More than the records take in one change. Nothing was written and they have no fault.
    TooLarge,
    /// Closed for an update: nothing was run.
    Shut,
    /// The records can no longer be written or shown: intake stops.
    Broken,
}

pub type Commit = fn(&mut ledger::Books, Built) -> Result<i64, WriteError>;

/// The one way anything is written.
pub fn commit(books: &mut ledger::Books, built: Built) -> Result<i64, WriteError> {
    books.commit(built).map(|done| done.0)
}

/// What the paper just committed changed of the years it is not of.
pub(crate) fn other_years(books: &ledger::Books, document: &DocumentId, click: Option<&ClickId>) -> Option<filing::Told> {
    let row = books.rows_of(std::slice::from_ref(document)).into_iter().next()?;
    let [from, to] = row.period?;
    let names = filing::Names::of(books).ok()?;
    let mut changes = filing::figures(books.last_changed(), &names);
    changes.retain(|c| c.year < from.year || c.year > to.year);
    let click = click.map(|c| c.as_str().to_owned());
    (!changes.is_empty()).then(|| filing::Told { code: filing::Code::AlsoChanged, why: filing::Cause::File, document: Some(document.as_str().to_owned()), click, changes, because: None, moved: None })
}

/// Builds one change and commits it; `None`: there was nothing new. Else the click to undo, if the
/// change holds his answer. A change that went stale is
/// built again, once.
pub fn write(
    m: &mut ledger::Books,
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
                    Rule::Unique => "Unique",
                })));
            }
            Err(WriteError::Journal(e)) if e.is_full() => return Err(Failure::Full),
            Err(WriteError::Journal(journal::Error::TooBig)) => return Err(Failure::TooLarge),
            Err(_) => return Err(Failure::Broken),
        }
    }
}
