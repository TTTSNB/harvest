//! The commands of the first start: thin wrappers (docs/specs/W5-first-start.md 5.5). No answer holds a path, a letter, the
//! name of a drive or an account.
use crate::{
    first::{limit::{self, Gate, Outcome}, Drive},
    intake::{engine::{label, Intake, RestorePlan}, settings, Code},
    intake_commands::{with, Open, Or},
    worker::restoring::Places,
};
use harvest_core::backup::{Backup, Found};
use serde::Serialize;
use std::{fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering}, Arc, OnceLock}, time::Duration};
use tauri::State;

/// What a look found, and nothing else: no path, letter, name of a drive or account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Looked { Missing, NotReady, Several, NotRecognised, Ready, Working }

/// What one press came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Used {
    /// Both places are set, and the first backup is asked for.
    Done,
    /// Nothing was made: the drive is not ready, or another press is at work.
    State { state: Looked },
    Refused {
        code: Code,
        /// A sheet number, or one of the two folder names; nothing else.
        #[serde(skip_serializing_if = "Option::is_none")]
        about: Option<String>,
    },
}

/// Where the first steps stand: 3, or 0 for finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FirstView { pub step: u8 }

/// Whether the page opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Page { pub opened: bool }

pub fn view(intake: &Intake) -> FirstView { FirstView { step: intake.first_step() } }

pub fn at(intake: &Intake, step: u8) -> Or<FirstView> { intake.first_at(step).map(|()| FirstView { step }).into() }

/// What a restore asks of the drive, so that a test can stand in for it.
pub(crate) trait Reach: Send + Sync {
    fn is_folder(&self, path: &Path) -> bool;
    /// The newest records file lying in `folder` itself; an error: it could not be told.
    fn newest(&self, folder: &Path) -> Result<Option<Found>, ()>;
    /// The folder My Drive of Google's app, when the app is ready.
    fn my_drive(&self) -> Option<PathBuf>;
    /// Marks a records file of a backup as one to keep. `false`: it could not be done.
    fn keep(&self, found: &Found) -> bool;
}

/// The disk, and how My Drive is found.
pub(crate) struct OnDisk(pub Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>);

impl Reach for OnDisk {
    fn is_folder(&self, path: &Path) -> bool { fs::metadata(path).is_ok_and(|found| found.is_dir()) }
    fn newest(&self, folder: &Path) -> Result<Option<Found>, ()> {
        Backup::find(folder).map(|found| found.into_iter().find(|f| f.path().parent() == Some(folder))).map_err(drop)
    }
    fn my_drive(&self) -> Option<PathBuf> { (self.0)() }
    fn keep(&self, found: &Found) -> bool { Backup::keep_found(found).is_ok() }
}

/// What the look at the drive found. Nothing here is set yet.
struct Chosen {
    /// The places he had that can be reached: they stay.
    had: Held,
    /// The places that come back with the restore.
    come: Held,
    /// The files the restore stands on could not be marked, in a place he has: no backup may thin them.
    unmarked: bool,
}

#[derive(Default)]
struct Held { backup: Option<PathBuf>, papers: Option<PathBuf> }

/// 10 A: the places that come back with a restore, looked at on the drive and checked as the places of Settings are. A place that is
/// set and can be reached stays. A place comes back only if it lies in Google's My Drive (or is My Drive itself). Nothing is made,
/// renamed or removed. Where the backup place in force holds the file used, that file and the newest file of its folder are marked to
/// keep, so that the backups that follow thin neither of them; if that cannot be done, or the call has run out of time (`stop`), a
/// new backup place is not set, and one he has is held (`unmarked`).
fn choose(reach: &dyn Reach, plan: &RestorePlan, used: Option<&Found>, stop: &AtomicBool) -> Chosen {
    let reachable = |place: &Option<PathBuf>| place.clone().filter(|place| reach.is_folder(place));
    let had = Held { backup: reachable(&plan.backup), papers: reachable(&plan.watched) };
    let root = reach.my_drive().and_then(|root| fs::canonicalize(root).ok());
    let in_drive = |place: &Path| root.as_ref().is_some_and(|root| fs::canonicalize(place).is_ok_and(|place| place.starts_with(root)));
    // The folder `HARVEST backup {sheet}` holds the file: its parent is the place, and the papers folder lies beside that.
    let place = used.filter(|f| !f.sheet.is_empty()).and_then(|f| f.path().parent()).and_then(Path::parent);
    let others = |more: [&Option<PathBuf>; 2]| -> Vec<PathBuf> { plan.kept.iter().cloned().chain(more.into_iter().flatten().cloned()).collect() };
    let check = |path: &Path, others: &[PathBuf]| settings::place(path, &others.iter().map(PathBuf::as_path).collect::<Vec<_>>()).ok();
    let backup = had.backup.is_none().then_some(place).flatten().filter(|place| reach.is_folder(place) && in_drive(place))
        .and_then(|place| check(place, &others([&had.papers, &None])))
        .filter(|_| used.is_none_or(|used| kept(reach, plan, used, stop)));
    let unmarked = had.backup.as_deref().zip(used).is_some_and(|(place, used)| lies_in(used, place) && !kept(reach, plan, used, stop));
    let papers = had.papers.is_none().then(|| place.and_then(Path::parent).map(|up| up.join("HARVEST papers"))).flatten()
        .filter(|papers| reach.is_folder(papers) && in_drive(papers))
        .and_then(|papers| check(&papers, &others([&had.backup, &backup])));
    Chosen { had, come: Held { backup, papers }, unmarked }
}

