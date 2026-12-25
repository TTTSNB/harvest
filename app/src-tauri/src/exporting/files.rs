//! What an export asks of this PC, as one trait (`docs/specs/W3-export.md` section 6.1), so that every
//! answer of the disk, also those only Windows gives (free space, a rename that is refused), has a
//! test on both systems. Nothing here holds a name or an amount of his; a path never leaves it but
//! as its last two names.
use harvest_core::read::Date;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
    time::Duration,
};

/// What a file is called while it is written: never a name that is good.
pub const PART_ENDING: &str = ".harvest-part";
/// The room kept beside the papers (section 6.1).
pub const ROOM: u64 = 50 * 1024 * 1024;

/// The system, as an export sees it.
pub trait System: Send + Sync {
    /// The bytes this user may still write where `folder` is; `None`: it cannot be told.
    fn free_space(&self, folder: &Path) -> Option<u64>;
    fn resolve(&self, path: &Path) -> io::Result<PathBuf>;
    fn make_folder(&self, folder: &Path) -> io::Result<()>;
    /// A new file, read and write; it is an error if the name is taken.
    fn create(&self, path: &Path) -> io::Result<File>;
    /// Gives a file its name, **never over another file**: an error if `to` is there.
    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove(&self, path: &Path) -> io::Result<()>;
    fn exists(&self, path: &Path) -> bool;
    /// The names of the files in a folder.
    fn list(&self, folder: &Path) -> io::Result<Vec<String>>;
    fn open(&self, path: &Path) -> io::Result<File>;
    /// What a program that holds a file, an antivirus for one, is waited for.
    fn pause(&self, how_long: Duration);
    /// Eight bytes for the name of a part.
    fn unique(&self) -> [u8; 8];
    /// Shows a folder in the file manager.
    fn show(&self, folder: &Path) -> io::Result<()>;
    /// A folder that an environment variable names, such as `OneDrive`.
    fn var(&self, _name: &str) -> Option<PathBuf> { None }
}

/// Whether a path is there, asked on a thread of its own: a drive that does not answer within `limit`
/// counts as not there, and the thread is let go. Nothing on the records' thread asks a disk but the
/// records' own, and this is how the rest asks.
pub fn exists_within(sys: Arc<dyn System>, path: PathBuf, limit: Duration) -> bool {
    let (answer, answered) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = answer.send(sys.exists(&path));
    });
    answered.recv_timeout(limit).unwrap_or(false)
}

/// The path as Explorer is given it: a resolved path begins with `\\?\` (`\\?\UNC\` for a share), which
/// Explorer does not take.
pub fn plain_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{share}"));
    }
    text.strip_prefix(r"\\?\").map_or_else(|| path.to_path_buf(), PathBuf::from)
}

/// The one argument Explorer is given, whole and in quotes, so that a comma or a space in a name cannot
/// break it.
#[cfg_attr(not(windows), allow(dead_code))] // only Windows opens a folder with Explorer; every system tests the argument
pub fn explorer_arg(path: &Path) -> String { format!("\"{}\"", plain_path(path).display()) }

/// The variables that name a folder OneDrive copies.
const ONEDRIVE: [&str; 3] = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"];

/// Who copies a folder to the internet, if anyone: OneDrive (the folders its variables name, or one that is
/// called so) or Google's app (the folder that holds his watched folder). Whole folders are compared, not
/// the beginnings of their names.
pub fn copied_by(sys: &dyn System, folder: &Path, watched: Option<&Path>) -> Option<&'static str> {
    let resolved = |p: &Path| sys.resolve(p).unwrap_or_else(|_| p.to_path_buf());
    let folder = resolved(folder);
    let by_variable = ONEDRIVE.iter().filter_map(|name| sys.var(name)).any(|root| folder.starts_with(resolved(&root)));
    if by_variable || folder.components().any(|c| c.as_os_str().eq_ignore_ascii_case("OneDrive")) {
        return Some("OneDrive");
    }
    let drive = watched.map(resolved).and_then(|w| w.ancestors().find(|a| a.file_name().is_some_and(|n| n.eq_ignore_ascii_case("My Drive") || n.eq_ignore_ascii_case("Google Drive"))).map(Path::to_path_buf));
    drive.filter(|root| folder.starts_with(root)).map(|_| "Google Drive")
}

/// This PC.
pub struct Pc;

