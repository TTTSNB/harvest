//! The intake of open records: what each thread does in a turn, what the page is told, and his
//! settings. A turn is one piece of work; the threads only take turns and wait. No turn holds a
//! lock that `status` needs while it touches a folder or a file.
use super::{
    backups::Backups,
    emptying::Emptying,
    locked,
    places::{self, Look, OnDisk},
    questions::Questions,
    read::{self, Pages, Reader},
    settings::{self, Folder, Settings},
    take::{self, Taken, Waits},
    Code, Shared,
};
use harvest_core::{slot::StoreId, sweep::{self, Sort, Stamp}};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, Arc, Condvar, Mutex},
    time::{Duration, Instant, UNIX_EPOCH},
};

const INBOX_EVERY: i64 = 10;
const WATCHED_EVERY: i64 = 30;
/// A file or a listing that takes longer is Google Drive not answering.
const SLOW: i64 = 120;
/// How long until a file that could not be read is asked for again.
const AGAIN: i64 = 600;
/// `seen` is written at most this often while a batch runs.
const SEEN_EVERY: i64 = 10;
/// The two threads of the watched folder.
pub const SLOTS: usize = 2;

pub type Folders = Box<dyn Fn(&Path, bool) -> Box<dyn Look> + Send + Sync>;
/// Folders on this computer.
pub fn on_disk() -> Folders { Box::new(|root, inbox| Box::new(OnDisk { root: root.to_path_buf(), inbox })) }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NotTaken { pub name: String, pub code: Code }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place { pub label: String, pub state: Code, pub waiting: u32 }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BackupState { pub label: Option<String>, pub code: Code, pub at: Option<i64>, pub late: bool, pub missing: u32 }
/// What the page is told once a second. `found`, `stored`, `read` and `repeated` count since the
/// queue was last empty.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
    pub found: u32,
    pub stored: u32,
    pub to_read: u32,
    pub read: u32,
    pub repeated: u32,
    /// Files of this batch are still to be taken in.
    pub adding: bool,
    pub now: Option<String>,
    pub not_taken: Vec<NotTaken>,
    pub questions: u32,
    pub inbox: Place,
    pub watched: Option<Place>,
    pub backup: BackupState,
    pub pause: Option<Code>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SettingsView {
    pub inbox: String,
    pub watched: Option<String>,
    pub paused: bool,
    pub backup: Option<String>,
    pub empty_inbox: bool,
    /// `settings_lost`.
    pub code: Option<Code>,
}

/// Which folder he chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Which { Inbox, Watched, Backup }

/// The last two names of a folder, never its path.
pub fn label(path: &Path) -> String {
    let names: Vec<String> = path.iter().map(|p| p.to_string_lossy().into_owned()).filter(|p| p != "/" && p != "\\").collect();
    names[names.len().saturating_sub(2)..].join(" \u{203a} ")
}

#[derive(Default)]
pub struct Counts {
    pub found: u32,
    pub stored: u32,
    pub to_read: u32,
    pub read: u32,
    pub repeated: u32,
    /// Files of the batch done with, taken in or not.
    handled: u32,
    pub questions: u32,
    /// What is dropped and not taken, by name.
    dropped: BTreeMap<String, Code>,
    /// Names that are not text, by folder.
    unnamed: HashMap<bool, Vec<String>>,
    /// Unnamed ones he has dismissed, while they are still listed.
    hidden: HashSet<String>,
    inbox_waiting: u32,
    inbox_state: Option<Code>,
}

impl Counts {
    /// The names of one folder that are not text, as last listed.
    fn listed(&mut self, inbox: bool, names: Vec<String>) {
        self.unnamed.insert(inbox, names);
        let unnamed = &self.unnamed;
        self.hidden.retain(|n| unnamed.values().flatten().any(|p| p.rsplit('/').next() == Some(n.as_str())));
    }
}

#[derive(Default)]
struct Watched {
    next: i64,
    queue: VecDeque<(String, Stamp)>,
    /// What each thread has in hand, a listing included, and since when.
    busy: [Option<(Option<String>, i64)>; SLOTS],
    /// Files that could not be read, and when to try again.
    drive: HashMap<String, i64>,
    state: Option<Code>,
    settling: u32,
    /// The folder was changed: what is in hand belongs to the old one.
    epoch: u32,
}

/// What a turn holds while it works, so that `rest` can wait for it.
struct Busy<'a>(&'a AtomicUsize);
impl<'a> Busy<'a> {
    fn on(count: &'a AtomicUsize) -> Busy<'a> {
        count.fetch_add(1, Ordering::SeqCst);
        Busy(count)
    }
}
impl Drop for Busy<'_> {
    fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); }
}