/// Whether the file used lies in the folder of a sheet in `place`, as the system compares the two.
fn lies_in(used: &Found, place: &Path) -> bool {
    used.path().parent().and_then(Path::parent).is_some_and(|folder| same_file::is_same_file(folder, place).unwrap_or(false))
}

/// The file used and the newest of its folder are marked, unless they are already: the backups of this PC go to that folder and
/// thin it by count. Another sheet's folder is not thinned by this PC. A folder that cannot be listed counts as not marked.
fn kept(reach: &dyn Reach, plan: &RestorePlan, used: &Found, stop: &AtomicBool) -> bool {
    if !used.sheet.eq_ignore_ascii_case(&plan.sheet) { return true; }
    let Some(newest) = used.path().parent().map(|folder| reach.newest(folder)) else { return false };
    let Ok(newest) = newest else { return false };
    [Some(used.clone()), newest.filter(|newest| newest.path() != used.path())].into_iter().flatten().filter(|f| !f.kept)
        .all(|file| !stop.load(Ordering::SeqCst) && reach.keep(&file))
}

/// Lets the backups go on when the step ends, however it ends.
struct Release<'a>(&'a Intake);
impl Drop for Release<'_> {
    fn drop(&mut self) { self.0.release_backups(); }
}

/// What the places came to once the plan was set: the page is told of those that are on, and a backup is asked for if a backup
/// place was set here. Nothing here fails: what is not set stays unset. `None`: the drive did not answer about a place
/// he has, so nothing is known and nothing is said.
pub(crate) fn places_after(intake: &Intake, used: Option<&Found>, gate: &Gate, limit: Duration, reach: &Arc<dyn Reach>) -> Option<Places> {
    let _release = Release(intake);
    let plan = intake.restore_plan();
    let (looks, job_plan, job_used) = (Arc::clone(reach), plan.clone(), used.cloned());
    let stop = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&stop);
    let looked = gate.run(limit, move || choose(looks.as_ref(), &job_plan, job_used.as_ref(), &asked));
    // No answer in time, or a call that has not returned yet: nothing is set, and the call that comes back late marks nothing more.
    let Outcome::Done(Chosen { had, come, unmarked }) = looked else {
        stop.store(true, Ordering::SeqCst);
        // Without a place of his own there is none now, and the page says so. Whether one he has is reached is not known.
        return plan.backup.is_none().then(Places::default);
    };
    if unmarked { intake.hold_backups_run(); }
    let had_backup = had.backup.filter(|_| !unmarked);
    let new_backup = come.backup.is_some();
    // One saved change; if it cannot be kept only what he had is on.
    if intake.restore_places(&plan, come.backup.clone(), come.papers.clone()).is_err() { return Some(names(had_backup, had.papers)); }
    if new_backup { intake.backup_now(); }
    Some(names(come.backup.or(had_backup), come.papers.or(had.papers)))
}

fn names(backup: Option<PathBuf>, papers: Option<PathBuf>) -> Places {
    Places { backup: backup.as_deref().map(label), papers: papers.as_deref().map(label) }
}

static LOOKS: OnceLock<Gate> = OnceLock::new();

/// After a restore: the places that come back with it, and a backup asked for (10 A). Never fails: what cannot be set is left unset.
pub fn restore_places(intake: &Intake, drive: &Arc<Drive>, used: Option<&Found>) -> Option<Places> {
    let drive = Arc::clone(drive);
    places_after(intake, used, LOOKS.get_or_init(Gate::default), limit::MAKING, &(Arc::new(OnDisk(Arc::new(move || drive.my_drive()))) as Arc<dyn Reach>))
}

/// Hands the one address to the system. Anything else it is asked for is not its business: it takes no argument.
pub fn page(hand_over: impl FnOnce() -> bool) -> Page { Page { opened: hand_over() } }

#[cfg(windows)]
fn open_google_page() -> bool { crate::webview::open_google_page() }
#[cfg(not(windows))]
fn open_google_page() -> bool { false }

#[tauri::command]
pub async fn first_view(open: State<'_, Open>) -> Result<FirstView, ()> { with(&open, view).await }

#[tauri::command]
pub async fn first_at(open: State<'_, Open>, step: u8) -> Result<Or<FirstView>, ()> { with(&open, move |intake| at(intake, step)).await }

#[tauri::command]
pub async fn drive_look(drive: State<'_, Arc<Drive>>) -> Result<Looked, ()> {
    let drive = Arc::clone(&drive);
    tauri::async_runtime::spawn_blocking(move || drive.look()).await.map_err(|_| ())
}

#[tauri::command]
pub async fn drive_use(open: State<'_, Open>, drive: State<'_, Arc<Drive>>, anyway: bool) -> Result<Used, ()> {
    let drive = Arc::clone(&drive);
    with(&open, move |intake| drive.use_drive(intake, anyway)).await
}

#[tauri::command]
pub async fn google_page() -> Result<Page, ()> {
    tauri::async_runtime::spawn_blocking(|| page(open_google_page)).await.map_err(|_| ())
}

#[cfg(test)]
#[path = "restore_places_tests.rs"]
mod restore_places_tests;