impl System for Pc {
    #[cfg(windows)]
    fn free_space(&self, folder: &Path) -> Option<u64> { crate::webview::free_space(folder) }
    #[cfg(not(windows))]
    fn free_space(&self, _: &Path) -> Option<u64> { None }

    fn resolve(&self, path: &Path) -> io::Result<PathBuf> { fs::canonicalize(path) }
    fn make_folder(&self, folder: &Path) -> io::Result<()> { fs::create_dir_all(folder) }
    fn create(&self, path: &Path) -> io::Result<File> {
        let mut how = OpenOptions::new();
        how.read(true).write(true).create_new(true);
        // His papers are in it: nobody else of this Mac reads it.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
        how.open(path)
    }
    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()> { rename_new(from, to) }
    fn remove(&self, path: &Path) -> io::Result<()> { fs::remove_file(path) }
    fn exists(&self, path: &Path) -> bool { path.symlink_metadata().is_ok() }
    fn list(&self, folder: &Path) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                if let Some(name) = entry.file_name().to_str() {
                    names.push(name.to_owned());
                }
            }
        }
        Ok(names)
    }
    fn open(&self, path: &Path) -> io::Result<File> { File::open(path) }
    fn pause(&self, how_long: Duration) { std::thread::sleep(how_long); }
    fn show(&self, folder: &Path) -> io::Result<()> { show(folder) }
    fn var(&self, name: &str) -> Option<PathBuf> { std::env::var_os(name).map(PathBuf::from) }
    fn unique(&self) -> [u8; 8] {
        // Not secret and not an id: only a name that is not taken. The clock, this process and a
        // counter are enough, and `create` refuses a name that is.
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let mut hash = Sha256::new();
        hash.update(time.to_be_bytes());
        hash.update(std::process::id().to_be_bytes());
        hash.update(COUNT.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        let hash = hash.finalize();
        std::array::from_fn(|i| hash[i])
    }
}

#[cfg(windows)]
fn show(folder: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    // One argument, in quotes, as `explorer_arg` makes it: `arg` would quote only for a space, and Explorer
    // splits what it is given at a comma.
    std::process::Command::new("explorer.exe").raw_arg(explorer_arg(folder)).spawn().map(|_| ())
}
#[cfg(not(windows))]
fn show(folder: &Path) -> io::Result<()> {
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(opener).arg(plain_path(folder)).spawn().map(|_| ())
}

/// Windows moves a file over another one unless it is told not to.
#[cfg(windows)]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use windows::{
        core::HSTRING,
        Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS},
    };
    // SAFETY: both strings live until the call returns; flag 0 asks neither for replacing nor copying.
    unsafe { MoveFileExW(&HSTRING::from(from), &HSTRING::from(to), MOVE_FILE_FLAGS(0)) }.map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xFFFF))
}

/// A hard link fails if the name is taken, and the part is then removed; where the file system has
/// none (a stick), the name is looked at first.
#[cfg(not(windows))]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    match fs::hard_link(from, to) {
        Ok(()) => fs::remove_file(from),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(e),
        Err(_) if to.symlink_metadata().is_ok() => Err(io::ErrorKind::AlreadyExists.into()),
        Err(_) => fs::rename(from, to),
    }
}

/// The hash of a whole file, in pieces.
///
/// # Errors
/// Why it could not be read.
pub fn hash_of(file: &mut File) -> io::Result<[u8; 32]> {
    file.seek(SeekFrom::Start(0))?;
    let (mut hash, mut buf) = (Sha256::new(), vec![0; 1 << 20]);
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(hash.finalize().into());
        }
        hash.update(&buf[..n]);
    }
}

/// `<16 hex>.harvest-part`.
pub fn part_name(unique: [u8; 8]) -> String {
    let hex: String = unique.iter().map(|b| format!("{b:02x}")).collect();
    format!("{hex}{PART_ENDING}")
}

