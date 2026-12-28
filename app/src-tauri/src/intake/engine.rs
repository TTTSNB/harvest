//! The intake of open records: what each thread does in a turn, what the page is told, and his
//! settings. A turn is one piece of work; the threads only take turns and wait. No turn holds a
//! lock that `status` needs while it touches a folder or a file.
use super::{
    backups::{Backups, Checked},
    emptying::Emptying,
    locked,
    places::{self, Look, OnDisk},
    questions::Questions,
    read::{self, Pages, Reader},
    settings::{self, Folder, Settings},
    take::{self, Taken, Waits},
    Code, Shared,
};
use crate::exporting::files::{self, Pc, System};
use harvest_core::{slot::StoreId, sweep::{self, Sort, Stamp}};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    fs,
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Component, Path, PathBuf},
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
/// A file that cannot be taken is told of after this long.
const TOLD: i64 = 60;
/// Where a file that cannot be taken was met.
const INBOX: u8 = 0;
const DROPPED: u8 = 1;

pub type Folders = Box<dyn Fn(&Path, bool) -> Box<dyn Look> + Send + Sync>;
/// Folders on this computer.
pub fn on_disk() -> Folders { Box::new(|root, inbox| Box::new(OnDisk { root: root.to_path_buf(), inbox })) }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NotTaken {
    pub name: String,
    pub code: Code,
    /// For something dropped or chosen that stays on the list: what "Dismiss" sends back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dismiss: Option<String>,
    /// Where "Dismiss" gives up more than this line: the dropped folder that goes with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}
/// Stands for a dropped path, which the page is never given.
pub fn token(path: &Path) -> String {
    Sha256::digest(path.to_string_lossy().as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}
// The same for what did not come by a path of its own.
fn seen_token(folder: Folder, path: &str) -> String { token(Path::new(&format!("seen {folder:?}/{path}"))) }
fn dropped_token(name: &str) -> String { token(Path::new(&format!("dropped {name}"))) }
fn unnamed_token(path: &str) -> String { token(Path::new(&format!("unnamed {path}"))) }
pub(super) fn bin_token(path: &str) -> String { token(Path::new(&format!("bin {path}"))) }
fn last(path: &str) -> String { path.rsplit('/').next().unwrap_or(path).to_owned() }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place { pub label: String, pub state: Code, pub waiting: u32 }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BackupState {
    pub label: Option<String>,
    pub code: Code,
    pub at: Option<i64>,
    pub late: bool,
    pub missing: u32,
    /// What the last check found, if it ended without a fault. It stays until another check ends, another
    /// place is chosen, or a backup shows that the newest copy opens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<Checked>,
}
/// What the page is told once a second. `found`, `stored`, `read` and `repeated` count since the
/// queue was last empty.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
    pub found: u32,
    pub stored: u32,
    pub to_read: u32,
    pub read: u32,
    pub repeated: u32,
    /// Goes up when a paper was read or its accounts were compared, and never starts again: a paper read between two
    /// looks of the page leaves every other count as it was.
    pub changes: u32,
    /// Files of this batch are still to be taken in.
    pub adding: bool,
    pub now: Option<String>,
    pub not_taken: Vec<NotTaken>,
    pub questions: u32,
    /// Past workbooks still to be read: "Reading your workbooks".
    pub workbooks: u32,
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
    /// Who copies the inbox to the internet, if anyone (`exporting::files::copied_by`).
    pub inbox_cloud: Option<&'static str>,
    /// `settings_lost`, `inbox_moved`.
    pub code: Option<Code>,
}

/// What choosing a folder came to.
#[derive(Debug, Clone, PartialEq)]
pub enum Chosen {
    Done(SettingsView),
    Refused(Code),
    /// The inbox would be copied to the internet by this service: he is asked, and `choose_pending` is his yes.
    Asked(&'static str),
}

/// What the places after a restore are made of, taken at once (W5-first-start 10 A).
#[derive(Debug, Clone)]
pub struct RestorePlan {
    /// The records, the inbox and the exports, which no place may lie in or around.
    pub kept: Vec<PathBuf>,
    pub inbox: Option<PathBuf>,
    pub exports: Option<PathBuf>,
    pub watched: Option<PathBuf>,
    pub backup: Option<PathBuf>,
    /// The number of this PC's recovery sheet.
    pub sheet: String,
}

/// Backups that wait: until a time, for a restore that has not yet marked the files it stands on, or until he chooses the place again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Hold {
    #[default]
    Free,
    Until(Instant),
    Run,
}

/// What "Use my Google Drive" asks of the settings, taken at once.
#[derive(Debug, Clone)]
pub struct DrivePlan {
    /// A backup place is set already.
    pub backup_set: bool,
    /// The papers folder he chose in Settings, if any: it stays.
    pub watched: Option<PathBuf>,
    /// The inbox and the folder of exports he chose, as they were when the plan was taken.
    pub inbox: Option<PathBuf>,
    pub exports: Option<PathBuf>,
    /// The records, the inbox and the exports, which no new folder may lie in or around.
    pub kept: Vec<PathBuf>,
    /// A restore ended the first steps on this run, and the end could not be kept: no folder is made.
    pub restored: bool,
    /// The number of this PC's recovery sheet.
    pub sheet: String,
}

/// Which folder he chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Which { Inbox, Watched, Backup, Exports }

/// The last two names of a folder, never its path, and never a drive's letter.
pub fn label(path: &Path) -> String {
    let names: Vec<String> = path.components()
        .filter_map(|c| if let Component::Normal(name) = c { Some(name.to_string_lossy().into_owned()) } else { None })
        .collect();
    // The top of a drive has no name of its own.
    if names.is_empty() { return "Whole drive".to_owned(); }
    names[names.len().saturating_sub(2)..].join(" \u{203a} ")
}

#[derive(Default)]
pub struct Counts {
    pub found: u32,
    pub stored: u32,
    pub to_read: u32,
    pub read: u32,
    pub repeated: u32,
    /// See `Status::changes`.
    changes: u32,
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
    /// Files that cannot be taken yet, by where they were met and their path: why, and since when.
    stalled: BTreeMap<(u8, String), (Code, i64)>,
    /// Dropped entries that are not there or cannot be listed whole, and since when.
    away: BTreeMap<PathBuf, i64>,
}

impl Counts {
    /// The names of one folder that are not text, as last listed.
    fn listed(&mut self, inbox: bool, names: Vec<String>) {
        self.unnamed.insert(inbox, names);
        let unnamed = &self.unnamed;
        self.hidden.retain(|h| unnamed.values().flatten().any(|p| p == h));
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
    /// The newest listing begun: one that comes back after it says nothing.
    listing: u32,
}

/// What a turn holds while it works, so that `rest` can wait for it.
pub(super) struct Busy<'a>(&'a AtomicUsize);
impl<'a> Busy<'a> {
    pub(super) fn on(count: &'a AtomicUsize) -> Busy<'a> {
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
    pub(super) lost: AtomicBool,
    /// The settings could not be read: nothing is written over them until they have been.
    unread: AtomicBool,
    /// The inbox to make when none has been chosen.
    inbox: Option<PathBuf>,
    /// Where the inbox of Documents would be now. Windows moves Documents into OneDrive when it is switched on for it.
    documents_inbox: Mutex<Option<PathBuf>>,
    /// A folder in a cloud that he was asked about: the page holds no path, so his "use it anyway" finds it here.
    pending: Mutex<Option<PathBuf>>,
    /// Dropped files with a time ahead of the clock: what was seen of each, and when.
    ahead: Mutex<HashMap<PathBuf, (Stamp, i64)>>,
    /// Turns begun and not ended, which `rest` waits for.
    pub(super) turning: AtomicUsize,
    /// A thread met a panic outside any one file.
    pub(super) hurt: AtomicBool,
    aside: AtomicBool,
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
    /// An export is running: an update waits for it (W3-export section 10).
    exporting: AtomicBool,
    pub(super) resting: AtomicBool,
    /// Whether backups wait, for a restore that is not yet in order.
    backup_hold: Mutex<Hold>,
    closed: AtomicBool,
    /// A restore ended the first steps on this run, and the end could not be kept.
    first_held: AtomicBool,
    wake: (Mutex<u64>, Condvar),
}

impl Intake {
    /// The intake of records that have just opened. `inbox`: the folder to make and use when none
    /// has been chosen.
    pub fn open(shared: Arc<Shared>, records: &Path, id: StoreId, inbox: Option<&Path>, pages: Box<dyn Pages + Send + Sync>, folders: Folders) -> Arc<Intake> {
        let (kept, lost, unread) = match settings::load(&shared.docs) {
            Ok(kept) => (kept, false, false),
            Err(settings::Kept::Damaged) => (Settings::default(), true, false),
            Err(settings::Kept::Unreadable) => (Settings::default(), false, true),
        };
        let intake = Arc::new(Intake {
            shared, pages, folders, records: records.to_path_buf(), settings: Mutex::new(kept),
            lost: AtomicBool::new(lost), unread: AtomicBool::new(unread), inbox: inbox.map(Path::to_path_buf), documents_inbox: Mutex::default(), pending: Mutex::default(),
            ahead: Mutex::default(), turning: AtomicUsize::new(0), hurt: AtomicBool::new(false), aside: AtomicBool::new(false),
            counts: Mutex::default(), inbox_waits: Mutex::default(), inbox_next: Mutex::new(0), watched_waits: Mutex::default(),
            watched: Mutex::default(), handled: Mutex::default(), reader: Mutex::default(), backups: Backups::new(id), emptying: Emptying::default(),
            questions: Questions::default(), busy: AtomicUsize::new(0), exporting: AtomicBool::new(false), resting: AtomicBool::new(false), backup_hold: Mutex::default(), closed: AtomicBool::new(false), first_held: AtomicBool::new(false),
            wake: (Mutex::new(0), Condvar::new()),
        });
        // Before anything can be written over them.
        if lost { intake.keep_aside("settings.sealed"); }
        intake.keep_lost_list();
        if !unread { intake.default_inbox(); }
        intake
    }

    /// A copy of a file that cannot be made out, beside it.
    fn keep_aside(&self, name: &str) {
        let _ = fs::copy(self.records.join(name), self.records.join(format!("{name}.{}.aside", self.shared.now())));
    }
    fn keep_lost_list(&self) {
        if self.shared.seen_lost.load(Ordering::SeqCst) && !self.aside.swap(true, Ordering::SeqCst) {
            self.keep_aside("seen.sealed");
        }
    }
    fn default_inbox(&self) {
        let mut settings = locked(&self.settings);
        if settings.inbox.is_some() { return; }
        // One that cannot be made shows as missing.
        if let Some(path) = self.inbox.as_deref().filter(|p| fs::create_dir_all(p).is_ok()) {
            settings.inbox = settings::place(path, &[&self.records]).ok();
            let _ = settings::save(&self.shared.docs, &settings);
        }
    }
    /// Another try at what could not be read.
    fn reload(&self) {
        self.shared.reload_seen();
        self.keep_lost_list();
        if !self.unread.load(Ordering::SeqCst) { return; }
        match settings::load(&self.shared.docs) {
            Ok(kept) => {
                *locked(&self.settings) = kept;
                self.unread.store(false, Ordering::SeqCst);
                self.default_inbox();
            }
            Err(settings::Kept::Damaged) => {
                self.keep_aside("settings.sealed");
                self.lost.store(true, Ordering::SeqCst);
                self.unread.store(false, Ordering::SeqCst);
                self.default_inbox();
            }
            Err(settings::Kept::Unreadable) => {}
        }
    }
    /// Nothing of his settings is changed while they have not been read.
    fn writable_settings(&self) -> Result<(), Code> {
        self.reload();
        if self.unread.load(Ordering::SeqCst) { Err(Code::Io) } else { Ok(()) }
    }

    /// Notes a file that could not be taken, or forgets the note.
    pub(super) fn stall(&self, area: u8, path: &str, taken: Taken) {
        let code = match taken {
            Taken::Not(Code::InUse) | Taken::Later => Some(Code::InUse),
            Taken::Unread => Some(Code::Unreadable),
            _ => None,
        };
        let now = self.shared.now();
        let mut counts = locked(&self.counts);
        let key = (area, path.to_owned());
        match code {
            Some(code) => counts.stalled.entry(key).or_insert((code, now)).0 = code,
            None => { counts.stalled.remove(&key); }
        }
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

    pub(super) fn save_seen(&self) {
        self.shared.save_seen(&locked(&self.shared.seen));
    }

    /// The inbox and what was dropped. `false`: nothing was done.
    pub fn turn_inbox(&self) -> bool {
        let _turning = Busy::on(&self.turning);
        if !self.may_work() { return false; }
        let now = self.shared.now();
        {
            let mut next = locked(&self.inbox_next);
            if now < *next { return false; }
            *next = now + INBOX_EVERY;
        }
        let _busy = Busy::on(&self.busy);
        self.reload();
        let inbox = locked(&self.settings).inbox.clone();
        if let Some(root) = inbox {
            let folder = (self.folders)(&root, true);
            let plan = take::plan(&self.shared, Folder::Inbox, &*folder, &self.inbox_waits);
            let fresh = {
                let mut counts = locked(&self.counts);
                if let Some(listed) = &plan.listed {
                    counts.stalled.retain(|(area, path), _| *area != INBOX || listed.contains(path));
                }
                // A file that has been met and not taken waits; it is not found again.
                let fresh = plan.due.iter().filter(|f| !counts.stalled.contains_key(&(INBOX, f.0.clone()))).count();
                let again = u32::try_from(plan.due.len() - fresh).unwrap_or(u32::MAX);
                (counts.inbox_waiting, counts.inbox_state) = (plan.waiting.saturating_add(again), plan.state);
                counts.listed(true, plan.unnamed);
                fresh
            };
            self.found(fresh);
            let mut saved = now;
            let any = !plan.due.is_empty();
            for (path, stamp) in plan.due {
                if !self.may_work() { break; }
                let taken = take::take(&self.shared, &*folder, &path, Some(stamp), &self.inbox_waits);
                take::note(&self.shared, Folder::Inbox, &path, stamp, taken);
                self.emptying.forget(&path);
                self.stall(INBOX, &path, taken);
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
            // Not there may mean not there yet: it stays, and he can dismiss it.
            let Ok(found) = fs::symlink_metadata(entry) else {
                self.away(entry);
                continue;
            };
            let (root, files, mut all) = if found.is_dir() {
                let folder = (self.folders)(entry, false);
                let Ok(listing) = sweep::walk(|at| folder.list(at)) else {
                    self.away(entry);
                    continue;
                };
                for name in listing.unnamed { locked(&self.counts).dropped.insert(name, Code::BadName); }
                if listing.too_many {
                    // There will never be more of it: he is told, and what was listed is taken.
                    let name = entry.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    locked(&self.counts).dropped.insert(name, Code::TooManyFiles);
                }
                let whole = listing.complete || listing.too_many;
                if whole { locked(&self.counts).away.remove(entry); } else { self.away(entry); }
                (entry.clone(), listing.files, whole)
            } else {
                let parent = entry.parent().map_or_else(PathBuf::new, Path::to_path_buf);
                let (name, text) = places::named(entry.file_name().unwrap_or_default().to_owned());
                let sort = if found.is_file() { Sort::File } else { Sort::Link };
                if !text {
                    locked(&self.counts).dropped.insert(name, Code::BadName);
                    finished.push(entry.clone());
                    continue;
                }
                locked(&self.counts).away.remove(entry);
                let stamp = Stamp { size: found.len(), changed: changed(&found) };
                let files = if sweep::passed_over(&name, sort) { Vec::new() } else { vec![(name, stamp)] };
                (parent, files, true)
            };
            let folder = (self.folders)(&root, false);
            let handled = |path: &str| locked(&self.handled).contains(&root.join(path));
            let new: Vec<(String, Stamp)> = files.into_iter().filter(|f| !handled(&f.0)).collect();
            let now = self.shared.now();
            let ready: Vec<&(String, Stamp)> = new.iter().filter(|f| self.still(root.join(&f.0), f.1, now)).collect();
            all &= ready.len() == new.len();
            self.found(ready.len());
            for (path, _) in ready {
                let taken = take::take(&self.shared, &*folder, path, None, &waits);
                self.counted(taken);
                let name = path.rsplit('/').next().unwrap_or(path).to_owned();
                let full = root.join(path);
                self.stall(DROPPED, &full.to_string_lossy(), taken);
                match taken {
                    Taken::Stored(_) | Taken::Here(_) => { locked(&self.counts).dropped.remove(&name); }
                    Taken::Not(code) if code != Code::InUse => { locked(&self.counts).dropped.insert(name, code); }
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
        self.off_the_list(&finished);
    }

    fn away(&self, entry: &Path) {
        let now = self.shared.now();
        locked(&self.counts).away.entry(entry.to_path_buf()).or_insert(now);
    }
    /// A dropped file is taken once it has not changed for a while. One with a time ahead of the
    /// clock has no age: it is taken when two looks find it the same.
    fn still(&self, path: PathBuf, stamp: Stamp, now: i64) -> bool {
        let changed = stamp.changed / 1_000_000_000;
        if sweep::settled(changed, now) { return true; }
        if changed <= now { return false; }
        let mut ahead = locked(&self.ahead);
        match ahead.get(&path) {
            Some((then, since)) if *then == stamp && *since <= now => now - since >= sweep::STILL,
            _ => {
                ahead.insert(path, (stamp, now));
                false
            }
        }
    }
    /// Forgets dropped entries. Dropping one again later takes it again.
    fn off_the_list(&self, entries: &[PathBuf]) {
        let under = |p: &Path| entries.iter().any(|e| p.starts_with(e));
        locked(&self.handled).retain(|p| !under(p));
        locked(&self.ahead).retain(|p, _| !under(p));
        {
            let mut counts = locked(&self.counts);
            counts.away.retain(|p, _| !under(p));
            counts.stalled.retain(|(area, path), _| *area != DROPPED || !under(Path::new(path)));
        }
        locked(&self.shared.seen).dropped.retain(|d| !entries.contains(d));
        self.save_seen();
    }
    /// His "Dismiss", for whatever line carried this. The same file offered again is listed again.
    pub fn dismiss(&self, token_of: &str) {
        let entries: Vec<PathBuf> = locked(&self.shared.seen).dropped.iter().filter(|e| token(e) == token_of).cloned().collect();
        if !entries.is_empty() { return self.off_the_list(&entries); }
        {
            let mut seen = locked(&self.shared.seen);
            for folder in [Folder::Inbox, Folder::Watched] {
                for (path, file) in seen.folder_mut(folder) {
                    if seen_token(folder, path) == token_of { file.dismissed = true; }
                }
            }
        }
        self.save_seen();
        self.emptying.dismiss(token_of);
        let mut counts = locked(&self.counts);
        counts.dropped.retain(|name, _| dropped_token(name) != token_of);
        let unnamed: Vec<String> = counts.unnamed.values().flatten().filter(|p| unnamed_token(p) == token_of).cloned().collect();
        counts.hidden.extend(unnamed);
    }

    /// Inbox paths that could not be taken at the last look.
    pub(super) fn stalled_in_inbox(&self) -> HashSet<String> {
        locked(&self.counts).stalled.keys().filter(|k| k.0 == INBOX).map(|k| k.1.clone()).collect()
    }

    /// Takes dropped or chosen files; they are kept until taken in.
    pub fn add(&self, paths: Vec<PathBuf>) {
        // Offered again, so looked at again even while its entry is still on the list.
        locked(&self.handled).retain(|p| !paths.iter().any(|a| p.starts_with(a)));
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
        let _turning = Busy::on(&self.turning);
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
                // One thread lists at a time. One that has hung does not stop the listing.
                None if now >= watched.next && !watched.busy.iter().flatten().any(|b| b.0.is_none() && now - b.1 <= SLOW) => {
                    watched.next = now + WATCHED_EVERY;
                    watched.listing = watched.listing.wrapping_add(1);
                    None
                }
                None => return false,
            };
            watched.busy[slot] = Some((job.as_ref().map(|f| f.0.clone()), now));
            (job, (watched.epoch, watched.listing))
        };
        let _busy = Busy::on(&self.busy);
        let folder = (self.folders)(&root, false);
        match job {
            None => self.list_watched(&*folder, epoch),
            Some((path, stamp)) => {
                let taken = take::take(&self.shared, &*folder, &path, Some(stamp), &self.watched_waits);
                let mut watched = locked(&self.watched);
                if watched.epoch == epoch.0 {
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

    fn list_watched(&self, folder: &dyn Look, epoch: (u32, u32)) {
        let plan = take::plan(&self.shared, Folder::Watched, folder, &self.watched_waits);
        let now = self.shared.now();
        let due = {
            let mut watched = locked(&self.watched);
            if (watched.epoch, watched.listing) != epoch { return; }
            // A file that has gone from the folder is no longer waited for.
            if let Some(listed) = &plan.listed { watched.drive.retain(|path, _| listed.contains(path)); }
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
        let _turning = Busy::on(&self.turning);
        if !self.may_work() { return false; }
        let _busy = Busy::on(&self.busy);
        // What he is waiting to be asked about goes first.
        if self.serve() { return true; }
        if !self.pages.works() { return false; }
        let mut reader = locked(&self.reader);
        let read = reader.step(&self.shared, &*self.pages);
        let pending = u32::try_from(reader.pending()).unwrap_or(u32::MAX);
        drop(reader);
        {
            let mut counts = locked(&self.counts);
            counts.to_read = pending;
            if read { counts.read += 1; }
        }
        if read {
            self.questions.compare.store(true, Ordering::SeqCst);
            // A workbook read gives other labels; a paper read, other payments.
            self.shared.due_again.store(true, Ordering::SeqCst);
            self.recount();
        }
        // The accounts are compared when the queue is empty; his workbooks are asked when nothing is left to read.
        let done = read || (pending == 0 && self.may_work() && (self.compare_step() || self.past_step()));
        if done {
            let mut counts = locked(&self.counts);
            counts.changes = counts.changes.wrapping_add(1);
        }
        done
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
                    _ if self.hurt.load(Ordering::SeqCst) => Code::PartStopped,
                    // A listing that does not come back, or both threads held.
                    _ if watched.busy.iter().all(slow) || watched.busy.iter().any(|b| slow(b) && b.as_ref().is_some_and(|b| b.0.is_none())) => Code::DriveSlow,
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
            changes: counts.changes,
            adding: counts.handled < counts.found,
            now: locked(&self.shared.in_hand).clone(),
            not_taken,
            questions: counts.questions,
            workbooks: self.shared.books_left.load(Ordering::Relaxed),
            inbox: Place {
                label: settings.inbox.as_deref().map(label).unwrap_or_default(),
                state: match counts.inbox_state {
                    _ if self.hurt.load(Ordering::SeqCst) => Code::PartStopped,
                    Some(state) => state,
                    None if settings.inbox.is_none() => Code::FolderMissing,
                    None => Code::Watching,
                },
                waiting: counts.inbox_waiting,
            },
            watched,
            backup,
            pause: trouble
                .or(self.hurt.load(Ordering::SeqCst).then_some(Code::PartStopped))
                .or((stuck || !self.pages.works()).then_some(Code::ReaderStuck))
                .or((self.unread.load(Ordering::SeqCst) || self.shared.seen_unread.load(Ordering::SeqCst)).then_some(Code::ListUnread))
                .or(self.shared.seen_lost.load(Ordering::SeqCst).then_some(Code::ListLost))
                .or(self.lost.load(Ordering::SeqCst).then_some(Code::SettingsLost))
                .or(self.documents_moved(&settings).then_some(Code::InboxMoved)),
        }
    }

    fn not_taken(&self) -> Vec<NotTaken> {
        let mut out: Vec<NotTaken> = Vec::new();
        {
            let seen = locked(&self.shared.seen);
            for folder in [Folder::Inbox, Folder::Watched] {
                for (path, file) in seen.folder(folder) {
                    if let (settings::Outcome::NotTaken(code), false) = (&file.outcome, file.dismissed) {
                        let dismiss = Some(seen_token(folder, path));
                        out.push(NotTaken { name: last(path), code: *code, dismiss, folder: None });
                    }
                }
            }
        }
        let now = self.shared.now();
        let dropped = locked(&self.shared.seen).dropped.clone();
        let name_of = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let counts = locked(&self.counts);
        out.extend(counts.dropped.iter().map(|(name, code)| {
            NotTaken { name: name.clone(), code: *code, dismiss: Some(dropped_token(name)), folder: None }
        }));
        for path in counts.unnamed.values().flatten() {
            let name = last(path);
            if !counts.hidden.contains(path) {
                out.push(NotTaken { name, code: Code::BadName, dismiss: Some(unnamed_token(path)), folder: None });
            }
        }
        for path in self.emptying.refused() {
            out.push(NotTaken { name: last(&path), code: Code::BinRefused, dismiss: Some(bin_token(&path)), folder: None });
        }
        for ((area, path), (code, since)) in &counts.stalled {
            if now - since < TOLD { continue; }
            let path = Path::new(path);
            let entry = dropped.iter().find(|e| *area == DROPPED && path.starts_with(e));
            let folder = entry.filter(|e| e.as_path() != path).map(|e| name_of(e));
            out.push(NotTaken { name: name_of(path), code: *code, dismiss: entry.map(|e| token(e)), folder });
        }
        for (entry, since) in &counts.away {
            if now - since >= TOLD {
                out.push(NotTaken { name: name_of(entry), code: Code::NotFound, dismiss: Some(token(entry)), folder: None });
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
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
        let s = locked(&self.settings).clone();
        SettingsView {
            inbox: s.inbox.as_deref().map(label).unwrap_or_default(),
            watched: s.watched.as_deref().map(label),
            paused: s.paused,
            backup: s.backup.as_deref().map(label),
            empty_inbox: s.empty_inbox,
            inbox_cloud: s.inbox.as_deref().and_then(|inbox| self.copied_by(inbox, s.watched.as_deref())),
            code: match () {
                () if self.unread.load(Ordering::SeqCst) => Some(Code::ListUnread),
                () if self.lost.load(Ordering::SeqCst) => Some(Code::SettingsLost),
                () => self.documents_moved(&s).then_some(Code::InboxMoved),
            },
        }
    }

    /// The one rule of the exports (`copied_by`), asked of this PC.
    fn copied_by(&self, folder: &Path, watched: Option<&Path>) -> Option<&'static str> { files::copied_by(&Pc, folder, watched) }
    fn resolved(&self, path: &Path) -> PathBuf { Pc.resolve(path).unwrap_or_else(|_| path.to_path_buf()) }

    /// Where the inbox of Documents would be now, when Documents is somewhere else than it was.
    pub fn set_documents_inbox(&self, path: PathBuf) {
        *locked(&self.documents_inbox) = Some(path);
    }
    /// Whether the inbox was made in Documents, and Documents has since moved into a cloud (Windows does it
    /// when OneDrive is switched on for it). The old place is then missing, or there beside the new one;
    /// HARVEST keeps watching the old place only and makes nothing at either, so he is told.
    fn documents_moved(&self, settings: &Settings) -> bool {
        let (Some(kept), Some(now)) = (settings.inbox.as_deref(), locked(&self.documents_inbox).clone()) else { return false };
        let name = |p: &Path| p.file_name().map(std::ffi::OsStr::to_os_string);
        let parent = |p: &Path| p.parent().and_then(name);
        name(kept) == name(&now)
            && parent(kept) == parent(&now)
            && self.resolved(kept) != self.resolved(&now)
            && self.copied_by(&now, None).is_some()
            && self.copied_by(kept, settings.watched.as_deref()).is_none()
    }

    /// Changes the settings and keeps them: the change is made to a copy, the copy is kept, and only
    /// then does it take the place of the live settings. If it cannot be kept, nothing has changed.
    pub(super) fn change(&self, change: impl FnOnce(&mut Settings)) -> Result<SettingsView, Code> {
        self.change_then(change, || {})
    }

    /// `change`, and `then` runs once the new settings are in place, before anything else can read them:
    /// what was known of the old places goes only when they are really gone.
    fn change_then(&self, change: impl FnOnce(&mut Settings), then: impl FnOnce()) -> Result<SettingsView, Code> {
        self.writable_settings()?;
        {
            let mut live = locked(&self.settings);
            let mut next = live.clone();
            change(&mut next);
            settings::save(&self.shared.docs, &next).map_err(|e| match e {
                harvest_core::docs::DocError::Full => Code::DiskFull,
                _ => Code::Io,
            })?;
            *live = next;
            then();
        }
        self.nudge();
        Ok(self.settings())
    }

    /// The folder he chose for this use.
    ///
    /// # Errors
    /// `place_unusable` or `place_overlap`.
    pub fn choose(&self, which: Which, chosen: &Path) -> Result<SettingsView, Code> {
        self.writable_settings()?;
        let now = locked(&self.settings).clone();
        let found = self.place_for(which, chosen)?;
        match which {
            Which::Inbox => {
                let new = now.inbox.as_ref() != Some(&found);
                self.change_then(|s| s.inbox = Some(found), || {
                    if new { locked(&self.shared.seen).folder_mut(Folder::Inbox).clear(); }
                    *locked(&self.inbox_waits) = Waits::default();
                    *locked(&self.inbox_next) = 0;
                    self.save_seen();
                })
            }
            Which::Watched => {
                let new = now.watched.as_ref() != Some(&found);
                self.change_then(|s| (s.watched, s.paused) = (Some(found), false), || if new { self.drop_watched() })
            }
            // A backup folder chosen in Settings ends the first steps (W5-first-start 5.2).
            Which::Backup => self.change_then(
                |s| (s.backup, s.good, s.next, s.first) = (Some(found), None, String::new(), Some(0)),
                || {
                    self.backups.forget();
                    self.lift_backups();
                },
            ),
            Which::Exports => self.change(|s| s.exports = Some(found)),
        }
    }
    /// The folder as it will be kept, if no other place of HARVEST is in it or around it.
    fn place_for(&self, which: Which, chosen: &Path) -> Result<PathBuf, Code> {
        let now = locked(&self.settings).clone();
        let mut others = vec![self.records.as_path()];
        let places = [(Which::Inbox, &now.inbox), (Which::Watched, &now.watched), (Which::Backup, &now.backup), (Which::Exports, &now.exports)];
        others.extend(places.iter().filter(|p| p.0 != which).filter_map(|p| p.1.as_deref()));
        settings::place(chosen, &others)
    }

    /// `choose`, except that an inbox in a cloud is asked about first (W3-export 6.1, for the inbox): the
    /// folder is kept for `choose_pending`, his "use it anyway". The Drive folder HARVEST reads, the backup
    /// and the exports are not asked about here.
    pub fn choose_checked(&self, which: Which, chosen: &Path) -> Chosen {
        *locked(&self.pending) = None;
        if which == Which::Inbox {
            if let Err(code) = self.writable_settings() { return Chosen::Refused(code); }
            let watched = locked(&self.settings).watched.clone();
            match self.place_for(which, chosen) {
                Ok(found) => {
                    if let Some(service) = self.copied_by(&found, watched.as_deref()) {
                        *locked(&self.pending) = Some(found);
                        return Chosen::Asked(service);
                    }
                }
                Err(code) => return Chosen::Refused(code),
            }
        }
        self.choose(which, chosen).map_or_else(Chosen::Refused, Chosen::Done)
    }
    /// His yes: the folder that was asked about, once. `wrong_state` when none is.
    pub fn choose_pending(&self) -> Chosen {
        let Some(found) = locked(&self.pending).take() else { return Chosen::Refused(Code::WrongState) };
        self.choose(Which::Inbox, &found).map_or_else(Chosen::Refused, Chosen::Done)
    }
    /// What was known of the watched folder goes with it.
    fn drop_watched(&self) {
        {
            let mut watched = locked(&self.watched);
            let (epoch, busy) = (watched.epoch.wrapping_add(1), std::mem::take(&mut watched.busy));
            *watched = Watched { epoch, busy, ..Watched::default() };
        }
        *locked(&self.watched_waits) = Waits::default();
        locked(&self.counts).unnamed.remove(&false);
        locked(&self.shared.seen).folder_mut(Folder::Watched).clear();
        self.save_seen();
    }
    pub fn forget_watched(&self) -> Result<SettingsView, Code> {
        self.change_then(|s| (s.watched, s.paused) = (None, false), || self.drop_watched())
    }
    /// Where the first steps stand: 3, or 0 for finished. Records that cannot be looked into now count as finished,
    /// so that nobody is led through them again by a failure.
    pub fn first_step(&self) -> u8 {
        if self.first_held.load(Ordering::SeqCst) { return 0; }
        let settings = locked(&self.settings).clone();
        let has_documents = self.shared.desk.his(|m| !m.documents().is_empty());
        has_documents.map_or(0, |has| settings.first_step(has))
    }
    /// A restore ended the first steps: written, and when that cannot be kept, held for this run, so that no press makes folders.
    pub fn first_after_restore(&self) {
        if self.first_at(0).is_err() { self.first_held.store(true, Ordering::SeqCst); }
    }
    /// Writes where the first steps stand: 3 or 0, nothing else.
    ///
    /// # Errors
    /// `wrong_state` for another number; `io` or `disk_full`: nothing was changed.
    pub fn first_at(&self, step: u8) -> Result<(), Code> {
        if !matches!(step, 0 | 3) { return Err(Code::WrongState); }
        self.change(|s| s.first = Some(step)).map(drop)
    }
    /// What "Use my Google Drive" asks of the settings, taken at once (W5-first-start 5.4).
    pub fn drive_plan(&self) -> DrivePlan {
        let s = locked(&self.settings).clone();
        let mut kept = vec![self.records.clone()];
        kept.extend([&s.inbox, &s.exports].into_iter().flatten().cloned());
        DrivePlan { backup_set: s.backup.is_some(), watched: s.watched, inbox: s.inbox, exports: s.exports, kept, restored: self.first_held.load(Ordering::SeqCst), sheet: self.backups.id.sheet() }
    }
    /// Sets the places of "Use my Google Drive" in one saved change: the papers folder (none: the one he chose stays) and the
    /// backup folder, with the first steps at 3. Nothing is changed if the settings cannot be kept, or if a place the plan was made of
    /// or a backup place is not as it was.
    ///
    /// # Errors
    /// `wrong_state`, `io` or `disk_full`.
    pub fn use_places(&self, plan: &DrivePlan, papers: Option<PathBuf>, backup: PathBuf) -> Result<(), Code> {
        let refused = std::cell::Cell::new(false);
        let (new_papers, held) = (papers.is_some(), &refused);
        self.change_then(
            |s| {
                // What the plan was made of is not what the settings are now: nothing is set.
                if s.backup.is_some() || s.watched != plan.watched || s.inbox != plan.inbox || s.exports != plan.exports { held.set(true); return; }
                if papers.is_some() { s.watched = papers; }
                (s.paused, s.backup, s.good, s.next, s.first) = (false, Some(backup), None, String::new(), Some(3));
            },
            || if !refused.get() {
                if new_papers { self.drop_watched(); }
                self.backups.forget();
            },
        )?;
        if refused.get() { Err(Code::WrongState) } else { Ok(()) }
    }
    /// No backup is made until `release_backups`, or `until`, whichever is first.
    pub fn hold_backups(&self, until: Instant) {
        let mut hold = locked(&self.backup_hold);
        if *hold != Hold::Run { *hold = Hold::Until(until); }
    }
    /// No backup is made until he chooses the backup place again: the files a restore stands on could not be kept.
    pub fn hold_backups_run(&self) { *locked(&self.backup_hold) = Hold::Run; }
    /// The hold of a restore is over; one that holds for the run is not.
    pub fn release_backups(&self) {
        let mut hold = locked(&self.backup_hold);
        if matches!(*hold, Hold::Until(_)) { *hold = Hold::Free; }
        drop(hold);
        self.nudge();
    }
    /// He chose the place again: backups that were held for the run go on.
    fn lift_backups(&self) {
        let mut hold = locked(&self.backup_hold);
        if *hold == Hold::Run { *hold = Hold::Free; }
    }
    /// Whether backups wait.
    pub(super) fn backups_held(&self) -> bool {
        let mut hold = locked(&self.backup_hold);
        match *hold {
            Hold::Free => false,
            Hold::Run => true,
            Hold::Until(until) if Instant::now() < until => true,
            Hold::Until(_) => {
                *hold = Hold::Free;
                false
            }
        }
    }
    /// What the places after a restore are made of, taken at once.
    pub fn restore_plan(&self) -> RestorePlan {
        let s = locked(&self.settings).clone();
        let mut kept = vec![self.records.clone()];
        kept.extend([&s.inbox, &s.exports].into_iter().flatten().cloned());
        RestorePlan { kept, inbox: s.inbox, exports: s.exports, watched: s.watched, backup: s.backup, sheet: self.backups.id.sheet() }
    }
    /// Sets the places that come back after a restore in one saved change: the backup folder and the papers folder, each
    /// only if given. The first steps are left as they are. Nothing is changed if the settings cannot be kept, or if a place the
    /// plan was made of is not as it was.
    ///
    /// # Errors
    /// `wrong_state`, `io` or `disk_full`.
    pub fn restore_places(&self, plan: &RestorePlan, backup: Option<PathBuf>, papers: Option<PathBuf>) -> Result<(), Code> {
        if backup.is_none() && papers.is_none() { return Ok(()); }
        let refused = std::cell::Cell::new(false);
        let (new_backup, new_papers, held) = (backup.is_some(), papers.is_some(), &refused);
        self.change_then(
            |s| {
                if s.backup != plan.backup || s.watched != plan.watched || s.inbox != plan.inbox || s.exports != plan.exports { held.set(true); return; }
                if backup.is_some() { (s.backup, s.good, s.next) = (backup, None, String::new()); }
                if papers.is_some() { (s.watched, s.paused) = (papers, false); }
            },
            || if !refused.get() {
                if new_papers { self.drop_watched(); }
                if new_backup {
                    self.backups.forget();
                    self.lift_backups();
                }
            },
        )?;
        if refused.get() { Err(Code::WrongState) } else { Ok(()) }
    }
    pub fn set_paused(&self, paused: bool) -> Result<SettingsView, Code> {
        self.change(|s| s.paused = paused)
    }
    pub fn set_empty_inbox(&self, on: bool) -> Result<SettingsView, Code> {
        self.change(|s| s.empty_inbox = on)
    }

    /// For the updater: nothing new is taken, and what is in hand is finished. `false`: not quiet
    /// within `longest`.
    pub fn rest(&self, longest: Duration) -> bool {
        // An export is not cut off: the update is put off, as it is for a file in hand.
        if self.exporting.load(Ordering::SeqCst) { return false; }
        self.resting.store(true, Ordering::SeqCst);
        let began = Instant::now();
        // A turn counts from before it asks whether it may work, so none is missed.
        while self.turning.load(Ordering::SeqCst) > 0 {
            if began.elapsed() >= longest { return false; }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }
    /// The update did not happen: work goes on.
    pub fn resume(&self) {
        self.shared.page.resume();
        self.resting.store(false, Ordering::SeqCst);
        self.nudge();
    }
    /// An ordinary close: the read in hand does not count against its file.
    pub fn close(&self) {
        // The page's text is written out; after an update gave the folder up, nothing is.
        self.write_out();
        let _ = self.shared.page.hold(Duration::ZERO);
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
    /// One turn. A panic that is not one file's leaves a state he can see, and the thread goes on.
    pub(super) fn guarded(&self, watched: Option<usize>, turn: impl FnOnce() -> bool) -> bool {
        catch_unwind(AssertUnwindSafe(turn)).unwrap_or_else(|_| {
            self.hurt.store(true, Ordering::SeqCst);
            *locked(&self.shared.in_hand) = None;
            if let Some(slot) = watched { locked(&self.watched).busy[slot] = None; }
            self.backups.stopped();
            false
        })
    }
    /// Takes turns until the app closes, waiting while there is nothing to do.
    fn run(&self, watched: Option<usize>, turn: impl Fn() -> bool) {
        while !self.closed.load(Ordering::SeqCst) {
            let before = *locked(&self.wake.0);
            if !self.guarded(watched, &turn) {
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
        self.questions.threaded.store(true, Ordering::SeqCst);
        let thread = |work: fn(&Intake)| {
            let intake = Arc::clone(self);
            std::thread::spawn(move || work(&intake))
        };
        vec![
            thread(|i| {
                // Before anything is taken in: the records may not yet be writable.
                while !i.shared.desk.ready() && !i.closed.load(Ordering::SeqCst) { std::thread::sleep(Duration::from_millis(100)); }
                if !i.closed.load(Ordering::SeqCst) {
                    i.guarded(None, || {
                        i.start();
                        true
                    });
                }
                i.run(None, || {
                    i.tick();
                    i.turn_inbox()
                });
            }),
            thread(|i| i.run(Some(0), || i.turn_watched(0))),
            thread(|i| i.run(Some(1), || i.turn_watched(1))),
            thread(|i| i.run(None, || i.turn_reader())),
            thread(|i| i.run(None, || {
                let made = i.turn_backup();
                i.turn_bin() || made
            })),
        ]
    }
}

/// What an export asks of the settings (W3-export section 6.1), in one place.
impl Intake {
    /// The folder he chose for exports, and the folders an export may have left parts in.
    pub fn export_places(&self) -> (Option<PathBuf>, Vec<PathBuf>) {
        let s = locked(&self.settings);
        (s.exports.clone(), s.exporting.clone())
    }
    /// The folder that Google's app copies, if he has one: an export into it is asked about.
    pub fn watched_folder(&self) -> Option<PathBuf> { locked(&self.settings).watched.clone() }
    /// A folder for exports with its links resolved, if it lies neither in nor around the records,
    /// the inbox, the watched folder or the backup. Asked at every export, the default one too.
    ///
    /// # Errors
    /// `place_unusable` or `place_overlap`.
    pub fn export_place_ok(&self, base: &Path) -> Result<PathBuf, Code> {
        let s = locked(&self.settings).clone();
        let mut others = vec![self.records.as_path()];
        others.extend([&s.inbox, &s.watched, &s.backup].into_iter().filter_map(|p| p.as_deref()));
        settings::place(base, &others)
    }
    /// Notes a folder an export is written into: a start looks there until the note is taken back.
    ///
    /// # Errors
    /// `io` or `disk_full`: nothing was noted.
    pub fn note_export_folder(&self, folder: &Path) -> Result<(), Code> {
        self.change(|s| {
            if !s.exporting.iter().any(|f| f == folder) {
                s.exporting.push(folder.to_path_buf());
            }
        })
        .map(|_| ())
    }
    /// Takes a note back: nothing it speaks of is left.
    ///
    /// # Errors
    /// `io` or `disk_full`: the note stays, and the next start looks again.
    pub fn forget_export_folder(&self, folder: &Path) -> Result<(), Code> {
        self.change(|s| s.exporting.retain(|f| f != folder)).map(|_| ())
    }
    /// An export runs: an update is put off until it ends.
    pub fn set_exporting(&self, on: bool) { self.exporting.store(on, Ordering::SeqCst); }
    /// Whether an export is at work, or a start is dealing with what one left.
    pub fn is_exporting(&self) -> bool { self.exporting.load(Ordering::SeqCst) }
    /// Whether an update has put intake to rest: nothing new begins.
    pub fn is_resting(&self) -> bool { self.resting.load(Ordering::SeqCst) }
}

/// Time changed, in nanoseconds since 1970.
fn changed(m: &fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
}
