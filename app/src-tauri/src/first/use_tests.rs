//! F9 to F13 of docs/specs/W5-first-start.md, on real temporary folders: the one press that makes his two folders. The drive
//! is a folder of this test; Google's app is a stand-in that lists it. Every name is invented.
use super::{
    look::{Drive as Volume, Google},
    make::{Disk, Kind, Real},
    Drive,
};
use crate::{
    first_commands::{self, FirstView, Looked, Page, Used},
    intake::{engine::{self, Intake}, fixture::Home, read::Pdfium, settings, Code},
    intake_commands::Or,
};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{atomic::{AtomicUsize, Ordering}, Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

const PAPERS: &str = "HARVEST papers";
const BACKUP: &str = "HARVEST backup";

/// An invented PC: the drives it shows, and whether Google's app is there. What a root lists is what is in the folder.
#[derive(Clone)]
struct Pc {
    drives: Vec<(PathBuf, String)>,
    installed: bool,
    running: bool,
    /// The app fails (a panic) at `running`.
    panics: bool,
}

impl Google for Pc {
    fn drives(&self) -> Vec<Volume> {
        self.drives.iter().map(|(root, name)| Volume { root: root.clone(), name: name.clone(), file_system: "FAT32".to_owned() }).collect()
    }
    fn folders(&self, root: &Path) -> Option<Vec<String>> {
        let entries = fs::read_dir(root).ok()?;
        Some(entries.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().into_string().ok()).collect())
    }
    fn installed(&self) -> bool { self.installed }
    fn running(&self) -> bool {
        assert!(!self.panics, "a stand-in that fails");
        self.running
    }
}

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

/// His PC: records, a stand-in for Google's app, and a Drive that is a folder of this test.
struct Rig {
    home: Home,
    intake: Arc<Intake>,
    /// The folder that holds `G`, the drive. `My Drive` is in it.
    cloud: tempfile::TempDir,
    pc: Pc,
    /// The settings as the records opened with them.
    base: settings::Settings,
}

impl Rig {
    fn new() -> Rig {
        let home = Home::new();
        let intake = Intake::open(Arc::new(home.shared()), &home.dir.path().join("records"), home.id, Some(&home.inbox()), Box::new(Pdfium::load(Path::new("nowhere"))), engine::on_disk());
        let cloud = tempfile::tempdir().expect("a folder");
        fs::create_dir_all(cloud.path().join("G").join("My Drive")).expect("makes");
        let pc = Pc { drives: vec![(cloud.path().join("G"), "Google Drive".to_owned())], installed: true, running: true, panics: false };
        let base = settings::load(&home.docs).expect("settings");
        Rig { home, intake, cloud, pc, base }
    }
    fn my_drive(&self) -> PathBuf { self.cloud.path().join("G").join("My Drive") }
    fn drive(&self, disk: impl Disk + 'static) -> Drive {
        let mut drive = Drive::with(Arc::new(self.pc.clone()), Arc::new(disk));
        drive.limits.settle = Duration::ZERO;
        drive
    }
    fn settings(&self) -> settings::Settings { settings::load(&self.home.docs).expect("settings") }
    fn in_my_drive(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.my_drive()).expect("lists").map(|e| e.expect("entry").file_name().into_string().expect("a name")).collect();
        names.sort();
        names
    }
}

fn refused(code: Code) -> Used { Used::Refused { code, about: None } }

/// Keeps the settings from being saved: a folder stands where their file lies.
struct Unkeepable { path: PathBuf, kept: Vec<u8> }
impl Unkeepable {
    fn at(home: &Home) -> Unkeepable {
        let path = home.dir.path().join("records").join("settings.sealed");
        let kept = fs::read(&path).expect("settings are kept");
        fs::remove_file(&path).expect("takes it away");
        fs::create_dir(&path).expect("in its place");
        Unkeepable { path, kept }
    }
    fn mend(self) {
        fs::remove_dir(&self.path).expect("takes it away");
        fs::write(&self.path, self.kept).expect("puts it back");
    }
}

