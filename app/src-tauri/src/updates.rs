//! From "is there a new version?" to the hand-over, and the start check (`docs/specs/W1-updater.md`
//! sections 6, 9 and 10). What touches the app or Windows is behind a trait, so that every step is
//! tested on every system. No answer holds a path or an error's text.
use crate::{intake, worker};
use harvest_update::{
    decide::{check_due, decide, Verdict},
    fetch::{latest_list, release_list, FetchError, Source},
    shelf::{Held, Shelf},
    signed::{self, ListError, Release, LIST_LIMIT},
    start::{self, Started},
    state::{Kept, Pending, State},
};
use semver::Version;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// Free space an update asks for.
const ROOM: u64 = 1 << 30;
const FIRST_CHECK: i64 = 30;
const LOOK_EVERY: i64 = 3600;
const LATE: i64 = 14 * 86_400;
/// After a hand-over, how long the installer is taken to be at work where that cannot be told.
const WAIT_FOR_INSTALLER: i64 = 120;
/// What was handed over, kept beside what every version knows: `at`, `pid`, `started`.
const INSTALLER: &str = "installer";
pub const BEING_UPDATED: &str = "HARVEST is being updated. It opens by itself in a moment.";
/// When updates were first looked after, kept in the state beside what every version knows.
const SINCE: &str = "since";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UpState { Off, Idle, Checking, Ready, Downloading, BackingUp, Installing }

/// Every code of an update. The page holds the wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    Offline, NotGenuine, ByHand, GaveUp, DiskFull, NoWayBack, StillBusy, BackupNeeded, InstallerBlocked,
    NotInstalled, WentBack, BackMissing, CouldNotPrepare, CopyFailed,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Offer { pub version: String, pub made: String, pub megabytes: u32, pub notes: Vec<String> }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Note { pub version: String, pub notes: Vec<String> }

/// What the page is told.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Updates {
    pub state: UpState,
    pub running: String,
    pub last_check: Option<i64>,
    pub late: bool,
    pub offer: Option<Offer>,
    pub percent: Option<u8>,
    pub code: Option<Code>,
    /// Why the backup did not work, with `backup_needed`.
    pub reason: Option<intake::Code>,
    pub note: Option<Note>,
    /// The version there is a way back to, while this one is unproved.
    pub back: Option<String>,
    /// What is being installed is the version before.
    pub going_back: bool,
}

/// A process that was started: its id, and when it started, where that is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub started: Option<u64>,
}

/// The rest of the app, as an update asks it. Every call waits until it is done.
pub trait Around: Send + Sync {
    /// The worker's screen. `None`: the worker is gone.
    fn screen(&self) -> Option<(worker::Screen, Option<worker::Code>)>;
    /// Intake takes nothing new and finishes what is in hand. `false`: not quiet in time.
    fn rest(&self) -> bool;
    /// An export is being written: an update waits for it, and so does "Go back".
    fn exporting(&self) -> bool { false }
    /// `Backup::make`, which must answer good.
    fn backup(&self) -> Result<(), intake::Code>;
    /// Closes the records, keeps the lock, and copies them into the folder `to`.
    fn copy_records(&self, to: &Path) -> io::Result<()>;
    /// The records, then the lock.
    fn close(&self);
    /// After a failure: the records are opened again if they were closed, and intake goes on.
    fn reopen(&self);
    /// Background work may write from now on.
    fn release(&self);
    fn exit(&self);
}

/// What only Windows can do.
pub trait Machine: Send + Sync {
    /// Free bytes where `folder` is. `None`: not known.
    fn free(&self, folder: &Path) -> Option<u64>;
    /// Starts the installer. `None`: it did not start.
    fn start(&self, installer: &Path) -> Option<Proc>;
    /// Whether that very process still runs. `None`: it cannot be told.
    fn at_work(&self, process: Proc) -> Option<bool>;
    /// A yes or no box with "No" already marked. `true`: yes.
    fn ask(&self, text: &str) -> bool;
    fn tell(&self, text: &str);
}

