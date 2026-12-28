// No console window behind the app on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod again;
mod again_commands;
mod clock;
mod commands;
mod export_commands;
mod exporting;
mod filing;
mod filing_commands;
mod first;
mod first_commands;
#[cfg(test)]
mod how_tests;
mod intake;
mod intake_commands;
mod os_store;
mod recycle;
mod report;
mod updates;
mod updates_app;
mod webview;
mod worker;

use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, Arc}};
use tauri::{webview::NewWindowResponse, App, DragDropEvent, Manager, RunEvent, Url, WindowEvent, WebviewUrl, WebviewWindowBuilder};

/// Whether an address belongs to the app itself. `dev` is the development server, if any.
fn own_origin(url: &Url, dev: Option<&Url>) -> bool {
    let is = |scheme, host| url.scheme() == scheme && url.host_str() == Some(host) && url.port().is_none();
    is("tauri", "localhost") || is("https", "tauri.localhost") || dev.is_some_and(|dev| url.origin() == dev.origin())
}

/// Not the install folder and not the identifier folder: the uninstaller can delete the latter,
/// and the records must survive that. A debug build keeps its own.
fn records_folder(local_data: PathBuf) -> PathBuf {
    local_data.join(if cfg!(debug_assertions) { "HARVEST Records (development)".to_owned() } else { updates_app::folder_name("HARVEST Records") })
}

fn open_window(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let dev = app.config().build.dev_url.clone().filter(|_| tauri::is_dev());
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title(updates_app::TITLE)
        .inner_size(1280.0, 800.0)
        .min_inner_size(1024.0, 700.0)
        .incognito(true)
        .general_autofill_enabled(false)
        .browser_accelerator_keys(false)
        // The page and its commands are then https://tauri.localhost and https://ipc.localhost: a request that ever got past
        // the program's own answer (the web view does not promise it for every request) meets a TLS handshake that no
        // program can finish unless it holds a certificate authority this PC trusts (a debugging proxy, a company's or an
        // antivirus's root, or a program that put one in this user's store: it could read the page anyway), and then no
        // request leaves. With http it would meet a program on port 80. The one known exception is that sentence.
        .use_https_scheme(true)
        // Lifted once the records are open or there is a problem to show.
        .content_protected(true)
        .on_navigation(move |url| own_origin(url, dev.as_ref()))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false);
    // The web view's own environment would send crash dumps; this one keeps them on this computer.
    #[cfg(windows)]
    let window = {
        let data = app.path().app_local_data_dir()?;
        webview::remove_dumps(&data);
        window.with_environment(webview::environment(&data)?)
    };
    let window = window.build()?;
    // SmartScreen's checks go to Microsoft: see `webview::stop_reputation_checks`.
    #[cfg(windows)]
    let _ = window.with_webview(|web| {
        webview::stop_reputation_checks(&web.controller());
        webview::cancel_certificate_errors(&web.controller());
    });
    let open = app.state::<intake_commands::Open>().inner().clone();
    window.on_window_event(move |event| {
        // What the page sent last is on disk before the window goes.
        if let (WindowEvent::CloseRequested { .. }, Some(intake)) = (event, open.get()) {
            intake.write_out();
        }
        if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
            if let Some(intake) = open.get() {
                let (intake, paths) = (Arc::clone(intake), paths.clone());
                tauri::async_runtime::spawn_blocking(move || intake.add(paths));
            }
        }
    });
    Ok(())
}

/// The handler of every command, behind the gate of an update.
type Commands = Box<dyn Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync>;