pub struct Intake {
    pub shared: Arc<Shared>,
    pub(super) settings: Mutex<Settings>,
    pub(super) lost: bool,
    pub(super) pages: Box<dyn Pages + Send + Sync>,
    folders: Folders,
    /// The records folder: no other place may lie in it or around it.
    pub(super) records: PathBuf,
    pub(super) counts: Mutex<Counts>,
    inbox_waits: Mutex<Waits>,
    inbox_next: Mutex<i64>,
    watched_waits: Mutex<Waits>,
    watched: Mutex<Watched>,
    /// Dropped files already taken in this run.
    handled: Mutex<HashSet<PathBuf>>,
    reader: Mutex<Reader>,
    pub(super) backups: Backups,
    pub(super) emptying: Emptying,
    pub(super) questions: Questions,
    busy: AtomicUsize,
    pub(super) resting: AtomicBool,
    closed: AtomicBool,
    wake: (Mutex<u64>, Condvar),
}

impl Intake {
    /// The intake of records that have just opened. `inbox`: the folder to make and use when none
    /// has been chosen.
    pub fn open(shared: Arc<Shared>, records: &Path, id: StoreId, inbox: Option<&Path>, pages: Box<dyn Pages + Send + Sync>, folders: Folders) -> Arc<Intake> {
        let (mut kept, lost) = settings::load(&shared.docs);
        if kept.inbox.is_none() {
            // One that cannot be made shows as missing.
            if let Some(path) = inbox.filter(|p| fs::create_dir_all(p).is_ok()) {
                kept.inbox = settings::place(path, &[records]).ok();
                let _ = settings::save(&shared.docs, &kept);
            }
        }
        Arc::new(Intake {
            shared, lost, pages, folders, records: records.to_path_buf(), settings: Mutex::new(kept),
            counts: Mutex::default(), inbox_waits: Mutex::default(), inbox_next: Mutex::new(0), watched_waits: Mutex::default(),
            watched: Mutex::default(), handled: Mutex::default(), reader: Mutex::default(), backups: Backups::new(id), emptying: Emptying::default(),
            questions: Questions::default(), busy: AtomicUsize::new(0), resting: AtomicBool::new(false), closed: AtomicBool::new(false),
            wake: (Mutex::new(0), Condvar::new()),
        })
    }

    /// The first thing: orphans are adopted, missing documents noted and questions counted.
    pub fn start(&self) {
        take::start(&self.shared);
        self.recount();
    }

    /// Whether a turn may do anything.
    pub(super) fn may_work(&self) -> bool {
        !self.resting.load(Ordering::SeqCst) && self.shared.desk.ready() && self.shared.trouble().is_none()
    }

    /// A new batch starts the counts again.
    fn found(&self, files: usize) {
        if files == 0 { return; }
        let idle = self.busy.load(Ordering::SeqCst) <= 1 && locked(&self.watched).queue.is_empty();
        let mut counts = locked(&self.counts);
        if idle && counts.to_read == 0 {
            (counts.found, counts.stored, counts.read, counts.repeated, counts.handled) = (0, 0, 0, 0, 0);
        }
        counts.found = counts.found.saturating_add(u32::try_from(files).unwrap_or(u32::MAX));
    }
    fn counted(&self, taken: Taken) {
        let mut counts = locked(&self.counts);
        // One that stopped intake is still to be taken in.
        if !matches!(taken, Taken::Halt(_)) { counts.handled = counts.handled.saturating_add(1); }
        match taken {
            Taken::Stored(_) => {
                counts.stored += 1;
                counts.to_read += 1;
            }
            Taken::Here(_) => counts.repeated += 1,
            _ => {}
        }
        drop(counts);
        if matches!(taken, Taken::Stored(_)) { self.nudge(); }
    }

    fn save_seen(&self) {
        // `seen` only saves reading: a failure costs a second look.
        let _ = settings::save_seen(&self.shared.docs, &locked(&self.shared.seen));
    }

