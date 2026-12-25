//! A1, A2, A4, A6 and the start check, with stand-ins for the network, the app and Windows. The
//! folder, the state file and the signatures are real.
use super::*;
use crate::worker::{Build, Screen, Session, System};
use harvest_core::{journal::DataKey, slot::StoreId, vault::{SecretStore, StoreError}};
use harvest_update::fetch::{release_installer, REPOSITORY};
use std::{
    cell::RefCell,
    collections::HashMap,
    io::Write,
    rc::Rc,
    sync::atomic::{AtomicBool, AtomicI64},
};

#[path = "../../../crates/update/tests/common/mod.rs"]
mod common;
use common::{bytes, installer, release_value, v, Key};

#[derive(Default)]
struct Net {
    pages: HashMap<String, Result<Vec<u8>, FetchError>>,
    asked: Vec<String>,
    /// Every request waits for this.
    hold: Option<mpsc::Receiver<()>>,
}

#[derive(Clone, Default)]
struct FakeNet(Arc<Mutex<Net>>);
impl Source for FakeNet {
    fn get(&self, url: &str, _: u64, to: &mut dyn Write, go_on: &dyn Fn(u64) -> bool) -> Result<(), FetchError> {
        let (page, hold) = {
            let mut net = locked(&self.0);
            net.asked.push(url.to_owned());
            (net.pages.get(url).cloned().unwrap_or(Err(FetchError::Refused(404))), net.hold.take())
        };
        if let Some(hold) = hold {
            let _ = hold.recv();
        }
        let page = page?;
        to.write_all(&page).map_err(|e| FetchError::Disk(e.kind()))?;
        go_on(page.len() as u64);
        Ok(())
    }
}

struct Seen {
    screen: Option<(Screen, Option<worker::Code>)>,
    rest: bool,
    backup: Result<(), intake::Code>,
    copy: Option<io::ErrorKind>,
    starts: bool,
    at_work: Option<bool>,
    yes: bool,
    free: Option<u64>,
    exporting: bool,
    log: Vec<String>,
}

/// The rest of the app and Windows together.
#[derive(Clone)]
struct Pc(Arc<Mutex<Seen>>);

impl Pc {
    fn new() -> Pc {
        Pc(Arc::new(Mutex::new(Seen {
            screen: Some((Screen::Open, None)), rest: true, backup: Ok(()), copy: None, starts: true, at_work: Some(false), yes: false,
            free: None, log: Vec::new(), exporting: false,
        })))
    }
    fn set(&self, change: impl FnOnce(&mut Seen)) { change(&mut locked(&self.0)); }
    fn note(&self, what: impl Into<String>) { locked(&self.0).log.push(what.into()); }
    fn log(&self) -> Vec<String> { std::mem::take(&mut locked(&self.0).log) }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

impl Around for Pc {
    fn screen(&self) -> Option<(Screen, Option<worker::Code>)> { locked(&self.0).screen }
    fn rest(&self) -> bool {
        self.note("rest");
        locked(&self.0).rest
    }
    fn exporting(&self) -> bool { locked(&self.0).exporting }
    fn backup(&self) -> Result<(), intake::Code> {
        self.note("backup");
        locked(&self.0).backup
    }
    fn copy_records(&self, to: &Path) -> io::Result<()> {
        self.note(format!("copy {}", file_name(to)));
        locked(&self.0).copy.map_or(Ok(()), |kind| Err(kind.into()))
    }
    fn close(&self) { self.note("close"); }
    fn reopen(&self) { self.note("reopen"); }
    fn release(&self) { self.note("release"); }
    fn exit(&self) { self.note("exit"); }
}

impl Machine for Pc {
    fn free(&self, _: &Path) -> Option<u64> { locked(&self.0).free }
    fn start(&self, installer: &Path) -> Option<Proc> {
        self.note(format!("start {}", file_name(installer)));
        locked(&self.0).starts.then_some(Proc { pid: 4321, started: Some(77) })
    }
    fn at_work(&self, process: Proc) -> Option<bool> {
        assert_eq!(process, Proc { pid: 4321, started: Some(77) });
        locked(&self.0).at_work
    }
    fn ask(&self, text: &str) -> bool {
        self.note(format!("ask {text}"));
        locked(&self.0).yes
    }
    fn tell(&self, text: &str) { self.note(format!("tell {text}")); }
}

struct Rig {
    home: tempfile::TempDir,
    key: Key,
    net: FakeNet,
    pc: Pc,
    now: Arc<AtomicI64>,
    installing: Arc<AtomicBool>,
    up: Updater,
}

/// The key, the server, the PC, the clock and the gate.
type Stand<'a> = (String, &'a FakeNet, &'a Pc, &'a Arc<AtomicI64>, &'a Arc<AtomicBool>);

fn make(folder: &Path, running: &str, on: bool, stand: Stand<'_>) -> Updater {
    let (key, net, pc, now, installing) = stand;
    let parts = Parts {
        on, running: v(running), keys: vec![key], base: REPOSITORY.to_owned(), folder: folder.to_owned(),
        shelf: Shelf::new(folder), source: Box::new(net.clone()),
    };
    let now = Arc::clone(now);
    Updater::new(parts, Box::new(pc.clone()), Box::new(pc.clone()), Box::new(move || now.load(Ordering::SeqCst)), Arc::clone(installing))
}

const START: i64 = 1_900_000_000;

impl Rig {
    fn new() -> Rig {
        let home = tempfile::tempdir().expect("a folder");
        let (key, net, pc) = (Key::new(), FakeNet::default(), Pc::new());
        let (now, installing) = (Arc::new(AtomicI64::new(START)), Arc::new(AtomicBool::new(false)));
        let up = make(home.path(), "0.1.1", true, (key.public(), &net, &pc, &now, &installing));
        let rig = Rig { home, key, net, pc, now, installing, up };
        rig.publish("0.1.1");
        rig
    }

