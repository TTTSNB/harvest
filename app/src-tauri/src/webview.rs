//! What keeps a crash from sending memory anywhere, and the one message shown when there is no
//! window: a dump could hold the recovery words or the data key. The other `unsafe` code is one call in `clock.rs`.
#[cfg(any(windows, test))]
use std::path::Path;

/// Fixed wording: no error text and no path.
#[cfg(any(windows, test))]
pub const COULD_NOT_START: &str = "HARVEST could not start. Restart the computer and try again. If this comes back, call the person who looks after HARVEST. Nothing has been deleted.";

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
pub use windows_only::{ask_yes_no, build_number, cancel_certificate_errors, environment, exclude_from_crash_reports, stop_reputation_checks, free_space, open_google_page, open_mail, process_started, show_could_not_start, tell};

#[cfg(windows)]
mod windows_only {
    use super::COULD_NOT_START;
    use std::{path::Path, sync::mpsc};
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
    use windows::{
        core::{w, Interface, HSTRING, PCWSTR},
        Wdk::System::SystemServices::RtlGetVersion,
        Win32::{
            Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, E_POINTER, E_UNEXPECTED, FILETIME},
            Storage::FileSystem::GetDiskFreeSpaceExW,
            Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES, MAX_LOCALE_NAME},
            System::{
                Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE},
                Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX},
                ErrorReporting::WerAddExcludedApplication,
                SystemInformation::OSVERSIONINFOW,
                Threading::{GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
            },
            UI::{Shell::ShellExecuteW, WindowsAndMessaging::{MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_YESNO, SW_SHOWNORMAL}},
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

    /// The box of the start check. "No" is marked, so that Enter changes nothing.
    pub fn ask_yes_no(text: &str) -> bool {
        // SAFETY: both strings live until the call returns, and there is no owner window.
        let answer = unsafe { MessageBoxW(None, &HSTRING::from(text), w!("HARVEST"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_SETFOREGROUND) };
        answer == IDYES
    }

    pub fn tell(text: &str) {
        // SAFETY: both strings live until the call returns, and there is no owner window.
        unsafe {
            MessageBoxW(None, &HSTRING::from(text), w!("HARVEST"), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND);
        }
    }

    /// Hands one `mailto:` to the system, which starts his mail program for it. `true`: Windows took it
    /// (a number above 32 is how `ShellExecuteW` says so; it also says so when it asks him which program).
    /// Anything that is not a `mailto:` is refused here as well, so that no other link or file can be started.
    pub fn open_mail(url: &str) -> bool {
        if !url.starts_with("mailto:") || url.contains('\0') {
            return false;
        }
        shell_open(url)
    }

    /// Opens the one page of Google that HARVEST knows (`first::GOOGLE_PAGE`) in his browser. It takes no address.
    pub fn open_google_page() -> bool { shell_open(crate::first::GOOGLE_PAGE) }

    fn shell_open(url: &str) -> bool {
        // SAFETY: the strings live until the call returns, and there is no owner window. COM is set up
        // for this thread because shell extensions may need it, and let go again if it was this call that did.
        unsafe {
            let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
            let done = ShellExecuteW(None, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
            if started {
                CoUninitialize();
            }
            done.0 as usize > 32
        }
    }

    /// The build number of Windows (such as 26100), from the call that does not lie about it.
    pub fn build_number() -> Option<u32> {
        let mut info = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
        // SAFETY: `info` is a valid place to write, with its size in it.
        let said = unsafe { RtlGetVersion(&mut info) };
        said.is_ok().then_some(info.dwBuildNumber)
    }

    /// The bytes this user may still write where `folder` is.
    pub fn free_space(folder: &Path) -> Option<u64> {
        let mut free = 0;
        // A share is asked for with its last backslash.
        let mut asked_for = folder.as_os_str().to_os_string();
        if !asked_for.to_string_lossy().ends_with('\\') {
            asked_for.push("\\");
        }
        // SAFETY: the path lives until the call returns, and `free` is a valid place to write.
        let asked = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(asked_for), Some(&mut free), None, None) };
        asked.ok()?;
        Some(free)
    }

    /// What `GetExitCodeProcess` says of a process that has not ended.
    const STILL_ACTIVE: u32 = 259;

    /// When the process `pid` started, if it still runs. An error: it cannot be told.
    pub fn process_started(pid: u32) -> std::result::Result<Option<u64>, ()> {
        // SAFETY: no pointer is passed; the handle is closed below.
        let process = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
            Ok(process) => process,
            // No process has that id.
            Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(None),
            Err(_) => return Err(()),
        };
        let mut code = 0;
        let mut times = [FILETIME::default(); 4];
        let [created, exited, kernel, user] = &mut times;
        // SAFETY: the handle is open, and every pointer is to a value that outlives the call.
        let read = unsafe { GetExitCodeProcess(process, &mut code).and_then(|()| GetProcessTimes(process, created, exited, kernel, user)) };
        // SAFETY: the handle was opened above and is not used again.
        let _ = unsafe { CloseHandle(process) };
        read.map_err(|_| ())?;
        let started = u64::from(times[0].dwHighDateTime) << 32 | u64::from(times[0].dwLowDateTime);
        Ok((code == STILL_ACTIVE).then_some(started))
    }

    /// Turns off Microsoft Defender SmartScreen's checks in the web view (`IsReputationCheckingRequired`, documented in
    /// "Data and privacy in WebView2"): what it is for is that the web view then sends no address or download to
    /// Microsoft's reputation service. HARVEST shows only its own page, so there is nothing to look up. The setting
    /// is of `ICoreWebView2Settings8`; a runtime too old to have it, or a refusal, is not an error, as with `wry`'s own
    /// settings, and the `--disable-features` argument above stays as it was. Call it on the window's thread, with the controller.
    pub fn stop_reputation_checks(controller: &ICoreWebView2Controller) {
        // SAFETY: the controller is alive for the call, and nothing is passed that outlives it.
        unsafe {
            let Ok(web_view) = controller.CoreWebView2() else { return };
            let Ok(settings) = web_view.Settings() else { return };
            if let Ok(settings) = settings.cast::<ICoreWebView2Settings8>() {
                let _ = settings.SetIsReputationCheckingRequired(false);
            }
        }
    }

    /// Cancels every certificate error of the web view (`ServerCertificateErrorDetected`), whatever the page or the name: the
    /// default would, for a page that is loaded, show a box with a link that goes on anyway, and a page that a program of
    /// his served under `https://tauri.localhost` would then be taken for the app's own. The window's address is answered by
    /// the program itself, so no certificate is ever asked of it; an error can only come from a request that missed that
    /// answer. Set on the controller of the window, in the same call as `stop_reputation_checks`, right after `build()`:
    /// the web view gives no earlier hold of it, and the first page is the program's own answer, which has no certificate.
    /// An older web view without `ICoreWebView2_14` is left as it is, as with the setting above, and the default stands.
    pub fn cancel_certificate_errors(controller: &ICoreWebView2Controller) {
        // SAFETY: the controller is alive for the call; the handler owns nothing of ours.
        unsafe {
            let Ok(web_view) = controller.CoreWebView2() else { return };
            let Ok(web_view) = web_view.cast::<ICoreWebView2_14>() else { return };
            let handler = ServerCertificateErrorDetectedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)?;
                }
                Ok(())
            }));
            let mut token = 0_i64;
            let _ = web_view.add_ServerCertificateErrorDetected(&handler, &mut token);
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
        assert_eq!(COULD_NOT_START, "HARVEST could not start. Restart the computer and try again. If this comes back, call the person who looks after HARVEST. Nothing has been deleted.");
        assert!(!COULD_NOT_START.contains(['/', '\\', '{', ':']));
    }

    /// What can be proved of the hand-over without a mail program: no program is started by any of this.
    #[cfg(windows)]
    #[test]
    fn nothing_but_a_mailto_is_handed_to_windows_and_its_longest_fits() {
        for other in ["", "https://example.org/", "file:///C:/Windows/notepad.exe", "C:\\Windows\\notepad.exe", "MAILTO:help@example.org", " mailto:help@example.org", "mailto:help@example.org\0&x"] {
            assert!(!open_mail(other), "{other:?}");
        }
        // The longest link this program makes is well inside what the call takes (2,048 UTF-16 units).
        let head = crate::report::mail("help@example.org", "").expect("an empty text").len();
        let longest = crate::report::mail("help@example.org", &"a".repeat(1800 - head)).expect("the longest text of one letter fits");
        let wide: Vec<u16> = longest.encode_utf16().collect();
        assert!(wide.len() == 1800 && !wide.contains(&0));
        let worst = crate::report::mail("help@example.org", &"é\n".repeat(120)).expect("a long text of six-character letters fits");
        assert!(worst.encode_utf16().count() <= 1800);
    }

    /// Would fail if the build number were not the one `winver` shows (Windows 10 began at 10240).
    #[cfg(windows)]
    #[test]
    fn windows_says_its_build() {
        assert!(build_number().is_some_and(|n| (10240..1_000_000).contains(&n)));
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