    /// The inbox and what was dropped. `false`: nothing was done.
    pub fn turn_inbox(&self) -> bool {
        if !self.may_work() { return false; }
        let now = self.shared.now();
        {
            let mut next = locked(&self.inbox_next);
            if now < *next { return false; }
            *next = now + INBOX_EVERY;
        }
        let _busy = Busy::on(&self.busy);
        let inbox = locked(&self.settings).inbox.clone();
        if let Some(root) = inbox {
            let folder = (self.folders)(&root, true);
            let plan = take::plan(&self.shared, Folder::Inbox, &*folder, &self.inbox_waits);
            {
                let mut counts = locked(&self.counts);
                (counts.inbox_waiting, counts.inbox_state) = (plan.waiting, plan.state);
                counts.listed(true, plan.unnamed);
            }
            self.found(plan.due.len());
            let mut saved = now;
            let any = !plan.due.is_empty();
            for (path, stamp) in plan.due {
                if !self.may_work() { break; }
                let taken = take::take(&self.shared, &*folder, &path, Some(stamp), &self.inbox_waits);
                take::note(&self.shared, Folder::Inbox, &path, stamp, taken);
                self.counted(taken);
                if self.shared.now() - saved >= SEEN_EVERY {
                    self.save_seen();
                    saved = self.shared.now();
                }
            }
            if any { self.save_seen(); }
        }
        self.dropped();
        *locked(&self.shared.in_hand) = None;
        true
    }

    /// Files and folders dropped on the window or chosen, until each has been taken in.
    fn dropped(&self) {
        let entries = locked(&self.shared.seen).dropped.clone();
        if entries.is_empty() { return; }
        let waits = Mutex::new(Waits::default());
        let mut finished = Vec::new();
        for entry in &entries {
            if !self.may_work() { break; }
            let Ok(found) = fs::symlink_metadata(entry) else {
                finished.push(entry.clone());
                continue;
            };
            let (root, files, mut all) = if found.is_dir() {
                let folder = (self.folders)(entry, false);
                let Ok(listing) = sweep::walk(|at| folder.list(at)) else { continue };
                for name in listing.unnamed { locked(&self.counts).dropped.insert(name, Code::BadName); }
                (entry.clone(), listing.files, listing.complete)
            } else {
                let parent = entry.parent().map_or_else(PathBuf::new, Path::to_path_buf);
                let (name, text) = places::named(entry.file_name().unwrap_or_default().to_owned());
                let sort = if found.is_file() { Sort::File } else { Sort::Link };
                if !text {
                    locked(&self.counts).dropped.insert(name, Code::BadName);
                    finished.push(entry.clone());
                    continue;
                }
                let stamp = Stamp { size: found.len(), changed: changed(&found) };
                let files = if sweep::passed_over(&name, sort) { Vec::new() } else { vec![(name, stamp)] };
                (parent, files, true)
            };
            let folder = (self.folders)(&root, false);
            let handled = |path: &str| locked(&self.handled).contains(&root.join(path));
            let new: Vec<(String, Stamp)> = files.into_iter().filter(|f| !handled(&f.0)).collect();
            let now = self.shared.now();
            let ready: Vec<&(String, Stamp)> = new.iter().filter(|f| sweep::settled(f.1.changed / 1_000_000_000, now)).collect();
            all &= ready.len() == new.len();
            self.found(ready.len());
            for (path, _) in ready {
                let taken = take::take(&self.shared, &*folder, path, None, &waits);
                self.counted(taken);
                let name = path.rsplit('/').next().unwrap_or(path).to_owned();
                match taken {
                    Taken::Stored(_) | Taken::Here(_) => { locked(&self.counts).dropped.remove(&name); }
                    Taken::Not(code) => { locked(&self.counts).dropped.insert(name, code); }
                    _ => {}
                }
                if matches!(taken, Taken::Stored(_) | Taken::Here(_)) || matches!(taken, Taken::Not(c) if c != Code::InUse) {
                    locked(&self.handled).insert(root.join(path));
                } else {
                    all = false;
                }
            }
            if all { finished.push(entry.clone()); }
        }
        if finished.is_empty() { return; }
        // Dropping it again later takes it again.
        locked(&self.handled).retain(|p| !finished.iter().any(|f| p.starts_with(f)));
        locked(&self.shared.seen).dropped.retain(|d| !finished.contains(d));
        self.save_seen();
    }

    /// Takes dropped or chosen files; they are kept until taken in.
    pub fn add(&self, paths: Vec<PathBuf>) {
        {
            let mut seen = locked(&self.shared.seen);
            for path in paths {
                let real = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                if !seen.was_dropped.contains(&real) { seen.was_dropped.push(real); }
                if !seen.dropped.contains(&path) { seen.dropped.push(path); }
            }
        }
        self.save_seen();
        *locked(&self.inbox_next) = 0;
        self.nudge();
    }