    /// The program ends and `running` starts on the same folder.
    fn restart(&mut self, running: &str) {
        self.installing.store(false, Ordering::SeqCst);
        self.up = make(self.home.path(), running, true, (self.key.public(), &self.net, &self.pc, &self.now, &self.installing));
        self.pc.log();
    }

    fn page(&self, url: String, page: Result<Vec<u8>, FetchError>) {
        locked(&self.net.0).pages.insert(url, page);
    }

    /// Puts `version` on the server, as the newest.
    fn publish(&self, version: &str) {
        let program = installer(version);
        let list = self.key.update(&bytes(&release_value(version, &program)), version);
        self.page(latest_list(REPOSITORY), Ok(list.clone()));
        self.page(release_list(REPOSITORY, &v(version)), Ok(list));
        self.page(release_installer(REPOSITORY, &v(version)), Ok(program));
    }

    fn turn(&self) { assert!(self.up.turn(Duration::ZERO)); }

    fn check(&self) -> Updates {
        self.up.check_now().expect("not busy");
        self.turn();
        self.up.view()
    }

    /// The page drawn, 0.1.2 published and found.
    fn ready(&self) {
        self.up.drawn();
        self.publish("0.1.2");
        assert_eq!(self.check().state, UpState::Ready);
        self.pc.log();
    }

    fn update(&self, copy_only: bool) -> Updates {
        self.up.install("0.1.2", copy_only).expect("offered");
        self.turn();
        self.up.view()
    }

    /// The programs he sees.
    fn programs(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.home.path()).expect("lists")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".exe"))
            .collect();
        names.sort();
        names
    }

    fn state(&self) -> State { Shelf::new(self.home.path()).load() }

    fn requests(&self) -> Vec<String> { std::mem::take(&mut locked(&self.net.0).asked) }
}

// ---- From the click to the new version ----

/// Would fail if the installer started before the backup, or the records stayed open.
#[test]
fn a_click_backs_up_marks_closes_and_hands_over_in_that_order() {
    let rig = Rig::new();
    rig.ready();
    assert_eq!(rig.state().proved, Some(v("0.1.1")));
    let shown = rig.update(false);
    assert_eq!(rig.pc.log(), ["rest", "backup", "close", "start HARVEST 0.1.2.exe", "exit"]);
    assert!(rig.installing.load(Ordering::SeqCst));
    assert_eq!(shown.state, UpState::Installing);
    assert_eq!(rig.programs(), ["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"]);
    let pending = rig.state().pending.expect("marked");
    assert_eq!((pending.from, pending.to, pending.screen.as_str()), (v("0.1.1"), v("0.1.2"), "open"));
}

/// A6. Would fail if its own installer were fetched again once kept.
#[test]
fn its_own_installer_is_fetched_once() {
    let rig = Rig::new();
    rig.ready();
    rig.pc.set(|s| s.rest = false);
    rig.requests();
    rig.update(false);
    assert!(rig.requests().contains(&release_list(REPOSITORY, &v("0.1.1"))));
    rig.update(false);
    assert_eq!(rig.requests(), Vec::<String>::new());
}

/// A6. Would fail if an update went on with no way back.
#[test]
fn without_its_own_installer_nothing_is_backed_up_or_handed_over() {
    type Own = Option<Result<Vec<u8>, FetchError>>;
    let cases: [(Own, Code); 3] =
        [(None, Code::NoWayBack), (Some(Ok(b"{}".to_vec())), Code::NoWayBack), (Some(Err(FetchError::Offline)), Code::Offline)];
    for (own, code) in cases {
        let rig = Rig::new();
        rig.ready();
        let url = release_list(REPOSITORY, &v("0.1.1"));
        match own {
            Some(page) => rig.page(url, page),
            None => {
                locked(&rig.net.0).pages.remove(&url);
            }
        }
        assert_eq!(rig.update(false).code, Some(code));
        assert_eq!(rig.pc.log(), Vec::<String>::new());
    }
    let rig = Rig::new();
    rig.ready();
    let older = rig.key.update(&bytes(&release_value("0.1.0", b"x")), "0.1.0");
    rig.page(release_list(REPOSITORY, &v("0.1.1")), Ok(older));
    assert_eq!(rig.update(false).code, Some(Code::NoWayBack));
    for (program, code) in [
        (Err(FetchError::Refused(404)), Code::NoWayBack),
        (Err(FetchError::Offline), Code::Offline),
        (Err(FetchError::Disk(io::ErrorKind::StorageFull)), Code::DiskFull),
    ] {
        let rig = Rig::new();
        rig.ready();
        rig.page(release_installer(REPOSITORY, &v("0.1.1")), program);
        assert_eq!(rig.update(false).code, Some(code));
    }
}

