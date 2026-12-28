//! W5-first-start 10 A, on real temporary folders: after a restore the places come back in one change, and no folder is made.
//! The drive is a folder of this test; every name is invented.
use super::{places_after, OnDisk, Reach};
use crate::worker::restoring::Places;
use crate::{
    first::limit::Gate,
    intake::{engine::{self, Intake, Which}, fixture::Home, read::Pdfium, settings},
};
use harvest_core::backup::{Backup, Found};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

const LONG: Duration = Duration::from_secs(10);

/// Everything under a folder with its bytes: a folder is `None`.
fn tree(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut found = BTreeMap::new();
    let mut open = vec![root.to_path_buf()];
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(&folder).expect("lists").map(|e| e.expect("entry")) {
            let path = entry.path();
            let kept = path.strip_prefix(root).expect("below").to_path_buf();
            if path.is_dir() {
                found.insert(kept, None);
                open.push(path);
            } else {
                found.insert(kept, Some(fs::read(&path).expect("reads")));
            }
        }
    }
    found
}

fn open(home: &Home) -> Arc<Intake> {
    Intake::open(Arc::new(home.shared()), &home.dir.path().join("records"), home.id, Some(&home.inbox()), Box::new(Pdfium::load(Path::new("nowhere"))), engine::on_disk())
}

/// His new PC after a restore: the records are back, the backup files lie in the Drive, and no place is set.
struct Rig {
    home: Home,
    intake: Arc<Intake>,
    /// Holds `My Drive`.
    cloud: tempfile::TempDir,
    /// Where Google's app says My Drive is; none: it is not ready.
    root: Option<PathBuf>,
}

impl Rig {
    /// `n` backups of this PC's records, one after the other, in `My Drive/HARVEST backup`.
    fn new(n: usize) -> Rig { Rig::build(n, false) }
    /// The same, on a PC that kept its backup place: a restore on the PC it was made on.
    fn with_place(n: usize) -> Rig { Rig::build(n, true) }
    fn build(n: usize, keeps_place: bool) -> Rig {
        let home = Home::new();
        let cloud = tempfile::tempdir().expect("a folder");
        fs::create_dir_all(cloud.path().join("My Drive").join("HARVEST backup")).expect("makes");
        let old = open(&home);
        old.choose(Which::Backup, &cloud.path().join("My Drive").join("HARVEST backup")).expect("chosen");
        for _ in 0..n {
            home.pass(10);
            old.backup_now();
            assert!(old.turn_backup(), "a backup was made");
        }
        drop(old);
        // The places are not in what the restore brought: as on a new PC.
        if !keeps_place {
            let mut none = settings::load(&home.docs).expect("settings");
            (none.backup, none.good, none.next) = (None, None, String::new());
            settings::save(&home.docs, &none).expect("keeps");
        }
        let intake = open(&home);
        let root = Some(cloud.path().join("My Drive"));
        Rig { home, intake, cloud, root }
    }
    fn drive(&self) -> PathBuf { self.cloud.path().join("My Drive") }
    fn backup(&self) -> PathBuf { self.drive().join("HARVEST backup") }
    fn papers(&self) -> PathBuf { self.drive().join("HARVEST papers") }
    fn sheet(&self) -> PathBuf { self.backup().join(format!("HARVEST backup {}", self.home.id.sheet())) }
    /// The files of the backup, newest first, as the restore found them.
    fn found(&self) -> Vec<Found> { Backup::find(&self.backup()).expect("finds") }
    fn settings(&self) -> settings::Settings { settings::load(&self.home.docs).expect("settings") }
    /// Everything in the sheet's folder that is a file, with its bytes.
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let names = fs::read_dir(self.sheet()).expect("lists").map(|e| e.expect("entry").path()).filter(|p| p.is_file());
        names.map(|p| (p.clone(), fs::read(p).expect("reads"))).collect()
    }
    /// The records files of the sheet's folder, and the notes that keep some of them.
    fn records(&self) -> Vec<PathBuf> { self.files().into_keys().filter(|p| p.extension().is_some_and(|e| e == "harvest")).collect() }
    fn notes(&self) -> Vec<PathBuf> { self.files().into_keys().filter(|p| p.extension().is_some_and(|e| e == "keep")).collect() }
    /// `n` backups of this PC, one after the other.
    fn back_up(&self, n: usize) {
        for _ in 0..n {
            self.home.pass(10);
            self.intake.backup_now();
            assert!(self.intake.turn_backup(), "a backup was made");
        }
    }
    fn disk(&self) -> OnDisk {
        let root = self.root.clone();
        OnDisk(Arc::new(move || root.clone()))
    }
    fn step(&self, used: Option<&Found>) -> Places { self.step_on(used, Arc::new(self.disk())).expect("the drive answered") }
    fn step_on(&self, used: Option<&Found>, reach: Arc<dyn Reach>) -> Option<Places> { places_after(&self.intake, used, &Gate::default(), LONG, &reach) }
}