    /// One thread's turn at the watched folder: list it, or take one file.
    pub fn turn_watched(&self, slot: usize) -> bool {
        if !self.may_work() { return false; }
        let (root, paused) = {
            let settings = locked(&self.settings);
            (settings.watched.clone(), settings.paused)
        };
        let Some(root) = root.filter(|_| !paused) else { return false };
        let now = self.shared.now();
        let (job, epoch) = {
            let mut watched = locked(&self.watched);
            let job = match watched.queue.pop_front() {
                Some(file) => Some(file),
                // One thread lists at a time.
                None if now >= watched.next && !watched.busy.iter().flatten().any(|b| b.0.is_none()) => {
                    watched.next = now + WATCHED_EVERY;
                    None
                }
                None => return false,
            };
            watched.busy[slot] = Some((job.as_ref().map(|f| f.0.clone()), now));
            (job, watched.epoch)
        };
        let _busy = Busy::on(&self.busy);
        let folder = (self.folders)(&root, false);
        match job {
            None => self.list_watched(&*folder, epoch),
            Some((path, stamp)) => {
                let taken = take::take(&self.shared, &*folder, &path, Some(stamp), &self.watched_waits);
                let mut watched = locked(&self.watched);
                if watched.epoch == epoch {
                    if taken == Taken::Unread {
                        watched.drive.insert(path.clone(), self.shared.now() + AGAIN);
                    } else {
                        watched.drive.remove(&path);
                    }
                    take::note(&self.shared, Folder::Watched, &path, stamp, taken);
                }
                let last = watched.queue.is_empty();
                drop(watched);
                self.counted(taken);
                if last || self.shared.now() % SEEN_EVERY == 0 { self.save_seen(); }
                *locked(&self.shared.in_hand) = None;
            }
        }
        locked(&self.watched).busy[slot] = None;
        true
    }

    fn list_watched(&self, folder: &dyn Look, epoch: u32) {
        let plan = take::plan(&self.shared, Folder::Watched, folder, &self.watched_waits);
        let now = self.shared.now();
        let due = {
            let mut watched = locked(&self.watched);
            if watched.epoch != epoch { return; }
            (watched.state, watched.settling) = (plan.state, plan.waiting);
            if plan.state == Some(Code::FolderMissing) { return; }
            let busy: Vec<String> = watched.busy.iter().flatten().filter_map(|b| b.0.clone()).collect();
            let due: VecDeque<(String, Stamp)> = plan.due.into_iter()
                .filter(|f| !busy.contains(&f.0) && watched.drive.get(&f.0).is_none_or(|at| *at <= now))
                .collect();
            let new = due.iter().filter(|f| !watched.drive.contains_key(&f.0)).count();
            watched.queue = due;
            new
        };
        locked(&self.counts).listed(false, plan.unnamed);
        self.found(due);
    }

    /// Reads one document. `false`: there was nothing to read.
    pub fn turn_reader(&self) -> bool {
        if !self.may_work() || !self.pages.works() { return false; }
        let _busy = Busy::on(&self.busy);
        let mut reader = locked(&self.reader);
        let read = reader.step(&self.shared, &*self.pages);
        let pending = u32::try_from(reader.pending()).unwrap_or(u32::MAX);
        drop(reader);
        {
            let mut counts = locked(&self.counts);
            counts.to_read = pending;
            if read { counts.read += 1; }
        }
        if read { self.recount(); }
        read
    }

    /// What passes with time: a read that lasts too long is marked.
    pub fn tick(&self) {
        read::stuck(&self.shared);
    }

