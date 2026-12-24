//! What the review of the engine found: a file forgotten, or a state that never ends.
use super::{
    common,
    engine::{self, Folders, Intake, Which},
    engine_tests::{drive, file_reading, hash, open, open_with, put, records, states, total, work, Drive},
    fixture::{Held, Home},
    places::{Look, OnDisk, Open},
    questions::{Done, Known, Reply},
    Books, Code, Desk, Job, Shared,
};
use harvest_core::{model::{self, ids::*}, pdf::Engine, sweep::Item};
use std::{
    fs, io,
    path::Path,
    sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, Arc, Mutex, PoisonError},
    time::Duration,
};

fn engine_of() -> Engine { super::engine_tests::engine() }
/// Sets the clock to shortly after the file was written.
fn now_after(home: &Home, file: &Path, seconds: i64) {
    let written = fs::metadata(file).expect("is").modified().expect("a time");
    let written = written.duration_since(std::time::UNIX_EPOCH).expect("since").as_secs() as i64;
    home.now.store(written + seconds, Ordering::SeqCst);
}
fn not_taken(intake: &Intake) -> Vec<(String, Code)> { intake.status().not_taken.into_iter().map(|n| (n.name, n.code)).collect() }
fn looks(home: &Home, intake: &Intake, times: usize) {
    for _ in 0..times {
        home.pass(10);
        intake.turn_inbox();
    }
}

#[test]
fn a_refused_file_that_is_removed_stops_waiting() {
    let home = Home::new();
    let watched = drive(&home);
    let google = Drive::default();
    let intake = open_with(&home, home.shared(), google.folders(&watched), Box::new(engine_of()));
    intake.choose(Which::Watched, &watched).expect("chosen");
    google.refuses.store(true, Ordering::SeqCst);
    put(&watched, "a.txt", b"in the cloud");
    work(&home, &intake);
    assert_eq!(intake.status().watched.expect("watched").state, Code::DriveWaiting);
    fs::remove_file(watched.join("a.txt")).expect("removes");
    google.refuses.store(false, Ordering::SeqCst);
    home.pass(700);
    work(&home, &intake);
    let watched = intake.status().watched.expect("watched");
    assert_eq!((watched.state, watched.waiting), (Code::Watching, 0), "it waits for a file that is no longer there");
}

#[test]
fn a_dropped_file_whose_folder_is_away_for_a_moment_is_not_forgotten() {
    let home = Home::new();
    let intake = open(&home);
    let (stick, away) = (home.dir.path().join("stick"), home.dir.path().join("stick away"));
    fs::create_dir_all(&stick).expect("makes");
    put(&stick, "bill.txt", b"a bill, invented");
    now_after(&home, &stick.join("bill.txt"), 60);
    intake.add(vec![stick.join("bill.txt")]);
    fs::rename(&stick, &away).expect("unplugged");
    looks(&home, &intake, 1);
    fs::rename(&away, &stick).expect("plugged in");
    looks(&home, &intake, 4);
    assert!(states(&home).iter().any(|s| s.0 == "bill.txt"), "the dropped file was forgotten without a word");
}

#[test]
fn a_dropped_file_with_a_time_ahead_is_taken() {
    let home = Home::new();
    let intake = open(&home);
    let out = home.dir.path().join("elsewhere");
    fs::create_dir_all(&out).expect("makes");
    put(&out, "ahead.txt", b"from a camera with a wrong clock");
    now_after(&home, &out.join("ahead.txt"), -86_400);
    intake.add(vec![out.join("ahead.txt")]);
    looks(&home, &intake, 3);
    assert!(states(&home).iter().any(|s| s.0 == "ahead.txt"), "{:?}", intake.status());
}

/// A folder whose first listing waits, as Google's drive may.
struct SlowList { inner: OnDisk, gate: Arc<Mutex<()>>, calls: Arc<AtomicUsize> }
impl Look for SlowList {
    fn list(&self, at: &str) -> io::Result<Vec<Item>> {
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            drop(self.gate.lock().unwrap_or_else(PoisonError::into_inner));
        }
        self.inner.list(at)
    }
    fn open(&self, path: &str) -> io::Result<Box<dyn Open>> { self.inner.open(path) }
    fn writing(&self, path: &str) -> bool { self.inner.writing(path) }
}

