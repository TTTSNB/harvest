//! The one thing that takes a file out of a folder of his: the inbox copy of a stored file goes to
//! the Recycle Bin (`docs/specs/W1-intake.md`, section 11). Whatever cannot be decided here leaves
//! the file where it is. No path or name goes into a log or an error.
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};

/// The Recycle Bin. An error: it would not take the file.
pub trait Bin: Send + Sync {
    fn bin(&self, path: &Path) -> io::Result<()>;
}

/// Where a file waits when the bin cannot take it while it is held open. No sweep enters a name
/// that begins with a dot.
pub const ASIDE: &str = ".harvest-bin";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    Binned,
    /// It is not the file that was stored, or that cannot be told.
    Stayed,
    /// The bin would not take it; it is where it was.
    Refused,
}

/// Only plain names: nothing hidden, nothing that leaves the folder.
fn parts(relative: &str) -> Option<Vec<&str>> {
    let plain = |p: &&str| !p.is_empty() && !p.starts_with('.') && !p.contains(std::path::MAIN_SEPARATOR);
    let parts: Vec<&str> = relative.split('/').collect();
    parts.iter().all(plain).then_some(parts)
}

/// The inbox with its links resolved, and the file, if it really lies there: no part of the way is
/// a link or a junction.
fn inside(inbox: &Path, relative: &str) -> Option<(PathBuf, PathBuf)> {
    let root = fs::canonicalize(inbox).ok()?;
    let mut path = root.clone();
    path.extend(parts(relative)?);
    let real = fs::canonicalize(&path).ok()?;
    let file = fs::symlink_metadata(&path).ok()?.is_file();
    (real == path && file).then_some((root, path))
}

/// Opened so that nobody can write to it until it is closed; renaming and removing stay possible.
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

fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let m = fs::symlink_metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Whether the open file is the stored one, and stood still while it was read. `read`: what is
/// done between the last byte and the second look; tests save over the file there.
fn is_stored(file: &mut fs::File, path: &Path, sha256: &[u8; 32], read: &dyn Fn()) -> bool {
    let Some(before) = stamp(path) else { return false };
    let mut hash = Sha256::new();
    let mut piece = vec![0; 1 << 16];
    loop {
        match file.read(&mut piece) {
            Ok(0) => break,
            Ok(n) => hash.update(&piece[..n]),
            Err(_) => return false,
        }
    }
    read();
    let hash: [u8; 32] = hash.finalize().into();
    hash == *sha256 && stamp(path) == Some(before)
}

fn gone(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
}

/// Moves `from` to `to` without ever replacing a file; a taken name gets a number.
fn put_back(from: &Path, to: &Path) -> bool {
    let stem = to.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ending = to.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let names = std::iter::once(to.to_path_buf()).chain((1..100).map(|n| to.with_file_name(format!("{stem} (kept {n}){ending}"))));
    for name in names {
        // A link fails if the name is taken; where there are none, look first.
        match fs::hard_link(from, &name) {
            Ok(()) => return fs::remove_file(from).is_ok(),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(_) if gone(&name) => return fs::rename(from, &name).is_ok(),
            Err(_) => {}
        }
    }
    false
}

/// Removes the folders under `dir` that hold nothing, and `dir` itself.
fn tidy(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            tidy(&entry.path());
        }
    }
    // One that holds something stays.
    let _ = fs::remove_dir(dir);
}

/// The second way, for a bin that cannot take a held file: into the hidden folder, proved there,
/// and from there to the bin or back.
fn aside(root: &Path, path: &Path, sha256: &[u8; 32], bin: &dyn Bin) -> Moved {
    let folder = root.join(ASIDE);
    let Ok(below) = path.strip_prefix(root) else { return Moved::Stayed };
    let waiting = folder.join(below);
    let Some(parent) = waiting.parent() else { return Moved::Stayed };
    // The folder must be a real one of this inbox, not a link to another place.
    let made = fs::create_dir_all(parent).is_ok() && fs::canonicalize(parent).is_ok_and(|real| real == parent);
    if !made || !gone(&waiting) || fs::rename(path, &waiting).is_err() {
        tidy(&folder);
        return Moved::Refused;
    }
    let stored = hold(&waiting).is_ok_and(|mut file| is_stored(&mut file, &waiting, sha256, &|| {}));
    let outcome = if !stored {
        Moved::Stayed
    } else if bin.bin(&waiting).is_ok() && gone(&waiting) {
        Moved::Binned
    } else {
        Moved::Refused
    };
    if outcome != Moved::Binned && !gone(&waiting) {
        put_back(&waiting, path);
    }
    tidy(&folder);
    outcome
}

