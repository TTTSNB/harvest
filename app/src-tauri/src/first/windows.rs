//! What Windows shows of Google's app: the drives, the folders at a root, whether the app is installed,
//! whether it runs. It reads neither the settings, databases nor logs of Google's app, and changes nothing.
//! On other systems the answer is "missing".
use super::look::{Drive, Google};
use std::path::Path;

#[allow(dead_code)] // package 4's commands call it
pub struct Pc;

impl Google for Pc {
    fn drives(&self) -> Vec<Drive> {
        #[cfg(windows)]
        return sys::drives();
        #[cfg(not(windows))]
        Vec::new()
    }

    /// The names of the folders (hidden ones too) at `root`; `None` if it cannot be listed.
    fn folders(&self, root: &Path) -> Option<Vec<String>> {
        let entries = std::fs::read_dir(root).ok()?;
        Some(entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).filter_map(|e| e.file_name().into_string().ok()).collect())
    }

    fn installed(&self) -> bool {
        #[cfg(windows)]
        return sys::installed();
        #[cfg(not(windows))]
        false
    }

    fn running(&self) -> bool {
        #[cfg(windows)]
        return sys::running();
        #[cfg(not(windows))]
        false
    }
}

#[cfg(windows)]
#[allow(dead_code)] // package 4's commands call it
mod sys {
    use super::Drive;
    use ::windows::{
        core::{w, HSTRING, PCWSTR, PWSTR},
        Win32::{
            Foundation::{CloseHandle, ERROR_SUCCESS},
            Storage::FileSystem::{GetLogicalDrives, GetVolumeInformationW},
            System::{
                Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
                Registry::{RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_SAM_FLAGS, RRF_RT_REG_SZ},
            },
        },
    };

    /// The text of a buffer that Windows filled, up to the first 0.
    fn text(buffer: &[u16]) -> String {
        String::from_utf16_lossy(buffer.split(|&c| c == 0).next().unwrap_or_default())
    }

    /// Each drive with its name and file system. A drive that gives neither (an empty card reader) is left out.
    pub fn drives() -> Vec<Drive> {
        // SAFETY: the call takes no argument; each bit of the answer is one letter.
        let letters = unsafe { GetLogicalDrives() };
        (0..26u8).filter(|bit| letters & (1 << bit) != 0).filter_map(|bit| {
            let root = format!("{}:\\", char::from(b'A' + bit));
            let (mut name, mut file_system) = ([0u16; 261], [0u16; 261]);
            // SAFETY: the buffers are ours and the lengths are theirs.
            unsafe { GetVolumeInformationW(&HSTRING::from(root.as_str()), Some(&mut name), None, None, None, Some(&mut file_system)) }.ok()?;
            Some(Drive { root: root.into(), name: text(&name), file_system: text(&file_system) })
        }).collect()
    }

    /// Whether a process of Google's app is there.
    pub fn running() -> bool {
        // SAFETY: a snapshot of the processes, closed below.
        let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return false };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        // SAFETY: `entry` is ours and holds its size, as the calls ask.
        let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
        let mut found = false;
        while more && !found {
            found = text(&entry.szExeFile).eq_ignore_ascii_case("GoogleDriveFS.exe");
            // SAFETY: as above.
            more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
        }
        // SAFETY: the snapshot is not used again.
        let _ = unsafe { CloseHandle(snapshot) };
        found
    }

    /// Whether the uninstall list of this PC holds an entry called `Google Drive`, in either view of the registry.
    pub fn installed() -> bool {
        [KEY_WOW64_64KEY, KEY_WOW64_32KEY].into_iter().any(uninstall_entry)
    }

    fn uninstall_entry(view: REG_SAM_FLAGS) -> bool {
        let mut list = HKEY(std::ptr::null_mut());
        // SAFETY: `list` is ours; it is closed below.
        let opened = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"), None, KEY_READ | view, &mut list) };
        if opened != ERROR_SUCCESS { return false; }
        let mut found = false;
        for index in 0u32.. {
            let mut key = [0u16; 256];
            let mut length = key.len() as u32;
            // SAFETY: `key` is ours and `length` is its size in characters. The name comes back ending in 0.
            let more = unsafe { RegEnumKeyExW(list, index, Some(PWSTR(key.as_mut_ptr())), &mut length, None, None, None, None) };
            // The end of the list, or a list that cannot be read on.
            if more != ERROR_SUCCESS { break; }
            let mut value = [0u16; 128];
            let mut size = size_of_val(&value) as u32;
            // SAFETY: `value` is ours and `size` is its size in bytes.
            let got = unsafe { RegGetValueW(list, PCWSTR(key.as_ptr()), w!("DisplayName"), RRF_RT_REG_SZ, None, Some(value.as_mut_ptr().cast()), Some(&mut size)) };
            found = got == ERROR_SUCCESS && text(&value) == "Google Drive";
            if found { break; }
        }
        // SAFETY: `list` is not used again.
        let _ = unsafe { RegCloseKey(list) };
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_at_a_root_are_named_and_files_are_not() {
        let root = tempfile::tempdir().unwrap();
        for folder in ["My Drive", "Shared drives", ".hidden"] { std::fs::create_dir(root.path().join(folder)).unwrap(); }
        std::fs::write(root.path().join("Notes"), b"x").unwrap();
        let mut names = Pc.folders(root.path()).unwrap();
        names.sort();
        assert_eq!(names, [".hidden", "My Drive", "Shared drives"]);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 4, "nothing was made or removed");
        assert_eq!(Pc.folders(&root.path().join("gone")), None);
    }

    /// The build machine has no Google Drive: the search through the list of programs must come to its end.
    #[cfg(windows)]
    #[test]
    fn a_pc_without_googles_app_is_missing_it_within_the_limit() {
        use crate::first::{limit::{Gate, LOOKING}, look::{look, State}};
        if std::env::var_os("GITHUB_ACTIONS").is_none() { return; }
        assert!(Pc.drives().iter().any(|d| d.root == Path::new("C:\\") && d.file_system == "NTFS"), "the drives are seen");
        let google: std::sync::Arc<dyn Google> = std::sync::Arc::new(Pc);
        assert_eq!(look(&google, &Gate::default(), LOOKING), Some(State::Missing));
    }

    /// Only Windows shows Google's app.
    #[cfg(not(windows))]
    #[test]
    fn elsewhere_nothing_is_seen() {
        assert!(Pc.drives().is_empty());
        assert!(!Pc.installed() && !Pc.running());
    }
}