/// What an updater is made of.
pub struct Parts {
    /// Off on a Mac, in every debug build and without keys: no thread and no request.
    pub on: bool,
    pub running: Version,
    pub keys: Vec<String>,
    /// Where releases are, and the folder `shelf` uses.
    pub base: String,
    pub folder: PathBuf,
    pub shelf: Shelf,
    pub source: Box<dyn Source + Send + Sync>,
}

/// What the page asks of the update thread.
enum Ask { Check, Install { version: String, copy_only: bool }, GoBack }

struct Inner {
    state: State,
    up: UpState,
    offer: Option<Release>,
    /// The offer is shown and cannot be installed from here: `by_hand`, `gave_up`.
    blocked: bool,
    percent: Option<u8>,
    code: Option<Code>,
    reason: Option<intake::Code>,
    drawn: Option<i64>,
    looked: Option<i64>,
    /// "Go back" is being carried out.
    going: bool,
    /// The installer handed over: nobody may change it until the app has gone.
    held: Option<Held>,
    /// The records are being handed over to the next start (start over, go back): nothing else starts.
    again: bool,
}

impl Inner {
    fn busy(&self) -> bool {
        self.again || matches!(self.up, UpState::Checking | UpState::Downloading | UpState::BackingUp | UpState::Installing)
    }
    fn settle(&mut self) {
        self.up = if self.offer.is_some() && !self.blocked { UpState::Ready } else { UpState::Idle };
        self.percent = None;
    }
}

/// Why an update stopped; the app stays open.
struct Failed(Code, Option<intake::Code>);
impl From<Code> for Failed {
    fn from(code: Code) -> Failed { Failed(code, None) }
}

enum NoList { Fetch(FetchError), List(ListError) }

pub struct Updater {
    parts: Parts,
    around: Box<dyn Around>,
    machine: Box<dyn Machine>,
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    inner: Mutex<Inner>,
    /// From step 3 to the exit: commands that change something are refused.
    installing: Arc<AtomicBool>,
    asks: mpsc::Sender<Ask>,
    asked: Mutex<mpsc::Receiver<Ask>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The words of the box at a start that did not come to a screen.
pub fn did_not_open(running: &Version, back: &Version) -> String {
    format!("HARVEST {running} did not open properly last time. Your records are safe. Go back to HARVEST {back}, the version you had before? \"No\" tries HARVEST {running} once more.")
}

pub fn missing(running: &Version, back: &Version) -> String {
    format!("The installer of HARVEST {back} is missing. Please call the person who looks after HARVEST. You can go on using HARVEST {running} meanwhile.")
}

pub fn blocked(back: &Version) -> String {
    format!("Windows or your virus scanner did not let the installer of HARVEST {back} start. Nothing was changed, and your records are safe. HARVEST will close now. Restart the computer and open HARVEST again: it will ask you once more. If this happens again, please call the person who looks after HARVEST.")
}

/// Disk full only when it is.
fn disk(kind: io::ErrorKind) -> Code {
    if kind == io::ErrorKind::StorageFull { Code::DiskFull } else { Code::CouldNotPrepare }
}

fn name(screen: worker::Screen) -> &'static str {
    match screen {
        worker::Screen::FirstRun => "first_run",
        worker::Screen::NeedsCode => "needs_code",
        worker::Screen::Open => "open",
        worker::Screen::Problem => "problem",
    }
}

fn failed_once(state: &mut State, version: &Version) -> u32 {
    let count = match &state.failed {
        Some((failed, count)) if failed == version => count.saturating_add(1),
        _ => 1,
    };
    state.failed = Some((version.clone(), count));
    count
}