/// Whether a name is that of a part.
pub fn is_part(name: &str) -> bool {
    name.strip_suffix(PART_ENDING).is_some_and(|hex| hex.len() == 16 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// How a part ends up with its name: tried again a few times when a program holds it, which an
/// antivirus does for a moment after a file is written.
const TRIES: u32 = 10;
const WAIT: Duration = Duration::from_secs(1);

/// Gives `from` the name `to`, never over another file.
///
/// # Errors
/// `AlreadyExists` at once; any other error after the tries.
pub fn name_it(sys: &dyn System, from: &Path, to: &Path) -> io::Result<()> {
    let mut last = io::Error::other("no try was made");
    for _ in 0..TRIES {
        match sys.rename_new(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(e),
            Err(e) => last = e,
        }
        sys.pause(WAIT);
    }
    Err(last)
}

// ---- where it goes (section 6.1) ----

/// The folders the system knows of: Documents, and the user's own folder.
#[derive(Clone, Debug, Default)]
pub struct Roots {
    pub documents: Option<PathBuf>,
    pub home: Option<PathBuf>,
}

/// The name of the folder in Documents; a development build has its own, as the inbox has.
pub fn folder_name() -> &'static str {
    if cfg!(debug_assertions) { "HARVEST Exports (development)" } else { "HARVEST Exports" }
}


/// The name of the inbox in Documents; a development build has its own.
pub fn inbox_name() -> &'static str {
    if cfg!(debug_assertions) { "HARVEST Inbox (development)" } else { "HARVEST Inbox" }
}

/// Where exports go when he has chosen nothing: `HARVEST Exports` in Documents; if Documents lies in
/// OneDrive, in his user folder, since the packet is complete and would be on the internet without a
/// click of his.
pub fn default_base(sys: &dyn System, roots: &Roots) -> Option<PathBuf> { default_in(sys, roots, folder_name()) }

/// Where the inbox is made when he has chosen nothing: the same rule, for the same reason (his
/// statements would be copied to a cloud he never chose).
pub fn default_inbox(sys: &dyn System, roots: &Roots) -> Option<PathBuf> { default_in(sys, roots, inbox_name()) }

/// The one rule: `name` in Documents, unless `copied_by` knows Documents, and then in his user folder.
fn default_in(sys: &dyn System, roots: &Roots, name: &str) -> Option<PathBuf> {
    let documents = roots.documents.as_ref().map(|d| sys.resolve(d).unwrap_or_else(|_| d.clone()));
    match (documents, &roots.home) {
        (Some(documents), _) if copied_by(sys, &documents, None).is_none() => Some(documents.join(name)),
        (_, Some(home)) => Some(home.join(name)),
        (Some(documents), None) => Some(documents.join(name)),
        (None, None) => None,
    }
}

/// What a folder holds of the name of a business, made safe for a file name as in section 5.3 and cut.
pub fn clean(text: &str, longest: usize) -> String {
    let safe: String = text
        .chars()
        .map(|c| {
            let hidden = matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{00AD}' | '\u{061C}' | '\u{FEFF}');
            if c.is_control() || hidden || "<>:\"/\\|?*".contains(c) { '_' } else { c }
        })
        .collect();
    let end = |c: char| c == '.' || c.is_whitespace() || c == '\u{00A0}' || c == '\u{3000}';
    let cut: String = safe.trim_end_matches(end).chars().take(longest).collect();
    cut.trim_end_matches(end).to_owned()
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The names of the two files of an export (section 6.1). `nth` is 1 for the first of a day.
pub struct Names {
    pub workbook: String,
    pub packet: String,
}

/// "Acme 2025 workbook, Feb 20 2026.xlsx" and "Acme 2025 ALL papers, keep for yourself, Feb 20 2026.zip"; with
/// no name of a business, "HARVEST 2025 workbook for the accountant, Feb 20 2026.xlsx".
pub fn names(business: Option<&str>, year: i32, day: Date, nth: u32) -> Names {
    let name = business.map(|b| clean(b, 20)).filter(|b| !b.is_empty());
    let on = format!("{} {} {}", MONTHS[usize::from(day.month.clamp(1, 12)) - 1], day.day, day.year);
    let again = if nth > 1 { format!(" ({nth})") } else { String::new() };
    // Without a name of the business there is none made up: HARVEST's own name stands, and says who it is for.
    let (workbook, packet) = match &name {
        Some(name) => (format!("{name} {year} workbook"), format!("{name} {year} ALL papers, keep for yourself")),
        None => (format!("HARVEST {year} workbook for the accountant"), format!("HARVEST {year} ALL papers, keep for yourself")),
    };
    Names { workbook: format!("{workbook}, {on}{again}.xlsx"), packet: format!("{packet}, {on}{again}.zip") }
}

/// The first `nth` for which neither name is taken, in the folder or by an export he has stored.
pub fn free_names(sys: &dyn System, folder: &Path, business: Option<&str>, year: i32, day: Date, stored: &[String]) -> Names {
    (1..)
        .map(|nth| names(business, year, day, nth))
        .find(|n| {
            let taken = |name: &String| sys.exists(&folder.join(name)) || stored.iter().any(|s| s.eq_ignore_ascii_case(name));
            !taken(&n.workbook) && !taken(&n.packet)
        })
        .unwrap_or_else(|| names(business, year, day, u32::MAX))
}

// ---- reading the end of a packet (section 11, "the index is read the same way") ----

/// What a zip says of its last entry: where its bytes are and how many.
struct Last {
    entries: u64,
    at: u64,
    size: u64,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?)) }