#[test]
fn a_listing_that_hangs_is_said_and_the_folder_is_still_looked_at() {
    let home = Home::new();
    let watched = fs::canonicalize(drive(&home)).expect("resolves");
    let (gate, calls) = (Arc::new(Mutex::new(())), Arc::new(AtomicUsize::new(0)));
    let (slow, at, count) = (watched.clone(), Arc::clone(&gate), Arc::clone(&calls));
    let folders: Folders = Box::new(move |root, inbox| {
        let inner = OnDisk { root: root.to_path_buf(), inbox };
        if root == slow { Box::new(SlowList { inner, gate: Arc::clone(&at), calls: Arc::clone(&count) }) } else { Box::new(inner) }
    });
    let intake = open_with(&home, home.shared(), folders, Box::new(engine_of()));
    intake.choose(Which::Watched, &watched).expect("chosen");
    put(&watched, "a.txt", b"one");
    let held = gate.lock().expect("free");
    let state = std::thread::scope(|scope| {
        let intake = &intake;
        scope.spawn(move || intake.turn_watched(0));
        while calls.load(Ordering::SeqCst) == 0 { std::thread::yield_now(); }
        home.pass(121);
        let state = intake.status().watched.expect("watched").state;
        // The other thread lists and takes while the first is still held.
        for _ in 0..3 {
            home.pass(30);
            while intake.turn_watched(1) && calls.load(Ordering::SeqCst) < 10 {}
        }
        let taken = states(&home).len();
        drop(held);
        (state, taken)
    });
    assert_eq!(state, (Code::DriveSlow, 1));
}

#[test]
fn a_list_of_files_seen_that_is_damaged_is_kept_aside_and_said() {
    let home = Home::new();
    fs::write(records(&home).join("seen.sealed"), b"not the list").expect("writes");
    let intake = open(&home);
    assert_eq!(intake.status().pause, Some(Code::ListLost));
    let aside: Vec<Vec<u8>> = fs::read_dir(records(&home)).expect("lists").map(|e| e.expect("entry"))
        .filter(|e| e.file_name().to_string_lossy().ends_with(".aside"))
        .map(|e| fs::read(e.path()).expect("reads")).collect();
    assert_eq!(aside, [b"not the list".to_vec()]);
}

#[test]
fn a_list_that_cannot_be_read_now_is_not_written_over_and_nothing_on_it_is_lost() {
    let home = Home::new();
    let (first, second) = (home.dir.path().join("away/a.txt"), home.dir.path().join("away/b.txt"));
    let intake = open(&home);
    intake.add(vec![first.clone()]);
    drop(intake);
    let path = records(&home).join("seen.sealed");
    let kept = fs::read(&path).expect("reads");
    fs::remove_file(&path).expect("removes");
    fs::create_dir(&path).expect("in its place");
    let intake = open(&home);
    assert_eq!(intake.status().pause, Some(Code::ListUnread));
    intake.add(vec![second.clone()]);
    looks(&home, &intake, 1);
    fs::remove_dir(&path).expect("removes");
    fs::write(&path, kept).expect("back");
    looks(&home, &intake, 1);
    assert_eq!(intake.status().pause, None);
    let mut dropped = super::locked(&intake.shared.seen).dropped.clone();
    dropped.sort();
    assert_eq!(dropped, [first, second]);
}

#[test]
fn settings_that_cannot_be_read_now_are_not_written_over() {
    let home = Home::new();
    let watched = drive(&home);
    let intake = open(&home);
    intake.choose(Which::Watched, &watched).expect("chosen");
    let chosen = intake.settings();
    drop(intake);
    let path = records(&home).join("settings.sealed");
    let kept = fs::read(&path).expect("reads");
    fs::remove_file(&path).expect("removes");
    fs::create_dir(&path).expect("in its place");
    let intake = open(&home);
    assert_eq!(intake.settings().code, Some(Code::ListUnread));
    assert_eq!(intake.set_paused(true), Err(Code::Io));
    assert_eq!(intake.choose(Which::Watched, &watched), Err(Code::Io));
    fs::remove_dir(&path).expect("removes");
    fs::write(&path, &kept).expect("back");
    looks(&home, &intake, 1);
    assert_eq!(intake.settings(), chosen);
}

/// A folder where one file makes the program panic when it is opened.
struct Panicky(OnDisk);
impl Look for Panicky {
    fn list(&self, at: &str) -> io::Result<Vec<Item>> { self.0.list(at) }
    fn open(&self, at: &str) -> io::Result<Box<dyn Open>> {
        assert!(at != "bad.txt", "invented fault");
        self.0.open(at)
    }
    fn writing(&self, _: &str) -> bool { false }
}

#[test]
fn a_file_that_makes_intake_panic_is_not_taken_and_the_next_one_is() {
    let home = Home::new();
    let folders: Folders = Box::new(|root, inbox| Box::new(Panicky(OnDisk { root: root.to_path_buf(), inbox })));
    let intake = open_with(&home, home.shared(), folders, Box::new(engine_of()));
    put(&home.inbox(), "bad.txt", b"one");
    put(&home.inbox(), "good.txt", b"two");
    work(&home, &intake);
    assert_eq!(states(&home).into_iter().map(|s| s.0).collect::<Vec<_>>(), ["good.txt"]);
    assert_eq!(not_taken(&intake), [("bad.txt".to_owned(), Code::ReaderStopped)]);
}