impl Updater {
    pub fn new(parts: Parts, around: Box<dyn Around>, machine: Box<dyn Machine>, clock: Box<dyn Fn() -> i64 + Send + Sync>, installing: Arc<AtomicBool>) -> Updater {
        let state = if parts.on { parts.shelf.load() } else { State::default() };
        let (asks, asked) = mpsc::channel();
        let inner = Inner {
            state, up: UpState::Idle, offer: None, blocked: false, percent: None, code: None, reason: None,
            drawn: None, looked: None, going: false, held: None, again: false,
        };
        Updater { parts, around, machine, clock, inner: Mutex::new(inner), installing, asks, asked: Mutex::new(asked) }
    }

    pub fn on(&self) -> bool { self.parts.on }

    /// "Start over" and "Go back" close the program and exchange the records at the next start, so
    /// they are never beside an installer, nor while an update waits to be proved, nor in a step of an
    /// update. `false`: not now, and nothing was changed. On `true` no update or way back can begin, and
    /// commands that change something are refused, until `release_again` or until the program has gone.
    #[allow(dead_code)] // H4's commands call it
    pub fn claim_for_again(&self) -> bool {
        if self.parts.on && self.being_updated() { return false; }
        let mut inner = locked(&self.inner);
        if inner.busy() || inner.held.is_some() || inner.state.pending.is_some() || self.installing.load(Ordering::SeqCst) {
            return false;
        }
        inner.again = true;
        self.installing.store(true, Ordering::SeqCst);
        true
    }
    /// After a failure: updates may begin again.
    #[allow(dead_code)] // H4's commands call it
    pub fn release_again(&self) {
        let mut inner = locked(&self.inner);
        if inner.again {
            inner.again = false;
            self.installing.store(false, Ordering::SeqCst);
        }
    }

    fn save(&self, state: &State) -> io::Result<()> { self.parts.shelf.save(state) }

    /// The names in the folder, put right. What cannot be renamed now is tried at the next start.
    fn tidy(&self, state: &State) {
        let _ = self.parts.shelf.tidy(&self.parts.running, state);
        let _ = self.parts.shelf.true_names(&self.parts.running, state);
    }

    /// Notes that an installer is about to be started.
    fn mark_installer(&self, state: &mut State) {
        let at = (self.clock)();
        state.other.insert(INSTALLER.to_owned(), serde_json::json!({ "at": at }));
    }

    /// Keeps the installer that was started, and which process it is.
    fn started(&self, held: Held, process: Proc) {
        let mut inner = locked(&self.inner);
        if let Some(mark) = inner.state.other.get_mut(INSTALLER).and_then(serde_json::Value::as_object_mut) {
            mark.insert("pid".to_owned(), process.pid.into());
            if let Some(started) = process.started {
                mark.insert("started".to_owned(), started.into());
            }
        }
        let _ = self.save(&inner.state);
        inner.held = Some(held);
    }

