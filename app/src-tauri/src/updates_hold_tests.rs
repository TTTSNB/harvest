//! A3 and A5 of section 13, against the real worker, journal, intake and backup, asked through the
//! same code the app uses. Only Windows' part is a stand-in.
use super::*;
use crate::{
    filing::{self, Call, Code as FilingCode, Sorting, Used},
    intake::{common, engine::{self, Intake, Which}, read::Pdfium, Code as IntakeCode, Desk, Shared},
    intake_commands::Open,
    updates_app::InApp,
    worker::{Answer, Build, Session, System, Worker},
};
use crate::intake::questions::Done;
use harvest_core::{
    file::ledger::Books,
    journal::DataKey,
    model::{self, lit::Time, Account, Context, Model, State as Doc},
    slot::StoreId,
    vault::{SecretStore, Start, StoreError, Vault},
};
use std::{
    io::Write,
    sync::atomic::{AtomicI64, AtomicUsize},
};

#[derive(Clone, Default)]
struct Store(Arc<Mutex<Option<[u8; 32]>>>);
impl SecretStore for Store {
    fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(locked(&self.0).map(DataKey::from_bytes)) }
    fn save(&self, _: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        *locked(&self.0) = Some(*key.expose());
        Ok(())
    }
}

struct NoNet;
impl Source for NoNet {
    fn get(&self, _: &str, _: u64, _: &mut dyn Write, _: &dyn Fn(u64) -> bool) -> Result<(), FetchError> { Err(FetchError::Offline) }
}

/// An installer that Windows will not start.
struct Blocked;
impl Machine for Blocked {
    fn free(&self, _: &Path) -> Option<u64> { None }
    fn start(&self, _: &Path) -> Option<Proc> { None }
    fn at_work(&self, _: Proc) -> Option<bool> { None }
    fn ask(&self, _: &str) -> bool { false }
    fn tell(&self, _: &str) {}
}

struct Real {
    dir: tempfile::TempDir,
    worker: Worker,
    open: Open,
    store: Store,
    now: Arc<AtomicI64>,
}

impl Real {
    /// New records, and their intake, made as the app makes them. Its threads are not started:
    /// the tests take the turns, by the given clock.
    fn new() -> Real {
        let dir = tempfile::tempdir().expect("a folder");
        let (records, inbox) = (dir.path().join("records"), dir.path().join("inbox"));
        fs::create_dir(&inbox).expect("makes");
        let (store, now) = (Store::default(), Arc::new(AtomicI64::new(1_900_000_000)));
        let (keys, folder) = (store.clone(), records.clone());
        let build = Build { version: "0.0.0", system: System::Windows };
        let worker = Worker::spawn(move || Session::new(folder, Box::new(keys), build));
        let open = Open::default();
        let (books, told, clock) = (worker.clone(), Arc::clone(&open), Arc::clone(&now));
        worker.on_open(move |docs, id| {
            let clock = Arc::clone(&clock);
            let shared = Shared::new(docs, Desk::new(Box::new(books.clone())), Box::new(move || clock.load(Ordering::SeqCst)));
            let pages = Box::new(Pdfium::load(Path::new("no library: the files here are notes")));
            let _ = told.set(Intake::open(Arc::new(shared), &records, id, Some(&inbox), pages, engine::on_disk()));
        });
        let real = Real { dir, worker, open, store, now };
        real.ask(|s| {
            let Answer::Setup(setup) = s.setup_begin() else { panic!("set-up starts") };
            s.setup_finish(&setup.words.join(" "), false);
        });
        real
    }

