//! A folder of his, as far as intake can touch it: list it, and open a file to read. There is no
//! function here that writes, renames or removes, so the watched folder has none.
use harvest_core::sweep::{Item, Sort, Stamp};
use std::{fs, io, path::{Path, PathBuf}, time::UNIX_EPOCH};

/// The name as text, and whether it is that name: one that is not cannot be asked for again.
pub fn named(name: std::ffi::OsString) -> (String, bool) {
    match name.into_string() {
        Ok(name) => (name, true),
        Err(name) => (name.to_string_lossy().into_owned(), false),
    }
}

/// An open file: its bytes, and what the system says of it now.
pub trait Open: io::Read {
    fn stamp(&self) -> io::Result<Stamp>;
}
impl Open for fs::File {
    fn stamp(&self) -> io::Result<Stamp> { self.metadata().map(|m| stamp(&m)) }
}

/// What intake asks of a folder. Paths are below the folder, parts joined by `/`.
pub trait Look: Send + Sync {
    fn list(&self, at: &str) -> io::Result<Vec<Item>>;
    fn open(&self, path: &str) -> io::Result<Box<dyn Open>>;
    /// Whether another program is writing the file. Only the inbox asks.
    fn writing(&self, path: &str) -> bool;
}

/// Time changed, in nanoseconds since 1970.
fn stamp(m: &fs::Metadata) -> Stamp {
    let changed = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    Stamp { size: m.len(), changed: changed.map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX)) }
}

#[cfg(windows)]
fn hidden(m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // Hidden or system.
    m.file_attributes() & 6 != 0
}
/// Elsewhere a hidden name begins with a dot.
#[cfg(not(windows))]
fn hidden(_: &fs::Metadata) -> bool { false }

/// Opening while refusing writers fails with a sharing or lock violation when one is at work.
#[cfg(windows)]
fn held(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    let done = fs::File::options().read(true).share_mode(1).open(path);
    done.is_err_and(|e| matches!(e.raw_os_error(), Some(32 | 33)))
}
/// Elsewhere nothing says so; the two sweeps must do.
#[cfg(not(windows))]
fn held(_: &Path) -> bool { false }

/// A folder on this computer. `inbox`: writers are asked about.
pub struct OnDisk {
    pub root: PathBuf,
    pub inbox: bool,
}
impl OnDisk {
    /// Only plain names, so nothing outside the folder is reached.
    fn path(&self, at: &str) -> io::Result<PathBuf> {
        let mut out = self.root.clone();
        for part in at.split('/').filter(|p| !p.is_empty()) {
            if part == "." || part == ".." || part.contains(std::path::MAIN_SEPARATOR) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            out.push(part);
        }
        Ok(out)
    }
}
impl Look for OnDisk {
    fn list(&self, at: &str) -> io::Result<Vec<Item>> {
        let mut out = Vec::new();
        for entry in fs::read_dir(self.path(at)?)? {
            let entry = entry?;
            // Neither follows a link; on Windows both come from the listing and open nothing.
            let (kind, m) = (entry.file_type()?, entry.metadata()?);
            let (name, text) = named(entry.file_name());
            let sort = match () {
                () if !kind.is_file() && !kind.is_dir() => Sort::Link,
                () if !text => Sort::Unnamed,
                () if kind.is_file() => Sort::File,
                () => Sort::Folder,
            };
            out.push(Item { name, sort, hidden: hidden(&m), stamp: stamp(&m) });
        }
        Ok(out)
    }
    fn open(&self, at: &str) -> io::Result<Box<dyn Open>> {
        let path = self.path(at)?;
        // Not a link, and not a pipe that would be waited on.
        if !fs::symlink_metadata(&path)?.is_file() { return Err(io::ErrorKind::InvalidInput.into()); }
        Ok(Box::new(fs::File::open(path)?))
    }
    fn writing(&self, at: &str) -> bool {
        self.inbox && self.path(at).is_ok_and(|p| held(&p))
    }
}