/// A disk whose `make` waits until the test lets it go, then makes the folder.
#[derive(Default)]
struct Waits { open: Mutex<bool>, changed: Condvar, begun: AtomicUsize }
impl Waits {
    fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.changed.notify_all();
    }
    fn until_begun(&self) {
        let ends = Instant::now() + Duration::from_secs(5);
        while self.begun.load(Ordering::SeqCst) == 0 {
            assert!(Instant::now() < ends, "the call never began");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
struct Blocks(Arc<Waits>);
impl Disk for Blocks {
    fn kind(&self, path: &Path) -> Kind { Real.kind(path) }
    fn make(&self, path: &Path) -> io::Result<()> {
        self.0.begun.fetch_add(1, Ordering::SeqCst);
        let mut open = self.0.open.lock().unwrap();
        while !*open { open = self.0.changed.wait(open).unwrap(); }
        drop(open);
        Real.make(path)
    }
}

/// A disk that does not make the `n`th folder.
struct Fails { at: usize, made: AtomicUsize }
impl Disk for Fails {
    fn kind(&self, path: &Path) -> Kind { Real.kind(path) }
    fn make(&self, path: &Path) -> io::Result<()> {
        if self.made.fetch_add(1, Ordering::SeqCst) + 1 == self.at { return Err(io::ErrorKind::PermissionDenied.into()); }
        Real.make(path)
    }
}

/// A disk on which each folder is made by somebody else between the look and the call.
#[derive(Default)]
struct Races;
impl Disk for Races {
    fn kind(&self, path: &Path) -> Kind { if path.exists() { Kind::Folder } else { Kind::Gone } }
    fn make(&self, path: &Path) -> io::Result<()> {
        Real.make(path)?;
        Real.make(path)
    }
}

/// F9: a press in any state but "ready" makes nothing: the tree is the same, byte for byte, with no new entry.
#[test]
fn f9_makes_no_folder_unless_the_state_is_ready_and_nothing_is_in_the_way() {
    let rig = Rig::new();
    fs::write(rig.my_drive().join("Notes.txt"), b"mine").expect("writes");
    let more = |rig: &Rig, name: &str, folders: &[&str]| {
        let root = rig.cloud.path().join(name);
        for folder in folders { fs::create_dir_all(root.join(folder)).expect("makes"); }
        root
    };
    let (second, bare) = (more(&rig, "H", &["My Drive"]), more(&rig, "J", &["Photos"]));
    let ready = rig.pc.clone();
    let cases: Vec<(&str, Pc, Used)> = vec![
        ("the app is not there", Pc { drives: vec![], installed: false, running: false, ..ready.clone() }, Used::State { state: Looked::Missing }),
        ("the app is not running", Pc { running: false, ..ready.clone() }, Used::State { state: Looked::NotReady }),
        ("two drives", Pc { drives: vec![ready.drives[0].clone(), (second, "Google Drive (2)".to_owned())], ..ready.clone() }, Used::State { state: Looked::Several }),
        ("a drive without My Drive", Pc { drives: vec![(bare, "Google Drive".to_owned())], ..ready.clone() }, Used::State { state: Looked::NotRecognised }),
        ("the app fails", Pc { panics: true, ..ready.clone() }, Used::State { state: Looked::NotReady }),
    ];
    let before = tree(rig.cloud.path());
    for (what, pc, answer) in cases {
        let drive = Drive::with(Arc::new(pc), Arc::new(Real));
        assert_eq!(drive.use_drive(&rig.intake, false), answer, "{what}");
        assert_eq!(tree(rig.cloud.path()), before, "{what}: the tree is the same");
        assert_eq!(rig.settings(), rig.base, "{what}: nothing was set");
    }
    // A backup place is set already: `wrong_state`, and nothing is made.
    let chosen = rig.home.dir.path().join("chosen");
    fs::create_dir(&chosen).expect("makes");
    rig.intake.choose(engine::Which::Backup, &chosen).expect("chosen");
    let (before, kept) = (tree(rig.cloud.path()), rig.settings());
    assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), refused(Code::WrongState));
    assert_eq!((tree(rig.cloud.path()), rig.settings()), (before, kept));
}