    fn ask<T: Send + 'static>(&self, job: impl FnOnce(&mut Session) -> T + Send + 'static) -> T {
        tauri::async_runtime::block_on(self.worker.ask(job)).expect("the worker runs")
    }
    fn model<T: Send + 'static>(&self, job: impl FnOnce(&mut Books) -> T + Send + 'static) -> T {
        self.ask(|s| job(s.model().expect("open")))
    }
    fn intake(&self) -> &Arc<Intake> { self.open.get().expect("the records opened") }
    fn app(&self) -> InApp {
        InApp { worker: self.worker.clone(), open: Arc::clone(&self.open), exit: Box::new(|| {}) }
    }
    /// How long the journal is, and its head.
    fn journal(&self) -> (i64, Option<[u8; 32]>) {
        self.model(|m| {
            let length = m.records().len();
            (length, m.head_at(length))
        })
    }
    fn notes(&self, n: usize) {
        for i in 0..n {
            fs::write(self.dir.path().join("inbox").join(format!("note {i:02}.txt")), format!("invented note {i}")).expect("writes");
        }
    }
    /// `n` statements in force, each of an account of its own: documents that "Stop counting"
    /// does write about. A note that nothing has read is only in the queue.
    fn statements(&self, n: u8) {
        self.model(move |m| {
            for i in 0..n {
                let lines = [common::on(1_000 + i64::from(i), (2025, 6, 2))];
                let reading = common::card(&format!("{}", 1000 + u32::from(i)), Some((2025, 5, 21)), (2025, 6, 20), &lines);
                let filing = model::Intake {
                    file: common::file(i + 1, "paper.pdf"), reading: &reading, account: Account::New,
                    pairs: &[], accepted: None, click: None,
                };
                let mut mint = model::Random;
                let mut cx = Context { now: Time(1_900_000_000), mint: &mut mint };
                let built = model::statement_change(m, &filing, &mut cx).expect("builds").expect("something new");
                m.commit(built).expect("files");
            }
        });
    }
    /// Every turn once, ten seconds later. `true`: one of them did something.
    fn turns(&self) -> bool {
        self.now.fetch_add(10, Ordering::SeqCst);
        let intake = self.intake();
        intake.tick();
        let done = [intake.turn_inbox(), intake.turn_watched(0), intake.turn_reader(), intake.turn_backup(), intake.turn_bin()];
        done.contains(&true)
    }
    fn take_in(&self, files: usize) {
        self.intake().start();
        for _ in 0..100 {
            self.turns();
            if self.model(|m| m.queue().len()) >= files {
                break;
            }
        }
    }

    /// An updater of 0.1.2, just installed over 0.1.1, with a way back that will not start.
    fn updated(&self) -> Updater {
        let folder = self.dir.path().join("updates");
        fs::create_dir_all(&folder).expect("makes");
        let program = b"an invented installer of 0.1.1".to_vec();
        fs::write(folder.join("Go back to HARVEST 0.1.1.exe"), &program).expect("writes");
        let version = |text: &str| text.parse::<Version>().expect("a version");
        let back = Kept { version: version("0.1.1"), size: program.len() as u64, sha256: Sha256::digest(&program).into() };
        let pending = Pending { from: version("0.1.1"), to: version("0.1.2"), back, screen: "open".to_owned(), starts: 0, going_back: false };
        Shelf::new(&folder).save(&State { pending: Some(pending), ..State::default() }).expect("saves");
        let parts = Parts {
            on: true, running: version("0.1.2"), keys: Vec::new(), base: String::new(), folder: folder.clone(),
            shelf: Shelf::new(folder), source: Box::new(NoNet),
        };
        let now = Arc::clone(&self.now);
        Updater::new(parts, Box::new(self.app()), Box::new(Blocked), Box::new(move || now.load(Ordering::SeqCst)), Arc::default())
    }

    /// `updated()`, with the gate it shares with the commands.
    fn updated_with_gate(&self) -> (Updater, Arc<AtomicBool>) {
        let version = |text: &str| text.parse::<Version>().expect("a version");
        let back = Kept { version: version("0.1.1"), size: 1, sha256: [1; 32] };
        let pending = Pending { from: version("0.1.1"), to: version("0.1.2"), back, screen: "open".to_owned(), starts: 0, going_back: false };
        self.updater_of(State { pending: Some(pending), ..State::default() }, Box::new(Blocked), true)
    }

    /// The real updater of 0.1.2 with the state given, the machine given, and the gate it shares with the commands.
    fn updater_of(&self, state: State, machine: Box<dyn Machine>, on: bool) -> (Updater, Arc<AtomicBool>) {
        let folder = self.dir.path().join("updates");
        fs::create_dir_all(&folder).expect("makes");
        let shelf = Shelf::new(&folder);
        shelf.save(&state).expect("saves");
        let version = |text: &str| text.parse::<Version>().expect("a version");
        let parts = Parts { on, running: version("0.1.2"), keys: Vec::new(), base: String::new(), folder, shelf, source: Box::new(NoNet) };
        let (now, gate) = (Arc::clone(&self.now), Arc::new(AtomicBool::new(false)));
        (Updater::new(parts, Box::new(self.app()), machine, Box::new(move || now.load(Ordering::SeqCst)), Arc::clone(&gate)), gate)
    }

    /// One hour of the given clock in which nothing may be written and no backup made.
    fn an_hour_in_which_nothing_is_written(&self, before: (i64, Option<[u8; 32]>), stick: &Path) {
        for _ in 0..360 {
            assert!(!self.turns());
        }
        assert_eq!(self.journal(), before);
        assert_eq!(fs::read_dir(stick).expect("lists").count(), 0, "a backup was made");
        assert_eq!(fs::read_dir(self.dir.path().join("inbox")).expect("lists").count(), 5);
    }
}