fn start(app: &App, installing: Arc<AtomicBool>) -> Result<(), Box<dyn std::error::Error>> {
    commands::set_version(app.package_info().version.to_string());
    let dir = records_folder(app.path().local_data_dir()?);
    let records = dir.clone();
    let records_note = dir.join(harvest_core::vault::NOTE_NAME);
    #[cfg(feature = "test-updates")]
    let probe_folder = dir.clone();
    let worker = worker::Worker::spawn(move || worker::Session::new(dir, Box::new(os_store::OsStore), commands::build()));
    let open = intake_commands::Open::default();
    let hold = intake_commands::RestoreHold::default();
    intake_commands::at_open(app, &worker, &open, &hold, records)?;
    // Before there is a web view. Only the updater releases the worker: unproved, only its judge.
    let updater = updates_app::make(app, &worker, &open, installing)?;
    if !updater.at_start() {
        std::process::exit(0);
    }
    if updates_app::broken_build() {
        std::process::exit(1);
    }
    updates_app::spawn(&updater);
    // The first job of the worker, so that a note that asks for the records to be exchanged is done
    // before any command is answered: every other job waits behind it.
    worker.first(records_note.exists());
    // The smoke test of the installed test build asks the app to restart itself, ten times.
    #[cfg(feature = "test-updates")]
    {
        let handle = app.handle().clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            worker::again::probe(&probe_folder, || handle.request_restart());
        });
    }
    let roots = exporting::files::Roots { documents: app.path().document_dir().ok(), home: app.path().home_dir().ok() };
    let exporter = Arc::new(exporting::Exporter::new(roots, Arc::new(exporting::files::Pc)));
    exporting::recover_when_open(&open, &exporter);
    app.manage(exporter);
    app.manage(updater);
    app.manage(worker);
    app.manage(open);
    let drive = Arc::new(first::Drive::new(Arc::new(first::windows::Pc)));
    app.manage(commands::Restorer { hold, drive: Arc::clone(&drive) });
    app.manage(drive);
    app.manage(Arc::<worker::restoring::Steps>::default());
    open_window(app)
}

/// Without a console nothing printed is seen on Windows, so it says so in a message box there.
fn could_not_start(error: &dyn std::fmt::Display) -> ! {
    eprintln!("HARVEST could not start: {error}");
    #[cfg(windows)]
    webview::show_could_not_start();
    std::process::exit(1)
}