fn canonical(path: &Path) -> PathBuf { fs::canonicalize(path).expect("is there") }
const BACKUP_LABEL: &str = "My Drive \u{203a} HARVEST backup";
const PAPERS_LABEL: &str = "My Drive \u{203a} HARVEST papers";

#[test]
fn the_backup_place_and_the_papers_folder_come_back_in_one_change_and_the_first_steps_stay() {
    let rig = Rig::new(2);
    fs::create_dir(rig.papers()).expect("makes");
    rig.intake.first_after_restore();
    let before = rig.settings();
    assert_eq!((before.backup.clone(), before.watched.clone(), before.first), (None, None, Some(0)));
    let done = rig.step(rig.found().first());
    let now = rig.settings();
    assert_eq!(now.backup, Some(canonical(&rig.backup())), "the parent of the sheet's folder, not the folder");
    assert_eq!(now.watched, Some(canonical(&rig.papers())));
    assert_eq!((now.first, now.paused, now.good), (Some(0), false, None), "finished stays finished");
    assert_eq!((done.backup.as_deref(), done.papers.as_deref()), (Some(BACKUP_LABEL), Some(PAPERS_LABEL)));
    assert_eq!(rig.intake.settings().backup.as_deref(), Some(BACKUP_LABEL), "the status names the same place");
    assert!(rig.intake.turn_backup(), "a backup was asked for, and is made");
    assert_eq!(rig.records().len(), 3);
}

#[test]
fn a_papers_folder_that_is_not_there_or_is_a_file_is_not_set() {
    let rig = Rig::new(1);
    let done = rig.step(rig.found().first());
    assert_eq!((rig.settings().backup.is_some(), rig.settings().watched), (true, None), "only the backup place");
    assert_eq!((done.papers, done.backup.is_some()), (None, true));
    assert!(!rig.papers().exists(), "none was made");
    let again = Rig::new(1);
    fs::write(again.papers(), b"mine").expect("writes");
    let done = again.step(again.found().first());
    assert_eq!((again.settings().watched, done.papers), (None, None), "a file is not a folder");
    assert_eq!(fs::read(again.papers()).expect("kept"), b"mine");
}

#[test]
fn places_that_are_set_and_can_be_reached_stay_and_those_that_cannot_are_replaced() {
    let rig = Rig::new(2);
    fs::create_dir(rig.papers()).expect("makes");
    let (mine, notes) = (rig.cloud.path().join("mine"), rig.cloud.path().join("notes"));
    fs::create_dir_all(&mine).expect("makes");
    fs::create_dir_all(&notes).expect("makes");
    rig.intake.choose(Which::Backup, &mine).expect("chosen");
    rig.intake.choose(Which::Watched, &notes).expect("chosen");
    let before = (rig.settings(), rig.files());
    let done = rig.step(rig.found().first());
    assert_eq!((rig.settings(), rig.files()), before, "nothing is saved over what he has, and no note is written");
    assert_eq!((done.backup, done.papers), (Some(engine::label(&canonical(&mine))), Some(engine::label(&canonical(&notes)))));
    // The same two places, now gone: the folders beside the backup he restored from take over.
    fs::remove_dir(&mine).expect("goes");
    fs::remove_dir(&notes).expect("goes");
    rig.step(rig.found().first());
    let now = rig.settings();
    assert_eq!((now.backup, now.watched), (Some(canonical(&rig.backup())), Some(canonical(&rig.papers()))));
}