fn u32_at(b: &[u8], at: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?)) }
fn u64_at(b: &[u8], at: usize) -> Option<u64> { Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?)) }

/// The end record of the zip and, where the sizes are too large for it, the zip64 one.
fn end_of(file: &mut File) -> Option<(u64, u64, u64)> {
    let len = file.seek(SeekFrom::End(0)).ok()?;
    let tail_len = len.min(66_000);
    file.seek(SeekFrom::Start(len - tail_len)).ok()?;
    let mut tail = vec![0; usize::try_from(tail_len).ok()?];
    file.read_exact(&mut tail).ok()?;
    let at = (0..tail.len().checked_sub(22)? + 1).rev().find(|&i| tail[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])?;
    let (mut entries, mut size, mut offset) = (u64::from(u16_at(&tail, at + 10)?), u64::from(u32_at(&tail, at + 12)?), u64::from(u32_at(&tail, at + 16)?));
    if entries == 0xFFFF || size == 0xFFFF_FFFF || offset == 0xFFFF_FFFF {
        let locator = at.checked_sub(20)?;
        if tail[locator..locator + 4] != [0x50, 0x4b, 0x06, 0x07] {
            return None;
        }
        let record = u64_at(&tail, locator + 8)?;
        file.seek(SeekFrom::Start(record)).ok()?;
        let mut z = [0u8; 56];
        file.read_exact(&mut z).ok()?;
        if z[..4] != [0x50, 0x4b, 0x06, 0x06] {
            return None;
        }
        (entries, size, offset) = (u64_at(&z, 32)?, u64_at(&z, 40)?, u64_at(&z, 48)?);
    }
    Some((entries, size, offset))
}

fn last_of(file: &mut File) -> Option<Last> {
    let (entries, size, offset) = end_of(file)?;
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut central = vec![0; usize::try_from(size).ok()?];
    file.read_exact(&mut central).ok()?;
    let (mut at, mut found) = (0usize, None);
    while at < central.len() {
        if central.get(at..at + 4)? != [0x50, 0x4b, 0x01, 0x02] {
            return None;
        }
        let (name, extra, comment) = (usize::from(u16_at(&central, at + 28)?), usize::from(u16_at(&central, at + 30)?), usize::from(u16_at(&central, at + 32)?));
        let (mut packed, mut whole, mut place) = (u64::from(u32_at(&central, at + 20)?), u64::from(u32_at(&central, at + 24)?), u64::from(u32_at(&central, at + 42)?));
        // The sizes and the place that did not fit in four bytes stand in the extra field, in this order.
        let mut field = at + 46 + name;
        let end = field + extra;
        while field + 4 <= end {
            let (id, len) = (u16_at(&central, field)?, usize::from(u16_at(&central, field + 2)?));
            if id == 1 {
                let mut next = field + 4;
                for value in [&mut whole, &mut packed, &mut place] {
                    if *value == 0xFFFF_FFFF {
                        *value = u64_at(&central, next)?;
                        next += 8;
                    }
                }
            }
            field += 4 + len;
        }
        found = Some((whole, packed, place));
        at = end + comment;
    }
    let (whole, packed, place) = found?;
    // The index is stored, not packed, so that what is read is what was written.
    if whole != packed {
        return None;
    }
    file.seek(SeekFrom::Start(place)).ok()?;
    let mut header = [0u8; 30];
    file.read_exact(&mut header).ok()?;
    if header[..4] != [0x50, 0x4b, 0x03, 0x04] {
        return None;
    }
    let start = place + 30 + u64::from(u16_at(&header, 26)?) + u64::from(u16_at(&header, 28)?);
    Some(Last { entries, at: start, size: whole })
}