/// F9: another sheet's backup stops the press before anything is made, and so does a drive whose root changes between two looks.
#[test]
fn f9_a_backup_of_another_sheet_and_a_drive_that_moves_stop_it_before_anything_is_made() {
    let rig = Rig::new();
    let other = rig.my_drive().join(BACKUP).join("HARVEST backup 1111-1111");
    fs::create_dir_all(&other).expect("makes");
    fs::write(other.join("records 2026-12-22 140233 00001234 9f3a21c7.harvest"), b"theirs").expect("writes");
    let before = tree(rig.cloud.path());
    let answer = rig.drive(Real).use_drive(&rig.intake, false);
    assert_eq!(answer, Used::Refused { code: Code::DriveOtherBackup, about: Some("1111-1111".to_owned()) });
    assert_eq!(tree(rig.cloud.path()), before);
    assert_eq!(rig.settings(), rig.base);

    // The drive that showed itself is gone a moment later, and another stands in its place.
    struct Moves(Mutex<usize>, PathBuf, PathBuf);
    impl Google for Moves {
        fn drives(&self) -> Vec<Volume> {
            let mut looked = self.0.lock().unwrap();
            *looked += 1;
            let root = if *looked == 1 { &self.1 } else { &self.2 };
            vec![Volume { root: root.clone(), name: "Google Drive".to_owned(), file_system: "FAT32".to_owned() }]
        }
        fn folders(&self, _: &Path) -> Option<Vec<String>> { Some(vec!["My Drive".to_owned()]) }
        fn installed(&self) -> bool { true }
        fn running(&self) -> bool { true }
    }
    let (g, h) = (rig.cloud.path().join("G"), rig.cloud.path().join("H"));
    fs::create_dir_all(h.join("My Drive")).expect("makes");
    let mut drive = Drive::with(Arc::new(Moves(Mutex::new(0), g, h)), Arc::new(Real));
    drive.limits.settle = Duration::ZERO;
    let before = tree(rig.cloud.path());
    assert_eq!(drive.use_drive(&rig.intake, true), Used::State { state: Looked::NotReady });
    assert_eq!(tree(rig.cloud.path()), before);
}

/// F10: none, one or both folders there; a file with the name; a folder that cannot be made in; one that appears between the look and the call.
#[test]
fn f10_the_two_folders_are_made_or_used_and_what_was_in_them_stays() {
    for there in [&[][..], &[PAPERS][..], &[BACKUP][..], &[PAPERS, BACKUP][..]] {
        let rig = Rig::new();
        for name in there {
            fs::create_dir(rig.my_drive().join(name)).expect("makes");
            fs::write(rig.my_drive().join(name).join("Kept.txt"), name.as_bytes()).expect("writes");
        }
        let before = tree(&rig.my_drive());
        assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), Used::Done, "{there:?}");
        assert_eq!(rig.in_my_drive(), [BACKUP, PAPERS]);
        let after = tree(&rig.my_drive());
        for (path, bytes) in &before { assert_eq!(after.get(path), Some(bytes), "{there:?}: {path:?} is as it was"); }
        let s = rig.settings();
        assert_eq!((s.first, s.paused, s.good, s.next.as_str()), (Some(3), false, None, ""));
        assert!(s.watched.is_some_and(|w| w.ends_with(PAPERS)) && s.backup.is_some_and(|b| b.ends_with(BACKUP)), "both places are set");
    }

    // A file has the name of a folder: nothing is set, and the file is as it was.
    for name in [PAPERS, BACKUP] {
        let rig = Rig::new();
        fs::write(rig.my_drive().join(name), b"a file").expect("writes");
        let before = tree(rig.cloud.path());
        let answer = rig.drive(Real).use_drive(&rig.intake, false);
        assert_eq!(answer, Used::Refused { code: Code::DriveNameTaken, about: Some(name.to_owned()) });
        assert_eq!(rig.settings(), rig.base);
        let after = tree(rig.cloud.path());
        for (path, bytes) in &before { assert_eq!(after.get(path), Some(bytes)); }
    }

    // A folder that cannot be made in.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let rig = Rig::new();
        fs::set_permissions(rig.my_drive(), fs::Permissions::from_mode(0o555)).expect("locks");
        let answer = rig.drive(Real).use_drive(&rig.intake, false);
        fs::set_permissions(rig.my_drive(), fs::Permissions::from_mode(0o755)).expect("unlocks");
        assert_eq!(answer, refused(Code::DriveNoFolder));
        assert!(rig.in_my_drive().is_empty());
        assert_eq!(rig.settings(), rig.base);
    }

    // "My Drive" is gone between the look and the call: no folder is made above the two, and so none is made at all.
    struct Ghost(PathBuf);
    impl Google for Ghost {
        fn drives(&self) -> Vec<Volume> { vec![Volume { root: self.0.clone(), name: "Google Drive".to_owned(), file_system: "FAT32".to_owned() }] }
        fn folders(&self, _: &Path) -> Option<Vec<String>> { Some(vec!["My Drive".to_owned()]) }
        fn installed(&self) -> bool { true }
        fn running(&self) -> bool { true }
    }
    let rig = Rig::new();
    fs::remove_dir(rig.my_drive()).expect("takes it away");
    let mut drive = Drive::with(Arc::new(Ghost(rig.cloud.path().join("G"))), Arc::new(Real));
    drive.limits.settle = Duration::ZERO;
    assert_eq!(drive.use_drive(&rig.intake, false), refused(Code::DriveNoFolder));
    assert!(tree(rig.cloud.path()).keys().all(|path| path.as_os_str() == "G"), "not even My Drive was made");

    // The folders appear between the look and the call: they are used.
    let rig = Rig::new();
    assert_eq!(rig.drive(Races).use_drive(&rig.intake, false), Used::Done);
    assert_eq!(rig.in_my_drive(), [BACKUP, PAPERS]);
}