#[test]
fn a_file_from_a_folder_without_the_form_of_a_sheet_sets_nothing_and_marks_nothing() {
    let rig = Rig::new(1);
    fs::create_dir(rig.papers()).expect("makes");
    let loose = rig.cloud.path().join("loose");
    fs::create_dir(&loose).expect("makes");
    let file = rig.found().remove(0);
    fs::copy(file.path(), loose.join(file.path().file_name().expect("named"))).expect("copies");
    let found = Backup::find(&loose).expect("finds");
    assert_eq!(found.len(), 1);
    let before = (rig.settings(), tree(rig.cloud.path()));
    let done = rig.step(found.first());
    assert_eq!((rig.settings(), tree(rig.cloud.path()), done), (before.0, before.1, Places::default()));
    assert!(rig.step(rig.found().first()).backup.is_some() && rig.settings().backup.is_some(), "the file of a folder with the form sets them");
}

#[test]
fn a_place_that_would_overlap_is_left_unset_and_the_restore_stands() {
    // The inbox holds the whole Drive: neither folder may be set.
    let rig = Rig::new(1);
    fs::create_dir(rig.papers()).expect("makes");
    rig.intake.choose(Which::Inbox, &rig.drive()).expect("chosen");
    let before = rig.settings();
    let done = rig.step(rig.found().first());
    assert_eq!((rig.settings(), done, rig.notes().len()), (before, Places::default(), 0));
    // A papers folder he set lies inside the backup place: the papers stay, the backup place is not set.
    let rig = Rig::new(1);
    let inside = rig.backup().join("inner");
    fs::create_dir(&inside).expect("makes");
    rig.intake.choose(Which::Watched, &inside).expect("chosen");
    let done = rig.step(rig.found().first());
    assert_eq!((rig.settings().backup, rig.settings().watched), (None, Some(canonical(&inside))));
    assert_eq!((done.backup, done.papers.is_some()), (None, true));
    // The exports lie in the backup place.
    let rig = Rig::new(1);
    rig.intake.choose(Which::Exports, &rig.backup()).expect("chosen");
    let done = rig.step(rig.found().first());
    assert_eq!((rig.settings().backup, done.backup), (None, None));
}

/// Keeps the settings from being saved: a folder stands where their file lies.
fn unkeepable(home: &Home) -> (PathBuf, Vec<u8>) {
    let path = home.dir.path().join("records").join("settings.sealed");
    let kept = fs::read(&path).expect("settings are kept");
    fs::remove_file(&path).expect("takes it away");
    fs::create_dir(&path).expect("in its place");
    (path, kept)
}

#[test]
fn when_the_settings_cannot_be_kept_nothing_is_set_and_no_backup_is_asked() {
    let rig = Rig::new(1);
    fs::create_dir(rig.papers()).expect("makes");
    let (path, kept) = unkeepable(&rig.home);
    let done = rig.step(rig.found().first());
    assert_eq!((rig.intake.settings().backup, rig.intake.settings().watched), (None, None), "neither place is set in memory");
    assert_eq!(done, Places::default(), "the page is told that no place is set");
    assert!(!rig.intake.turn_backup(), "no backup place, no backup");
    fs::remove_dir(&path).expect("takes it away");
    fs::write(&path, kept).expect("puts it back");
    assert_eq!((rig.settings().backup, rig.settings().watched), (None, None), "nor on disk");
    rig.step(rig.found().first());
    assert!(rig.settings().backup.is_some() && rig.settings().watched.is_some(), "a later look sets both");
}

/// A drive whose notes cannot be written.
struct Refuses(OnDisk);
impl Reach for Refuses {
    fn is_folder(&self, path: &Path) -> bool { self.0.is_folder(path) }
    fn newest(&self, folder: &Path) -> Result<Option<Found>, ()> { self.0.newest(folder) }
    fn my_drive(&self) -> Option<PathBuf> { self.0.my_drive() }
    fn keep(&self, _: &Found) -> bool { false }
}

