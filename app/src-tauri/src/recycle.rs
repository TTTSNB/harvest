//! The one thing that takes a file out of a folder of his: the inbox copy of a stored file goes to
//! the Recycle Bin (`docs/specs/W1-intake.md`, section 11). There is one way. The file is moved
//! into a hidden folder of the inbox, whose paths no other program knows; it is proved there,
//! through the open file, to be the stored one; and from there it goes to the bin or back.
//! Whatever cannot be decided leaves the file where it is. No path or name goes into a log or an
//! error.
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

/// The Recycle Bin. An error: it would not take the file.
pub trait Bin: Send + Sync {
    fn bin(&self, path: &Path) -> io::Result<()>;
}

/// The Recycle Bin of this computer. On Windows `trash` leaves a file alone that cannot be
/// recycled, and never deletes it.
pub struct OsBin;
impl Bin for OsBin {
    fn bin(&self, path: &Path) -> io::Result<()> {
        #[allow(unused_mut)]
        let mut bin = trash::TrashContext::new();
        #[cfg(target_os = "macos")]
        {
            use trash::macos::{DeleteMethod, TrashContextExtMacos};
            bin.set_delete_method(DeleteMethod::NsFileManager);
        }
        bin.delete(path).map_err(io::Error::other)
    }
}

/// Where a file waits on its way to the bin, and where "Restore" puts one back. No sweep enters a
/// name that begins with a dot.
pub const ASIDE: &str = ".harvest-bin";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    Binned,
    /// It is not the file that was stored, or that cannot be told now.
    Stayed,
    /// The bin, or the way to it, would not take it; it is where it was.
    Refused,
}

/// A file found in the hidden folder and moved home.
#[derive(Debug, PartialEq, Eq)]
pub struct Back {
    /// Where it had been taken from, and the name it has now: paths below the inbox.
    pub was: String,
    pub now: String,
    pub sha256: [u8; 32],
}

/// The inbox with its links resolved, and the file, if it really lies there: a plain name, nothing
/// hidden, and no part of the way a link or a junction.
fn inside(inbox: &Path, relative: &str) -> Option<(PathBuf, PathBuf)> {
    if relative.split('/').any(|p| p.is_empty() || p.starts_with('.')) {
        return None;
    }
    let root = fs::canonicalize(inbox).ok()?;
    let mut path = root.clone();
    path.extend(relative.split('/'));
    let real = fs::canonicalize(&path).ok()?;
    let file = fs::symlink_metadata(&path).ok()?.is_file();
    (real == path && file).then_some((root, path))
}

/// Opened so that nobody can begin to write to it until it is closed.
fn hold(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Shares reading and deleting.
        options.share_mode(1 | 4);
    }
    options.open(path)
}

/// The hash of the open file, if it stood still while it was read. `read`: what is done between
/// the last byte and the second look; tests save over the file there.
fn hashed(path: &Path, read: &dyn Fn(&Path)) -> Option<[u8; 32]> {
    let mut file = hold(path).ok()?;
    let stamp = |file: &fs::File| file.metadata().and_then(|m| Ok((m.len(), m.modified()?))).ok();
    let before = stamp(&file);
    let mut hash = Sha256::new();
    let mut piece = vec![0; 1 << 16];
    loop {
        match file.read(&mut piece) {
            Ok(0) => break,
            Ok(n) => hash.update(&piece[..n]),
            Err(_) => return None,
        }
    }
    read(path);
    (stamp(&file) == before).then(|| hash.finalize().into())
}

fn gone(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
}

/// Makes the folders below `root` down to `parent`, each a real one and not a link to elsewhere.
fn real_folders(root: &Path, parent: &Path) -> bool {
    let Ok(below) = parent.strip_prefix(root) else { return false };
    let mut at = root.to_path_buf();
    below.components().all(|part| {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Ok(m) => m.is_dir(),
            Err(e) => e.kind() == io::ErrorKind::NotFound && fs::create_dir(&at).is_ok(),
        }
    })
}

/// On Windows a dot means nothing to Explorer.
fn hide(folder: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // By its full path, so that no other program of that name is run; without a window. `attrib`
        // does not take the `\\?\` form of a path.
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
        let folder = folder.to_string_lossy();
        let plain = folder.strip_prefix(r"\\?\").unwrap_or(&folder);
        let _ = std::process::Command::new(system.join("System32").join("attrib.exe")).arg("+h").arg(plain).creation_flags(0x0800_0000).status();
    }
    #[cfg(not(windows))]
    let _ = folder;
}