/// The number of entries of a zip and the text of its last entry, read from the finished file on the
/// disk without the zip library, so that a mistake of the writer is not repeated by the check.
/// `None`: the end of the file is not a zip's, or the last entry is not stored plain or is larger
/// than `limit`.
pub fn last_entry(file: &mut File, limit: u64) -> Option<(u64, String)> {
    let last = last_of(file)?;
    if last.size > limit {
        return None;
    }
    file.seek(SeekFrom::Start(last.at)).ok()?;
    let mut bytes = vec![0; usize::try_from(last.size).ok()?];
    file.read_exact(&mut bytes).ok()?;
    Some((last.entries, String::from_utf8(bytes).ok()?))
}

/// The text of the first entry, which is the mark and nothing else, if it is stored plain.
pub fn first_entry(file: &mut File, limit: u64) -> Option<String> {
    file.seek(SeekFrom::Start(0)).ok()?;
    let mut header = [0u8; 30];
    file.read_exact(&mut header).ok()?;
    if header[..4] != [0x50, 0x4b, 0x03, 0x04] || u16_at(&header, 8)? != 0 {
        return None;
    }
    let size = u64::from(u32_at(&header, 22)?);
    if size > limit {
        return None;
    }
    file.seek(SeekFrom::Start(30 + u64::from(u16_at(&header, 26)?) + u64::from(u16_at(&header, 28)?))).ok()?;
    let mut bytes = vec![0; usize::try_from(size).ok()?];
    file.read_exact(&mut bytes).ok()?;
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> Date { Date { year: 2026, month: 2, day: 20 } }

    /// Would fail if a name were not the one section 6.1 shows, or the day were not one that
    /// `export::open::day_in_name` reads back.
    #[test]
    fn the_names_say_what_each_file_is_for() {
        let n = names(None, 2025, day(), 1);
        assert_eq!(n.workbook, "HARVEST 2025 workbook for the accountant, Feb 20 2026.xlsx");
        assert_eq!(n.packet, "HARVEST 2025 ALL papers, keep for yourself, Feb 20 2026.zip");
        let own = names(Some("Acme"), 2025, day(), 1);
        assert_eq!(own.workbook, "Acme 2025 workbook, Feb 20 2026.xlsx");
        for name in [&n.workbook, &n.packet] {
            assert_eq!(harvest_core::export::open::day_in_name(name), Some(day()), "{name}");
        }
        let second = names(None, 2025, day(), 2);
        assert_eq!(second.workbook, "HARVEST 2025 workbook for the accountant, Feb 20 2026 (2).xlsx");
        assert_eq!(harvest_core::export::open::day_in_name(&second.packet), Some(day()));
    }

    /// Would fail if a long or unsafe business name reached a file name as it was.
    #[test]
    fn a_business_name_is_cleaned_and_cut_to_twenty() {
        assert_eq!(clean("Acme: Lakeside/Cabins?", 20), "Acme_ Lakeside_Cabin");
        assert_eq!(clean("a".repeat(40).as_str(), 20).chars().count(), 20);
        assert_eq!(clean("Cabins. ", 20), "Cabins");
        assert_eq!(clean("tab\there\u{202E}", 20), "tab_here_");
        assert_eq!(clean("...", 20), "");
        let n = names(Some("..."), 2025, day(), 1);
        assert!(n.workbook.starts_with("HARVEST 2025"), "an empty name is no name");
        assert!(names(Some(&"é".repeat(30)), 2025, day(), 1).workbook.starts_with(&format!("{} 2025", "é".repeat(20))));
    }

    #[test]
    fn a_part_is_known_by_its_name_only() {
        let name = part_name([0xab, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(name, "ab01020304050607.harvest-part");
        assert!(is_part(&name));
        for not in ["ab01020304050607.harvest-part.txt", "AB01020304050607.harvest-part", "ab0102030405060.harvest-part", "x.xlsx", ".harvest-part"] {
            assert!(!is_part(not), "{not}");
        }
    }

    #[test]
    fn onedrive_is_known_by_a_whole_folder_of_the_path() {
        for yes in ["C:/Users/a/OneDrive/Documents", "/x/onedrive/y"] {
            assert_eq!(copied_by(&Pc, Path::new(yes), None), Some("OneDrive"), "{yes}");
        }
        for no in ["C:/Users/a/Documents", "/x/MyOne/Drive", "/x/Dropbox", "/x/OneDriveConsumer/y", "/x/OneDrive - Acme/y"] {
            assert_eq!(copied_by(&Pc, Path::new(no), None), None, "{no}: only the variables name the others");
        }
    }

    /// Would fail if a rename went over a file that is there, on any system.
    #[test]
    fn a_name_is_never_given_over_a_file() {
        let dir = tempfile::tempdir().expect("a folder");
        let (a, b) = (dir.path().join("a.part"), dir.path().join("b.xlsx"));
        fs::write(&a, b"new").expect("writes");
        fs::write(&b, b"old").expect("writes");
        let refused = name_it(&Pc, &a, &b).expect_err("refused");
        assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&b).expect("reads"), b"old");
        assert_eq!(fs::read(&a).expect("reads"), b"new", "the part stays");
        fs::remove_file(&b).expect("removes");
        name_it(&Pc, &a, &b).expect("named");
        assert_eq!(fs::read(&b).expect("reads"), b"new");
        assert!(!a.exists());
    }

    /// A program that holds the file is waited for, a few times, and then it is an error.
    #[test]
    fn a_held_file_is_tried_again_and_then_given_up() {
        use crate::exporting::tests::Faulty;
        use std::sync::atomic::Ordering;
        let dir = tempfile::tempdir().expect("a folder");
        let (from, to) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&from, b"x").expect("writes");
        let brief = Faulty { rename: Some((1, 2, io::ErrorKind::PermissionDenied)), ..Faulty::fine() };
        name_it(&brief, &from, &to).expect("goes through after the holds");
        assert_eq!(brief.renames.load(Ordering::SeqCst), 3);
        assert_eq!(brief.pauses.load(Ordering::SeqCst), 2, "it waited each time it was held");
        let long = Faulty { rename: Some((1, 100, io::ErrorKind::PermissionDenied)), ..Faulty::fine() };
        assert_eq!(name_it(&long, &dir.path().join("c"), &dir.path().join("d")).expect_err("gives up").kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(long.renames.load(Ordering::SeqCst), TRIES);
        assert_eq!(long.pauses.load(Ordering::SeqCst), TRIES);
    }

    #[test]
    fn the_default_folder_keeps_out_of_onedrive() {
        let roots = |d: &str, h: &str| Roots { documents: Some(d.into()), home: Some(h.into()) };
        let plain = default_base(&Pc, &roots("/nowhere/Documents", "/nowhere/me")).expect("a folder");
        assert_eq!(plain, Path::new("/nowhere/Documents").join(folder_name()));
        let cloud = default_base(&Pc, &roots("/nowhere/OneDrive/Documents", "/nowhere/me")).expect("a folder");
        assert_eq!(cloud, Path::new("/nowhere/me").join(folder_name()));
        assert_eq!(default_base(&Pc, &Roots::default()), None);
        let alone = Roots { documents: Some("/nowhere/OneDrive/Documents".into()), home: None };
        assert_eq!(default_base(&Pc, &alone), Some(Path::new("/nowhere/OneDrive/Documents").join(folder_name())), "no user folder: Documents it is");
    }

    /// Would fail if the inbox had a rule of its own, or none: the same four cases as the exports, and the
    /// same answer for both wherever Documents lies.
    #[test]
    fn the_default_inbox_keeps_out_of_onedrive_by_the_rule_of_the_exports() {
        let roots = |d: Option<&str>, h: Option<&str>| Roots { documents: d.map(Into::into), home: h.map(Into::into) };
        let plain = default_inbox(&Pc, &roots(Some("/nowhere/Documents"), Some("/nowhere/me")));
        assert_eq!(plain, Some(Path::new("/nowhere/Documents").join(inbox_name())));
        let cloud = default_inbox(&Pc, &roots(Some("/nowhere/OneDrive/Documents"), Some("/nowhere/me")));
        assert_eq!(cloud, Some(Path::new("/nowhere/me").join(inbox_name())), "his user folder, not OneDrive");
        let alone = default_inbox(&Pc, &roots(Some("/nowhere/OneDrive/Documents"), None));
        assert_eq!(alone, Some(Path::new("/nowhere/OneDrive/Documents").join(inbox_name())), "no user folder: Documents it is");
        assert_eq!(default_inbox(&Pc, &roots(None, Some("/nowhere/me"))), Some(Path::new("/nowhere/me").join(inbox_name())));
        assert_eq!(default_inbox(&Pc, &Roots::default()), None);
        // One rule: the folders of the two differ in their name only.
        for (d, h) in [("/nowhere/Documents", "/nowhere/me"), ("/nowhere/OneDrive/Documents", "/nowhere/me"), ("/nowhere/OneDrive/x", "")] {
            let r = roots(Some(d), (!h.is_empty()).then_some(h));
            let parent = |p: Option<PathBuf>| p.and_then(|p| p.parent().map(Path::to_path_buf));
            assert_eq!(parent(default_inbox(&Pc, &r)), parent(default_base(&Pc, &r)), "{d}");
        }
        assert_ne!(inbox_name(), folder_name());
    }

    #[test]
    fn free_names_move_to_the_next_free_one() {
        let dir = tempfile::tempdir().expect("a folder");
        let first = free_names(&Pc, dir.path(), None, 2025, day(), &[]);
        assert_eq!(first.workbook, names(None, 2025, day(), 1).workbook);
        fs::write(dir.path().join(&first.packet), b"x").expect("writes");
        assert_eq!(free_names(&Pc, dir.path(), None, 2025, day(), &[]).workbook, names(None, 2025, day(), 2).workbook, "one of the two is enough");
        let stored = vec![names(None, 2025, day(), 2).workbook.to_uppercase()];
        assert_eq!(free_names(&Pc, dir.path(), None, 2025, day(), &stored).workbook, names(None, 2025, day(), 3).workbook, "a stored name counts");
    }

    #[test]
    fn the_hash_is_of_the_whole_file() {
        let dir = tempfile::tempdir().expect("a folder");
        fs::create_dir(dir.path().join("sub")).expect("makes");
        fs::write(dir.path().join("a"), [1u8; 10]).expect("writes");
        fs::write(dir.path().join("sub/b"), [2u8; 5]).expect("writes");
        let mut file = File::open(dir.path().join("a")).expect("opens");
        assert_eq!(hash_of(&mut file).expect("hashes"), <[u8; 32]>::from(Sha256::digest([1u8; 10])));
        assert_eq!(Pc.list(dir.path()).expect("lists"), vec!["a".to_owned()], "files, not folders");
    }

    // ---- the end of a zip, written out here by hand ----

    fn zip(entries: &[(&str, &[u8])], big: bool) -> Vec<u8> {
        let (mut out, mut central) = (Vec::new(), Vec::new());
        for (name, data) in entries {
            let (offset, len) = (out.len() as u64, data.len() as u32);
            out.extend(b"PK\x03\x04");
            out.extend([20, 0, 0, 0, 0, 0]);
            out.extend([0u8; 8]);
            out.extend(len.to_le_bytes());
            out.extend(len.to_le_bytes());
            out.extend((name.len() as u16).to_le_bytes());
            out.extend(0u16.to_le_bytes());
            out.extend(name.as_bytes());
            out.extend(*data);
            central.extend(b"PK\x01\x02");
            central.extend([20, 0, 20, 0, 0, 0, 0, 0]);
            central.extend([0u8; 8]);
            let extra: Vec<u8> = if big {
                [1u16.to_le_bytes().to_vec(), 24u16.to_le_bytes().to_vec(), u64::from(len).to_le_bytes().to_vec(), u64::from(len).to_le_bytes().to_vec(), offset.to_le_bytes().to_vec()].concat()
            } else {
                vec![]
            };
            let (sizes, at) = if big { (0xFFFF_FFFFu32, 0xFFFF_FFFFu32) } else { (len, offset as u32) };
            central.extend(sizes.to_le_bytes());
            central.extend(sizes.to_le_bytes());
            central.extend((name.len() as u16).to_le_bytes());
            central.extend((extra.len() as u16).to_le_bytes());
            central.extend([0u8; 2 + 2 + 2 + 4]);
            central.extend(at.to_le_bytes());
            central.extend(name.as_bytes());
            central.extend(&extra);
        }
        let at = out.len() as u64;
        out.extend(&central);
        let n = entries.len() as u64;
        if big {
            let record = out.len() as u64;
            out.extend(b"PK\x06\x06");
            out.extend(44u64.to_le_bytes());
            out.extend([45, 0, 45, 0]);
            out.extend([0u8; 8]);
            for v in [n, n, central.len() as u64, at] {
                out.extend(v.to_le_bytes());
            }
            out.extend(b"PK\x06\x07");
            out.extend(0u32.to_le_bytes());
            out.extend(record.to_le_bytes());
            out.extend(1u32.to_le_bytes());
            out.extend(b"PK\x05\x06");
            out.extend([0u8; 4]);
            out.extend([0xFF; 2 + 2 + 4 + 4]);
            out.extend([0u8; 2]);
        } else {
            out.extend(b"PK\x05\x06");
            out.extend([0u8; 4]);
            out.extend((n as u16).to_le_bytes());
            out.extend((n as u16).to_le_bytes());
            out.extend((central.len() as u32).to_le_bytes());
            out.extend((at as u32).to_le_bytes());
            out.extend([0u8; 2]);
        }
        out
    }

    fn file_of(bytes: &[u8]) -> (tempfile::TempDir, File) {
        let dir = tempfile::tempdir().expect("a folder");
        fs::write(dir.path().join("z"), bytes).expect("writes");
        let file = File::open(dir.path().join("z")).expect("opens");
        (dir, file)
    }

    /// Would fail if the first and last entries of a zip, plain or with the large forms, were misread.
    #[test]
    fn the_first_and_the_last_entry_are_read_from_a_zip_of_either_form() {
        for big in [false, true] {
            let bytes = zip(&[("harvest-export.txt", b"the mark"), ("Index of papers.txt", b"the index")], big);
            let (_dir, mut file) = file_of(&bytes);
            assert_eq!(first_entry(&mut file, 100), Some("the mark".to_owned()), "big: {big}");
            assert_eq!(last_entry(&mut file, 100), Some((2, "the index".to_owned())), "big: {big}");
            assert_eq!(last_entry(&mut file, 3), None, "over the limit");
            assert_eq!(first_entry(&mut file, 3), None, "over the limit");
        }
    }

    /// Would fail if a damaged zip were read as an index.
    #[test]
    fn a_damaged_zip_gives_no_index() {
        let good = zip(&[("harvest-export.txt", b"the mark"), ("Index of papers.txt", b"the index")], false);
        let cd = good.windows(4).position(|w| w == b"PK\x01\x02").expect("a central directory");
        let local_last = good.windows(4).rposition(|w| w == b"PK\x03\x04").expect("a local header");
        let spoilt = |at: usize, value: u8| {
            let mut bytes = good.clone();
            bytes[at] = value;
            let (dir, mut file) = file_of(&bytes);
            let _keep = dir;
            (first_entry(&mut file, 100), last_entry(&mut file, 100))
        };
        assert_eq!(spoilt(cd, b'X').1, None, "a central record that is none");
        assert_eq!(spoilt(local_last, b'X').1, None, "a local header that is none");
        let second_cd = cd + good[cd..].windows(4).skip(1).position(|w| w == b"PK\x01\x02").expect("a second record") + 1;
        assert_eq!(spoilt(second_cd + 20, 7).1, None, "packed, not stored");
        assert_eq!(spoilt(8, 8).0, None, "the first entry is packed");
        assert_eq!(spoilt(0, b'X').0, None, "no first entry");
        let end = good.len() - 22;
        assert_eq!(spoilt(end, b'X').1, None, "no end record");
        // The large form announced and not there.
        let mut bytes = good.clone();
        bytes[end + 10] = 0xFF;
        bytes[end + 11] = 0xFF;
        let (_dir, mut file) = file_of(&bytes);
        assert_eq!(last_entry(&mut file, 100), None, "no record of the large form");
        // A record of the large form that is none.
        let big = zip(&[("a", b"x"), ("b", b"y")], true);
        let at = big.windows(4).position(|w| w == b"PK\x06\x06").expect("a record");
        let mut bytes = big.clone();
        bytes[at] = b'X';
        let (_dir, mut file) = file_of(&bytes);
        assert_eq!(last_entry(&mut file, 100), None);
        let mut bytes = big;
        let locator = bytes.windows(4).position(|w| w == b"PK\x06\x07").expect("a locator");
        bytes[locator] = b'X';
        let (_dir, mut file) = file_of(&bytes);
        assert_eq!(last_entry(&mut file, 100), None, "a locator that is none");
    }

    /// Would fail if a system's own errors were not kept to themselves.
    #[test]
    fn a_folder_that_cannot_be_read_is_nothing_to_sum() {
        assert_eq!(Pc.list(Path::new("/nowhere/at/all")).map_err(|e| e.kind()), Err(io::ErrorKind::NotFound));
    }
}