/// Five files waiting, a backup place chosen, and a model whose next change raises the version.
fn waiting() -> (Real, tempfile::TempDir) {
    let real = Real::new();
    let stick = tempfile::tempdir().expect("a folder");
    real.intake().choose(Which::Backup, stick.path()).expect("a place");
    real.notes(5);
    real.model(|m| m.pretend_since(|_| 2));
    (real, stick)
}

/// A5. Would fail if anything but the judge released the worker, or an undone "Go back" did.
#[test]
fn a5_an_unproved_start_writes_nothing_until_it_is_proved() {
    let (real, stick) = waiting();
    let up = real.updated();
    let before = real.journal();
    assert!(up.at_start());
    assert!(!real.worker.released());
    real.an_hour_in_which_nothing_is_written(before, stick.path());
    // "Go back" that does not come about: everything is opened again, and still held.
    up.go_back().expect("unproved");
    assert!(up.turn(Duration::ZERO));
    assert_eq!(up.view().code, Some(Code::InstallerBlocked));
    real.model(|m| m.pretend_since(|_| 2));
    real.an_hour_in_which_nothing_is_written(before, stick.path());

    up.drawn();
    assert!(real.worker.released());
    real.take_in(5);
    assert_eq!(real.model(|m| m.queue().len()), 5);
    assert!(real.journal().0 > before.0);
    assert!(fs::read_dir(stick.path()).expect("lists").count() > 0, "no backup");
    // And that was a change an older HARVEST could not have read: the hold was what kept it out.
    let app = real.app();
    app.close();
    app.reopen();
    assert_eq!(app.screen().map(|s| s.1), Some(Some(worker::Code::Newer)));
}

#[test]
fn a5_on_the_problem_screen_nothing_is_ever_taken_in() {
    let (real, stick) = waiting();
    let up = real.updated();
    let before = real.journal();
    assert!(up.at_start());
    real.ask(Session::broken);
    up.drawn();
    assert!(!real.worker.released());
    real.an_hour_in_which_nothing_is_written(before, stick.path());
    // The same files are written as soon as something lets them: the hour had something to stop.
    real.worker.release();
    real.take_in(5);
    assert_eq!(real.model(|m| m.queue().len()), 5);
    assert!(real.journal().0 > before.0);
}