type Link = fn(&Path, &Path) -> io::Result<()>;

/// Moves `from` to `to` without ever replacing a file; a taken name gets a number. Gives the name
/// the file now has. `link`: a second name for a file, which fails if the name is taken.
fn put_back_with(from: &Path, to: &Path, link: Link) -> Option<PathBuf> {
    let stem = to.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ending = to.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let names = std::iter::once(to.to_path_buf()).chain((2..100).map(|n| to.with_file_name(format!("{stem} ({n}){ending}"))));
    for name in names {
        match link(from, &name) {
            Ok(()) => return fs::remove_file(from).is_ok().then_some(name),
            // A stop between the two steps left one file under two names.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if same_file::is_same_file(from, &name).unwrap_or(false) {
                    return fs::remove_file(from).is_ok().then_some(name);
                }
            }
            // Where there are no second names, look first.
            Err(_) if gone(&name) => return fs::rename(from, &name).is_ok().then_some(name),
            Err(_) => {}
        }
    }
    None
}
fn put_back(from: &Path, to: &Path) -> Option<PathBuf> {
    put_back_with(from, to, |from, to| fs::hard_link(from, to))
}

/// Removes the folders under `dir` that hold nothing, and `dir` itself. A link is not followed.
fn tidy(dir: &Path) {
    if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        tidy(&entry.path());
    }
    // One that holds something stays.
    let _ = fs::remove_dir(dir);
}

/// Sends the inbox file at `relative` to the bin, if it is the stored one.
pub fn to_bin(inbox: &Path, relative: &str, sha256: &[u8; 32], bin: &dyn Bin, read: &dyn Fn(&Path)) -> Moved {
    let Some((root, path)) = inside(inbox, relative) else { return Moved::Stayed };
    let folder = root.join(ASIDE);
    let mut waiting = folder.clone();
    waiting.extend(relative.split('/'));
    let Some(parent) = waiting.parent() else { return Moved::Stayed };
    if !real_folders(&root, parent) {
        tidy(&folder);
        return Moved::Refused;
    }
    hide(&folder);
    // What waits there already is not replaced. One held by another program is not moved.
    if !gone(&waiting) || fs::rename(&path, &waiting).is_err() {
        tidy(&folder);
        return Moved::Stayed;
    }
    let outcome = if hashed(&waiting, read) != Some(*sha256) {
        Moved::Stayed
    } else if bin.bin(&waiting).is_ok() && gone(&waiting) {
        Moved::Binned
    } else {
        Moved::Refused
    };
    if outcome != Moved::Binned && !gone(&waiting) {
        put_back(&waiting, &path);
    }
    tidy(&folder);
    outcome
}

fn bring_back(folder: &Path, at: &Path, home: &Path, out: &mut Vec<Back>) {
    let Ok(entries) = fs::read_dir(at) else { return };
    for entry in entries.flatten() {
        let (from, Ok(kind)) = (entry.path(), entry.file_type()) else { continue };
        if kind.is_dir() {
            bring_back(folder, &from, home, out);
            continue;
        }
        let Ok(below) = from.strip_prefix(folder) else { continue };
        let to = home.join(below);
        let Some(sha256) = kind.is_file().then(|| hashed(&from, &|_| {})).flatten() else { continue };
        if !to.parent().is_some_and(|p| real_folders(home, p)) {
            continue;
        }
        let relative = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        if let Some(name) = put_back(&from, &to) {
            if let Ok(now) = name.strip_prefix(home) {
                out.push(Back { was: relative(below), now: relative(now), sha256 });
            }
        }
    }
}

/// Moves home what is in the hidden folder: what a stop left there, or what "Restore" put there.
pub fn recover(inbox: &Path) -> Vec<Back> {
    let mut out = Vec::new();
    let Ok(root) = fs::canonicalize(inbox) else { return out };
    let folder = root.join(ASIDE);
    if fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) {
        bring_back(&folder, &folder, &root, &mut out);
        tidy(&folder);
    }
    out
}

#[cfg(test)]
mod tests {
    //! R1, the part that touches files.
    use super::*;
    use std::sync::Mutex;