/// F10: a failure at each step leaves the settings whole old or whole new, and a second press ends with two folders.
#[test]
fn f10_a_failure_at_each_step_leaves_the_old_settings_and_the_second_press_finds_the_folders() {
    // The second folder is not made.
    let rig = Rig::new();
    let answer = rig.drive(Fails { at: 2, made: AtomicUsize::new(0) }).use_drive(&rig.intake, false);
    assert_eq!(answer, refused(Code::DriveNoFolder));
    assert_eq!((rig.in_my_drive(), rig.settings()), ([PAPERS.to_owned()].to_vec(), rig.base.clone()));
    assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), Used::Done);
    assert_eq!(rig.in_my_drive(), [BACKUP, PAPERS], "two folders, not three");

    // The settings cannot be kept.
    let rig = Rig::new();
    let broken = Unkeepable::at(&rig.home);
    assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), refused(Code::Io));
    assert_eq!(rig.intake.settings().backup, None, "memory has the old places");
    broken.mend();
    assert_eq!(rig.settings(), rig.base, "the file has the old places");
    assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), Used::Done);
    assert_eq!(rig.in_my_drive(), [BACKUP, PAPERS], "two folders, not four");
    assert_eq!(rig.intake.settings().backup.as_deref(), Some("My Drive \u{203a} HARVEST backup"));
    assert!(rig.settings().watched.is_some());

    // The papers folder he chose stays, and only the backup folder is made.
    let rig = Rig::new();
    let chosen = rig.home.dir.path().join("papers");
    fs::create_dir(&chosen).expect("makes");
    rig.intake.choose(engine::Which::Watched, &chosen).expect("chosen");
    assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), Used::Done);
    assert_eq!(rig.in_my_drive(), [BACKUP]);
    assert_eq!(rig.settings().watched, Some(fs::canonicalize(&chosen).expect("resolves")));

    // His inbox is inside the drive: the new folders may not lie in it.
    let rig = Rig::new();
    rig.intake.choose(engine::Which::Inbox, &rig.my_drive()).expect("chosen");
    assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), refused(Code::PlaceOverlap));
    assert_eq!(rig.settings().backup, None);
}

/// F11: one press at a time; a panic lets go; a call that does not return gives `drive_no_answer`, and one that comes back late changes nothing.
#[test]
fn f11_two_presses_at_once_make_one_change() {
    let rig = Rig::new();
    let waits = Arc::new(Waits::default());
    let drive = Arc::new(rig.drive(Blocks(Arc::clone(&waits))));
    let first = {
        let (drive, intake) = (Arc::clone(&drive), Arc::clone(&rig.intake));
        std::thread::spawn(move || drive.use_drive(&intake, false))
    };
    waits.until_begun();
    assert_eq!(drive.use_drive(&rig.intake, false), Used::State { state: Looked::Working });
    assert_eq!(drive.look(), Looked::Working, "a look meanwhile");
    assert_eq!(rig.settings(), rig.base);
    waits.release();
    assert_eq!(first.join().expect("ends"), Used::Done);
    assert_eq!(rig.in_my_drive(), [BACKUP, PAPERS]);
    assert_eq!(drive.look(), Looked::Ready, "let go again");
    assert_eq!(drive.use_drive(&rig.intake, false), refused(Code::WrongState), "the places are set: no second change");
}