/// A2. Would fail if a step that failed left the records closed, a "Go back" file or `Pending`.
#[test]
fn a_failure_at_any_step_leaves_everything_as_it_was() {
    type Break = fn(&Rig);
    let cases: [(Break, Code, &[&str]); 6] = [
        (|r| r.pc.set(|s| s.free = Some(ROOM - 1)), Code::DiskFull, &[]),
        (|r| r.page(release_installer(REPOSITORY, &v("0.1.2")), Ok(b"another".to_vec())), Code::NotGenuine, &[]),
        (|r| r.page(release_installer(REPOSITORY, &v("0.1.2")), Err(FetchError::Offline)), Code::Offline, &[]),
        (|r| r.pc.set(|s| s.rest = false), Code::StillBusy, &["rest", "reopen"]),
        (|r| r.pc.set(|s| s.backup = Err(intake::Code::BackupFull)), Code::BackupNeeded, &["rest", "backup", "reopen"]),
        (|r| r.pc.set(|s| s.screen = None), Code::CouldNotPrepare, &[]),
    ];
    for (broken, code, log) in cases {
        let rig = Rig::new();
        rig.ready();
        // The last one: the worker goes after the click.
        if code == Code::CouldNotPrepare {
            rig.up.install("0.1.2", false).expect("offered");
            broken(&rig);
            rig.turn();
        } else {
            broken(&rig);
            rig.update(false);
        }
        let shown = rig.up.view();
        assert_eq!((shown.code, shown.state), (Some(code), UpState::Ready));
        let done = rig.pc.log();
        if !log.is_empty() {
            assert_eq!(done, log);
        }
        assert!(!done.iter().any(|d| d.starts_with("start")));
        assert!(!rig.installing.load(Ordering::SeqCst));
        assert_eq!(rig.state().pending, None);
        assert!(rig.programs().is_empty(), "{:?}", rig.programs());
    }
    let rig = Rig::new();
    rig.ready();
    rig.pc.set(|s| s.backup = Err(intake::Code::BackupFull));
    assert_eq!(rig.update(false).reason, Some(intake::Code::BackupFull));
}

/// Would fail if names that could not be given left a mark behind.
#[test]
fn a_name_that_cannot_be_given_undoes_the_mark() {
    let rig = Rig::new();
    rig.ready();
    fs::create_dir_all(rig.home.path().join("Go back to HARVEST 0.1.1.exe").join("in the way")).expect("makes");
    assert_eq!(rig.update(false).code, Some(Code::CouldNotPrepare));
    assert_eq!(rig.state().pending, None);
    assert!(!rig.pc.log().iter().any(|d| d.starts_with("start")));
}

/// Would fail if the state were not written before the names, or an unwritten mark were kept.
#[test]
fn a_mark_that_cannot_be_written_stops_the_update() {
    let rig = Rig::new();
    rig.ready();
    // The installers are fetched, then the state file cannot be replaced.
    rig.pc.set(|s| s.rest = false);
    rig.update(false);
    rig.pc.set(|s| s.rest = true);
    fs::create_dir_all(rig.home.path().join("internal").join("state.json.new")).expect("makes");
    assert_eq!(rig.update(false).code, Some(Code::CouldNotPrepare));
    assert_eq!(rig.up.view().back, None);
    assert!(rig.programs().iter().all(|p| !p.starts_with("Go back")));
}

#[test]
fn an_installer_that_will_not_start_counts_and_the_second_time_gives_up() {
    let rig = Rig::new();
    rig.ready();
    rig.pc.set(|s| s.starts = false);
    let first = rig.update(false);
    assert_eq!((first.code, first.state), (Some(Code::InstallerBlocked), UpState::Ready));
    assert_eq!(rig.pc.log(), ["rest", "backup", "close", "start HARVEST 0.1.2.exe", "reopen"]);
    assert_eq!(rig.programs(), ["HARVEST 0.1.1.exe"]);
    let second = rig.update(false);
    assert_eq!(second.state, UpState::Idle);
    assert_eq!(rig.state().failed, Some((v("0.1.2"), 2)));
    assert_eq!(rig.check().code, Some(Code::GaveUp));
    assert!(rig.up.install("0.1.2", false).is_none());
}

