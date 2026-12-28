//! The updater in the app: what it is made of on this computer, the test build of section 12, and
//! the commands. Wiring only; the steps are in `updates.rs`.
use crate::{
    intake,
    intake_commands::{Open, Or},
    updates::{self, Around, Machine, Parts, Proc, Updater, Updates},
    worker::{self, Worker},
};
use harvest_update::{fetch::Web, shelf::Shelf};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{App, Manager, State};

/// How long intake may take to finish the file in hand.
const QUIET: Duration = Duration::from_secs(60);

#[cfg(feature = "test-updates")]
pub const TITLE: &str = "HARVEST TEST BUILD";
#[cfg(not(feature = "test-updates"))]
pub const TITLE: &str = "HARVEST";

/// The test build of 0.0.3 in E3: built to end after the start check, before anything is drawn.
pub fn broken_build() -> bool {
    cfg!(feature = "test-updates") && option_env!("HARVEST_TEST_BROKEN").is_some()
}

/// The test build keeps records and updates of its own.
pub fn folder_name(name: &str) -> String {
    if cfg!(feature = "test-updates") { format!("{name} (test)") } else { name.to_owned() }
}

/// Whether updates are on, the keys, where releases are, the folder and the way to them.
type Releases = (bool, Vec<String>, String, Shelf, Web);

/// Where releases are, the keys they are signed with and the way to them.
#[cfg(not(feature = "test-updates"))]
fn releases(folder: &Path, _: &semver::Version) -> Releases {
    let keys: Vec<String> = harvest_update::keys().into_iter().map(str::to_owned).collect();
    let on = cfg!(windows) && !cfg!(debug_assertions) && !keys.is_empty();
    (on, keys, harvest_update::fetch::REPOSITORY.to_owned(), Shelf::new(folder), Web::new())
}

/// The test build: the job's own key, a server on this computer, and versions `0.0.x` only.
#[cfg(feature = "test-updates")]
fn releases(folder: &Path, running: &semver::Version) -> Releases {
    // `proof.ps1` looks for this text: it must be in the program.
    std::hint::black_box("harvest-test-updates-build");
    if (running.major, running.minor) != (0, 0) {
        std::process::exit(1);
    }
    let port: u16 = std::env::var("HARVEST_TEST_UPDATES").ok().and_then(|p| p.parse().ok()).unwrap_or(9);
    let base = format!("http://127.0.0.1:{port}");
    let shelf = Shelf::at(folder, &base);
    (cfg!(windows), vec![env!("HARVEST_TEST_KEY").to_owned()], base, shelf, Web::loopback(port))
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Makes the updater. An error: the local app data folder is not known.
pub fn make(app: &App, worker: &Worker, open: &Open, installing: Arc<AtomicBool>) -> tauri::Result<Arc<Updater>> {
    let folder: PathBuf = app.path().local_data_dir()?.join(folder_name("HARVEST Updates"));
    let running = app.package_info().version.clone();
    let (on, keys, base, shelf, web) = releases(&folder, &running);
    let parts = Parts { on, running, keys, base, folder, shelf, source: Box::new(web) };
    let handle = app.handle().clone();
    let around = InApp { worker: worker.clone(), open: Arc::clone(open), exit: Box::new(move || handle.exit(0)) };
    Ok(Arc::new(Updater::new(parts, Box::new(around), Box::new(ThisPc), Box::new(now), installing)))
}

/// The update thread, where updates are on.
pub fn spawn(updater: &Arc<Updater>) {
    if updater.on() {
        let updater = Arc::clone(updater);
        std::thread::spawn(move || while updater.turn(Duration::from_secs(1)) {});
    }
}

/// The worker and intake, as an update asks them.
pub struct InApp {
    pub worker: Worker,
    pub open: Open,
    pub exit: Box<dyn Fn() + Send + Sync>,
}

impl InApp {
    /// Runs `job` on the worker and waits. Never call it from the window's thread.
    fn ask<T: Send + 'static>(&self, job: impl FnOnce(&mut worker::Session) -> T + Send + 'static) -> Option<T> {
        tauri::async_runtime::block_on(self.worker.ask(job))
    }
}

impl Around for InApp {
    fn screen(&self) -> Option<(worker::Screen, Option<worker::Code>)> {
        self.ask(|s| {
            let state = s.app_state();
            (state.screen, state.code)
        })
    }
    fn rest(&self) -> bool {
        self.open.get().is_none_or(|intake| intake.rest(QUIET))
    }
    fn exporting(&self) -> bool {
        self.open.get().is_some_and(|intake| intake.is_exporting())
    }
    fn backup(&self) -> Result<(), intake::Code> {
        self.open.get().map_or(Err(intake::Code::BackupFailed), |intake| intake.backup_before_update())
    }
    fn copy_records(&self, to: &Path) -> io::Result<()> {
        let to = to.to_path_buf();
        if let Some(intake) = self.open.get() {
            intake.write_out();
        }
        self.worker.set_shut(true);
        self.ask(move |s| updates::plain_copy(&s.close_for_update(), &to))
            .unwrap_or_else(|| Err(io::Error::other("the worker has stopped")))
    }
    fn close(&self) {
        if let Some(intake) = self.open.get() {
            intake.give_up_page();
        }
        self.worker.set_shut(true);
        let _ = self.ask(worker::Session::let_go_for_update);
    }
    fn reopen(&self) {
        let _ = self.ask(worker::Session::reopen_after_update);
        self.worker.set_shut(false);
        if let Some(intake) = self.open.get() {
            intake.resume();
        }
    }
    fn release(&self) {
        self.worker.release();
    }
    fn exit(&self) {
        (self.exit)();
    }
}