#[test]
fn f11_a_panic_in_the_press_lets_go_of_it() {
    let rig = Rig::new();
    let drive = rig.drive(Real);
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _taken = drive.take(super::PRESSING).expect("free");
        assert!(drive.take(super::PRESSING).is_none(), "one at a time");
        panic!("a press that fails");
    }));
    assert!(caught.is_err());
    assert_eq!(drive.look(), Looked::Ready, "a third call works");
    // Google's app failing inside a call of the gate is a state, not a stop.
    let failing = Drive::with(Arc::new(Pc { panics: true, ..rig.pc.clone() }), Arc::new(Real));
    assert_eq!(failing.look(), Looked::NotReady);
    assert_eq!(failing.look(), Looked::NotReady);
}

/// F11: `create_dir` that does not come back within the limit: `drive_no_answer`, nothing set; when it comes back, the settings stay as they were.
#[test]
fn f11_a_call_that_comes_back_late_changes_no_setting() {
    let rig = Rig::new();
    let waits = Arc::new(Waits::default());
    let mut drive = rig.drive(Blocks(Arc::clone(&waits)));
    drive.limits.making = Duration::from_millis(150);
    let begun = Instant::now();
    assert_eq!(drive.use_drive(&rig.intake, false), refused(Code::DriveNoAnswer));
    assert!(begun.elapsed() < Duration::from_secs(3), "the press did not wait for the call");
    assert_eq!(rig.settings(), rig.base);
    waits.release();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(rig.settings(), rig.base, "the late call changed no setting");
    assert_eq!((rig.intake.settings().backup, rig.intake.settings().watched), (None, None));
    assert_eq!(rig.in_my_drive(), [PAPERS], "the call that came back late made its one folder and no other");
    // The next press finds what is there and ends.
    let ends = Instant::now() + Duration::from_secs(5);
    let mut again = Drive::with(Arc::new(rig.pc.clone()), Arc::new(Real));
    again.limits.settle = Duration::ZERO;
    assert_eq!(again.use_drive(&rig.intake, false), Used::Done);
    assert!(Instant::now() < ends);
    assert_eq!(rig.in_my_drive(), [BACKUP, PAPERS]);
}

/// F12: the backup of another sheet stops it with its number; with `anyway` both lie side by side and the other is untouched; this sheet's own is no question.
#[test]
fn f12_another_sheet_stops_it_and_with_anyway_neither_touches_the_other() {
    let rig = Rig::new();
    let other = rig.my_drive().join(BACKUP).join("HARVEST backup 1111-1111");
    fs::create_dir_all(&other).expect("makes");
    fs::write(other.join("records 2026-12-22 140233 00001234 9f3a21c7.harvest"), b"theirs").expect("writes");
    let theirs = tree(&other);
    let drive = rig.drive(Real);
    assert_eq!(drive.use_drive(&rig.intake, false), Used::Refused { code: Code::DriveOtherBackup, about: Some("1111-1111".to_owned()) });
    assert_eq!(rig.in_my_drive(), [BACKUP], "nothing was made");

    assert_eq!(drive.use_drive(&rig.intake, true), Used::Done);
    rig.home.pass(1000);
    assert!(rig.intake.turn_backup(), "the first backup is asked for");
    let mine = rig.my_drive().join(BACKUP).join(format!("HARVEST backup {}", rig.home.id.sheet()));
    assert!(mine.is_dir() && fs::read_dir(&mine).expect("lists").count() > 0, "a backup of this sheet lies beside");
    assert_eq!(tree(&other), theirs, "the other is untouched");

    // Its own sheet's folder is no question.
    let rig = Rig::new();
    fs::create_dir_all(rig.my_drive().join(BACKUP).join(format!("HARVEST backup {}", rig.home.id.sheet()))).expect("makes");
    assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), Used::Done);
}