/// Each row of "the backup, by screen".
#[test]
fn what_is_saved_before_the_update_goes_by_the_screen() {
    for (screen, copy_only, saved) in [
        (Screen::Open, true, Some("copy before 0.1.1")),
        (Screen::NeedsCode, false, Some("copy before 0.1.1")),
        (Screen::Problem, false, Some("copy before 0.1.1")),
        (Screen::FirstRun, false, None),
    ] {
        let rig = Rig::new();
        rig.ready();
        rig.pc.set(|s| s.screen = Some((screen, None)));
        rig.update(copy_only);
        let log = rig.pc.log();
        assert_eq!(log.iter().find(|d| d.starts_with("copy") || *d == "backup").map(String::as_str), saved);
        assert!(log.contains(&"exit".to_owned()));
    }
    for (kind, code) in [(io::ErrorKind::StorageFull, Code::DiskFull), (io::ErrorKind::Other, Code::CopyFailed)] {
        let rig = Rig::new();
        rig.ready();
        rig.pc.set(|s| s.copy = Some(kind));
        assert_eq!(rig.update(true).code, Some(code));
        assert!(!rig.pc.log().iter().any(|d| d.starts_with("start")));
    }
}

/// U2. Would fail if two clicks started two updates.
#[test]
fn only_the_version_shown_is_installed_and_only_once() {
    let rig = Rig::new();
    rig.ready();
    let other = rig.up.install("0.1.3", false).expect("answered with what is offered");
    assert_eq!((other.state, other.offer.expect("offered").version), (UpState::Ready, "0.1.2".to_owned()));
    rig.pc.set(|s| s.screen = Some((Screen::Problem, Some(worker::Code::Busy))));
    assert!(rig.up.install("0.1.2", false).is_none());
    rig.pc.set(|s| s.screen = Some((Screen::Open, None)));
    assert!(rig.up.install("0.1.2", false).is_some());
    assert!(rig.up.install("0.1.2", false).is_none());
    assert!(rig.up.check_now().is_none());
}

/// An update on top of an unproved one keeps the older way back.
#[test]
fn an_unproved_update_keeps_the_older_way_back() {
    let mut rig = Rig::new();
    rig.ready();
    rig.update(false);
    rig.pc.set(|s| s.screen = Some((Screen::Problem, Some(worker::Code::Damaged))));
    rig.restart("0.1.2");
    assert!(rig.up.at_start());
    rig.publish("0.1.3");
    rig.check();
    rig.up.install("0.1.3", false).expect("offered");
    rig.turn();
    assert_eq!(rig.programs(), ["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.3.exe"]);
}

// ---- The start check and "Go back" ----

#[test]
fn a_new_version_is_held_until_it_has_drawn_then_proved() {
    let mut rig = Rig::new();
    rig.ready();
    rig.update(false);
    rig.restart("0.1.2");
    assert!(rig.up.at_start());
    assert_eq!(rig.pc.log(), Vec::<String>::new(), "nothing is released at an unproved start");
    let before = rig.up.view();
    assert_eq!(before.back.as_deref(), Some("0.1.1"));
    assert_eq!(before.note.expect("a note").version, "0.1.2");
    let shown = rig.up.drawn();
    assert_eq!(rig.pc.log(), ["release"]);
    assert_eq!(shown.back, None);
    assert_eq!(rig.programs(), ["HARVEST 0.1.2.exe"]);
    assert_eq!(rig.state().proved, Some(v("0.1.2")));
    assert!(rig.up.note_read().note.is_none());
    assert_eq!(rig.state().note, None);
}

#[test]
fn a_screen_that_is_neither_open_nor_the_old_one_proves_nothing() {
    let mut rig = Rig::new();
    rig.ready();
    rig.update(false);
    rig.restart("0.1.2");
    assert!(rig.up.at_start());
    rig.pc.set(|s| s.screen = Some((Screen::Problem, Some(worker::Code::Newer))));
    assert_eq!(rig.up.drawn().back.as_deref(), Some("0.1.1"));
    assert_eq!(rig.pc.log(), Vec::<String>::new());
    // Proved is written: when it cannot be, nothing is released.
    rig.pc.set(|s| s.screen = Some((Screen::Open, None)));
    let block = rig.home.path().join("internal").join("state.json.new");
    fs::create_dir_all(&block).expect("makes");
    assert_eq!(rig.up.drawn().back.as_deref(), Some("0.1.1"));
    assert_eq!(rig.pc.log(), Vec::<String>::new());
    fs::remove_dir(&block).expect("removes");
    assert_eq!(rig.up.drawn().back, None);
    assert_eq!(rig.pc.log(), ["release"]);
}

/// A second unproved start of 0.1.2, with "Yes" or "No" ready in the box.
fn second_start(yes: bool) -> Rig {
    let mut rig = Rig::new();
    rig.ready();
    rig.update(false);
    rig.restart("0.1.2");
    assert!(rig.up.at_start());
    rig.restart("0.1.2");
    rig.pc.set(|s| s.yes = yes);
    rig
}