    /// Whether the installer of the hand-over can still be writing the program. Not asked of the
    /// version it installs: that one runs, so it has been written.
    fn being_updated(&self) -> bool {
        let inner = locked(&self.inner);
        let (Some(pending), Some(mark)) = (&inner.state.pending, inner.state.other.get(INSTALLER)) else {
            return false;
        };
        let installs = if pending.going_back { &pending.back.version } else { &pending.to };
        if *installs == self.parts.running {
            return false;
        }
        let pid = mark["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok());
        let process = pid.map(|pid| Proc { pid, started: mark["started"].as_u64() });
        process.and_then(|p| self.machine.at_work(p)).unwrap_or_else(|| {
            let now = (self.clock)();
            mark["at"].as_i64().is_some_and(|at| now >= at && now - at < WAIT_FOR_INSTALLER)
        })
    }

    /// A version that runs unproved with no `Pending`, while an older installer lies ready to go
    /// back to, is held and proved as after an update.
    fn adopt(&self, state: &mut State) {
        let running = &self.parts.running;
        if state.pending.is_some() || state.proved.as_ref() == Some(running) {
            return;
        }
        let way_back = self.parts.shelf.way_back(running, state)
            .filter(|k| k.version < *running && self.parts.shelf.hold(k).is_some());
        if let Some(back) = way_back {
            state.pending = Some(Pending {
                from: back.version.clone(), to: running.clone(), back, screen: "open".to_owned(), starts: 1, going_back: false,
            });
        }
    }

    /// What the page is told. Never waits for the worker or the network.
    pub fn view(&self) -> Updates {
        let now = (self.clock)();
        let inner = locked(&self.inner);
        let state = &inner.state;
        let since = state.checked.or_else(|| state.other.get(SINCE).and_then(serde_json::Value::as_i64));
        let running = &self.parts.running;
        Updates {
            state: if self.parts.on { inner.up } else { UpState::Off },
            running: running.to_string(),
            last_check: state.checked,
            late: since.is_some_and(|at| now.saturating_sub(at) >= LATE),
            offer: inner.offer.as_ref().map(|r| Offer {
                version: r.version.to_string(),
                made: r.made.clone(),
                megabytes: u32::try_from(r.size.div_ceil(1_000_000)).unwrap_or(u32::MAX),
                notes: r.notes.clone(),
            }),
            percent: inner.percent,
            code: inner.code,
            reason: inner.reason,
            note: state.note.as_ref().filter(|n| n.version == *running)
                .map(|n| Note { version: n.version.to_string(), notes: n.notes.clone() }),
            back: state.pending.as_ref().filter(|p| p.to == *running).map(|p| p.back.version.to_string()),
            going_back: inner.going,
        }
    }

    /// The start check, first thing in `setup`, before there is a web view. `false`: this program
    /// must end: an installer is at work, or the way back could not be taken yet.
    pub fn at_start(&self) -> bool {
        if !self.parts.on {
            self.around.release();
            return true;
        }
        let running = self.parts.running.clone();
        // Nothing is read into this start, and nothing written: the installer is not done.
        if self.being_updated() {
            self.machine.tell(BEING_UPDATED);
            return false;
        }
        let (started, unproved) = {
            let mut inner = locked(&self.inner);
            inner.state.other.remove(INSTALLER);
            let started = start::on_start(&running, &mut inner.state);
            inner.code = match started {
                Started::NotInstalled { .. } => Some(Code::NotInstalled),
                Started::WentBack => Some(Code::WentBack),
                _ => None,
            };
            self.adopt(&mut inner.state);
            let now = (self.clock)();
            inner.state.other.entry(SINCE).or_insert_with(|| now.into());
            // A start that cannot be written is still a start.
            let _ = self.save(&inner.state);
            self.tidy(&inner.state);
            (started, inner.state.pending.is_some())
        };
        if let Started::Again { back } = started {
            if self.machine.ask(&did_not_open(&running, &back.version)) {
                match self.hand_back(&back) {
                    Ok(()) => return false,
                    Err(Code::BackMissing) => self.machine.tell(&missing(&running, &back.version)),
                    // His choice stays open: the next start asks again.
                    Err(_) => {
                        self.machine.tell(&blocked(&back.version));
                        return false;
                    }
                }
                self.around.reopen();
            } else {
                let mut inner = locked(&self.inner);
                start::try_again(&mut inner.state);
                let _ = self.save(&inner.state);
            }
        }
        if !unproved {
            self.around.release();
        }
        true
    }

    /// Records that going back was chosen, closes the records and starts the installer of `back`.
    fn hand_back(&self, back: &Kept) -> Result<(), Code> {
        {
            let mut inner = locked(&self.inner);
            if let Some(pending) = &mut inner.state.pending {
                pending.going_back = true;
            }
            self.mark_installer(&mut inner.state);
            let _ = self.save(&inner.state);
        }
        self.around.close();
        let failed = match self.parts.shelf.hold(back) {
            None => Code::BackMissing,
            Some(held) => match self.machine.start(held.path()) {
                Some(process) => {
                    self.started(held, process);
                    return Ok(());
                }
                None => Code::InstallerBlocked,
            },
        };
        let mut inner = locked(&self.inner);
        start::try_again(&mut inner.state);
        inner.state.other.remove(INSTALLER);
        let _ = self.save(&inner.state);
        Err(failed)
    }

    /// The page has drawn itself, at first and at each change of screen: an update is judged.
    pub fn drawn(&self) -> Updates {
        if !self.parts.on {
            return self.view();
        }
        let screen = self.around.screen();
        let now = (self.clock)();
        let proved = {
            let mut inner = locked(&self.inner);
            inner.drawn.get_or_insert(now);
            let before = inner.state.clone();
            let judged = screen.is_some_and(|(screen, _)| start::judge(&self.parts.running, name(screen), &mut inner.state));
            // Proved is written, never inferred: unwritten, nothing is released.
            let written = judged && self.save(&inner.state).is_ok();
            if written {
                self.tidy(&inner.state);
            } else if judged {
                inner.state = before;
            }
            written
        };
        if proved {
            self.around.release();
        }
        self.view()
    }

    /// "Check now". `None`: not now.
    pub fn check_now(&self) -> Option<Updates> {
        if !self.parts.on {
            return Some(self.view());
        }
        {
            let mut inner = locked(&self.inner);
            if inner.busy() {
                return None;
            }
            inner.up = UpState::Checking;
        }
        let _ = self.asks.send(Ask::Check);
        Some(self.view())
    }

    /// "Update now" for the version he saw. If another is offered by now, that one is answered and
    /// nothing is installed. `None`: not now.
    pub fn install(&self, version: &str, copy_only: bool) -> Option<Updates> {
        let busy_elsewhere = matches!(self.around.screen(), Some((_, Some(worker::Code::Busy))) | None);
        {
            let mut inner = locked(&self.inner);
            let offered = inner.offer.as_ref().map(|r| r.version.to_string());
            if !self.parts.on || busy_elsewhere || offered.is_none() || inner.again {
                return None;
            }
            if offered.as_deref() == Some(version) {
                if inner.up != UpState::Ready {
                    return None;
                }
                (inner.up, inner.percent, inner.code, inner.reason) = (UpState::Downloading, Some(0), None, None);
                let _ = self.asks.send(Ask::Install { version: version.to_owned(), copy_only });
            }
        }
        Some(self.view())
    }

    /// "Go back", only while unproved.
    pub fn go_back(&self) -> Option<Updates> {
        {
            let mut inner = locked(&self.inner);
            let unproved = inner.state.pending.as_ref().is_some_and(|p| p.to == self.parts.running);
            if !self.parts.on || !unproved || inner.busy() {
                return None;
            }
            (inner.up, inner.code, inner.going) = (UpState::Installing, None, true);
            self.installing.store(true, Ordering::SeqCst);
        }
        let _ = self.asks.send(Ask::GoBack);
        Some(self.view())
    }

    pub fn note_read(&self) -> Updates {
        {
            let mut inner = locked(&self.inner);
            if inner.state.note.take().is_some() {
                let _ = self.save(&inner.state);
            }
            if matches!(inner.code, Some(Code::NotInstalled | Code::WentBack)) {
                inner.code = None;
            }
        }
        self.view()
    }

    /// Whether the daily check is due: 30 seconds after the page was drawn, then looked at hourly.
    fn due(&self, now: i64) -> bool {
        let mut inner = locked(&self.inner);
        let Some(drawn) = inner.drawn else { return false };
        if inner.busy() {
            return false;
        }
        let looked = inner.looked;
        match looked {
            None => {
                let due = now.saturating_sub(drawn) >= FIRST_CHECK;
                if due {
                    // Under the same lock, so that no click slips in between.
                    inner.up = UpState::Checking;
                }
                due
            }
            Some(at) if now < at || now - at >= LOOK_EVERY => {
                inner.looked = Some(now);
                let due = check_due(&inner.state, now);
                if due {
                    inner.up = UpState::Checking;
                }
                due
            }
            Some(_) => false,
        }
    }

    /// One turn of the update thread: what was asked, or a check that is due. `false`: the end.
    pub fn turn(&self, wait: Duration) -> bool {
        let asked = locked(&self.asked).recv_timeout(wait);
        match asked {
            Ok(Ask::Check) => self.check(true),
            Ok(Ask::Install { version, copy_only }) => self.update(&version, copy_only),
            Ok(Ask::GoBack) => self.back(),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if self.due((self.clock)()) {
                    self.check(false);
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return false,
        }
        true
    }

    fn list(&self, url: &str) -> Result<Release, NoList> {
        let mut bytes = Vec::new();
        self.parts.source.get(url, LIST_LIMIT, &mut bytes, &|_| true).map_err(NoList::Fetch)?;
        let keys: Vec<&str> = self.parts.keys.iter().map(String::as_str).collect();
        signed::read(&bytes, &keys).map_err(NoList::List)
    }

    /// `asked`: he pressed the button, so a failure is said.
    fn check(&self, asked: bool) {
        let records_newer = matches!(self.around.screen(), Some((_, Some(worker::Code::Newer))));
        let found = self.list(&latest_list(&self.parts.base));
        let now = (self.clock)();
        let mut guard = locked(&self.inner);
        let inner = &mut *guard;
        inner.looked = Some(now);
        // What the start said stays until he has read it.
        let kept = inner.code.filter(|c| matches!(c, Code::NotInstalled | Code::WentBack));
        match found {
            Ok(release) => {
                (inner.state.checked, inner.state.check_failed) = (Some(now), None);
                match decide(&self.parts.running, &mut inner.state, records_newer, release) {
                    Verdict::UpToDate => (inner.offer, inner.blocked, inner.code) = (None, false, kept),
                    Verdict::Older => inner.code = kept,
                    Verdict::Ready(r) => (inner.offer, inner.blocked, inner.code) = (Some(r), false, kept),
                    Verdict::ByHand(r) => (inner.offer, inner.blocked, inner.code) = (Some(r), true, Some(Code::ByHand)),
                    Verdict::GaveUp(r) => (inner.offer, inner.blocked, inner.code) = (Some(r), true, Some(Code::GaveUp)),
                }
            }
            Err(NoList::List(ListError::ByHand)) => {
                (inner.state.checked, inner.state.check_failed) = (Some(now), None);
                (inner.offer, inner.code) = (None, Some(Code::ByHand));
            }
            Err(e) => {
                inner.state.check_failed = Some(now);
                let code = match e {
                    NoList::Fetch(FetchError::WrongAddress | FetchError::TooBig | FetchError::Differs) | NoList::List(_) => Code::NotGenuine,
                    NoList::Fetch(_) => Code::Offline,
                };
                if asked || code == Code::NotGenuine {
                    inner.code = Some(code);
                }
            }
        }
        inner.settle();
        let _ = self.save(&inner.state);
    }

    fn update(&self, version: &str, copy_only: bool) {
        let release = {
            let mut inner = locked(&self.inner);
            let release = inner.offer.clone().filter(|r| !inner.blocked && r.version.to_string() == version);
            if release.is_none() {
                inner.settle();
            }
            release
        };
        let Some(release) = release else { return };
        match self.steps(&release, copy_only) {
            Ok(()) => self.around.exit(),
            Err(Failed(code, reason)) => {
                // Nothing is changed: the records open again, intake goes on.
                if self.installing.load(Ordering::SeqCst) {
                    self.around.reopen();
                    self.installing.store(false, Ordering::SeqCst);
                }
                let mut inner = locked(&self.inner);
                (inner.code, inner.reason) = (Some(code), reason);
                inner.settle();
            }
        }
    }

    fn show(&self, up: UpState) {
        let mut inner = locked(&self.inner);
        (inner.up, inner.percent) = (up, None);
    }

    /// Fetches the installer of `release`, saying how far it is.
    fn fetch(&self, release: &Release) -> Result<Kept, FetchError> {
        let go_on = |done: u64| {
            let percent = done.saturating_mul(100) / release.size.max(1);
            locked(&self.inner).percent = Some(u8::try_from(percent.min(100)).unwrap_or(100));
            true
        };
        self.parts.shelf.fetch(release, &*self.parts.source, &go_on)
    }

    /// The installer to go back to, kept or fetched now.
    fn way_back(&self) -> Result<Kept, Code> {
        let running = &self.parts.running;
        let known = {
            let inner = locked(&self.inner);
            self.parts.shelf.way_back(running, &inner.state)
        };
        if let Some(kept) = known.as_ref().filter(|k| self.parts.shelf.hold(k).is_some()) {
            return Ok(kept.clone());
        }
        let wanted = known.map_or_else(|| running.clone(), |k| k.version);
        let release = self.list(&release_list(&self.parts.base, &wanted)).map_err(|e| match e {
            NoList::Fetch(FetchError::Offline) => Code::Offline,
            _ => Code::NoWayBack,
        })?;
        if release.version != wanted {
            return Err(Code::NoWayBack);
        }
        let kept = self.fetch(&release).map_err(|e| match e {
            FetchError::Offline => Code::Offline,
            FetchError::Disk(kind) => disk(kind),
            _ => Code::NoWayBack,
        })?;
        // Remembered, so that it is not asked for again.
        if kept.version == *running {
            let mut inner = locked(&self.inner);
            inner.state.own = Some(kept.clone());
            let _ = self.save(&inner.state);
        }
        Ok(kept)
    }

    /// Steps 1 to 7 of section 10.
    fn steps(&self, release: &Release, copy_only: bool) -> Result<(), Failed> {
        let folder = &self.parts.folder;
        fs::create_dir_all(folder).map_err(|e| disk(e.kind()))?;
        if self.machine.free(folder).is_some_and(|free| free < ROOM) {
            return Err(Code::DiskFull.into());
        }
        let new = self.fetch(release).map_err(|e| match e {
            FetchError::Offline | FetchError::Refused(_) | FetchError::Stopped => Code::Offline,
            FetchError::Disk(kind) => disk(kind),
            FetchError::WrongAddress | FetchError::TooBig | FetchError::Differs => Code::NotGenuine,
        })?;
        let back = self.way_back()?;

        self.installing.store(true, Ordering::SeqCst);
        self.show(UpState::BackingUp);
        if !self.around.rest() {
            return Err(Code::StillBusy.into());
        }
        let screen = self.around.screen().map(|(screen, _)| screen).ok_or(Code::CouldNotPrepare)?;
        match screen {
            worker::Screen::FirstRun => {}
            worker::Screen::Open if !copy_only => {
                self.around.backup().map_err(|why| Failed(Code::BackupNeeded, Some(why)))?;
            }
            _ => {
                let to = folder.join("internal").join(format!("before {}", self.parts.running));
                self.around.copy_records(&to).map_err(|e| match e.kind() {
                    io::ErrorKind::StorageFull => Code::DiskFull,
                    _ => Code::CopyFailed,
                })?;
            }
        }
        self.show(UpState::Installing);
        self.hand_over(release, new, back, name(screen))
    }

    /// Steps 5 to 7: mark, close, hand over. A failure puts the names and `Pending` back.
    fn hand_over(&self, release: &Release, new: Kept, back: Kept, screen: &str) -> Result<(), Failed> {
        let running = &self.parts.running;
        let (before, back) = {
            let mut inner = locked(&self.inner);
            let mut before = inner.state.clone();
            if back.version == *running {
                before.own = Some(back.clone());
            }
            let back = start::hand_over(&mut inner.state, running, new.clone(), back, screen, &release.notes);
            self.mark_installer(&mut inner.state);
            if let Err(e) = self.save(&inner.state) {
                inner.state = before;
                return Err(disk(e.kind()).into());
            }
            (before, back)
        };
        if let Err(e) = self.parts.shelf.move_up(&new, &back) {
            self.undo(before);
            return Err(disk(e.kind()).into());
        }
        self.around.close();
        // Held only now, under its final name: a held file cannot be renamed.
        if let Some(held) = self.parts.shelf.hold(&new) {
            if let Some(process) = self.machine.start(held.path()) {
                self.started(held, process);
                return Ok(());
            }
        }
        self.undo(before);
        let mut inner = locked(&self.inner);
        inner.blocked = failed_once(&mut inner.state, &new.version) >= 2;
        let _ = self.save(&inner.state);
        Err(Code::InstallerBlocked.into())
    }

    fn undo(&self, before: State) {
        let mut inner = locked(&self.inner);
        inner.state = before;
        let _ = self.save(&inner.state);
        self.tidy(&inner.state);
    }

    /// "Go back" from the page.
    fn back(&self) {
        let back = locked(&self.inner).state.pending.as_ref().map(|p| p.back.clone());
        let done = match back {
            // An export that is being written is not cut off: it ends, or he stops it.
            Some(_) if self.around.exporting() => Err(Code::StillBusy),
            Some(back) => {
                // Unproved, so intake writes nothing; this only lets it finish what it holds.
                let _ = self.around.rest();
                self.hand_back(&back)
            }
            None => Err(Code::BackMissing),
        };
        match done {
            Ok(()) => self.around.exit(),
            Err(code) => {
                self.around.reopen();
                self.installing.store(false, Ordering::SeqCst);
                let mut inner = locked(&self.inner);
                (inner.code, inner.going) = (Some(code), false);
                inner.settle();
            }
        }
    }
}

/// The plain copy: `records.harvest` and, if present, its `-wal`, flushed and read back by size and
/// hash. The records are closed by then. The newest two copies are kept.
pub fn plain_copy(records: &Path, to: &Path) -> io::Result<()> {
    // Not `with_extension`: the name ends in a version.
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(".new");
    let new = to.with_file_name(name);
    if new.exists() {
        fs::remove_dir_all(&new)?;
    }
    fs::create_dir_all(&new)?;
    for file in ["records.harvest", "records.harvest-wal"] {
        let from = records.join(file);
        // Records that are gone have nothing to copy; one that cannot be looked at is a failure.
        if from.try_exists()? {
            let copy = new.join(file);
            fs::copy(&from, &copy)?;
            fs::OpenOptions::new().write(true).open(&copy)?.sync_all()?;
            if hash(&copy)? != hash(&from)? {
                return Err(io::Error::other("the copy differs"));
            }
        }
    }
    if to.exists() {
        fs::remove_dir_all(to)?;
    }
    fs::rename(&new, to)?;
    keep_two(to);
    Ok(())
}

fn hash(path: &Path) -> io::Result<(u64, [u8; 32])> {
    let mut file = fs::File::open(path)?;
    let (mut hash, mut length) = (Sha256::new(), 0);
    let mut block = vec![0; 64 * 1024];
    loop {
        match file.read(&mut block)? {
            0 => return Ok((length, hash.finalize().into())),
            n => {
                hash.update(&block[..n]);
                length += n as u64;
            }
        }
    }
}

/// Removes all copies but `newest` and the one before it. What will not go stays.
fn keep_two(newest: &Path) {
    let Some(Ok(entries)) = newest.parent().map(fs::read_dir) else { return };
    let mut older: Vec<_> = entries
        .flatten()
        .filter(|e| e.path() != newest && e.file_name().to_string_lossy().starts_with("before "))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    older.sort();
    older.reverse();
    for (_, path) in older.into_iter().skip(1) {
        let _ = fs::remove_dir_all(path);
    }
}

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "updates_hold_tests.rs"]
mod hold_tests;