    /// A bin that is a folder. `full`: it takes nothing; `lies`: says it has the file and leaves it.
    #[derive(Default)]
    struct Test {
        into: PathBuf,
        full: bool,
        lies: bool,
        /// Saved at the old place while the bin is at work.
        meanwhile: Option<PathBuf>,
        asked: Mutex<Vec<PathBuf>>,
    }
    impl Bin for Test {
        fn bin(&self, path: &Path) -> io::Result<()> {
            self.asked.lock().expect("free").push(path.to_path_buf());
            if let Some(at) = &self.meanwhile {
                fs::write(at, b"newer")?;
            }
            if self.lies {
                return Ok(());
            }
            if self.full {
                return Err(io::ErrorKind::Other.into());
            }
            fs::rename(path, self.into.join(path.file_name().expect("a name")))
        }
    }

    const BYTES: &[u8] = b"an invented statement";
    fn sha() -> [u8; 32] { Sha256::digest(BYTES).into() }

    struct Home {
        dir: tempfile::TempDir,
    }
    impl Home {
        fn new() -> Home {
            let dir = tempfile::tempdir().expect("a folder");
            for p in ["inbox/2025", "inbox/.keep", "bin", "outside"] {
                fs::create_dir_all(dir.path().join(p)).expect("makes");
            }
            for p in ["inbox/a.pdf", "inbox/.hidden.pdf", "inbox/.keep/a.pdf", "inbox/2025/b.pdf", "outside/c.pdf"] {
                fs::write(dir.path().join(p), BYTES).expect("writes");
            }
            Home { dir }
        }
        fn at(&self, p: &str) -> PathBuf { self.dir.path().join(p) }
        fn bin(&self) -> Test { Test { into: self.at("bin"), ..Test::default() } }
        fn send(&self, relative: &str, bin: &dyn Bin) -> Moved { to_bin(&self.at("inbox"), relative, &sha(), bin, &|_| {}) }
        fn read(&self, p: &str) -> Vec<u8> { fs::read(self.at(p)).expect("there") }
    }

    #[test]
    fn the_stored_file_goes_to_the_bin_from_the_hidden_folder() {
        let b = Home::new();
        let bin = b.bin();
        assert_eq!(b.send("a.pdf", &bin), Moved::Binned);
        assert_eq!(b.send("2025/b.pdf", &bin), Moved::Binned);
        assert!(gone(&b.at("inbox/a.pdf")) && gone(&b.at("inbox/.harvest-bin")));
        assert_eq!(b.read("bin/a.pdf"), BYTES);
        let asked = bin.asked.lock().expect("free");
        assert!(asked.iter().all(|p| p.components().any(|c| c.as_os_str() == ASIDE)), "{asked:?}");
    }

    #[test]
    fn r1_a_changed_missing_hidden_or_outside_file_is_never_moved() {
        let b = Home::new();
        let bin = b.bin();
        fs::write(b.at("inbox/a.pdf"), b"other bytes").expect("writes");
        for relative in ["a.pdf", "not there.pdf", "2025", "../outside/c.pdf", "2025/../../outside/c.pdf", "", ".hidden.pdf", ".keep/a.pdf", "/etc/hosts"] {
            assert_eq!(b.send(relative, &bin), Moved::Stayed, "{relative}");
        }
        assert!(bin.asked.lock().expect("free").is_empty());
        assert_eq!(b.read("inbox/a.pdf"), b"other bytes", "it is back");
        assert_eq!(to_bin(&b.at("no inbox"), "a.pdf", &sha(), &bin, &|_| {}), Moved::Stayed);
        // A folder is not moved aside at all, whatever stands in the way of that.
        fs::write(b.at("inbox/.harvest-bin"), b"in the way").expect("writes");
        assert_eq!(b.send("2025", &bin), Moved::Stayed);
    }

    #[cfg(unix)]
    #[test]
    fn r1_nothing_is_reached_through_a_link() {
        let b = Home::new();
        let bin = b.bin();
        std::os::unix::fs::symlink(b.at("outside"), b.at("inbox/folder")).expect("links");
        std::os::unix::fs::symlink(b.at("outside/c.pdf"), b.at("inbox/file.pdf")).expect("links");
        std::os::unix::fs::symlink(b.at("inbox/2025"), b.at("inbox/again")).expect("links");
        for relative in ["folder/c.pdf", "file.pdf", "again/b.pdf"] {
            assert_eq!(b.send(relative, &bin), Moved::Stayed, "{relative}");
        }
        assert!(b.at("outside/c.pdf").exists());
    }

