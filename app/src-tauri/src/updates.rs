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
    state::{Kept, State},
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
    NotInstalled, WentBack, BackMissing,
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
}

/// The rest of the app, as an update asks it. Every call waits until it is done.
pub trait Around: Send + Sync {
    /// The worker's screen. `None`: the worker is gone.
    fn screen(&self) -> Option<(worker::Screen, Option<worker::Code>)>;
    /// Intake takes nothing new and finishes what is in hand. `false`: not quiet in time.
    fn rest(&self) -> bool;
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
    /// Starts the installer. `false`: it did not start.
    fn start(&self, installer: &Path) -> bool;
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
enum Ask { Check, Install { copy_only: bool }, GoBack }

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
    /// The installer handed over: nobody may change it until the app has gone.
    held: Option<Held>,
}

impl Inner {
    fn busy(&self) -> bool {
        matches!(self.up, UpState::Checking | UpState::Downloading | UpState::BackingUp | UpState::Installing)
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
    format!("HARVEST {running} did not open properly last time. Nothing has been deleted. Go back to HARVEST {back}?")
}

pub fn missing(back: &Version) -> String {
    format!("The installer of HARVEST {back} is missing. Please call the person who looks after HARVEST.")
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
            drawn: None, looked: None, held: None,
        };
        Updater { parts, around, machine, clock, inner: Mutex::new(inner), installing, asks, asked: Mutex::new(asked) }
    }

    pub fn on(&self) -> bool { self.parts.on }

    fn save(&self, state: &State) -> io::Result<()> { self.parts.shelf.save(state) }

    /// The names in the folder, put right. What cannot be renamed now is tried at the next start.
    fn tidy(&self, state: &State) {
        let _ = self.parts.shelf.tidy(&self.parts.running, state);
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
        }
    }

    /// The start check, first thing in `setup`, before there is a web view. `false`: the installer
    /// of the version before has been started, and this program must end.
    pub fn at_start(&self) -> bool {
        if !self.parts.on {
            self.around.release();
            return true;
        }
        let running = self.parts.running.clone();
        let (started, unproved) = {
            let mut inner = locked(&self.inner);
            let started = start::on_start(&running, &mut inner.state);
            inner.code = match started {
                Started::NotInstalled { .. } => Some(Code::NotInstalled),
                Started::WentBack => Some(Code::WentBack),
                _ => None,
            };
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
                    Err(Code::BackMissing) => self.machine.tell(&missing(&back.version)),
                    Err(code) => locked(&self.inner).code = Some(code),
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
            let _ = self.save(&inner.state);
        }
        self.around.close();
        let failed = match self.parts.shelf.hold(back) {
            None => Code::BackMissing,
            Some(held) if self.machine.start(held.path()) => {
                locked(&self.inner).held = Some(held);
                return Ok(());
            }
            Some(_) => Code::InstallerBlocked,
        };
        let mut inner = locked(&self.inner);
        start::try_again(&mut inner.state);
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

    /// "Update now" for the version shown. `None`: it is not the one offered.
    pub fn install(&self, version: &str, copy_only: bool) -> Option<Updates> {
        let busy_elsewhere = matches!(self.around.screen(), Some((_, Some(worker::Code::Busy))) | None);
        {
            let mut inner = locked(&self.inner);
            let offered = inner.offer.as_ref().is_some_and(|r| r.version.to_string() == version);
            if !self.parts.on || busy_elsewhere || inner.up != UpState::Ready || !offered {
                return None;
            }
            (inner.up, inner.percent, inner.code, inner.reason) = (UpState::Downloading, Some(0), None, None);
        }
        let _ = self.asks.send(Ask::Install { copy_only });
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
            (inner.up, inner.code) = (UpState::Installing, None);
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
            None => now.saturating_sub(drawn) >= FIRST_CHECK,
            Some(at) if now < at || now - at >= LOOK_EVERY => {
                inner.looked = Some(now);
                check_due(&inner.state, now)
            }
            Some(_) => false,
        }
    }

    /// One turn of the update thread: what was asked, or a check that is due. `false`: the end.
    pub fn turn(&self, wait: Duration) -> bool {
        let asked = locked(&self.asked).recv_timeout(wait);
        match asked {
            Ok(Ask::Check) => self.check(true),
            Ok(Ask::Install { copy_only }) => self.update(copy_only),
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
        locked(&self.inner).up = UpState::Checking;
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

    fn update(&self, copy_only: bool) {
        let Some(release) = locked(&self.inner).offer.clone() else { return };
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
            FetchError::Disk(_) => Code::DiskFull,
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
        fs::create_dir_all(folder).map_err(|_| Code::DiskFull)?;
        if self.machine.free(folder).is_some_and(|free| free < ROOM) {
            return Err(Code::DiskFull.into());
        }
        let new = self.fetch(release).map_err(|e| match e {
            FetchError::Offline | FetchError::Refused(_) | FetchError::Stopped => Code::Offline,
            FetchError::Disk(_) => Code::DiskFull,
            FetchError::WrongAddress | FetchError::TooBig | FetchError::Differs => Code::NotGenuine,
        })?;
        let back = self.way_back()?;

        self.installing.store(true, Ordering::SeqCst);
        self.show(UpState::BackingUp);
        if !self.around.rest() {
            return Err(Code::StillBusy.into());
        }
        let screen = self.around.screen().map(|(screen, _)| screen).ok_or(Code::BackupNeeded)?;
        match screen {
            worker::Screen::FirstRun => {}
            worker::Screen::Open if !copy_only => {
                self.around.backup().map_err(|why| Failed(Code::BackupNeeded, Some(why)))?;
            }
            _ => {
                let to = folder.join("internal").join(format!("before {}", self.parts.running));
                self.around.copy_records(&to).map_err(|e| match e.kind() {
                    io::ErrorKind::StorageFull => Code::DiskFull,
                    _ => Code::BackupNeeded,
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
            if self.save(&inner.state).is_err() {
                inner.state = before;
                return Err(Code::DiskFull.into());
            }
            (before, back)
        };
        if self.parts.shelf.move_up(&new, &back).is_err() {
            self.undo(before);
            return Err(Code::DiskFull.into());
        }
        self.around.close();
        // Held only now, under its final name: a held file cannot be renamed.
        match self.parts.shelf.hold(&new) {
            Some(held) if self.machine.start(held.path()) => {
                locked(&self.inner).held = Some(held);
                return Ok(());
            }
            _ => {}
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
                inner.code = Some(code);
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