    pub fn status(&self) -> Status {
        let stuck = read::stuck(&self.shared);
        let now = self.shared.now();
        let settings = locked(&self.settings).clone();
        let watched = {
            let watched = locked(&self.watched);
            let slow = |b: &Option<(Option<String>, i64)>| b.as_ref().is_some_and(|b| now - b.1 > SLOW);
            let waiting = watched.drive.len() + watched.busy.iter().filter(|b| slow(b) && b.as_ref().is_some_and(|b| b.0.is_some())).count();
            settings.watched.as_deref().map(|path| {
                let state = match watched.state {
                    _ if settings.paused => Code::Paused,
                    _ if watched.busy.iter().all(slow) => Code::DriveSlow,
                    Some(state) => state,
                    None if waiting > 0 => Code::DriveWaiting,
                    None => Code::Watching,
                };
                let count = if state == Code::DriveWaiting { waiting } else { watched.settling as usize + watched.queue.len() };
                Place { label: label(path), state, waiting: u32::try_from(count).unwrap_or(u32::MAX) }
            })
        };
        let backup = self.backups.state(&self.shared, &settings);
        let trouble = self.shared.trouble();
        let not_taken = self.not_taken();
        let counts = locked(&self.counts);
        Status {
            found: counts.found,
            stored: counts.stored,
            to_read: counts.to_read,
            read: counts.read,
            repeated: counts.repeated,
            adding: counts.handled < counts.found,
            now: locked(&self.shared.in_hand).clone(),
            not_taken,
            questions: counts.questions,
            inbox: Place {
                label: settings.inbox.as_deref().map(label).unwrap_or_default(),
                state: match counts.inbox_state {
                    Some(state) => state,
                    None if settings.inbox.is_none() => Code::FolderMissing,
                    None => Code::Watching,
                },
                waiting: counts.inbox_waiting,
            },
            watched,
            backup,
            pause: trouble.or((stuck || !self.pages.works()).then_some(Code::ReaderStuck)).or(self.lost.then_some(Code::SettingsLost)),
        }
    }