fn main() {
    // Before anything that could crash with a secret in memory.
    #[cfg(windows)]
    webview::exclude_from_crash_reports();
    let installing = Arc::new(AtomicBool::new(false));
    let gate = Arc::clone(&installing);
    let commands: Commands = Box::new(tauri::generate_handler![
        commands::app_state,
        commands::retry,
        commands::setup_begin,
        commands::setup_finish,
        commands::recover,
        commands::restore_look,
        commands::restore,
        commands::restore_side,
        commands::restore_again,
        commands::restore_step,
        commands::report_text,
        commands::report_open,
        again_commands::again_look,
        again_commands::again_start,
        again_commands::again_back,
        again_commands::again_waiting,
        first_commands::first_view,
        first_commands::first_at,
        first_commands::drive_look,
        first_commands::drive_use,
        first_commands::google_page,
        intake_commands::intake_status,
        intake_commands::documents,
        intake_commands::add_files,
        intake_commands::look_now,
        intake_commands::dismiss_dropped,
        intake_commands::set_paused,
        intake_commands::settings,
        intake_commands::choose_place,
        intake_commands::use_place_anyway,
        intake_commands::forget_place,
        intake_commands::set_empty_inbox,
        intake_commands::questions,
        intake_commands::answer,
        intake_commands::remove_document,
        intake_commands::only_here,
        intake_commands::count_again,
        intake_commands::undo,
        intake_commands::backup_now,
        intake_commands::check_backup,
        intake_commands::page_image,
        intake_commands::table_rows,
        intake_commands::remember,
        intake_commands::remembered,
        filing_commands::year,
        filing_commands::todo,
        filing_commands::transactions,
        filing_commands::coverage,
        filing_commands::rules,
        filing_commands::would,
        filing_commands::answers,
        filing_commands::years,
        filing_commands::past,
        filing_commands::past_year,
        filing_commands::choose_books,
        filing_commands::set_headings,
        filing_commands::say_again,
        filing_commands::take_back,
        filing_commands::file,
        filing_commands::split,
        filing_commands::own,
        filing_commands::own_return,
        filing_commands::paid_from,
        filing_commands::always,
        filing_commands::join,
        filing_commands::same_money,
        filing_commands::not_same,
        filing_commands::no_statement,
        filing_commands::rename,
        filing_commands::category,
        filing_commands::that_payment,
        filing_commands::accept,
        filing_commands::category_kind,
        filing_commands::detail,
        filing_commands::correct,
        filing_commands::certainty,
        filing_commands::set_certainty,
        export_commands::export_look,
        export_commands::export_start,
        export_commands::export_status,
        export_commands::export_stop,
        export_commands::export_folder,
        updates_app::update_state,
        updates_app::update_check,
        updates_app::update_install,
        updates_app::update_go_back,
        updates_app::update_note_read,
        updates_app::app_drawn
    ]);
    let run = tauri::Builder::default()
        // First, so that a second start only brings the first window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .invoke_handler(move |invoke| {
            match updates_app::refuse(gate.load(Ordering::SeqCst), invoke.message.command()) {
                Some(true) => invoke.resolver.resolve(serde_json::json!({ "code": "updating" })),
                Some(false) => invoke.resolver.reject("updating"),
                None => return commands(invoke),
            }
            true
        })
        .setup(move |app| {
            // An error returned from here panics inside `tauri`, where nothing would be seen.
            if let Err(e) = start(app, Arc::clone(&installing)) {
                could_not_start(&e);
            }
            Ok(())
        })
        .build(tauri::generate_context!());
    match run {
        Ok(app) => app.run(|app, event| {
            // An ordinary close: the file in hand does not count against itself.
            if let RunEvent::Exit = event {
                // Closing the window is a stop: what it leaves, the next start clears.
                if let Some(exporter) = app.try_state::<Arc<exporting::Exporter>>() { exporter.stop(); }
                if let Some(intake) = app.state::<intake_commands::Open>().get() { intake.close(); }
            }
        }),
        Err(e) => could_not_start(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_have_their_own_folder_beside_the_others() {
        let folder = records_folder(PathBuf::from("local"));
        assert_eq!(folder.parent(), Some(std::path::Path::new("local")));
        let name = if cfg!(debug_assertions) { "HARVEST Records (development)".to_owned() } else { updates_app::folder_name("HARVEST Records") };
        assert_eq!(folder.file_name().and_then(|n| n.to_str()), Some(name.as_str()));
    }

    /// K30, the part that can be checked now: rows of past workbooks, with their amounts, leave
    /// the core only for the check on the maintainer's Mac, and only `harvest-cli` asks for it.
    /// (A build of the whole workspace at once would turn it on for the app too: build each alone.)
    #[test]
    fn the_app_has_no_rows_with_amounts() {
        assert!(!std::hint::black_box(harvest_core::HAS_CHECK));
    }

    #[test]
    fn navigation_stays_inside_the_app() {
        let url = |s: &str| Url::parse(s).unwrap();
        let dev = url("http://localhost:1420/");
        for ok in ["tauri://localhost/index.html", "https://tauri.localhost/", "tauri://localhost/#x"] {
            assert!(own_origin(&url(ok), None), "{ok}");
        }
        assert!(own_origin(&url("http://localhost:1420/index.html"), Some(&dev)));
        for bad in [
            "http://localhost:1420/", "https://example.com/", "http://localhost/", "tauri://example.com/",
            "https://tauri.localhost.example.com/", "https://tauri.localhost:8080/", "file:///etc/hosts",
            // The old address of the page, before `use_https_scheme`: a page there would be one that a program on port 80 could serve.
            "http://tauri.localhost/", "http://ipc.localhost/", "https://ipc.localhost/", "https://TAURI.localhost.evil/",
            "data:text/html,x",
        ] {
            assert!(!own_origin(&url(bad), None), "{bad}");
        }
        assert!(!own_origin(&url("http://localhost:1421/"), Some(&dev)));
    }
}