/// The plain copy while answers keep coming: each is in the copy or refused. Every document is in
/// force, so the one thing that can refuse its removal is that the records are closed.
fn copy_while_answering(with_wal: bool) {
    let real = Real::new();
    real.worker.release();
    real.statements(30);
    let ids: Vec<String> = real.intake().documents().into_iter().map(|d| d.id).collect();
    assert_eq!(ids.len(), 30);
    let written = |done: &Done| matches!(done, Done::Click { click: Some(_), .. });
    let first = real.intake().remove_document(&ids[0]);
    assert!(written(&first), "an answer of this kind writes: {first:?}");
    let records = real.dir.path().join("records");
    // Another reader keeps the `-wal` from going when the records close.
    let reader = with_wal.then(|| {
        let db = rusqlite::Connection::open(records.join("records.harvest")).expect("opens");
        let _: i64 = db.query_row("SELECT count(*) FROM journal", [], |r| r.get(0)).expect("reads");
        db
    });
    // There is no PDF library here, which is itself a reason to pause: it must stay the only one.
    let pause = real.intake().status().pause;
    let app = real.app();
    let to = real.dir.path().join("internal").join("before 0.1.1");
    let answered = Arc::new(AtomicUsize::new(0));
    let (intake, count, sent) = (Arc::clone(real.intake()), Arc::clone(&answered), ids.clone());
    // The last one is kept back, to be sent once the records are closed.
    let answering = std::thread::spawn(move || {
        sent[1..29].iter().map(|id| {
            let done = intake.remove_document(id);
            count.fetch_add(1, Ordering::SeqCst);
            done
        }).collect::<Vec<_>>()
    });
    while answered.load(Ordering::SeqCst) < 4 {
        std::thread::yield_now();
    }
    assert!(app.rest());
    app.copy_records(&to).expect("copies");
    let mut done = vec![first];
    done.extend(answering.join().expect("answers"));
    done.push(real.intake().remove_document(&ids[29]));
    // A filing click neither: he is told that nothing was done, not that HARVEST is at fault. Were
    // the records open, the answer would be that there is no such charge.
    let click = || {
        let used = Used { used: "personal".to_owned(), category: None, to: Vec::new() };
        let on = Sorting { year: 2025, seen: None };
        Call::File { charges: vec!["nothing".to_owned()], used, payee: None, offered: false, on }
    };
    assert_eq!(real.intake().call(click()), filing::refused(FilingCode::Updating));
    let refused = Done::Refused { code: IntakeCode::Updating };
    assert_eq!(done.last(), Some(&refused), "{done:?}");
    assert!(done.iter().filter(|d| written(d)).count() >= 5, "{done:?}");
    assert!(done.iter().all(|d| *d == refused || written(d)), "{done:?}");
    assert_eq!(to.join("records.harvest-wal").exists(), with_wal);

    let vault = Vault::acquire(&to).expect("locks");
    let Ok(Start::Open(opened)) = vault.start(&real.store) else { panic!("the copy opens") };
    let copy = Model::open(opened.records).expect("a model");
    let queue = copy.queue();
    for (id, answer) in ids.iter().zip(&done) {
        let row = queue.iter().find(|d| d.id.as_str() == id).expect("in the copy");
        assert_eq!(matches!(row.state, Doc::Out(_)), written(answer), "{id}: {done:?}");
    }
    let length = copy.records().len();
    app.reopen();
    // The same journal, so the same graph; and nothing was taken to be broken.
    assert_eq!(real.journal(), (length, copy.head_at(length)));
    assert_eq!(real.intake().status().pause, pause);
    assert_eq!(real.intake().call(click()), filing::refused(FilingCode::NotThere));
    // What was refused is taken now: it was the closing that refused it, not the document.
    for (id, _) in ids.iter().zip(&done).filter(|(_, d)| !written(d)) {
        let again = real.intake().remove_document(id);
        assert!(written(&again), "{id}: {again:?}");
    }
    drop(reader);
}

#[test]
fn a3_answers_during_the_plain_copy_are_in_it_or_refused() {
    copy_while_answering(false);
}

#[test]
fn a3_the_same_with_a_wal_beside_the_records() {
    copy_while_answering(true);
}