    fn not_taken(&self) -> Vec<NotTaken> {
        let mut out: Vec<NotTaken> = Vec::new();
        {
            let seen = locked(&self.shared.seen);
            for folder in [Folder::Inbox, Folder::Watched] {
                for (path, file) in seen.folder(folder) {
                    if let (settings::Outcome::NotTaken(code), false) = (&file.outcome, file.dismissed) {
                        let code = *code;
                        out.push(NotTaken { name: path.rsplit('/').next().unwrap_or(path).to_owned(), code });
                    }
                }
            }
        }
        let counts = locked(&self.counts);
        out.extend(counts.dropped.iter().map(|(name, code)| NotTaken { name: name.clone(), code: *code }));
        for path in counts.unnamed.values().flatten() {
            let name = path.rsplit('/').next().unwrap_or(path).to_owned();
            if !counts.hidden.contains(&name) { out.push(NotTaken { name, code: Code::BadName }); }
        }
        for path in self.emptying.refused() {
            out.push(NotTaken { name: path.rsplit('/').next().unwrap_or(&path).to_owned(), code: Code::BinRefused });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// He has read why a file was not taken. It is listed again if it is offered again.
    pub fn dismiss(&self, name: &str, code: Code) {
        if code == Code::BinRefused { return self.emptying.dismiss(name); }
        {
            let mut seen = locked(&self.shared.seen);
            for folder in [Folder::Inbox, Folder::Watched] {
                for (path, file) in seen.folder_mut(folder) {
                    if file.outcome == settings::Outcome::NotTaken(code) && path.rsplit('/').next() == Some(name) {
                        file.dismissed = true;
                    }
                }
            }
        }
        self.save_seen();
        let mut counts = locked(&self.counts);
        if counts.dropped.get(name) == Some(&code) { counts.dropped.remove(name); }
        if code == Code::BadName { counts.hidden.insert(name.to_owned()); }
    }

    /// Looks at the folders at once.
    pub fn look_now(&self) {
        *locked(&self.inbox_next) = 0;
        {
            let mut watched = locked(&self.watched);
            watched.next = 0;
            watched.drive.values_mut().for_each(|at| *at = 0);
        }
        self.nudge();
    }

    pub fn settings(&self) -> SettingsView {
        let s = locked(&self.settings);
        SettingsView {
            inbox: s.inbox.as_deref().map(label).unwrap_or_default(),
            watched: s.watched.as_deref().map(label),
            paused: s.paused,
            backup: s.backup.as_deref().map(label),
            empty_inbox: s.empty_inbox,
            code: self.lost.then_some(Code::SettingsLost),
        }
    }

    /// Changes the settings and keeps them.
    pub(super) fn change(&self, change: impl FnOnce(&mut Settings)) -> Result<SettingsView, Code> {
        {
            let mut settings = locked(&self.settings);
            change(&mut settings);
            settings::save(&self.shared.docs, &settings).map_err(|e| match e {
                harvest_core::docs::DocError::Full => Code::DiskFull,
                _ => Code::Io,
            })?;
        }
        self.nudge();
        Ok(self.settings())
    }

    /// The folder he chose for this use.
    ///
    /// # Errors
    /// `place_unusable` or `place_overlap`.
    pub fn choose(&self, which: Which, chosen: &Path) -> Result<SettingsView, Code> {
        let now = locked(&self.settings).clone();
        let mut others = vec![self.records.as_path()];
        let places = [(Which::Inbox, &now.inbox), (Which::Watched, &now.watched), (Which::Backup, &now.backup)];
        others.extend(places.iter().filter(|p| p.0 != which).filter_map(|p| p.1.as_deref()));
        let found = settings::place(chosen, &others)?;
        match which {
            Which::Inbox => {
                if now.inbox.as_ref() != Some(&found) { locked(&self.shared.seen).folder_mut(Folder::Inbox).clear(); }
                *locked(&self.inbox_waits) = Waits::default();
                *locked(&self.inbox_next) = 0;
                self.save_seen();
                self.change(|s| s.inbox = Some(found))
            }
            Which::Watched => {
                if now.watched.as_ref() != Some(&found) { self.drop_watched(); }
                self.change(|s| (s.watched, s.paused) = (Some(found), false))
            }
            Which::Backup => {
                self.backups.forget();
                self.change(|s| (s.backup, s.good, s.next) = (Some(found), None, String::new()))
            }
        }
    }
    /// What was known of the watched folder goes with it.
    fn drop_watched(&self) {
        {
            let mut watched = locked(&self.watched);
            let (epoch, busy) = (watched.epoch.wrapping_add(1), std::mem::take(&mut watched.busy));
            *watched = Watched { epoch, busy, ..Watched::default() };
        }
        *locked(&self.watched_waits) = Waits::default();
        locked(&self.shared.seen).folder_mut(Folder::Watched).clear();
        self.save_seen();
    }
    pub fn forget_watched(&self) -> Result<SettingsView, Code> {
        self.drop_watched();
        self.change(|s| (s.watched, s.paused) = (None, false))
    }
    pub fn set_paused(&self, paused: bool) -> Result<SettingsView, Code> {
        self.change(|s| s.paused = paused)
    }
    pub fn set_empty_inbox(&self, on: bool) -> Result<SettingsView, Code> {
        self.change(|s| s.empty_inbox = on)
    }

    /// For the updater: nothing new is taken, and what is in hand is finished. `false`: not quiet
    /// within `longest`.
    #[allow(dead_code)] // Only an updater calls this, and there is none yet.
    pub fn rest(&self, longest: Duration) -> bool {
        self.resting.store(true, Ordering::SeqCst);
        let began = Instant::now();
        while self.busy.load(Ordering::SeqCst) > 0 {
            if began.elapsed() >= longest { return false; }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }
    /// The update did not happen: work goes on.
    #[allow(dead_code)] // As `rest`.
    pub fn resume(&self) {
        self.resting.store(false, Ordering::SeqCst);
        self.nudge();
    }
    /// An ordinary close: the read in hand does not count against its file.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        self.resting.store(true, Ordering::SeqCst);
        read::close(&self.shared);
        self.nudge();
    }

    /// Wakes the threads.
    pub fn nudge(&self) {
        *locked(&self.wake.0) += 1;
        self.wake.1.notify_all();
    }
    /// Takes turns until the app closes, waiting while there is nothing to do.
    fn run(&self, turn: impl Fn() -> bool) {
        while !self.closed.load(Ordering::SeqCst) {
            let before = *locked(&self.wake.0);
            if !turn() {
                let guard = locked(&self.wake.0);
                if *guard == before {
                    drop(self.wake.1.wait_timeout(guard, Duration::from_secs(1)));
                }
            }
        }
    }

    /// One thread for the inbox, two for the watched folder, one reader, and one for backups and
    /// the Recycle Bin.
    pub fn spawn(self: &Arc<Intake>) -> Vec<std::thread::JoinHandle<()>> {
        let thread = |work: fn(&Intake)| {
            let intake = Arc::clone(self);
            std::thread::spawn(move || work(&intake))
        };
        vec![
            thread(|i| {
                // Before anything is taken in: the records may not yet be writable.
                while !i.shared.desk.ready() && !i.closed.load(Ordering::SeqCst) { std::thread::sleep(Duration::from_millis(100)); }
                if !i.closed.load(Ordering::SeqCst) { i.start(); }
                i.run(|| {
                    i.tick();
                    i.turn_inbox()
                });
            }),
            thread(|i| i.run(|| i.turn_watched(0))),
            thread(|i| i.run(|| i.turn_watched(1))),
            thread(|i| i.run(|| i.turn_reader())),
            thread(|i| i.run(|| {
                let made = i.turn_backup();
                i.turn_bin() || made
            })),
        ]
    }
}

/// Time changed, in nanoseconds since 1970.
fn changed(m: &fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
}