#[test]
fn a_job_that_panics_leaves_the_records_usable() {
    let home = Home::new();
    let shared = home.shared();
    assert_eq!(shared.desk.ask(|_| -> usize { panic!("invented fault") }), None);
    assert_eq!(shared.desk.his(|_| -> usize { panic!("invented fault") }), None);
    assert_eq!(shared.desk.ask(|m| m.queue().len()), Some(0));
}

/// A watched folder whose listing panics.
struct Broken(OnDisk);
impl Look for Broken {
    fn list(&self, _: &str) -> io::Result<Vec<Item>> { panic!("invented fault") }
    fn open(&self, at: &str) -> io::Result<Box<dyn Open>> { self.0.open(at) }
    fn writing(&self, _: &str) -> bool { false }
}

#[test]
fn a_thread_that_met_a_panic_says_so_and_never_says_watching() {
    let home = Home::new();
    let watched = drive(&home);
    let root = fs::canonicalize(&watched).expect("resolves");
    let folders: Folders = Box::new(move |at, inbox| {
        let folder = OnDisk { root: at.to_path_buf(), inbox };
        if at == root { Box::new(Broken(folder)) } else { Box::new(folder) }
    });
    let intake = open_with(&home, home.shared(), folders, Box::new(engine_of()));
    intake.choose(Which::Watched, &watched).expect("chosen");
    let threads = intake.spawn();
    for _ in 0..600 {
        if intake.status().pause == Some(Code::PartStopped) { break; }
        home.pass(10);
        intake.look_now();
        std::thread::sleep(Duration::from_millis(20));
    }
    let status = intake.status();
    intake.close();
    for thread in threads { thread.join().expect("the thread went on to the end"); }
    assert_eq!((status.pause, status.watched.map(|w| w.state)), (Some(Code::PartStopped), Some(Code::PartStopped)));
}

#[test]
fn a_file_in_the_inbox_that_cannot_be_opened_is_shown_after_a_minute() {
    let home = Home::new();
    let google = Drive::default();
    let intake = open_with(&home, home.shared(), google.folders(&home.inbox()), Box::new(engine_of()));
    google.refuses.store(true, Ordering::SeqCst);
    put(&home.inbox(), "held.txt", b"held by another program");
    looks(&home, &intake, 3);
    assert_eq!(not_taken(&intake), [], "not yet");
    looks(&home, &intake, 8);
    let shown = not_taken(&intake);
    assert!(matches!(shown.as_slice(), [(name, Code::InUse | Code::Unreadable)] if name == "held.txt"), "{shown:?}");
    assert_eq!(intake.status().found, 1, "one file, met many times");
    google.refuses.store(false, Ordering::SeqCst);
    home.pass(700);
    work(&home, &intake);
    assert_eq!((not_taken(&intake), states(&home).len()), (vec![], 1));
}

/// A folder with a folder in it that cannot be listed.
struct Closed(OnDisk);
impl Look for Closed {
    fn list(&self, at: &str) -> io::Result<Vec<Item>> {
        if at == "closed" { return Err(io::ErrorKind::PermissionDenied.into()); }
        self.0.list(at)
    }
    fn open(&self, at: &str) -> io::Result<Box<dyn Open>> { self.0.open(at) }
    fn writing(&self, _: &str) -> bool { false }
}

#[test]
fn a_dropped_folder_with_a_part_that_cannot_be_listed_is_shown_and_can_be_dismissed() {
    let home = Home::new();
    let folders: Folders = Box::new(|root, inbox| Box::new(Closed(OnDisk { root: root.to_path_buf(), inbox })));
    let intake = open_with(&home, home.shared(), folders, Box::new(engine_of()));
    let out = home.dir.path().join("dropped");
    fs::create_dir_all(out.join("closed")).expect("makes");
    put(&out, "a.txt", b"one");
    now_after(&home, &out.join("a.txt"), 60);
    intake.add(vec![out.clone()]);
    looks(&home, &intake, 8);
    assert_eq!(states(&home).len(), 1);
    assert_eq!(not_taken(&intake), [("dropped".to_owned(), Code::NotFound)]);
    let dismiss = intake.status().not_taken.remove(0).dismiss.expect("can be dismissed");
    intake.dismiss(&dismiss);
    assert_eq!((not_taken(&intake), super::locked(&intake.shared.seen).dropped.len()), (vec![], 0));
}