/// W3 A9. Would fail if the page's text were refused in a step of an update, or if writing it then
/// touched the records, their copy or a backup.
#[test]
fn what_the_page_keeps_is_taken_in_every_step_of_an_update() {
    let real = Real::new();
    let stick = tempfile::tempdir().expect("a folder");
    real.worker.release();
    real.statements(2);
    real.intake().choose(Which::Backup, stick.path()).expect("a place");
    let journal = real.journal();
    let records = real.dir.path().join("records");
    let to = real.dir.path().join("internal").join("before 0.1.1");
    let app = real.app();
    let keep = |step: &str| {
        let text = format!("typed at: {step}");
        assert_eq!(real.intake().remember_page(&text), Ok(()), "{step}");
        assert_eq!(real.intake().remembered_page(), Ok(Some(text)), "{step}");
    };
    assert!(app.rest());
    keep("rest");
    app.backup().expect("backs up");
    keep("backup");
    // And while the records are copied.
    let typing = std::sync::atomic::AtomicBool::new(true);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while typing.load(Ordering::SeqCst) {
                keep("during the copy");
            }
        });
        let copied = app.copy_records(&to);
        typing.store(false, Ordering::SeqCst);
        copied.expect("copies");
    });
    keep("copied");
    assert_eq!(real.intake().remember_page("typed just before the records close"), Ok(()));
    app.close();
    let sealed = || fs::read(records.join("page.sealed")).expect("written before the records were given up");
    let last = sealed();
    keep("closed");
    assert!(!real.intake().shared_page_is_written(), "written after the records were given up");
    assert_eq!(sealed(), last);
    let names = |folder: &Path| {
        let mut names: Vec<String> = fs::read_dir(folder).expect("lists").map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    };
    assert!(names(&to).iter().all(|n| n.starts_with("records.harvest")), "{:?}", names(&to));
    app.reopen();
    assert!(real.intake().shared_page_is_written(), "what was typed while closed is written now");
    assert_ne!(sealed(), last);
    keep("reopened");
    assert!(real.intake().shared_page_is_written());
    assert_eq!(real.journal(), journal, "the records are as they were");
    let mut backed = vec![stick.path().to_path_buf()];
    while let Some(path) = backed.pop() {
        if path.is_dir() {
            backed.extend(fs::read_dir(&path).expect("lists").map(|e| e.expect("an entry").path()));
        }
        assert!(!path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("page")), "{path:?}");
    }
    assert!(names(&records).iter().all(|n| !n.ends_with(".new")), "{:?}", names(&records));
    // The copy opens, and holds what the records held.
    let vault = Vault::acquire(&to).expect("locks");
    let Ok(Start::Open(opened)) = vault.start(&real.store) else { panic!("the copy opens") };
    assert_eq!(Model::open(opened.records).expect("a model").records().len(), journal.0);
}

/// An installer that is at work, as far as Windows can tell.
struct AtWork;
impl Machine for AtWork {
    fn free(&self, _: &Path) -> Option<u64> { None }
    fn start(&self, _: &Path) -> Option<Proc> { None }
    fn at_work(&self, _: Proc) -> Option<bool> { Some(true) }
    fn ask(&self, _: &str) -> bool { false }
    fn tell(&self, _: &str) {}
}

/// W3-help H3, `never_beside_an_installer`: with the real updater, start over and go back are never
/// beside an installer, nor while an update waits to be proved, nor in a step of an update; and once
/// they are claimed, no update or way back can begin and commands that change something are refused.
#[test]
fn never_beside_an_installer() {
    let real = Real::new();
    let version = |text: &str| text.parse::<Version>().expect("a version");

    // Nothing at work: claimed once, and then nothing else begins.
    let (up, gate) = real.updater_of(State::default(), Box::new(Blocked), true);
    assert!(up.claim_for_again());
    assert!(gate.load(Ordering::SeqCst), "commands that change something are refused now");
    assert_eq!(crate::updates_app::refuse(gate.load(Ordering::SeqCst), "answer"), Some(true));
    assert!(!up.claim_for_again(), "not twice");
    assert!(up.install("0.1.3", false).is_none() && up.go_back().is_none() && up.check_now().is_none());
    up.release_again();
    assert!(!gate.load(Ordering::SeqCst), "after a failure everything goes on");
    assert!(up.claim_for_again(), "and can be claimed again");

    // An update that waits to be proved.
    let (up, gate) = {
        let back = Kept { version: version("0.1.1"), size: 1, sha256: [1; 32] };
        let pending = Pending { from: version("0.1.1"), to: version("0.1.2"), back, screen: "open".to_owned(), starts: 0, going_back: false };
        real.updater_of(State { pending: Some(pending), ..State::default() }, Box::new(Blocked), true)
    };
    assert!(!up.claim_for_again() && !gate.load(Ordering::SeqCst), "unproved: nothing was changed");

    // An installer of the next version is at work.
    let (up, gate) = {
        let back = Kept { version: version("0.1.2"), size: 1, sha256: [1; 32] };
        let pending = Pending { from: version("0.1.2"), to: version("0.1.3"), back, screen: "open".to_owned(), starts: 0, going_back: false };
        let mut state = State { pending: Some(pending), ..State::default() };
        state.other.insert(INSTALLER.to_owned(), serde_json::json!({ "at": 1_900_000_000, "pid": 7, "started": 5 }));
        real.updater_of(state, Box::new(AtWork), true)
    };
    assert!(!up.claim_for_again() && !gate.load(Ordering::SeqCst), "an installer is at work");

    // A step of an update is under way.
    let (up, _) = real.updater_of(State::default(), Box::new(Blocked), true);
    up.check_now().expect("a check starts");
    assert!(!up.claim_for_again(), "a check is under way");

    // Without updates there is nothing to be beside.
    let (up, _) = real.updater_of(State::default(), Box::new(Blocked), false);
    assert!(up.claim_for_again());
}