struct ThisPc;

impl Machine for ThisPc {
    #[cfg(windows)]
    fn free(&self, folder: &Path) -> Option<u64> { crate::webview::free_space(folder) }
    #[cfg(not(windows))]
    fn free(&self, _: &Path) -> Option<u64> { None }

    fn start(&self, installer: &Path) -> Option<Proc> {
        if !cfg!(windows) {
            return None;
        }
        // Passive, keeping the shortcuts, and opening HARVEST again.
        let child = std::process::Command::new(installer).args(["/P", "/UPDATE", "/R"]).spawn().ok()?;
        let pid = child.id();
        Some(Proc { pid, started: noted(started(pid)) })
    }

    fn at_work(&self, process: Proc) -> Option<bool> {
        still(process.started, started(process.pid))
    }

    #[cfg(windows)]
    fn ask(&self, text: &str) -> bool { crate::webview::ask_yes_no(text) }
    #[cfg(not(windows))]
    fn ask(&self, _: &str) -> bool { false }

    #[cfg(windows)]
    fn tell(&self, text: &str) { crate::webview::tell(text) }
    #[cfg(not(windows))]
    fn tell(&self, _: &str) {}
}

/// What is kept of the start of a process just started. It may have ended already, stopped by a virus
/// scanner: that is known, and kept as a time no process has. `None`: it could not be told.
fn noted(now: Result<Option<u64>, ()>) -> Option<u64> { now.ok().map(Option::unwrap_or_default) }

/// Whether the process that was kept still runs. `None`: it cannot be told.
fn still(then: Option<u64>, now: Result<Option<u64>, ()>) -> Option<bool> {
    let then = then?;
    now.ok().map(|now| now == Some(then))
}

/// When the process `pid` started, if it still runs. An error: it cannot be told.
#[cfg(windows)]
fn started(pid: u32) -> Result<Option<u64>, ()> { crate::webview::process_started(pid) }
#[cfg(not(windows))]
fn started(_: u32) -> Result<Option<u64>, ()> { Err(()) }

/// The commands that change something: refused from step 3 of an update until the app has gone.
const CHANGING: &[&str] = &[
    "retry",
    "setup_begin",
    "setup_finish",
    "recover",
    "restore_look",
    "restore",
    "restore_side",
    "restore_again",
    "add_files",
    "set_paused",
    "choose_place",
    "use_place_anyway",
    "forget_place",
    "set_empty_inbox",
    "answer",
    "remove_document",
    "count_again",
    "undo",
    "file",
    "split",
    "own",
    "own_return",
    "paid_from",
    "always",
    "join",
    "same_money",
    "not_same",
    "no_statement",
    "rename",
    "category",
    "that_payment",
    "take_back",
    "accept",
    "category_kind",
    "correct",
    "set_certainty",
    "choose_books",
    "set_headings",
    "say_again",
    "export_start",
    "again_start",
    "again_back",
    "first_at",
    "drive_use",
];
/// The same, where the page expects a status and nothing else.
const STATUS_ONLY: &[&str] = &[
    "look_now",
    "dismiss_dropped",
    "backup_now",
    "check_backup",
];

/// Refuses `command` with `updating` while an update is being installed.
pub fn refuse(installing: bool, command: &str) -> Option<bool> {
    if !installing {
        return None;
    }
    if CHANGING.contains(&command) {
        Some(true)
    } else {
        STATUS_ONLY.contains(&command).then_some(false)
    }
}

type Shared<'a> = State<'a, Arc<Updater>>;

/// Runs what may wait for the worker off the window's thread.
async fn off<T: Send + 'static>(updater: &Shared<'_>, job: impl FnOnce(&Updater) -> T + Send + 'static) -> Result<T, ()> {
    let updater = Arc::clone(updater);
    tauri::async_runtime::spawn_blocking(move || job(&updater)).await.map_err(|_| ())
}

fn answer(updates: Option<Updates>) -> Or<Updates> {
    updates.map_or(Or::Code { code: intake::Code::WrongState }, Or::Answer)
}