/// Sends the inbox file at `relative` to the bin, if it is still the stored one. `barred`: folders
/// and files nothing is ever taken from. The file is held open until the bin has it.
pub fn to_bin(inbox: &Path, relative: &str, sha256: &[u8; 32], barred: &[PathBuf], bin: &dyn Bin, read: &dyn Fn()) -> Moved {
    let Some((root, path)) = inside(inbox, relative) else { return Moved::Stayed };
    if barred.iter().any(|b| path.starts_with(b)) {
        return Moved::Stayed;
    }
    let Ok(mut file) = hold(&path) else { return Moved::Stayed };
    if !is_stored(&mut file, &path, sha256, read) {
        return Moved::Stayed;
    }
    let taken = bin.bin(&path);
    if gone(&path) {
        return Moved::Binned;
    }
    drop(file);
    match taken {
        // It says it has the file, and the file is still there.
        Ok(()) => Moved::Refused,
        Err(_) => aside(&root, &path, sha256, bin),
    }
}

fn bring_back(folder: &Path, at: &Path, home: &Path) {
    let Ok(entries) = fs::read_dir(at) else { return };
    for entry in entries.flatten() {
        let (from, Ok(kind)) = (entry.path(), entry.file_type()) else { continue };
        if kind.is_dir() {
            bring_back(folder, &from, home);
        } else if kind.is_file() {
            let Ok(below) = from.strip_prefix(folder) else { continue };
            let to = home.join(below);
            if to.parent().is_some_and(|p| fs::create_dir_all(p).is_ok()) {
                put_back(&from, &to);
            }
        }
    }
}

/// What a stop left in the hidden folder comes back to where it was; the next turn sends it on.
pub fn recover(inbox: &Path) {
    let Ok(root) = fs::canonicalize(inbox) else { return };
    let folder = root.join(ASIDE);
    if !fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) {
        return;
    }
    bring_back(&folder, &folder, &root);
    tidy(&folder);
}

#[cfg(test)]
mod tests {
    //! R1, the part that touches files.
    use super::*;
    use std::sync::Mutex;

    /// A bin that is a folder. `held`: it takes a file only from the hidden folder; `full`: never;
    /// `lies`: says it has the file and leaves it.
    #[derive(Default)]
    struct Test {
        into: PathBuf,
        held: bool,
        full: bool,
        lies: bool,
        asked: Mutex<Vec<PathBuf>>,
    }
    impl Bin for Test {
        fn bin(&self, path: &Path) -> io::Result<()> {
            self.asked.lock().expect("free").push(path.to_path_buf());
            if self.lies {
                return Ok(());
            }
            if self.full || (self.held && !path.components().any(|c| c.as_os_str() == ASIDE)) {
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
            for p in ["inbox/2025", "bin", "outside"] {
                fs::create_dir_all(dir.path().join(p)).expect("makes");
            }
            for p in ["inbox/a.pdf", "inbox/2025/b.pdf", "outside/c.pdf"] {
                fs::write(dir.path().join(p), BYTES).expect("writes");
            }
            Home { dir }
        }
        fn at(&self, p: &str) -> PathBuf { self.dir.path().join(p) }
        fn bin(&self) -> Test { Test { into: self.at("bin"), ..Test::default() } }
        fn send(&self, relative: &str, bin: &Test) -> Moved { to_bin(&self.at("inbox"), relative, &sha(), &[], bin, &|| {}) }
    }

    #[test]
    fn the_stored_file_goes_to_the_bin() {
        let b = Home::new();
        let bin = b.bin();
        assert_eq!(b.send("a.pdf", &bin), Moved::Binned);
        assert_eq!(b.send("2025/b.pdf", &bin), Moved::Binned);
        assert!(gone(&b.at("inbox/a.pdf")));
        assert_eq!(fs::read(b.at("bin/a.pdf")).expect("there"), BYTES);
    }