/// A drive that cannot say which file is the newest.
struct Unlisted(OnDisk);
impl Reach for Unlisted {
    fn is_folder(&self, path: &Path) -> bool { self.0.is_folder(path) }
    fn newest(&self, _: &Path) -> Result<Option<Found>, ()> { Err(()) }
    fn my_drive(&self) -> Option<PathBuf> { self.0.my_drive() }
    fn keep(&self, found: &Found) -> bool { self.0.keep(found) }
}

/// A drive that fails by a panic where Google's app is asked.
struct Panics(OnDisk);
impl Reach for Panics {
    fn is_folder(&self, path: &Path) -> bool { self.0.is_folder(path) }
    fn newest(&self, folder: &Path) -> Result<Option<Found>, ()> { self.0.newest(folder) }
    fn my_drive(&self) -> Option<PathBuf> { panic!("a stand-in that fails") }
    fn keep(&self, found: &Found) -> bool { self.0.keep(found) }
}

#[test]
fn when_a_note_cannot_be_written_the_backup_place_is_not_set_but_the_papers_folder_is() {
    let rig = Rig::new(3);
    fs::create_dir(rig.papers()).expect("makes");
    let done = rig.step_on(rig.found().last(), Arc::new(Refuses(rig.disk()))).expect("answered");
    assert_eq!((rig.settings().backup, done.backup), (None, None), "the backup would thin what he did not agree to lose");
    assert_eq!((rig.settings().watched, done.papers.as_deref()), (Some(canonical(&rig.papers())), Some(PAPERS_LABEL)));
    assert!(!rig.intake.turn_backup(), "and no backup is made");
    assert_eq!(rig.records().len(), 3);
}

#[test]
fn a_drive_that_cannot_say_which_file_is_the_newest_counts_as_not_marked() {
    let rig = Rig::new(3);
    let done = rig.step_on(rig.found().last(), Arc::new(Unlisted(rig.disk()))).expect("answered");
    assert_eq!((rig.settings().backup, done.backup, rig.notes().len()), (None, None, 0), "the newest could not be told, so nothing counts as marked and no place is set");
}

#[test]
fn he_has_a_place_and_the_file_used_lies_in_it_so_the_files_are_marked_too() {
    let rig = Rig::with_place(12);
    assert_eq!(rig.settings().backup, Some(canonical(&rig.backup())), "the place was kept with the settings");
    let found = rig.found();
    let (used, newest) = (&found[5], &found[0]);
    let (used_bytes, newest_bytes) = (fs::read(used.path()).expect("reads"), fs::read(newest.path()).expect("reads"));
    let done = rig.step(Some(used));
    assert_eq!(rig.notes().len(), 2, "the file used and the newest are marked");
    assert_eq!(done.backup.as_deref(), Some(BACKUP_LABEL));
    rig.back_up(12);
    assert_eq!(fs::read(used.path()).expect("the used file is there"), used_bytes);
    assert_eq!(fs::read(newest.path()).expect("the newest unchosen file is there"), newest_bytes);
}

#[test]
fn backups_wait_until_the_marks_are_there_and_go_on_after_them_however_the_step_ends() {
    let rig = Rig::with_place(12);
    let found = rig.found();
    // The automatic turn can run before the restore has marked anything: it is held.
    rig.intake.hold_backups(Instant::now() + Duration::from_secs(60));
    rig.intake.backup_now();
    assert!(!rig.intake.turn_backup(), "no backup while the restore is not in order");
    assert_eq!(rig.records().len(), 10, "and nothing was thinned");
    rig.step(found.get(5));
    assert_eq!(rig.notes().len(), 2, "the marks are there");
    assert!(rig.intake.turn_backup(), "the step lets the turn go");
    assert_eq!(rig.records().len(), 11);
    // A step that fails by a panic lets it go too.
    let rig = Rig::with_place(2);
    rig.intake.hold_backups(Instant::now() + Duration::from_secs(60));
    let done = rig.step_on(rig.found().last(), Arc::new(Panics(rig.disk())));
    assert_eq!(done, None);
    rig.intake.backup_now();
    assert!(rig.intake.turn_backup(), "a panic does not leave the turn resting");
    // And a hold nobody lets go of ends by itself.
    let rig = Rig::with_place(1);
    rig.intake.hold_backups(Instant::now() - Duration::from_secs(1));
    rig.intake.backup_now();
    assert!(rig.intake.turn_backup());
}

