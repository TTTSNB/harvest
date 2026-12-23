// No console window behind the app on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod commands;
mod intake;
mod os_store;
mod webview;
mod worker;

use std::path::PathBuf;
use tauri::{webview::NewWindowResponse, App, Manager, Url, WebviewUrl, WebviewWindowBuilder};

/// Whether an address belongs to the app itself. `dev` is the development server, if any.
fn own_origin(url: &Url, dev: Option<&Url>) -> bool {
    let is = |scheme, host| url.scheme() == scheme && url.host_str() == Some(host) && url.port().is_none();
    is("tauri", "localhost") || is("http", "tauri.localhost") || dev.is_some_and(|dev| url.origin() == dev.origin())
}

/// Not the install folder and not the identifier folder: the uninstaller can delete the latter,
/// and the records must survive that. A debug build keeps its own.
fn records_folder(local_data: PathBuf) -> PathBuf {
    local_data.join(if cfg!(debug_assertions) { "HARVEST Records (development)" } else { "HARVEST Records" })
}

fn open_window(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let dev = app.config().build.dev_url.clone().filter(|_| tauri::is_dev());
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("HARVEST")
        .inner_size(1280.0, 800.0)
        .min_inner_size(1024.0, 700.0)
        .incognito(true)
        .general_autofill_enabled(false)
        .browser_accelerator_keys(false)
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
    window.build()?;
    Ok(())
}

fn start(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let dir = records_folder(app.path().local_data_dir()?);
    app.manage(worker::Worker::spawn(move || worker::Session::new(dir, Box::new(os_store::OsStore), commands::BUILD)));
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
    let run = tauri::Builder::default()
        // First, so that a second start only brings the first window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .invoke_handler(tauri::generate_handler![
            commands::app_state,
            commands::retry,
            commands::setup_begin,
            commands::setup_finish,
            commands::recover
        ])
        .setup(|app| {
            // An error returned from here panics inside `tauri`, where nothing would be seen.
            if let Err(e) = start(app) {
                could_not_start(&e);
            }
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = run {
        could_not_start(&e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_have_their_own_folder_beside_the_others() {
        let folder = records_folder(PathBuf::from("local"));
        assert_eq!(folder.parent(), Some(std::path::Path::new("local")));
        let name = if cfg!(debug_assertions) { "HARVEST Records (development)" } else { "HARVEST Records" };
        assert_eq!(folder.file_name().and_then(|n| n.to_str()), Some(name));
    }

    #[test]
    fn navigation_stays_inside_the_app() {
        let url = |s: &str| Url::parse(s).unwrap();
        let dev = url("http://localhost:1420/");
        for ok in ["tauri://localhost/index.html", "http://tauri.localhost/", "tauri://localhost/#x"] {
            assert!(own_origin(&url(ok), None), "{ok}");
        }
        assert!(own_origin(&url("http://localhost:1420/index.html"), Some(&dev)));
        for bad in [
            "http://localhost:1420/", "https://example.com/", "http://localhost/", "tauri://example.com/",
            "http://tauri.localhost.example.com/", "http://tauri.localhost:8080/", "file:///etc/hosts",
            "data:text/html,x", "http://ipc.localhost/",
        ] {
            assert!(!own_origin(&url(bad), None), "{bad}");
        }
        assert!(!own_origin(&url("http://localhost:1421/"), Some(&dev)));
    }
}