    #[cfg(unix)]
    #[test]
    fn r1_a_hidden_folder_that_is_a_link_is_refused_and_left_alone() {
        for link in [".harvest-bin", ".harvest-bin/2025"] {
            let b = Home::new();
            fs::create_dir_all(b.at("outside/empty")).expect("makes");
            if link.contains('/') {
                fs::create_dir(b.at("inbox/.harvest-bin")).expect("makes");
            }
            std::os::unix::fs::symlink(b.at("outside"), b.at(&format!("inbox/{link}"))).expect("links");
            assert_eq!(b.send("2025/b.pdf", &b.bin()), Moved::Refused, "{link}");
            assert_eq!(b.read("inbox/2025/b.pdf"), BYTES);
            assert!(b.at("outside/empty").is_dir() && gone(&b.at("outside/2025")), "nothing made or removed there");
            // Nor is anything brought from there.
            if !link.contains('/') {
                assert_eq!(recover(&b.at("inbox")), []);
                assert!(b.at("outside/c.pdf").exists());
            }
        }
    }

    #[test]
    fn r1_a_save_over_it_before_it_is_proved_leaves_it_in_the_inbox() {
        let b = Home::new();
        let bin = b.bin();
        // On Windows the write itself fails, as the file is held.
        let outcome = to_bin(&b.at("inbox"), "a.pdf", &sha(), &bin, &|waiting| {
            let _ = fs::write(waiting, b"saved over, and longer than before");
        });
        assert_eq!(outcome, if cfg!(windows) { Moved::Binned } else { Moved::Stayed });
        assert_eq!(b.at("inbox/a.pdf").exists(), !cfg!(windows));
    }

    #[test]
    fn r1_a_file_put_in_its_place_meanwhile_is_not_the_one_that_goes() {
        let b = Home::new();
        let bin = Test { meanwhile: Some(b.at("inbox/a.pdf")), ..b.bin() };
        assert_eq!(b.send("a.pdf", &bin), Moved::Binned);
        assert_eq!(b.read("bin/a.pdf"), BYTES);
        assert_eq!(b.read("inbox/a.pdf"), b"newer");
    }

    #[test]
    fn a_refused_file_stays_where_it_was() {
        let b = Home::new();
        for bin in [Test { full: true, ..b.bin() }, Test { lies: true, ..b.bin() }] {
            assert_eq!(b.send("2025/b.pdf", &bin), Moved::Refused);
            assert_eq!(b.read("inbox/2025/b.pdf"), BYTES);
            assert!(gone(&b.at("inbox/.harvest-bin")));
        }
        fs::write(b.at("inbox/.harvest-bin"), b"in the way").expect("writes");
        assert_eq!(b.send("a.pdf", &b.bin()), Moved::Refused);
        assert_eq!(b.read("inbox/a.pdf"), BYTES);
    }

    #[test]
    fn r1_what_waits_in_the_hidden_folder_is_never_replaced() {
        let b = Home::new();
        fs::create_dir(b.at("inbox/.harvest-bin")).expect("makes");
        fs::write(b.at("inbox/.harvest-bin/a.pdf"), b"left behind").expect("writes");
        assert_eq!(b.send("a.pdf", &b.bin()), Moved::Stayed);
        assert_eq!((b.read("inbox/a.pdf"), b.read("inbox/.harvest-bin/a.pdf")), (BYTES.to_vec(), b"left behind".to_vec()));
    }

    #[test]
    fn r1_what_is_in_the_hidden_folder_comes_home_and_replaces_nothing() {
        let b = Home::new();
        fs::create_dir_all(b.at("inbox/.harvest-bin/2025")).expect("makes");
        fs::write(b.at("inbox/.harvest-bin/2025/b.pdf"), b"left behind").expect("writes");
        fs::write(b.at("inbox/.harvest-bin/d.pdf"), BYTES).expect("writes");
        let mut back = recover(&b.at("inbox"));
        back.sort_by(|a, b| a.was.cmp(&b.was));
        let named = |back: &[Back]| back.iter().map(|b| (b.was.clone(), b.now.clone())).collect::<Vec<_>>();
        assert_eq!(named(&back), [("2025/b.pdf".into(), "2025/b (2).pdf".into()), ("d.pdf".into(), "d.pdf".into())]);
        assert_eq!(back[1].sha256, sha());
        assert_eq!(b.read("inbox/2025/b.pdf"), BYTES, "the name was taken");
        assert_eq!(b.read("inbox/2025/b (2).pdf"), b"left behind");
        assert!(gone(&b.at("inbox/.harvest-bin")));
        // Nothing to do, and no inbox.
        assert_eq!(recover(&b.at("inbox")), []);
        assert_eq!(recover(&b.at("no inbox")), []);
    }