/// The worker is asked for its records first, after the updater's own start check: that check may
/// end the program, and the note then waits for the next start.
#[test]
fn the_exchange_comes_after_the_start_check() {
    let main = include_str!("main.rs");
    let (check, first) = (main.find("updater.at_start()").expect("the check"), main.find("worker.first(").expect("the first job"));
    assert!(check < first);
    assert!(main[check..first].contains("process::exit(0)"), "an installer at work ends the program before the records are asked for");
}

/// W3-help H4, steps 1 to 4 of 4.2, against the real worker, intake, backup and updater.
#[test]
fn start_over_makes_the_backup_writes_the_note_and_lets_go_and_every_failure_changes_nothing() {
    use crate::again::hand_over;
    use harvest_core::vault::Wanted;
    let real = Real::new();
    real.worker.release();
    let (up, gate) = real.updater_of(State::default(), Box::new(Blocked), true);
    let records = real.dir.path().join("records");
    let note = records.join("start-over.txt");

    // No place for the backup: he is told, nothing has changed, everything goes on.
    assert_eq!(hand_over(&real.open, &real.worker, &up, &Wanted::Begin, Duration::from_secs(60)), "backup_none");
    assert!(!note.exists() && !gate.load(Ordering::SeqCst) && !real.intake().is_resting() && !real.worker.shut_for_tests());
    assert!(up.claim_for_again(), "the claim was let go");
    up.release_again();

    // An update that waits to be proved: not now, and nothing was claimed or rested.
    let stick = tempfile::tempdir().expect("a folder");
    real.intake().choose(Which::Backup, stick.path()).expect("a place");
    let (unproved, unproved_gate) = real.updated_with_gate();
    assert_eq!(hand_over(&real.open, &real.worker, &unproved, &Wanted::Begin, Duration::from_secs(60)), "again_not_now");
    assert!(!note.exists() && !unproved_gate.load(Ordering::SeqCst) && !real.intake().is_resting());

    // A place that is gone.
    let gone = tempfile::tempdir().expect("a folder");
    real.intake().choose(Which::Backup, gone.path()).expect("a place");
    drop(gone);
    assert_eq!(hand_over(&real.open, &real.worker, &up, &Wanted::Begin, Duration::from_secs(60)), "backup_place_missing");
    assert!(!note.exists() && !gate.load(Ordering::SeqCst));
    real.intake().choose(Which::Backup, stick.path()).expect("a place");

    // The way it goes: a backup that is kept, the note, the records and the lock let go; nothing opens them again here.
    assert_eq!(hand_over(&real.open, &real.worker, &up, &Wanted::Begin, Duration::from_secs(60)), "started");
    assert!(note.exists());
    assert!(gate.load(Ordering::SeqCst), "commands that change something stay refused until the program has gone");
    fn kept(folder: &Path) -> bool {
        fs::read_dir(folder).expect("lists").filter_map(Result::ok).any(|e| e.file_name().to_string_lossy().ends_with(".keep") || (e.path().is_dir() && kept(&e.path())))
    }
    assert!(kept(stick.path()), "the backup is kept for good");
    harvest_core::vault::Vault::acquire(&records).expect("the lock is free");
    assert!(!up.claim_for_again(), "no update begins beside it");
}