/// F13: what the page is told holds no path, letter or name of a drive, even when the drive's name holds an address.
#[test]
fn f13_no_answer_holds_a_path_a_letter_or_the_name_of_a_drive() {
    let mut rig = Rig::new();
    rig.pc.drives[0].1 = "Google Drive (https://example.org/x)".to_owned();
    let (cloud, home) = (rig.cloud.path().to_string_lossy().into_owned(), rig.home.dir.path().to_string_lossy().into_owned());
    let drive = rig.drive(Real);
    let mut said = vec![serde_json::to_string(&drive.look()).unwrap(), serde_json::to_string(&drive.use_drive(&rig.intake, false)).unwrap()];
    said.push(serde_json::to_string(&first_commands::view(&rig.intake)).unwrap());
    said.push(serde_json::to_string(&first_commands::at(&rig.intake, 0)).unwrap());
    said.push(serde_json::to_string(&first_commands::page(|| false)).unwrap());
    said.push(serde_json::to_string(&first_commands::page(|| true)).unwrap());
    let answers: Vec<String> = all_answers().iter().map(ToString::to_string).collect();
    for text in said.iter().chain(&answers) {
        for part in [cloud.as_str(), home.as_str(), "example.org", "https", "Google Drive", "My Drive", "\\", "/"] {
            assert!(!text.contains(part), "{text} holds {part}");
        }
        // No drive letter: a capital, a colon.
        assert!(!text.as_bytes().windows(2).any(|w| w[0].is_ascii_uppercase() && w[1] == b':'), "{text}");
    }
    assert_eq!(said[0], r#""ready""#);
    assert_eq!(said[1], r#"{"result":"done"}"#);
    assert_eq!(said[2], r#"{"step":3}"#);
}

/// Every answer the five commands can give, as the page gets them.
fn all_answers() -> Vec<serde_json::Value> {
    let each = |state| serde_json::to_value(Used::State { state }).unwrap();
    let states = [Looked::Missing, Looked::NotReady, Looked::Several, Looked::NotRecognised, Looked::Ready, Looked::Working];
    let codes = [Code::DriveOtherBackup, Code::DriveNameTaken, Code::DriveNoFolder, Code::DriveNoAnswer, Code::PlaceOverlap, Code::PlaceUnusable, Code::DiskFull, Code::Io, Code::WrongState];
    let mut all: Vec<serde_json::Value> = states.iter().map(|s| serde_json::to_value(s).unwrap()).collect();
    all.extend(states.into_iter().map(each));
    all.push(serde_json::to_value(Used::Done).unwrap());
    all.extend(codes.iter().map(|c| serde_json::to_value(Used::Refused { code: *c, about: None }).unwrap()));
    all.push(serde_json::to_value(Used::Refused { code: Code::DriveOtherBackup, about: Some("1111-1111".to_owned()) }).unwrap());
    all.push(serde_json::to_value(Used::Refused { code: Code::DriveNameTaken, about: Some(PAPERS.to_owned()) }).unwrap());
    all.extend([3, 0].map(|step| serde_json::to_value(FirstView { step }).unwrap()));
    all.extend([false, true].map(|opened| serde_json::to_value(Page { opened }).unwrap()));
    all.push(serde_json::to_value(Or::<FirstView>::Code { code: Code::WrongState }).unwrap());
    all
}

/// C1 for the five commands: the files the page is tested with are what the real types serialise.
#[test]
fn the_contract_file_is_what_the_real_types_serialise() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract/first.json");
    let text = serde_json::to_string_pretty(&all_answers()).expect("serialises") + "\n";
    if std::env::var_os("HARVEST_WRITE_CONTRACT").is_some_and(|v| v == "1") { fs::write(&path, &text).expect("writes the contract"); }
    assert_eq!(fs::read_to_string(&path).unwrap_or_default(), text, "first.json differs from what the real types serialise");
}

/// Only the commands the page may call, with the one address; each takes what its name says.
#[test]
fn the_one_address_is_google_s_page_and_the_step_is_three_or_nothing() {
    assert_eq!(super::GOOGLE_PAGE, "https://support.google.com/drive/answer/10838124#windows&zippy=%2Cinstall-on-windows");
    let rig = Rig::new();
    assert_eq!(rig.intake.first_at(2), Err(Code::WrongState));
    assert_eq!(rig.intake.first_at(3), Ok(()));
    assert_eq!(first_commands::view(&rig.intake).step, 3);
    assert_eq!(rig.intake.first_at(0), Ok(()));
    assert_eq!(rig.intake.first_step(), 0);
}

/// A disk that cannot tell, at its `at`th answer about `HARVEST backup`.
struct Unsure { at: usize, asked: AtomicUsize }
impl Disk for Unsure {
    fn kind(&self, path: &Path) -> Kind {
        if path.ends_with(BACKUP) && self.asked.fetch_add(1, Ordering::SeqCst) + 1 == self.at { Kind::Unknown } else { Real.kind(path) }
    }
    fn make(&self, path: &Path) -> io::Result<()> { Real.make(path) }
}

/// Item 1: an answer that is not "gone" is never taken for "no backup here": the other sheet's backup is not passed over.
#[test]
fn an_answer_that_cannot_tell_is_never_taken_for_no_backup_here() {
    for at in [1, 2] {
        let rig = Rig::new();
        fs::create_dir_all(rig.my_drive().join(BACKUP).join("HARVEST backup 1111-1111")).expect("makes");
        let before = tree(rig.cloud.path());
        assert_eq!(rig.drive(Unsure { at, asked: AtomicUsize::new(0) }).use_drive(&rig.intake, false), refused(Code::DriveNoFolder), "answer {at}");
        assert_eq!(tree(rig.cloud.path()), before, "answer {at}");
        assert_eq!(rig.settings(), rig.base);
    }
}

/// Item 2: both names are looked at before the first folder is made.
#[test]
fn a_file_in_the_way_of_the_second_folder_stops_the_press_before_the_first_is_made() {
    let rig = Rig::new();
    fs::write(rig.my_drive().join(BACKUP), b"a file").expect("writes");
    let before = tree(rig.cloud.path());
    assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), Used::Refused { code: Code::DriveNameTaken, about: Some(BACKUP.to_owned()) });
    assert_eq!(tree(rig.cloud.path()), before, "byte for byte, and nothing new");
    // The same where the system cannot say what the second name is.
    let rig = Rig::new();
    let before = tree(rig.cloud.path());
    assert_eq!(rig.drive(Unsure { at: 1, asked: AtomicUsize::new(0) }).use_drive(&rig.intake, false), refused(Code::DriveNoFolder));
    assert_eq!(tree(rig.cloud.path()), before);
}