#[test]
fn when_the_files_of_a_place_he_has_cannot_be_marked_the_place_stays_and_no_backup_thins_them_until_he_chooses_it_again() {
    let rig = Rig::with_place(12);
    let before = rig.settings();
    let done = rig.step_on(rig.found().get(5), Arc::new(Refuses(rig.disk()))).expect("answered");
    assert_eq!((rig.settings().backup, done.backup), (before.backup.clone(), None), "the place stays, and the page does not say that backups go there");
    rig.intake.backup_now();
    assert!(!rig.intake.turn_backup(), "no backup is made, which would thin them");
    assert_eq!(rig.records().len(), 10);
    rig.intake.choose(Which::Backup, &rig.backup()).expect("chosen again");
    rig.intake.backup_now();
    assert!(rig.intake.turn_backup(), "choosing the place again lets backups go on");
}

#[test]
fn a_copy_that_does_not_lie_in_google_drive_sets_nothing() {
    let rig = Rig::new(2);
    fs::create_dir(rig.papers()).expect("makes");
    let mut elsewhere = rig;
    // Downloads, a stick, another disk: Google's My Drive is somewhere else.
    let other = elsewhere.cloud.path().join("Elsewhere");
    fs::create_dir(&other).expect("makes");
    elsewhere.root = Some(other);
    let before = (elsewhere.settings(), tree(elsewhere.cloud.path()));
    let done = elsewhere.step(elsewhere.found().first());
    assert_eq!((elsewhere.settings(), tree(elsewhere.cloud.path())), before, "nothing is set and nothing is marked");
    assert_eq!(done, Places::default(), "the page says to choose a place");
}

#[test]
fn my_drive_itself_and_a_folder_deeper_in_it_are_in_google_drive_and_a_drive_that_is_not_ready_sets_nothing() {
    let rig = Rig::new(2);
    fs::create_dir(rig.papers()).expect("makes");
    let mut itself = Rig::new(2);
    itself.root = Some(itself.backup());
    assert!(itself.step(itself.found().first()).backup.is_some(), "the place is My Drive itself");
    assert!(rig.step(rig.found().first()).backup.is_some(), "the place is a folder in My Drive");
    assert!(rig.settings().watched.is_some());
    let mut waiting = Rig::new(2);
    fs::create_dir(waiting.papers()).expect("makes");
    waiting.root = None;
    let done = waiting.step(waiting.found().first());
    assert_eq!((waiting.settings().backup, waiting.settings().watched, done, waiting.notes().len()), (None, None, Places::default(), 0));
    // A place he has stays, in Google's drive or not.
    let had = Rig::with_place(2);
    let mut had_it = had;
    had_it.root = None;
    assert_eq!(had_it.step(had_it.found().first()).backup.as_deref(), Some(BACKUP_LABEL));
}

#[test]
fn a_papers_folder_outside_google_drive_is_not_set() {
    let mut rig = Rig::new(2);
    let apart = rig.cloud.path().join("Elsewhere");
    fs::create_dir(&apart).expect("makes");
    fs::create_dir(rig.papers()).expect("makes");
    // The backup place lies in the drive, the papers folder beside it does not: the drive is only the place of the backup.
    rig.root = Some(rig.backup());
    let done = rig.step(rig.found().first());
    assert_eq!((done.backup.is_some(), done.papers, rig.settings().watched), (true, None, None));
}

/// A drive that does not answer until the test lets it.
#[derive(Default)]
struct Hangs { open: Mutex<bool>, changed: Condvar }
impl Hangs {
    fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.changed.notify_all();
    }
    fn wait(&self) {
        let mut open = self.open.lock().unwrap();
        while !*open { open = self.changed.wait(open).unwrap(); }
    }
}
struct Waits(Arc<Hangs>, OnDisk);
impl Reach for Waits {
    fn is_folder(&self, path: &Path) -> bool {
        self.0.wait();
        self.1.is_folder(path)
    }
    fn newest(&self, folder: &Path) -> Result<Option<Found>, ()> { self.1.newest(folder) }
    fn my_drive(&self) -> Option<PathBuf> {
        self.0.wait();
        self.1.my_drive()
    }
    fn keep(&self, found: &Found) -> bool { self.1.keep(found) }
}