/// What the dialog is told: counts of what a start over clears, what stays, and the records he left.
#[test]
fn the_look_before_start_over_counts_what_goes_and_what_stays() {
    let real = Real::new();
    real.worker.release();
    // Statements are in the records and no paper is stored for them: their files are missing. Two papers are stored, and one
    // of those has been taken away.
    real.statements(3);
    let docs = Arc::clone(&real.intake().shared.docs);
    real.model(move |m| {
        for n in 0..2u8 {
            let bytes = format!("an invented stored paper {n}").into_bytes();
            let sha256: [u8; 32] = Sha256::digest(&bytes).into();
            docs.put(&sha256, bytes, "p.pdf", 0).expect("stores");
            let name = format!("stored {n}.pdf");
            let file = model::File { sha256, name: &name, bytes: 20, media_type: "application/pdf", pages: Some(1) };
            let mut mint = model::Random;
            let built = model::store_change(m, &file, &mut Context { now: Time(1_900_000_000), mint: &mut mint }).expect("builds").expect("new");
            m.commit(built).expect("commits");
        }
    });
    let sealed: Vec<_> = fs::read_dir(real.dir.path().join("records").join("documents")).expect("lists").filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "sealed")).collect();
    assert_eq!(sealed.len(), 2);
    fs::remove_file(&sealed[0]).expect("takes one away");
    let intake = real.intake();
    let look = intake.again_look().expect("reads");
    assert_eq!((look.files, look.sorted, look.rules, look.taken_out, look.missing), (5, 0, 0, 0, 4), "3 statements without papers, 1 taken away, 1 stored");
    assert!(look.accounts >= 3 && look.exported.is_empty() && look.earlier.is_empty());
    assert_eq!(look.backup, Some(crate::intake::Code::BackupNone), "no place yet");
    let stick = tempfile::tempdir().expect("a folder");
    intake.choose(Which::Backup, stick.path()).expect("a place");
    assert_eq!(intake.again_look().expect("reads").backup, None);
    drop(stick);
    assert_eq!(intake.again_look().expect("reads").backup, Some(crate::intake::Code::BackupPlaceMissing));
    assert_eq!(intake.earlier_by("00"), None);
    // The records he left: shown by day and head, and found again by that head.
    intake.list_earlier_for_tests(crate::intake::settings::LastGood { at: 7, length: 3, head: [0xab; 32] });
    let look = intake.again_look().expect("reads");
    assert_eq!(look.earlier, vec![crate::intake::Earlier { at: 7, head: "ab".repeat(32) }]);
    assert_eq!(intake.earlier_by(&"ab".repeat(32)), Some((3, [0xab; 32])));
}

/// M: a note that was left over is "not now", asked before any backup is made.
#[test]
fn a_note_that_was_left_over_is_not_now_and_no_backup_is_made() {
    use crate::again::hand_over;
    use harvest_core::vault::Wanted;
    let real = Real::new();
    real.worker.release();
    let (up, gate) = real.updater_of(State::default(), Box::new(Blocked), true);
    let stick = tempfile::tempdir().expect("a folder");
    real.intake().choose(Which::Backup, stick.path()).expect("a place");
    fs::write(real.dir.path().join("records").join("start-over.txt"), "left over").expect("writes");
    assert_eq!(hand_over(&real.open, &real.worker, &up, &Wanted::Begin, Duration::from_secs(60)), "again_not_now");
    assert_eq!(fs::read_dir(stick.path()).expect("lists").count(), 0, "no backup was made");
    assert!(!gate.load(Ordering::SeqCst) && up.claim_for_again(), "the claim was let go");
}

/// The refusals of the hand-over that come after the claim: each lets the claim go and leaves the note unwritten.
#[test]
fn a_hand_over_that_cannot_go_on_says_why_and_changes_nothing() {
    use crate::again::hand_over;
    use harvest_core::vault::Wanted;
    let real = Real::new();
    real.worker.release();
    let (up, gate) = real.updater_of(State::default(), Box::new(Blocked), true);
    let stick = tempfile::tempdir().expect("a folder");
    real.intake().choose(Which::Backup, stick.path()).expect("a place");
    let note = real.dir.path().join("records").join("start-over.txt");
    // Intake cannot rest: a turn is in hand for longer than it may take.
    real.intake().hold_a_turn_for_tests();
    assert_eq!(hand_over(&real.open, &real.worker, &up, &Wanted::Begin, Duration::from_millis(50)), "still_busy");
    real.intake().let_the_turn_go_for_tests();
    assert!(!note.exists() && !gate.load(Ordering::SeqCst) && !real.intake().is_resting());
    assert!(up.claim_for_again(), "the claim was let go");
}
