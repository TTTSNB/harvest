//! The one thread that owns the vault, and what each command answers.
//!
//! Every credential call is made on that thread: the Windows store may report an entry written on
//! one thread as missing on another. No answer holds the data key, a path or a raw error text.
use crate::intake::{self, Books};
use harvest_core::{file::ledger, model::{lit, Context, Model, OpenError, Random}, read::Date};
use harvest_core::recovery::CodeError;
use harvest_core::{docs::Docs, slot::StoreId};
use harvest_core::vault::{Exchanged, Gave, Opened, Pending, SecretStore, Start, Vault, VaultError, Why};
use serde::Serialize;
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc}, thread};
use tauri::async_runtime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen { FirstRun, NeedsCode, Open, Problem }

/// Every code a command can answer. The page holds the wording.
// The names are the codes the page reads, so `code_count` and `wrong_code` keep theirs.
#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    Missing, Mismatch, Unavailable,
    Busy, Newer, Damaged, NoKeyPossible, Io,
    SheetWrong, CodeCount, CodeWord, CodeChecksum, WrongCode, StoreUnavailable, WrongState,
    SheetDamaged, KeyNotSaved,
    /// The records file is gone and what was stored is here.
    RecordsGone,
    /// What a restore says of itself.
    RestoredLive, RestoredMissing, RecordsFault, RestoredUnread,
    /// Why a restore was not done.
    BackupNotFound, BackupPlaceMissing, NothingChosen, Parted, LiveUnread, FileUnread, RecordsUnread,
    /// What the exchange of records (start over, go back) did at the start, or why it did not.
    StartedOver, GoneBack, AgainFailed, AgainFull, AgainRoom, AgainNotNow, EarlierGone,
    /// A file is held by another program and the exchange waits: the problem screen, with Try again.
    AgainWaits,
    /// A file of the records is held by another program, and the start waited and gave up: the problem screen, with Try again.
    RecordsHeld,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum System { Windows, Macos }

/// What every answer says about this build.
#[derive(Debug, Clone, Copy)]
pub struct Build { pub version: &'static str, pub system: System }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppState {
    pub screen: Screen,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<Code>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    pub notices: Vec<Code>,
    pub version: &'static str,
    pub system: System,
    /// What a restore did, on the answer that opens the records it brought back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restored: Option<restoring::Report>,
}
impl AppState {
    pub fn new(build: Build, screen: Screen, code: Option<Code>, sheet: Option<String>, notices: Vec<Code>) -> Self {
        AppState { screen, code, sheet, notices, version: build.version, system: build.system, restored: None }
    }
}