#[test]
fn rest_does_not_say_quiet_while_a_turn_is_starting() {
    /// Holds a turn between its start and its work.
    struct Late(Held, Arc<AtomicBool>, Arc<Mutex<()>>);
    impl Books for Late {
        fn run(&self, job: Job) -> bool { self.0.run(job) }
        fn ready(&self) -> bool {
            self.1.store(true, Ordering::SeqCst);
            drop(self.2.lock().unwrap_or_else(PoisonError::into_inner));
            true
        }
    }
    let home = Home::new();
    let (asked, gate) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(())));
    let desk = Desk::new(Box::new(Late(home.held.clone(), Arc::clone(&asked), Arc::clone(&gate))));
    let now = Arc::clone(&home.now);
    let shared = Shared::new(Arc::clone(&home.docs), desk, Box::new(move || now.load(Ordering::SeqCst)));
    let intake = Intake::open(Arc::new(shared), &records(&home), home.id, Some(&home.inbox()), Box::new(engine_of()), engine::on_disk());
    let held = gate.lock().expect("free");
    let quiet = std::thread::scope(|scope| {
        let intake = &intake;
        scope.spawn(move || intake.turn_inbox());
        while !asked.load(Ordering::SeqCst) { std::thread::yield_now(); }
        let quiet = intake.rest(Duration::from_millis(50));
        drop(held);
        quiet
    });
    assert!(!quiet);
}

/// A stored file with a question about one charge, and what reading it gives.
fn asked(home: &Home, intake: &Intake) -> [u8; 32] {
    file_reading(home, 1, &common::report("1111", 2025, &[common::posted(800, (2025, 6, 5))]), None);
    let account = home.look(|m| m.transactions(2025).expect("rows")[0].account.clone());
    let bytes = b"%PDF- invented".to_vec();
    let sha256 = hash(&bytes);
    home.docs.put(&sha256, bytes, "june.pdf", 5).expect("puts");
    home.look(|m| {
        let file = model::File { sha256, name: "june.pdf", bytes: 14, media_type: "application/pdf", pages: None };
        super::write(m, 0, model::Model::commit, |m, cx| model::refused_change(m, &file, model::Refused::MayRepeat, cx)).expect("writes");
    });
    super::locked(&intake.shared.seen).note_choice(&sha256, &(super::settings::Noted::Account(model::Account::Existing(account)), None));
    sha256
}
fn statement_of(cents: i64) -> harvest_core::read::Reading {
    common::card("1111", Some((2025, 5, 21)), (2025, 6, 20), &[common::made(cents, (2025, 6, 3))])
}

#[test]
fn an_answer_to_a_question_that_has_changed_writes_nothing_and_gets_the_new_one() {
    let home = Home::new();
    let intake = open(&home);
    let sha256 = asked(&home, &intake);
    super::locked(&intake.questions.readings).insert(sha256, Known::of("june.pdf", 14, statement_of(800)));
    let shown = intake.questions().remove(0);
    let line = shown.lines.as_ref().expect("lines")[0].clone();
    assert_eq!((line.text.as_deref(), line.may_be[0].text.as_deref()), (Some("PRAIRIE GAS"), Some("PRAIRIE GAS")));
    let (before, rows) = (total(&home), home.look(|m| m.records().len()));
    // The same file now gives another figure.
    super::locked(&intake.questions.readings).insert(sha256, Known::of("june.pdf", 14, statement_of(900)));
    let reply = Reply::Lines(vec![]);
    let done = intake.answer(DocumentId::of(&sha256).as_str(), &shown.ask, reply);
    let Done::Changed { code, question } = done else { panic!("{done:?}") };
    assert_eq!(code, Code::QuestionChanged);
    assert_ne!(question.ask, shown.ask);
    assert_eq!((total(&home), home.look(|m| m.records().len())), (before, rows), "nothing is written");
}

#[test]
fn a_question_waits_for_the_reader_thread_only_so_long() {
    let home = Home::new();
    let intake = open(&home);
    let sha256 = asked(&home, &intake);
    intake.questions.threaded.store(true, Ordering::SeqCst);
    *super::locked(&intake.questions.patience) = Duration::from_millis(20);
    let question = intake.questions().remove(0);
    assert_eq!((question.code, question.lines.as_ref()), (Code::StillReading, None));
    assert_eq!(intake.answer(DocumentId::of(&sha256).as_str(), &question.ask, Reply::Lines(vec![])), Done::Refused { code: Code::StillReading });
    assert!(intake.turn_reader(), "the reader thread serves what was asked");
    assert_ne!(intake.questions()[0].code, Code::StillReading);
}

#[cfg(windows)]
#[test]
fn a_folder_is_named_without_the_drive_letter() {
    assert_eq!(engine::label(Path::new(r"\\?\G:\HARVEST")), "HARVEST");
    assert_eq!(engine::label(Path::new(r"G:\My Drive\HARVEST")), "My Drive \u{203a} HARVEST");
}