fn box_text() -> String { format!("ask {}", did_not_open(&v("0.1.2"), &v("0.1.1"))) }

#[test]
fn yes_at_the_second_start_hands_back_and_the_next_start_says_so() {
    let mut rig = second_start(true);
    assert!(!rig.up.at_start(), "this program ends");
    assert_eq!(rig.pc.log(), [box_text(), "close".to_owned(), "start Go back to HARVEST 0.1.1.exe".to_owned()]);
    assert!(rig.state().pending.expect("still marked").going_back);
    rig.restart("0.1.1");
    assert!(rig.up.at_start());
    assert_eq!(rig.pc.log(), ["release"]);
    assert_eq!(rig.up.view().code, Some(Code::WentBack));
    assert_eq!(rig.state().taken_back, Some(v("0.1.2")));
    rig.up.drawn();
    let shown = rig.check();
    assert_eq!((shown.offer, shown.code), (None, Some(Code::WentBack)), "not offered again");
    assert_eq!(rig.up.note_read().code, None);
}

#[test]
fn no_at_the_second_start_tries_again_and_can_still_be_proved() {
    let rig = second_start(false);
    assert!(rig.up.at_start());
    assert_eq!(rig.pc.log(), [box_text()]);
    assert!(!rig.state().pending.expect("marked").going_back);
    rig.up.drawn();
    assert_eq!(rig.pc.log(), ["release"]);
}

#[test]
fn a_way_back_that_is_missing_or_blocked_leaves_the_program_running_and_held() {
    let rig = second_start(true);
    fs::remove_file(rig.home.path().join("Go back to HARVEST 0.1.1.exe")).expect("removes");
    assert!(rig.up.at_start());
    let told = format!("tell {}", missing(&v("0.1.2"), &v("0.1.1")));
    assert_eq!(rig.pc.log(), [box_text(), "close".to_owned(), told, "reopen".to_owned()]);
    assert!(!rig.state().pending.expect("marked").going_back);
}

/// Would fail if a blocked "Yes" said nothing, or took the choice away.
#[test]
fn a_way_back_that_windows_will_not_start_is_said_and_asked_again() {
    let mut rig = second_start(true);
    rig.pc.set(|s| s.starts = false);
    assert!(!rig.up.at_start());
    let told = format!("tell {}", blocked(&v("0.1.1")));
    let start = "start Go back to HARVEST 0.1.1.exe".to_owned();
    assert_eq!(rig.pc.log(), [box_text(), "close".to_owned(), start, told]);
    assert!(!rig.state().pending.expect("marked").going_back);
    rig.restart("0.1.2");
    rig.pc.set(|s| s.yes = false);
    assert!(rig.up.at_start());
    assert_eq!(rig.pc.log(), [box_text()]);
}

#[test]
fn an_update_that_was_not_installed_is_said_and_released() {
    let mut rig = Rig::new();
    rig.ready();
    rig.update(false);
    rig.restart("0.1.1");
    assert!(rig.up.at_start());
    assert_eq!(rig.pc.log(), ["release"]);
    assert_eq!(rig.up.view().code, Some(Code::NotInstalled));
    assert_eq!(rig.state().failed, Some((v("0.1.2"), 1)));
}

#[test]
fn the_button_goes_back_only_while_unproved() {
    let mut rig = Rig::new();
    rig.ready();
    assert!(rig.up.go_back().is_none());
    rig.update(false);
    rig.restart("0.1.2");
    assert!(rig.up.at_start());
    rig.pc.set(|s| s.starts = false);
    assert_eq!(rig.up.go_back().expect("unproved").state, UpState::Installing);
    assert!(rig.installing.load(Ordering::SeqCst));
    assert!(rig.up.go_back().is_none());
    rig.turn();
    assert_eq!(rig.up.view().code, Some(Code::InstallerBlocked));
    assert!(!rig.installing.load(Ordering::SeqCst));
    assert_eq!(rig.pc.log(), ["rest", "close", "start Go back to HARVEST 0.1.1.exe", "reopen"]);
    rig.pc.set(|s| s.starts = true);
    rig.up.go_back().expect("still unproved");
    rig.turn();
    assert_eq!(rig.pc.log(), ["rest", "close", "start Go back to HARVEST 0.1.1.exe", "exit"]);
}

/// Would fail if "Go back" cut a running export off, or let intake go on as if nothing were asked.
#[test]
fn going_back_waits_for_an_export() {
    let mut rig = Rig::new();
    rig.ready();
    rig.update(false);
    rig.restart("0.1.2");
    assert!(rig.up.at_start());
    rig.pc.set(|s| s.exporting = true);
    rig.up.go_back().expect("unproved");
    rig.turn();
    assert_eq!(rig.up.view().code, Some(Code::StillBusy));
    assert!(!rig.installing.load(Ordering::SeqCst));
    assert_eq!(rig.pc.log(), ["reopen"], "nothing was closed, started or left");
    rig.pc.set(|s| s.exporting = false);
    rig.up.go_back().expect("still unproved");
    rig.turn();
    assert!(rig.pc.log().iter().any(|l| l.starts_with("start ")), "and when the export is done it goes");
}