/// Item 3: a look is made once at each step: not ready at the first, ready at the next, is "not ready".
#[test]
fn a_drive_that_is_ready_only_at_the_second_look_is_not_ready() {
    struct Later(AtomicUsize, PathBuf);
    impl Google for Later {
        fn drives(&self) -> Vec<Volume> { vec![Volume { root: self.1.clone(), name: "Google Drive".to_owned(), file_system: "FAT32".to_owned() }] }
        fn folders(&self, root: &Path) -> Option<Vec<String>> { Pc { drives: vec![], installed: true, running: true, panics: false }.folders(root) }
        fn installed(&self) -> bool { true }
        fn running(&self) -> bool { self.0.fetch_add(1, Ordering::SeqCst) > 0 }
    }
    let rig = Rig::new();
    let mut drive = Drive::with(Arc::new(Later(AtomicUsize::new(0), rig.cloud.path().join("G"))), Arc::new(Real));
    drive.limits.settle = Duration::ZERO;
    let before = tree(rig.cloud.path());
    assert_eq!(drive.use_drive(&rig.intake, false), Used::State { state: Looked::NotReady });
    assert_eq!(tree(rig.cloud.path()), before);
}

/// Item 5: the places are set only if what the plan was made of is what the settings are now.
#[test]
fn places_changed_since_the_plan_are_not_set() {
    let rig = Rig::new();
    let plan = rig.intake.drive_plan();
    let (papers, backup) = (rig.my_drive().join(PAPERS), rig.my_drive().join(BACKUP));
    for folder in [&papers, &backup] { fs::create_dir(folder).expect("makes"); }
    for (which, name) in [(engine::Which::Watched, "w"), (engine::Which::Inbox, "i"), (engine::Which::Exports, "e")] {
        let chosen = rig.home.dir.path().join(name);
        fs::create_dir(&chosen).expect("makes");
        rig.intake.choose(which, &chosen).expect("chosen");
        let kept = rig.settings();
        assert_eq!(rig.intake.use_places(&plan, Some(papers.clone()), backup.clone()), Err(Code::WrongState), "{which:?} changed");
        assert_eq!(rig.settings(), kept, "{which:?}: nothing was set");
    }
    let rig = Rig::new();
    let plan = rig.intake.drive_plan();
    for folder in [rig.my_drive().join(PAPERS), rig.my_drive().join(BACKUP)] { fs::create_dir(folder).expect("makes"); }
    assert_eq!(rig.intake.use_places(&plan, Some(rig.my_drive().join(PAPERS)), rig.my_drive().join(BACKUP)), Ok(()), "as it was");
}

