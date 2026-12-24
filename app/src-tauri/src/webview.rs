//! What keeps a crash from sending memory anywhere, and the one message shown when there is no
//! window: a dump could hold the recovery words or the data key. The other `unsafe` code is one call in `clock.rs`.
#[cfg(any(windows, test))]
use std::path::Path;

/// Fixed wording: no error text and no path.
#[cfg(any(windows, test))]
pub const COULD_NOT_START: &str = "HARVEST could not start. Restart the computer and try again. Nothing has been deleted.";

/// Removes the dumps the web view has kept in its data folder. They are not sent, and not wanted.
#[cfg(any(windows, test))]
pub fn remove_dumps(data: &Path) {
    let Ok(reports) = std::fs::read_dir(data.join("EBWebView").join("Crashpad").join("reports")) else { return };
    for report in reports.flatten() {
        let path = report.path();
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dmp")) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(windows)]
pub use windows_only::{environment, exclude_from_crash_reports, show_could_not_start};

#[cfg(windows)]
mod windows_only {
    use super::COULD_NOT_START;
    use std::{path::Path, sync::mpsc};
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
    use windows::{
        core::{w, HSTRING, PCWSTR},
        Win32::{
            Foundation::{E_POINTER, E_UNEXPECTED},
            Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES, MAX_LOCALE_NAME},
            System::{
                Com::{CoInitializeEx, COINIT_APARTMENTTHREADED},
                Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX},
                ErrorReporting::WerAddExcludedApplication,
            },
            UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND},
        },
    };

    /// Keeps Windows Error Reporting away from this program, for this user, and stops the system's
    /// crash boxes. A refusal here is no reason not to start.
    pub fn exclude_from_crash_reports() {
        unsafe {
            let _ = WerAddExcludedApplication(w!("harvest.exe"), false);
            SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        }
    }

    pub fn show_could_not_start() {
        unsafe {
            MessageBoxW(None, &HSTRING::from(COULD_NOT_START), w!("HARVEST"), MB_OK | MB_ICONERROR | MB_SETFOREGROUND);
        }
    }

    /// The web view's environment as `wry` 0.58.2 builds it, plus custom crash reporting, without
    /// which the web view sends its dumps to Microsoft. Call on the main thread, before the window.
    pub fn environment(data: &Path) -> webview2_com::Result<ICoreWebView2Environment> {
        let (tx, rx) = mpsc::channel();
        let options = CoreWebView2EnvironmentOptions::default();
        unsafe {
            // `wry` does this when it makes the window, which is after this.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            options.set_additional_browser_arguments("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection".into());
            options.set_are_browser_extensions_enabled(false);
            let mut language = [0; MAX_LOCALE_NAME as usize];
            LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut language), LOCALE_ALLOW_NEUTRAL_NAMES);
            options.set_language(String::from_utf16_lossy(&language));
            options.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_DEFAULT);
            options.set_is_custom_crash_reporting_enabled(true);
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &HSTRING::from(data),
                &ICoreWebView2EnvironmentOptions::from(options),
                &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |error, environment| {
                    let made = error.and_then(|()| environment.ok_or_else(|| E_POINTER.into()));
                    tx.send(made).map_err(|_| E_UNEXPECTED.into())
                })),
            )?;
        }
        Ok(webview2_com::wait_with_pump(rx)??)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_message_names_no_error_and_no_path() {
        assert_eq!(COULD_NOT_START, "HARVEST could not start. Restart the computer and try again. Nothing has been deleted.");
        assert!(!COULD_NOT_START.contains(['/', '\\', '{', ':']));
    }

    #[test]
    fn only_dumps_are_removed_from_the_report_folder() {
        let data = tempfile::tempdir().expect("folder");
        remove_dumps(data.path()); // nothing there yet
        let reports = data.path().join("EBWebView").join("Crashpad").join("reports");
        std::fs::create_dir_all(&reports).expect("reports");
        let beside = data.path().join("EBWebView").join("beside.dmp");
        for file in [reports.join("a.dmp"), reports.join("B.DMP"), reports.join("keep.txt"), beside.clone()] {
            std::fs::write(file, b"x").expect("file");
        }
        remove_dumps(data.path());
        let left: Vec<_> = std::fs::read_dir(&reports).expect("read").map(|e| e.expect("entry").file_name()).collect();
        assert_eq!(left, ["keep.txt"]);
        assert!(beside.exists());
    }
}