#[tauri::command]
pub async fn update_state(updater: Shared<'_>) -> Result<Updates, ()> { Ok(updater.view()) }

#[tauri::command]
pub async fn update_check(updater: Shared<'_>) -> Result<Or<Updates>, ()> { Ok(answer(updater.check_now())) }

#[tauri::command(rename_all = "snake_case")]
pub async fn update_install(updater: Shared<'_>, version: String, copy_only: bool) -> Result<Or<Updates>, ()> {
    off(&updater, move |u| answer(u.install(&version, copy_only))).await
}

#[tauri::command]
pub async fn update_go_back(updater: Shared<'_>) -> Result<Or<Updates>, ()> { Ok(answer(updater.go_back())) }

#[tauri::command]
pub async fn update_note_read(updater: Shared<'_>) -> Result<Updates, ()> { Ok(updater.note_read()) }

#[tauri::command]
pub async fn app_drawn(updater: Shared<'_>) -> Result<Updates, ()> { off(&updater, Updater::drawn).await }

#[cfg(test)]
mod tests {
    use super::*;

    /// What may still be called: looks, and the updater's own commands.
    const HARMLESS: &[&str] = &[
        "app_state",
        "restore_step",
        "report_text",
        "report_open",
        "first_view",
        "drive_look",
        "google_page",
        "intake_status",
        "documents",
        "settings",
        "questions",
        "only_here",
        "page_image",
        "table_rows",
        "remember",
        "remembered",
        "year",
        "todo",
        "transactions",
        "coverage",
        "rules",
        "would",
        "answers",
        "years",
        "detail",
        "certainty",
        "past",
        "export_look",
        "export_status",
        "export_stop",
        "export_folder",
        "past_year",
        "update_state",
        "update_check",
        "update_install",
        "update_go_back",
        "update_note_read",
        "app_drawn",
        "again_look",
        "again_waiting",
    ];

    /// Would fail if an installer stopped before it could be asked about were taken to be at work:
    /// HARVEST would not open for two minutes and say that it is being updated.
    #[test]
    fn an_installer_that_ended_at_once_is_known_to_have_ended() {
        assert_eq!(still(noted(Ok(None)), Ok(None)), Some(false));
        assert_eq!(still(noted(Ok(None)), Ok(Some(78))), Some(false), "another process has its number now");
        assert_eq!(still(noted(Ok(Some(77))), Ok(Some(77))), Some(true));
        assert_eq!(still(noted(Ok(Some(77))), Ok(None)), Some(false));
        assert_eq!(still(noted(Err(())), Ok(Some(77))), None, "it could not be told then");
        assert_eq!(still(noted(Ok(Some(77))), Err(())), None, "it cannot be told now");
    }

    /// Would fail if a new command were on no list, or a list named a command that is not there.
    #[test]
    fn every_command_is_refused_or_named_harmless() {
        let main = include_str!("main.rs");
        let list = main.split("generate_handler![").nth(1).and_then(|rest| rest.split(']').next()).expect("the list");
        let commands: Vec<&str> = list.split(',').filter_map(|c| c.trim().rsplit("::").next()).filter(|c| !c.is_empty()).collect();
        let lists = [CHANGING, STATUS_ONLY, HARMLESS].concat();
        for command in &commands {
            assert_eq!(lists.iter().filter(|n| *n == command).count(), 1, "{command}");
        }
        for name in &lists {
            assert!(commands.contains(name), "{name} is no command");
        }
    }

    /// Would fail if a changing command were added to `filing::Call` and not to `CHANGING`.
    #[test]
    fn every_call_is_held_back_in_an_update() {
        let body = include_str!("filing/call.rs").split("pub enum Call {").nth(1).and_then(|rest| rest.split("\n}").next()).expect("the enum");
        // A variant is a line of one indent that starts with a capital.
        let variants = body.lines().filter_map(|l| l.strip_prefix("    ")).filter(|l| l.starts_with(|c: char| c.is_ascii_uppercase()));
        let snake = |name: &str| -> String {
            let part = |(at, c): (usize, char)| (c.is_ascii_uppercase() && at > 0).then_some('_').into_iter().chain([c.to_ascii_lowercase()]);
            name.chars().take_while(char::is_ascii_alphanumeric).enumerate().flat_map(part).collect()
        };
        let names: Vec<String> = variants.map(snake).collect();
        assert!(names.len() > 10 && names.iter().any(|n| n == "that_payment"), "{names:?}");
        for name in &names {
            assert!(CHANGING.contains(&name.as_str()), "{name} is not refused during an update");
        }
    }

    /// Would fail if a command that writes were left out of the list, or a look were put into it.
    #[test]
    fn what_changes_something_is_refused_while_installing_and_looking_is_not() {
        assert_eq!(refuse(false, "answer"), None);
        for change in ["answer", "file", "take_back"] {
            assert_eq!(refuse(true, change), Some(true), "{change}");
        }
        assert_eq!(refuse(true, "backup_now"), Some(false));
        for look in ["app_state", "intake_status", "documents", "questions", "settings", "update_state", "app_drawn", "page_image", "table_rows", "remember", "remembered"] {
            assert_eq!(refuse(true, look), None, "{look}");
        }
    }
}