// ---- Checking ----

#[test]
fn a_daily_failure_is_silent_unless_the_list_is_not_genuine() {
    let rig = Rig::new();
    rig.up.drawn();
    for (page, daily, asked) in [
        (Err(FetchError::Offline), None, Some(Code::Offline)),
        (Ok(b"{}".to_vec()), Some(Code::NotGenuine), Some(Code::NotGenuine)),
        (Err(FetchError::TooBig), Some(Code::NotGenuine), Some(Code::NotGenuine)),
    ] {
        rig.page(latest_list(REPOSITORY), page);
        locked(&rig.up.inner).code = None;
        rig.up.check(false);
        assert_eq!(rig.up.view().code, daily);
        assert_eq!(rig.check().code, asked);
        assert_eq!(rig.state().check_failed, Some(START));
    }
}

#[test]
fn what_the_list_says_is_shown_as_it_is_decided() {
    let rig = Rig::new();
    rig.up.drawn();
    let same = rig.check();
    assert_eq!((same.state, same.offer, same.last_check), (UpState::Idle, None, Some(START)));
    // From a version above the running one: by hand.
    let program = installer("0.1.5");
    let mut far = release_value("0.1.5", &program);
    far["from"] = "0.1.4".into();
    rig.page(latest_list(REPOSITORY), Ok(rig.key.update(&bytes(&far), "0.1.5")));
    let by_hand = rig.check();
    assert_eq!((by_hand.state, by_hand.code), (UpState::Idle, Some(Code::ByHand)));
    // An older one than was seen keeps the offer there is.
    rig.publish("0.1.2");
    assert_eq!(rig.check().offer.expect("kept").version, "0.1.5");
    let mut newer = release_value("0.1.6", &program);
    newer["format"] = 2.into();
    rig.page(latest_list(REPOSITORY), Ok(rig.key.update(&bytes(&newer), "0.1.6")));
    let shown = rig.check();
    assert_eq!((shown.offer, shown.code), (None, Some(Code::ByHand)));
}

#[test]
fn late_from_the_fourteenth_day_without_a_good_check() {
    let rig = Rig::new();
    assert!(rig.up.at_start());
    rig.now.store(START + LATE - 1, Ordering::SeqCst);
    assert!(!rig.up.view().late);
    rig.now.store(START + LATE, Ordering::SeqCst);
    assert!(rig.up.view().late);
    rig.check();
    assert!(!rig.up.view().late);
}

/// A4. Would fail if a check were made before the page drew, or retried at once.
#[test]
fn checks_come_thirty_seconds_after_the_page_then_daily_and_hourly_after_a_failure() {
    let rig = Rig::new();
    let at = |seconds: i64| {
        rig.now.store(START + seconds, Ordering::SeqCst);
        rig.turn();
        rig.requests().len()
    };
    assert_eq!(at(1000), 0, "nothing before the page has drawn");
    rig.now.store(START, Ordering::SeqCst);
    rig.up.drawn();
    assert_eq!(at(29), 0);
    assert_eq!(at(30), 1);
    assert_eq!(at(3630), 0);
    assert_eq!(at(30 + 86_399), 0);
    assert_eq!(at(30 + 86_400 + 3600), 1);
    rig.page(latest_list(REPOSITORY), Err(FetchError::Offline));
    let failed = 30 + 3 * 86_400;
    assert_eq!(at(failed), 1);
    assert_eq!(at(failed + 3599), 0);
    assert_eq!(at(failed + 3600), 1);
}

/// A4. Would fail if the page's question waited for the network.
#[test]
fn what_the_page_asks_is_answered_while_a_source_hangs() {
    let rig = Rig::new();
    let (go, hold) = mpsc::channel();
    locked(&rig.net.0).hold = Some(hold);
    rig.up.check_now().expect("starts");
    std::thread::scope(|scope| {
        let checking = scope.spawn(|| assert!(rig.up.turn(Duration::ZERO)));
        while locked(&rig.net.0).asked.is_empty() {
            std::thread::yield_now();
        }
        assert_eq!(rig.up.view().state, UpState::Checking);
        assert!(!rig.up.due(START + 100));
        go.send(()).expect("goes on");
        checking.join().expect("checked");
    });
}

#[test]
fn off_means_no_thread_no_request_and_nothing_held() {
    let rig = Rig::new();
    let up = make(rig.home.path(), "0.1.1", false, (rig.key.public(), &rig.net, &rig.pc, &rig.now, &rig.installing));
    assert!(!up.on());
    assert!(up.at_start());
    assert_eq!(rig.pc.log(), ["release"]);
    assert_eq!(up.drawn().state, UpState::Off);
    assert_eq!(up.check_now().expect("answered").state, UpState::Off);
    assert!(up.install("0.1.2", false).is_none() && up.go_back().is_none());
    assert_eq!(rig.requests(), Vec::<String>::new());
}