#[test]
fn a_drive_that_does_not_answer_holds_up_nothing_sets_nothing_and_a_call_that_comes_back_late_writes_no_note() {
    let rig = Rig::new(3);
    fs::create_dir(rig.papers()).expect("makes");
    let (hangs, gate) = (Arc::new(Hangs::default()), Gate::default());
    let reach: Arc<dyn Reach> = Arc::new(Waits(Arc::clone(&hangs), rig.disk()));
    let before = (rig.settings(), tree(rig.cloud.path()));
    let began = Instant::now();
    let done = places_after(&rig.intake, rig.found().last(), &gate, Duration::from_millis(100), &reach);
    assert!(began.elapsed() < Duration::from_secs(3), "the restore is not held up");
    assert_eq!(done, Some(Places::default()), "no place is set, and the page says so");
    // The call that did not return keeps the next one away, as at the first start.
    assert_eq!(places_after(&rig.intake, rig.found().last(), &gate, Duration::from_millis(100), &reach), Some(Places::default()));
    hangs.release();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!((rig.settings(), tree(rig.cloud.path())), before, "when it does return it has set nothing and written no note");
    assert!(rig.step(rig.found().last()).backup.is_some(), "a drive that answers is looked at");
}

#[test]
fn a_drive_that_does_not_answer_is_no_reason_to_say_choose_a_place_to_one_who_has_one() {
    let rig = Rig::new(3);
    let mine = rig.cloud.path().join("mine");
    fs::create_dir(&mine).expect("makes");
    rig.intake.choose(Which::Backup, &mine).expect("chosen");
    let (hangs, gate) = (Arc::new(Hangs::default()), Gate::default());
    let reach: Arc<dyn Reach> = Arc::new(Waits(Arc::clone(&hangs), rig.disk()));
    let before = rig.settings();
    assert_eq!(places_after(&rig.intake, rig.found().last(), &gate, Duration::from_millis(100), &reach), None, "whether it is reached is not known: nothing is said");
    hangs.release();
    assert_eq!(rig.settings(), before);
}

#[test]
fn the_step_itself_makes_renames_and_removes_nothing_but_the_notes_that_keep_two_files() {
    let rig = Rig::new(3);
    fs::create_dir(rig.papers()).expect("makes");
    fs::write(rig.papers().join("Statement.pdf"), b"paper").expect("writes");
    let before = tree(rig.cloud.path());
    let found = rig.found();
    rig.step(found.last());
    let after = tree(rig.cloud.path());
    for (path, bytes) in &before { assert_eq!(after.get(path), Some(bytes), "{path:?} is the same"); }
    let new: Vec<_> = after.keys().filter(|k| !before.contains_key(*k)).map(|k| k.file_name().expect("named").to_owned()).collect();
    let mut notes: Vec<std::ffi::OsString> = [found.last(), found.first()].into_iter().flatten().map(|f| format!("{}.keep", f.path().file_name().and_then(|n| n.to_str()).expect("named")).into()).collect();
    notes.sort();
    let mut new = new;
    new.sort();
    assert_eq!(new, notes, "exactly the two notes: the file he used and the newest");
    let loose = rig.step(None);
    assert_eq!(loose.backup.as_deref(), Some(BACKUP_LABEL), "a place that is set stays");
    assert_eq!(tree(rig.cloud.path()), after, "and nothing more is written");
}

#[test]
fn after_twelve_backups_ten_files_remain_an_older_one_is_restored_twelve_more_are_made_and_the_used_and_the_newest_unchosen_are_still_there() {
    let rig = Rig::new(12);
    let found = rig.found();
    let (used, newest) = (&found[5], &found[0]);
    let (used_bytes, newest_bytes) = (fs::read(used.path()).expect("reads"), fs::read(newest.path()).expect("reads"));
    rig.step(Some(used));
    assert_eq!(rig.notes().len(), 2, "the file used and the newest are marked");
    rig.back_up(12);
    let now = rig.records();
    assert_eq!(fs::read(used.path()).expect("the used file is there"), used_bytes);
    assert_eq!(fs::read(newest.path()).expect("the newest unchosen file is there"), newest_bytes);
    assert_eq!(now.len(), 12, "the two kept and the ten newest of the others, which is the normal rule");
    let after = rig.found();
    let others: Vec<_> = after.iter().filter(|f| !f.kept).collect();
    assert_eq!(others.len(), 10, "ten of the others, as the normal rule says");
    assert!(others.iter().all(|f| f.made > newest.made), "and they are the newest, so those of the twelve that he did not choose are thinned as always");
}