    #[test]
    fn r1_one_file_under_two_names_becomes_one_again() {
        let b = Home::new();
        fs::create_dir(b.at("inbox/.harvest-bin")).expect("makes");
        fs::hard_link(b.at("inbox/a.pdf"), b.at("inbox/.harvest-bin/a.pdf")).expect("links");
        recover(&b.at("inbox"));
        assert_eq!(b.read("inbox/a.pdf"), BYTES);
        assert!(gone(&b.at("inbox/a (2).pdf")) && gone(&b.at("inbox/.harvest-bin")));
    }

    #[test]
    fn r1_without_second_names_nothing_is_replaced_either() {
        let b = Home::new();
        fs::write(b.at("outside/d.pdf"), b"another").expect("writes");
        let none: Link = |_, _| Err(io::ErrorKind::Unsupported.into());
        let now = put_back_with(&b.at("outside/d.pdf"), &b.at("inbox/a.pdf"), none);
        assert_eq!(now, Some(b.at("inbox/a (2).pdf")));
        assert_eq!((b.read("inbox/a.pdf"), b.read("inbox/a (2).pdf")), (BYTES.to_vec(), b"another".to_vec()));
    }

    /// W1: what only Windows can show, in its real Recycle Bin.
    #[cfg(windows)]
    #[test]
    fn w1_the_real_bin_and_a_file_others_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let b = Home::new();
        let (inbox, path) = (b.at("inbox"), b.at("inbox/a.pdf"));
        let ours = b.dir.path().file_name().expect("a name").to_string_lossy().to_lowercase();
        let listed = || {
            trash::os_limited::list().expect("lists").into_iter()
                .filter(|i| i.original_parent.to_string_lossy().to_lowercase().contains(&ours))
                .collect::<Vec<_>>()
        };
        // Held open by another program that shares reading only: it cannot be moved.
        let other = fs::File::options().read(true).share_mode(1).open(&path).expect("opens");
        assert_eq!(b.send("a.pdf", &OsBin), Moved::Stayed);
        drop(other);
        assert_eq!(b.read("inbox/a.pdf"), BYTES);
        // Another file renamed to its name in between stays; the stored one goes.
        let outcome = to_bin(&inbox, "a.pdf", &sha(), &OsBin, &|_| {
            use std::os::windows::fs::MetadataExt;
            let folder = fs::metadata(b.at("inbox/.harvest-bin")).expect("is");
            assert!(folder.file_attributes() & 2 != 0, "hidden from Explorer");
            fs::write(b.at("inbox/new.tmp"), b"newer").expect("writes");
            fs::rename(b.at("inbox/new.tmp"), &path).expect("renames");
        });
        assert_eq!(outcome, Moved::Binned);
        assert_eq!(b.read("inbox/a.pdf"), b"newer");
        let hidden = b.at("inbox/.harvest-bin");
        assert!(gone(&hidden));
        // Restore puts it back where it was taken from, and from there it comes home.
        let item = listed();
        assert_eq!(item.len(), 1, "{item:?}");
        assert!(item[0].original_parent.ends_with(ASIDE), "{item:?}");
        // Explorer makes the folder again itself; this call does not.
        fs::create_dir(&hidden).expect("makes");
        trash::os_limited::restore_all(item).expect("restores");
        let back = recover(&inbox);
        assert_eq!(back.iter().map(|b| b.now.as_str()).collect::<Vec<_>>(), ["a (2).pdf"]);
        assert_eq!(b.read("inbox/a (2).pdf"), BYTES);
        // A path past 260 characters goes to the bin or stays where it was, whole.
        let long = format!("{0}/{0}/{0}", "a long folder name of an invented kind ".repeat(3).trim());
        fs::create_dir_all(inbox.join(&long)).expect("makes");
        let file = format!("{long}/a.pdf");
        fs::write(inbox.join(&file), BYTES).expect("writes");
        match b.send(&file, &OsBin) {
            Moved::Binned => assert!(gone(&inbox.join(&file))),
            _ => assert_eq!(fs::read(inbox.join(&file)).expect("still there"), BYTES),
        }
        trash::os_limited::purge_all(listed()).expect("clears");
    }
}