// ---- The plain copy, and what the worker closes ----

#[test]
fn the_plain_copy_takes_the_records_and_their_wal_and_keeps_two() {
    let dir = tempfile::tempdir().expect("a folder");
    let (records, internal) = (dir.path().join("records"), dir.path().join("internal"));
    fs::create_dir_all(&records).expect("makes");
    let copy = |version: &str| {
        let to = internal.join(format!("before {version}"));
        plain_copy(&records, &to).expect("copies");
        to
    };
    // Records that are gone have nothing to copy.
    assert_eq!(fs::read_dir(copy("0.1.0")).expect("lists").count(), 0);
    fs::write(records.join("records.harvest"), b"rows").expect("writes");
    fs::write(records.join("records.harvest-wal"), vec![7; 200_000]).expect("writes");
    std::thread::sleep(Duration::from_millis(20));
    let one = copy("0.1.1");
    assert_eq!(fs::read(one.join("records.harvest")).expect("there"), b"rows");
    assert_eq!(fs::read(one.join("records.harvest-wal")).expect("there").len(), 200_000);
    // Made again: nothing of the last time stays, and a half copy is in no one's way.
    fs::remove_file(records.join("records.harvest-wal")).expect("removes");
    fs::create_dir_all(internal.join("before 0.1.1.new")).ok();
    assert!(!copy("0.1.1").join("records.harvest-wal").exists());
    std::thread::sleep(Duration::from_millis(20));
    copy("0.1.2");
    let mut left: Vec<_> = fs::read_dir(&internal).expect("lists").map(|e| e.expect("entry").file_name()).collect();
    left.sort();
    assert_eq!(left, ["before 0.1.1", "before 0.1.2"]);
}

#[derive(Clone, Default)]
struct Memory(Rc<RefCell<Option<[u8; 32]>>>);
impl SecretStore for Memory {
    fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(self.0.borrow().map(DataKey::from_bytes)) }
    fn save(&self, _: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        *self.0.borrow_mut() = Some(*key.expose());
        Ok(())
    }
}

/// Would fail if records opened again were told of twice, or the lock were lost for the copy.
#[test]
fn the_worker_closes_for_the_copy_keeps_the_lock_and_opens_again() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("records");
    let build = Build { version: "0.0.0", system: System::Windows };
    let store = Memory::default();
    let told = Arc::new(Mutex::new(0));
    let count = Arc::clone(&told);
    let mut s = Session::new(path.clone(), Box::new(store.clone()), build);
    s.on_open(Box::new(move |_, _| *locked(&count) += 1));
    s.reopen_after_update();
    let crate::worker::Answer::Setup(setup) = s.setup_begin() else { panic!("set-up starts") };
    s.setup_finish(&setup.words.join(" "), false);
    assert_eq!((s.close_for_update(), s.model().is_none()), (path.clone(), true));
    assert!(harvest_core::vault::Vault::acquire(&path).is_err(), "the lock is kept");
    s.reopen_after_update();
    assert!(s.model().is_some());
    s.let_go_for_update();
    assert!(harvest_core::vault::Vault::acquire(&path).is_ok(), "the lock is let go");
    s.reopen_after_update();
    assert!(s.model().is_some());
    assert_eq!(*locked(&told), 1);
    // Records that were not open before are told of when they open.
    let mut other = Session::new(path.clone(), Box::new(store), build);
    let count = Arc::clone(&told);
    drop(s);
    other.on_open(Box::new(move |_, _| *locked(&count) += 1));
    other.let_go_for_update();
    other.reopen_after_update();
    assert_eq!(*locked(&told), 2);
}

// ---- A1: what the page is told ----

#[test]
fn a1_every_answer_is_what_the_contract_file_says_and_holds_no_path() {
    let idle = Updates {
        state: UpState::Idle, running: "0.0.1".to_owned(), last_check: None, late: false, offer: None, percent: None,
        code: None, reason: None, note: None, back: None, going_back: false,
    };
    let offer = Offer { version: "0.0.2".to_owned(), made: "2031-03-09".to_owned(), megabytes: 6, notes: vec!["Invented note with <b> in it.".to_owned()] };
    let ready = Updates { state: UpState::Ready, last_check: Some(START), offer: Some(offer.clone()), ..idle.clone() };
    let states = [UpState::Off, UpState::Checking, UpState::BackingUp, UpState::Installing];
    let codes = [
        Code::Offline, Code::NotGenuine, Code::ByHand, Code::GaveUp, Code::DiskFull, Code::NoWayBack, Code::StillBusy,
        Code::BackupNeeded, Code::InstallerBlocked, Code::NotInstalled, Code::WentBack, Code::BackMissing,
        Code::CouldNotPrepare, Code::CopyFailed,
    ];
    let mut all = vec![idle.clone(), ready.clone()];
    all.push(Updates { state: UpState::Downloading, percent: Some(40), ..ready.clone() });
    all.extend(states.map(|state| Updates { state, ..idle.clone() }));
    all.extend(codes.map(|code| Updates {
        code: Some(code),
        reason: (code == Code::BackupNeeded).then_some(intake::Code::BackupFull),
        ..ready.clone()
    }));
    all.push(Updates { late: true, last_check: Some(START), ..idle.clone() });
    all.push(Updates { state: UpState::Installing, back: Some("0.0.0".to_owned()), going_back: true, ..idle.clone() });
    let note = Note { version: "0.0.1".to_owned(), notes: offer.notes.clone() };
    all.push(Updates { note: Some(note), back: Some("0.0.0".to_owned()), ..idle });
    let text = serde_json::to_string_pretty(&all).expect("serialises") + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract/updates.json");
    if std::env::var_os("HARVEST_WRITE_CONTRACT").is_some_and(|v| v == "1") {
        fs::write(&path, &text).expect("writes the contract");
    }
    assert_eq!(fs::read_to_string(&path).unwrap_or_default(), text);
    for part in ["http", "/", "\\", "C:", "Error"] {
        assert!(!text.contains(part), "{part}");
    }
}