/// The recovery words, on their way to the sheet. Not `Debug` and not `Clone`: they are the secret.
#[derive(Serialize)]
pub struct Setup { pub words: [&'static str; 8], pub sheet: String, pub ask: u8 }

/// The step was not taken; the form stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Refusal {
    pub code: Code,
    /// Which word, counted from 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<usize>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Answer { State(AppState), Setup(Setup), Refused(Refusal) }

/// The worker's state. Fields drop in this order, so the records close before the lock is let go.
pub struct Session {
    /// The open records with the ledger made of them. They do not hold the lock; `vault` does.
    books: Option<ledger::Books>,
    /// The day the ledger is of, and where the day comes from.
    day: Date,
    today: fn() -> Date,
    /// What is told of records that have opened: their documents and which store they are.
    on_open: Option<OnOpen>,
    /// The set-up not yet typed back. One code until it succeeds, so a printed sheet stays good.
    pending: Option<Pending>,
    vault: Option<Vault>,
    /// What the last look found. `None` until something asks.
    state: Option<AppState>,
    dir: PathBuf,
    store: Box<dyn SecretStore>,
    build: Build,
    restoring: restoring::Restoring,
    /// What an update closed, to be opened again if it is not installed.
    closed: update::Closed,
    /// Seconds since 1970; a test hands in its own.
    now: fn() -> i64,
    /// An exchange of records made at the start whose small files are not yet in order: whichever way the
    /// records open, they are put in order once (W3-help 4.3 step 5).
    owed: Option<again::Made>,
    /// What the exchange says on the screen that opens.
    told: Vec<Code>,
    /// The records he asked to go back to are not on this PC: their line goes off the list.
    gone: Option<(i64, [u8; 32])>,
}

/// The problem screen an error leads to.
fn problem_code(e: &VaultError) -> Code {
    match e {
        VaultError::Busy => Code::Busy,
        VaultError::Newer(_) => Code::Newer,
        VaultError::Damaged => Code::Damaged,
        VaultError::RecordsGone => Code::RecordsGone,
        VaultError::NoKeyPossible => Code::NoKeyPossible,
        VaultError::Held => Code::AgainWaits,
        VaultError::InUse => Code::RecordsHeld,
        VaultError::Full => Code::AgainRoom,
        _ => Code::Io,
    }
}
pub type OnOpen = Box<dyn FnMut(Arc<Docs>, StoreId)>;

fn refused(code: Code) -> Answer { Answer::Refused(Refusal { code, at: None }) }

impl Session {
    pub fn new(dir: PathBuf, store: Box<dyn SecretStore>, build: Build) -> Self {
        Session { books: None, day: crate::clock::today(), today: crate::clock::today, on_open: None, pending: None, vault: None, state: None, dir, store, build, restoring: restoring::Restoring::default(), closed: update::Closed::default(), now: again::seconds, owed: None, told: Vec::new(), gone: None }
    }

    pub fn on_open(&mut self, told: OnOpen) { self.on_open = Some(told); }
    /// The records can no longer be written or shown: the problem screen, until a restart.
    pub fn broken(&mut self) { self.keep(Screen::Problem, Some(Code::Io), None, Vec::new()); }
    /// The open records, their ledger brought to today.
    pub fn model(&mut self) -> Option<&mut ledger::Books> {
        let today = (self.today)();
        // A total too large to add up: the ledger of the day before stands.
        if today != self.day && self.books.as_mut().is_some_and(|b| b.set_today(today).is_ok()) {
            self.day = today;
        }
        self.books.as_mut()
    }

    fn keep(&mut self, screen: Screen, code: Option<Code>, sheet: Option<String>, notices: Vec<Code>) -> AppState {
        let state = AppState::new(self.build, screen, code, sheet, notices);
        self.state = Some(state.clone());
        state
    }
    fn problem(&mut self, e: &VaultError) -> AppState { self.keep(Screen::Problem, Some(problem_code(e)), None, Vec::new()) }
    fn opened(&mut self, opened: Opened, mut notices: Vec<Code>) -> AppState {
        if !opened.sheet_ok { notices.push(Code::SheetDamaged); }
        if !opened.key_saved { notices.push(Code::KeyNotSaved); }
        self.pending = None;
        notices.append(&mut self.told);
        // Both are so of records that the vault has opened.
        let Some(id) = opened.records.store_id() else { return self.problem(&VaultError::Damaged) };
        let model = match Model::open(opened.records) {
            Ok(model) => model,
            Err(e) => {
                let code = if matches!(e, OpenError::Newer(_)) { Code::Newer } else { Code::Damaged };
                return self.keep(Screen::Problem, Some(code), None, Vec::new());
            }
        };
        self.day = (self.today)();
        let Ok(books) = ledger::Books::open(model, self.day) else {
            return self.keep(Screen::Problem, Some(Code::Damaged), None, Vec::new());
        };
        self.books = Some(books);
        // The small files first: intake reads them as soon as the records are told of.
        if let Some((wanted, left)) = self.owed.take() {
            if again::settle(&opened.docs, wanted, left) { self.finish_exchange(); }
        }
        if let Some((length, head)) = self.gone.take() { let _ = intake::forget_earlier(&opened.docs, length, head); }
        if let Some(told) = &mut self.on_open { told(opened.docs, id); }
        self.keep(Screen::Open, None, None, notices)
    }
    /// What a step that was not taken answers.
    fn failed(&mut self, e: VaultError) -> Answer {
        match e {
            VaultError::SheetWrong => refused(Code::SheetWrong),
            VaultError::Code(CodeError::Count(_)) => refused(Code::CodeCount),
            VaultError::Code(CodeError::Word(at)) => Answer::Refused(Refusal { code: Code::CodeWord, at: Some(at) }),
            VaultError::Code(CodeError::Checksum) => refused(Code::CodeChecksum),
            VaultError::WrongCode => refused(Code::WrongCode),
            VaultError::Store(_) => refused(Code::StoreUnavailable),
            // The folder is not what it was: the next look finds out what it is now.
            VaultError::WrongState => {
                self.state = None;
                refused(Code::WrongState)
            }
            e => Answer::State(self.problem(&e)),
        }
    }

    fn start(&mut self) -> AppState {
        let vault = match self.vault.take() {
            Some(vault) => vault,
            None => match Vault::acquire(&self.dir) {
                Ok(vault) => vault,
                Err(e) => return self.problem(&e),
            },
        };
        // Before anything looks at the records: a note says they are to be exchanged.
        match self.exchange(&vault) {
            Ok((done, told)) => {
                self.owed = done;
                // What was not read yet stays: asking again says nothing new.
                if !told.is_empty() { self.told = told; }
            }
            Err(e) => {
                self.vault = Some(vault);
                return self.problem(&e);
            }
        };
        let found = vault.start(&*self.store);
        self.vault = Some(vault);
        match found {
            Ok(Start::FirstRun) => self.keep(Screen::FirstRun, None, None, Vec::new()),
            Ok(Start::NeedsCode { why, sheet }) => {
                self.pending = None;
                let code = match why {
                    Why::Missing => Code::Missing,
                    Why::Mismatch => Code::Mismatch,
                    Why::Unavailable => Code::Unavailable,
                };
                self.keep(Screen::NeedsCode, Some(code), Some(sheet), Vec::new())
            }
            Ok(Start::Open(opened)) => self.opened(opened, Vec::new()),
            Err(e) => self.problem(&e),
        }
    }

    pub fn app_state(&mut self) -> AppState {
        match &self.state {
            Some(state) => state.clone(),
            None => self.start(),
        }
    }

    /// Looks again, unless the records are already open.
    pub fn retry(&mut self) -> AppState {
        if self.books.is_some() { self.app_state() } else { self.start() }
    }

    pub fn setup_begin(&mut self) -> Answer {
        if self.app_state().screen != Screen::FirstRun { return refused(Code::WrongState); }
        let Some(vault) = &self.vault else { return refused(Code::WrongState) };
        if self.pending.is_none() {
            match vault.begin() {
                Ok(pending) => self.pending = Some(pending),
                Err(e) => return self.failed(e),
            }
        }
        match &self.pending {
            Some(p) => Answer::Setup(Setup { words: p.words(), sheet: p.sheet(), ask: p.ask() }),
            None => refused(Code::WrongState),
        }
    }

    pub fn setup_finish(&mut self, typed: &str, printed: bool) -> Answer {
        if self.app_state().screen != Screen::FirstRun { return refused(Code::WrongState); }
        let (Some(vault), Some(pending)) = (&self.vault, &self.pending) else { return refused(Code::WrongState) };
        match vault.finish(pending, typed, printed, &*self.store) {
            Ok(opened) => Answer::State(self.opened(opened, Vec::new())),
            Err(e) => self.failed(e),
        }
    }

    pub fn recover(&mut self, typed: &str) -> Answer {
        if self.app_state().screen != Screen::NeedsCode { return refused(Code::WrongState); }
        let Some(vault) = &self.vault else { return refused(Code::WrongState) };
        match vault.recover(typed, &*self.store) {
            Ok(opened) => Answer::State(self.opened(opened, Vec::new())),
            Err(e) => self.failed(e),
        }
    }
}

type Job = Box<dyn FnOnce(&mut Session) + Send>;

/// Background work is refused: an update that is not yet proved must be able to be taken back.
#[derive(Debug, PartialEq, Eq)]
pub struct Held;

/// The handle the commands hold. The session lives on its thread and nowhere else.
#[derive(Clone)]
pub struct Worker { jobs: mpsc::Sender<Job>, released: Arc<AtomicBool>, shut: Arc<AtomicBool>, putting_in_order: Arc<AtomicBool> }
impl Worker {
    pub fn spawn(make: impl FnOnce() -> Session + Send + 'static) -> Worker {
        let (jobs, queue) = mpsc::channel::<Job>();
        thread::spawn(move || {
            let mut session = make();
            for job in queue { job(&mut session); }
        });
        Worker { jobs, released: Arc::default(), shut: Arc::default(), putting_in_order: Arc::default() }
    }
    /// Runs `job` on the worker thread. `None` if that thread has stopped.
    pub async fn ask<T: Send + 'static>(&self, job: impl FnOnce(&mut Session) -> T + Send + 'static) -> Option<T> {
        let (answer, mut answered) = async_runtime::channel(1);
        self.jobs.send(Box::new(move |session| { let _ = answer.try_send(job(session)); })).ok()?;
        answered.recv().await
    }
    /// The one way for work he did not ask for: intake and automatic backups.
    ///
    /// # Errors
    /// `Held` until `release`.
    pub fn background(&self, job: impl FnOnce(&mut Session) + Send + 'static) -> Result<(), Held> {
        if !self.released() { return Err(Held); }
        self.jobs.send(Box::new(job)).map_err(|_| Held)
    }
    /// Only what judges an update may call this.
    pub fn release(&self) { self.released.store(true, Ordering::SeqCst); }
    pub fn released(&self) -> bool { self.released.load(Ordering::SeqCst) }
    /// Set before an update closes the records, lifted once they are open again.
    pub fn set_shut(&self, shut: bool) { self.shut.store(shut, Ordering::SeqCst); }
    #[cfg(test)]
    pub fn shut_for_tests(&self) -> bool { self.shut.load(Ordering::SeqCst) }
    /// Whom to tell of records that open. Sent before any command can be.
    pub fn on_open(&self, told: impl FnMut(Arc<Docs>, StoreId) + Send + 'static) {
        let _ = self.jobs.send(Box::new(|session| session.on_open(Box::new(told))));
    }
}

/// The open records, as intake asks for them. A job is dropped unrun if there are none.
impl Books for Worker {
    fn run(&self, job: intake::Job) -> bool {
        self.background(|session| { if let Some(model) = session.model() { job(model); } }).is_ok()
    }
    fn run_now(&self, job: intake::Job) -> bool {
        self.jobs.send(Box::new(|session| { if let Some(model) = session.model() { job(model); } })).is_ok()
    }
    fn ready(&self) -> bool { self.released() }
    fn shut(&self) -> bool { self.shut.load(Ordering::SeqCst) }
    fn broken(&self) {
        let _ = self.jobs.send(Box::new(Session::broken));
    }
}

#[path = "worker_update.rs"]
mod update;

#[path = "worker_again.rs"]
pub mod again;

#[path = "worker_restore.rs"]
pub mod restoring;

#[cfg(test)]
#[path = "worker_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "worker_again_tests.rs"]
mod again_tests;