#[test]
fn when_the_file_used_is_the_newest_only_it_is_marked() {
    let rig = Rig::new(3);
    let found = rig.found();
    rig.step(found.first());
    assert_eq!(rig.notes().len(), 1, "one note for one file");
    assert!(rig.found().first().is_some_and(|f| f.kept));
}

#[test]
fn a_note_that_is_there_already_is_not_written_again_and_the_other_file_is_marked() {
    let rig = Rig::new(3);
    let found = rig.found();
    Backup::keep_found(&found[2]).expect("kept before");
    let stamp = fs::metadata(rig.notes()[0].clone()).expect("there").modified().expect("a time");
    std::thread::sleep(Duration::from_millis(20));
    rig.step(rig.found().last());
    assert_eq!(rig.notes().len(), 2, "the oldest was marked already, so only the newest is added");
    assert_eq!(fs::metadata(rig.notes().iter().find(|n| n.to_string_lossy().contains(found[2].path().file_name().and_then(|n| n.to_str()).expect("named"))).expect("there")).expect("there").modified().expect("a time"), stamp);
}

#[test]
fn a_backup_of_another_sheet_sets_the_places_marks_nothing_and_the_next_backup_lands_in_this_sheets_own_folder() {
    let rig = Rig::new(1);
    let other = Rig::new(0);
    let place = rig.backup();
    let elsewhere = open(&other.home);
    elsewhere.choose(Which::Backup, &place).expect("chosen");
    other.home.pass(10);
    elsewhere.backup_now();
    assert!(elsewhere.turn_backup());
    let theirs_folder = place.join(format!("HARVEST backup {}", other.home.id.sheet()));
    let theirs = |folder: &Path| -> BTreeMap<PathBuf, Vec<u8>> { fs::read_dir(folder).expect("lists").map(|e| e.expect("entry").path()).filter(|p| p.is_file()).map(|p| (p.clone(), fs::read(p).expect("reads"))).collect() };
    let before = theirs(&theirs_folder);
    assert!(!before.is_empty());
    let found = Backup::find(&place).expect("finds");
    let used = found.iter().find(|f| f.sheet == other.home.id.sheet()).expect("the other sheet's file");
    rig.step(Some(used));
    assert!(rig.settings().backup.is_some());
    assert_eq!((rig.notes().len(), theirs(&theirs_folder)), (0, before.clone()), "no note in either folder: the other sheet's is not ours to mark");
    rig.back_up(1);
    assert_eq!(rig.records().len(), 2, "the next backup lands in this sheet's own folder");
    assert_eq!(theirs(&theirs_folder), before, "and the other sheet's files are as they were");
}

#[test]
fn the_places_and_the_finished_first_steps_are_there_after_a_restart() {
    let rig = Rig::new(2);
    fs::create_dir(rig.papers()).expect("makes");
    rig.intake.first_after_restore();
    rig.step(rig.found().first());
    let Rig { home, intake, cloud, .. } = rig;
    drop(intake);
    let again = open(&home);
    assert_eq!(again.settings().backup.as_deref(), Some(BACKUP_LABEL));
    assert_eq!(again.settings().watched.as_deref(), Some(PAPERS_LABEL));
    assert_eq!(again.first_step(), 0);
    let kept = settings::load(&home.docs).expect("settings");
    assert_eq!((kept.backup, kept.watched, kept.first), (Some(canonical(&cloud.path().join("My Drive").join("HARVEST backup"))), Some(canonical(&cloud.path().join("My Drive").join("HARVEST papers"))), Some(0)));
}

#[test]
fn the_top_of_a_drive_has_a_name_for_the_page() {
    assert_eq!(engine::label(Path::new("/")), "Whole drive");
    assert_eq!(engine::label(Path::new("/Drive/My Drive")), "Drive \u{203a} My Drive");
}