// ---- While an installer is at work ----

/// Would fail if a start by hand were read as "not installed".
#[test]
fn a_start_while_the_installer_runs_says_so_and_touches_nothing() {
    let mut rig = Rig::new();
    rig.ready();
    rig.update(false);
    let marked = rig.state();
    rig.restart("0.1.1");
    rig.pc.set(|s| s.at_work = Some(true));
    assert!(!rig.up.at_start());
    assert_eq!(rig.pc.log(), [format!("tell {BEING_UPDATED}")]);
    assert_eq!(rig.state(), marked);
    // Where it cannot be told: two minutes from the hand-over.
    rig.restart("0.1.1");
    rig.pc.set(|s| s.at_work = None);
    rig.now.store(START + WAIT_FOR_INSTALLER - 1, Ordering::SeqCst);
    assert!(!rig.up.at_start());
    rig.now.store(START + WAIT_FOR_INSTALLER, Ordering::SeqCst);
    rig.restart("0.1.1");
    assert!(rig.up.at_start());
    assert_eq!(rig.up.view().code, Some(Code::NotInstalled));
}

#[test]
fn the_new_version_started_by_the_installer_is_not_kept_waiting_and_going_back_is() {
    let mut rig = Rig::new();
    rig.ready();
    rig.update(false);
    rig.restart("0.1.2");
    rig.pc.set(|s| s.at_work = Some(true));
    assert!(rig.up.at_start(), "the installer has written what runs");
    rig.up.go_back().expect("unproved");
    rig.turn();
    rig.restart("0.1.2");
    assert!(!rig.up.at_start());
    assert_eq!(rig.pc.log(), [format!("tell {BEING_UPDATED}")]);
}

/// Would fail if a version with a way back but no record ran without the hold.
#[test]
fn a_new_version_without_a_record_takes_the_hold_when_an_older_one_lies_ready() {
    let mut rig = Rig::new();
    rig.publish("0.1.2");
    rig.check();
    rig.update(false);
    let mut state = rig.state();
    state.pending = None;
    Shelf::new(rig.home.path()).save(&state).expect("saves");
    rig.restart("0.1.2");
    assert!(rig.up.at_start());
    assert_eq!(rig.pc.log(), Vec::<String>::new(), "held");
    assert_eq!(rig.up.view().back.as_deref(), Some("0.1.1"));
    rig.up.drawn();
    assert_eq!(rig.pc.log(), ["release"]);
}

/// The names with a version that was never recorded as proved: "By hand" opens the file that
/// begins with "HARVEST", and that has to be the one he has.
#[test]
fn a_failed_update_of_an_unproved_version_leaves_true_names() {
    let mut rig = Rig::new();
    rig.publish("0.1.2");
    rig.check();
    rig.pc.set(|s| s.starts = false);
    assert_eq!(rig.update(false).code, Some(Code::InstallerBlocked));
    assert_eq!(rig.programs(), ["HARVEST 0.1.1.exe"]);
    rig.pc.set(|s| s.starts = true);
    rig.update(false);
    rig.restart("0.1.1");
    assert!(rig.up.at_start());
    assert_eq!(rig.programs(), ["HARVEST 0.1.1.exe"]);
}

/// Would fail if a version he has not read were installed.
#[test]
fn a_newer_list_that_arrives_with_the_click_is_shown_and_not_installed() {
    let rig = Rig::new();
    rig.ready();
    rig.up.install("0.1.2", false).expect("offered");
    rig.publish("0.1.3");
    rig.up.check(true);
    rig.turn();
    assert_eq!(rig.pc.log(), Vec::<String>::new());
    let shown = rig.up.view();
    assert_eq!((shown.state, shown.offer.expect("offered").version), (UpState::Ready, "0.1.3".to_owned()));
    let again = rig.up.install("0.1.2", false).expect("answered");
    assert_eq!(again.state, UpState::Ready);
}