    #[test]
    fn r1_a_changed_missing_or_outside_file_is_never_moved() {
        let b = Home::new();
        let bin = b.bin();
        fs::write(b.at("inbox/a.pdf"), b"other bytes").expect("writes");
        for relative in ["a.pdf", "not there.pdf", "2025", "../outside/c.pdf", "2025/../../outside/c.pdf", "", ".harvest-bin/x", "/etc/hosts"] {
            assert_eq!(b.send(relative, &bin), Moved::Stayed, "{relative}");
        }
        assert!(bin.asked.lock().expect("free").is_empty());
        assert_eq!(to_bin(&b.at("no inbox"), "a.pdf", &sha(), &[], &bin, &|| {}), Moved::Stayed);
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

    #[test]
    fn r1_nothing_is_taken_from_a_barred_folder_or_file() {
        let b = Home::new();
        let bin = b.bin();
        let root = fs::canonicalize(b.at("inbox")).expect("there");
        for barred in [root.join("2025"), root.join("2025/b.pdf")] {
            assert_eq!(to_bin(&b.at("inbox"), "2025/b.pdf", &sha(), &[barred], &bin, &|| {}), Moved::Stayed);
        }
        assert!(b.at("inbox/2025/b.pdf").exists());
    }

    #[test]
    fn r1_saving_over_it_while_it_is_read_leaves_it_in_the_inbox() {
        let b = Home::new();
        let bin = b.bin();
        let path = b.at("inbox/a.pdf");
        // On Windows the write itself fails, as the file is held.
        let outcome = to_bin(&b.at("inbox"), "a.pdf", &sha(), &[], &bin, &|| {
            let _ = fs::write(&path, b"saved over, and longer than before");
        });
        assert_eq!(outcome, if cfg!(windows) { Moved::Binned } else { Moved::Stayed });
        assert_eq!(path.exists(), !cfg!(windows));
    }

    #[test]
    fn a_bin_that_cannot_take_a_held_file_takes_it_from_the_hidden_folder() {
        let b = Home::new();
        let bin = Test { held: true, ..b.bin() };
        assert_eq!(b.send("2025/b.pdf", &bin), Moved::Binned);
        assert_eq!(fs::read(b.at("bin/b.pdf")).expect("there"), BYTES);
        assert!(gone(&b.at("inbox/.harvest-bin")), "nothing is left aside");
    }

    #[test]
    fn a_refused_file_stays_where_it_was() {
        let b = Home::new();
        for bin in [Test { full: true, ..b.bin() }, Test { lies: true, ..b.bin() }] {
            assert_eq!(b.send("2025/b.pdf", &bin), Moved::Refused);
            assert_eq!(fs::read(b.at("inbox/2025/b.pdf")).expect("there"), BYTES);
            assert!(gone(&b.at("inbox/.harvest-bin")));
        }
    }

    #[test]
    fn a_hidden_folder_that_cannot_be_used_leaves_the_file() {
        let b = Home::new();
        fs::write(b.at("inbox/.harvest-bin"), b"in the way").expect("writes");
        assert_eq!(b.send("a.pdf", &Test { held: true, ..b.bin() }), Moved::Refused);
        assert!(b.at("inbox/a.pdf").exists());
    }

    #[test]
    fn r1_what_a_stop_left_aside_comes_back_and_replaces_nothing() {
        let b = Home::new();
        fs::create_dir_all(b.at("inbox/.harvest-bin/2025")).expect("makes");
        fs::write(b.at("inbox/.harvest-bin/2025/b.pdf"), b"left behind").expect("writes");
        fs::write(b.at("inbox/.harvest-bin/d.pdf"), BYTES).expect("writes");
        recover(&b.at("inbox"));
        assert_eq!(fs::read(b.at("inbox/2025/b.pdf")).expect("there"), BYTES, "the name was taken");
        assert_eq!(fs::read(b.at("inbox/2025/b (kept 1).pdf")).expect("there"), b"left behind");
        assert_eq!(fs::read(b.at("inbox/d.pdf")).expect("there"), BYTES);
        assert!(gone(&b.at("inbox/.harvest-bin")));
        // Nothing to do, and no inbox.
        recover(&b.at("inbox"));
        recover(&b.at("no inbox"));
    }
}