/// Item 9: his own papers folder that holds the place of the backup folder is refused, before anything is made.
#[test]
fn a_papers_folder_of_his_that_holds_the_new_backup_folder_stops_the_press_before_anything_is_made() {
    for holder in [".", ".."] {
        let rig = Rig::new();
        let chosen = rig.my_drive().join(holder);
        rig.intake.choose(engine::Which::Watched, &chosen).expect("chosen");
        let before = tree(rig.cloud.path());
        assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), refused(Code::PlaceOverlap), "{holder}");
        assert_eq!(tree(rig.cloud.path()), before, "{holder}: nothing was made");
    }
}

/// Item 6: a restore that could not keep the end of the first steps leaves no press that makes folders.
#[test]
fn a_press_after_a_restore_that_could_not_keep_its_end_makes_nothing() {
    let rig = Rig::new();
    let broken = Unkeepable::at(&rig.home);
    rig.intake.first_after_restore();
    broken.mend();
    assert_eq!(rig.intake.first_step(), 0);
    let before = tree(rig.cloud.path());
    assert_eq!(rig.drive(Real).use_drive(&rig.intake, false), refused(Code::WrongState));
    assert_eq!(tree(rig.cloud.path()), before);
}

/// A Google whose `running` waits until the test lets it go: a look that holds the press.
struct Slow { pc: Pc, open: Arc<Waits> }
impl Google for Slow {
    fn drives(&self) -> Vec<Volume> { self.pc.drives() }
    fn folders(&self, root: &Path) -> Option<Vec<String>> { self.pc.folders(root) }
    fn installed(&self) -> bool { true }
    fn running(&self) -> bool {
        if self.open.begun.fetch_add(1, Ordering::SeqCst) == 0 {
            let mut open = self.open.open.lock().unwrap();
            while !*open { open = self.open.changed.wait(open).unwrap(); }
        }
        true
    }
}

/// Item 8: a press that comes while a look holds the flag waits for it; two presses still make one change.
#[test]
fn a_press_that_comes_during_a_look_is_not_lost_and_two_presses_make_one_change() {
    let rig = Rig::new();
    let waits = Arc::new(Waits::default());
    let mut drive = Drive::with(Arc::new(Slow { pc: rig.pc.clone(), open: Arc::clone(&waits) }), Arc::new(Real));
    drive.limits.settle = Duration::ZERO;
    let drive = Arc::new(drive);
    let looking = { let drive = Arc::clone(&drive); std::thread::spawn(move || drive.look()) };
    waits.until_begun();
    let presses: Vec<_> = (0..2).map(|_| {
        let (drive, intake) = (Arc::clone(&drive), Arc::clone(&rig.intake));
        std::thread::spawn(move || drive.use_drive(&intake, false))
    }).collect();
    std::thread::sleep(Duration::from_millis(200));
    waits.release();
    assert_eq!(looking.join().expect("ends"), Looked::Ready);
    let answers: Vec<Used> = presses.into_iter().map(|p| p.join().expect("ends")).collect();
    assert_eq!(answers.iter().filter(|a| **a == Used::Done).count(), 1, "one press makes the change: {answers:?}");
    assert!(answers.iter().all(|a| matches!(a, Used::Done | Used::State { state: Looked::Working } | Used::Refused { code: Code::WrongState, .. })), "{answers:?}");
    assert_eq!(rig.in_my_drive(), [BACKUP, PAPERS]);
}
