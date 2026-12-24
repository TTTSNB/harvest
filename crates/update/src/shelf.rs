//! What is kept on his disk: the folder `HARVEST Updates`. He sees at most two programs in it,
//! `HARVEST <version>.exe` and `Go back to HARVEST <version>.exe`; all else is in `internal`.
use crate::fetch::{release_installer, FetchError, Source, REPOSITORY};
use crate::signed::{plain_version, Release};
use crate::state::{Kept, State, STATE_LIMIT};
use semver::Version;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const BACK: &str = "Go back to ";

pub struct Shelf {
    folder: PathBuf,
    /// Where releases are fetched from.
    base: String,
    /// Stops the n-th rename or delete and all after it, as a crash would.
    #[cfg(test)]
    fail_after: std::cell::Cell<usize>,
}

/// A kept installer that was just hashed. While this lives, nobody can change it (Windows).
pub struct Held {
    _file: File,
    path: PathBuf,
}

impl Held {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// A program in the folder he sees.
struct Program {
    version: Version,
    back: bool,
}

impl Shelf {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Shelf {
            folder: folder.into(),
            base: REPOSITORY.to_owned(),
            #[cfg(test)]
            fail_after: std::cell::Cell::new(usize::MAX),
        }
    }

    /// For tests and the test build: releases are fetched from `base`.
    #[cfg(feature = "loopback")]
    pub fn at(folder: impl Into<PathBuf>, base: &str) -> Self {
        Shelf {
            base: base.to_owned(),
            ..Shelf::new(folder)
        }
    }

    fn internal(&self) -> PathBuf {
        self.folder.join("internal")
    }

    fn top(&self, version: &Version, back: bool) -> PathBuf {
        let start = if back { BACK } else { "" };
        self.folder.join(format!("{start}HARVEST {version}.exe"))
    }

    fn below(&self, version: &Version) -> PathBuf {
        self.internal().join(format!("HARVEST {version}.setup"))
    }

    /// Every place a kept installer of `version` can be.
    fn places(&self, version: &Version) -> [PathBuf; 3] {
        [
            self.top(version, false),
            self.top(version, true),
            self.below(version),
        ]
    }

    /// A missing or damaged file is a blank state, never an error.
    pub fn load(&self) -> State {
        let mut bytes = Vec::new();
        let read = File::open(self.internal().join("state.json"))
            .and_then(|f| f.take(STATE_LIMIT + 1).read_to_end(&mut bytes));
        if read.is_err() || bytes.len() as u64 > STATE_LIMIT {
            return State::default();
        }
        State::from_bytes(&bytes)
    }

    /// Replaced by write, flush, rename.
    pub fn save(&self, state: &State) -> io::Result<()> {
        fs::create_dir_all(self.internal())?;
        let new = self.internal().join("state.json.new");
        let mut file = File::create(&new)?;
        file.write_all(&state.to_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(new, self.internal().join("state.json"))
    }

    /// The installer of `release`, kept: the one already here, or fetched into a `.part` file that
    /// gets its name only when length and hash both fit.
    pub fn fetch(
        &self,
        release: &Release,
        from: &dyn Source,
        go_on: &dyn Fn(u64) -> bool,
    ) -> Result<Kept, FetchError> {
        let kept = Kept {
            version: release.version.clone(),
            size: release.size,
            sha256: release.sha256,
        };
        if self.hold(&kept).is_some() {
            return Ok(kept);
        }
        let disk = |e: io::Error| FetchError::Disk(e.kind());
        fs::create_dir_all(self.internal()).map_err(disk)?;
        let part = self
            .internal()
            .join(format!("HARVEST {}.part", kept.version));
        let url = release_installer(&self.base, &kept.version);
        let done = download(&part, &url, &kept, from, go_on)
            .and_then(|()| fs::rename(&part, self.below(&kept.version)).map_err(disk));
        if done.is_err() {
            // Fetched from the start next time.
            let _ = fs::remove_file(&part);
        }
        done.map(|()| kept)
    }

    /// Hashed now, and kept open so that nobody can change it.
    pub fn hold(&self, kept: &Kept) -> Option<Held> {
        self.places(&kept.version)
            .into_iter()
            .find_map(|path| hold_file(path, kept))
    }

    /// The installer to go back to if an update starts now, for `hand_over`. `None`: none is
    /// kept, and the running version's own has to be fetched first.
    pub fn way_back(&self, running: &Version, state: &State) -> Option<Kept> {
        if let Some(pending) = &state.pending {
            return Some(pending.back.clone());
        }
        // The version that runs was not seen to work, and an older one still lies here: that one
        // stays the way back. Its record is gone, so it is taken as it is on the disk.
        if state.proved.as_ref() != Some(running) {
            let older = self.programs().ok().and_then(|programs| {
                programs
                    .into_iter()
                    .filter(|p| p.back && p.version < *running)
                    .map(|p| p.version)
                    .max()
            });
            if let Some(version) = older {
                let data = fs::read(self.top(&version, true)).ok()?;
                return Some(Kept {
                    version,
                    size: data.len() as u64,
                    sha256: Sha256::digest(&data).into(),
                });
            }
        }
        state.own.clone().filter(|k| k.version == *running)
    }

    /// At the hand-over: the running version's installer gets its "Go back" name and the new one
    /// moves up beside it. Nothing moves unless both are there and right.
    pub fn move_up(&self, new: &Kept, back: &Kept) -> io::Result<()> {
        if new.version == back.version {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let right = |kept: &Kept| {
            self.hold(kept)
                .map(|held| held.path().to_owned())
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        };
        right(new)?;
        right(back)?;
        // Others step down first, so that there are never more than two.
        for p in self.programs()? {
            let stays = if p.back {
                p.version == back.version
            } else {
                p.version == new.version || p.version == back.version
            };
            if !stays {
                self.step_down(&p)?;
            }
        }
        self.rename(&right(back)?, &self.top(&back.version, true))?;
        self.step_down_if_there(&back.version)?;
        self.rename(&right(new)?, &self.top(&new.version, false))
    }

    /// Puts the names right for what `state` says. Called at each start and after `judge`, also
    /// after a crash between two renames. With neither a pending update nor `running` recorded as
    /// proved, nothing is touched: nothing is deleted or taken out of sight on a guess.
    pub fn tidy(&self, running: &Version, state: &State) -> io::Result<()> {
        let pending = state.pending.as_ref();
        if pending.is_none() && state.proved.as_ref() != Some(running) {
            return Ok(());
        }
        let back = pending.map(|p| &p.back);
        // The version he has, and what is known of its installer.
        let mine = pending.map_or(running, |p| &p.to);
        let own = state.own.as_ref().filter(|k| k.version == *mine);
        let here = |v: &Version| self.places(v).iter().any(|p| p.is_file());
        let mine_here = Some(mine).filter(|v| here(v));

        let programs = self.programs()?;
        // Which `HARVEST` file stays up: his own, or if that is nowhere, the newest there is.
        let up = mine_here.cloned().or_else(|| {
            programs
                .iter()
                .filter(|p| !p.back)
                .map(|p| p.version.clone())
                .max()
        });
        for p in programs.iter().filter(|p| !p.back) {
            let going_back = back.is_some_and(|b| b.version == p.version);
            if up.as_ref() != Some(&p.version) && !going_back {
                self.step_down(p)?;
            }
        }
        for p in programs.iter().filter(|p| p.back) {
            match back {
                // Only when the pending way back is really here does another one make room.
                Some(back) => {
                    if p.version != back.version && here(&back.version) {
                        self.step_down(p)?;
                    }
                }
                // It is his own installer; it gets its own name back below.
                None if p.version == *mine => {}
                // Proved: from now on the new version may write what the old one cannot open.
                None if p.version < *mine => self.remove(&p.path(self))?,
                None => self.step_down(p)?,
            }
        }
        if let Some(back) = back {
            self.bring(&back.version, Some(back), true)?;
            self.step_down_if_there(&back.version)?;
        }
        if let Some(mine) = mine_here {
            self.bring(mine, own, false)?;
        }
        if pending.is_none() {
            self.sweep(running)?;
        }
        Ok(())
    }

    /// The names when `tidy` has nothing to go by: no update is pending and `running` was never
    /// recorded as proved. What is true even so: `running` is the version he has, and none above it
    /// is installed. Its installer gets the plain name, and every other `HARVEST` file and every
    /// "Go back" file for a newer version is put out of sight. Nothing is deleted.
    pub fn true_names(&self, running: &Version, state: &State) -> io::Result<()> {
        if state.pending.is_some() || state.proved.as_ref() == Some(running) {
            return Ok(());
        }
        for p in self.programs()? {
            let wrong = if p.back {
                p.version > *running
            } else {
                p.version != *running
            };
            if wrong {
                self.step_down(&p)?;
            }
        }
        if self.places(running).iter().any(|p| p.is_file()) {
            let own = state.own.as_ref().filter(|k| k.version == *running);
            self.bring(running, own, false)?;
        }
        Ok(())
    }

    /// Gives the installer of `version` its name in the folder he sees: the copy that is known to
    /// be right if there is one, otherwise the one that has the name, otherwise any.
    fn bring(&self, version: &Version, kept: Option<&Kept>, back: bool) -> io::Result<()> {
        let name = self.top(version, back);
        let right = kept.and_then(|k| self.hold(k).map(|h| h.path().to_owned()));
        let found = right.or_else(|| {
            [name.clone()]
                .into_iter()
                .chain(self.places(version))
                .find(|p| p.is_file())
        });
        match found {
            Some(found) if found != name => self.rename(&found, &name),
            _ => Ok(()),
        }
    }

    /// Removes installers and half downloads of versions older than the proved one. A newer
    /// `.part` may be arriving at this moment.
    fn sweep(&self, proved: &Version) -> io::Result<()> {
        for name in names(&self.internal())? {
            let version = named(&name, ".setup").or_else(|| named(&name, ".part"));
            if version.is_some_and(|v| v < *proved) {
                self.remove(&self.internal().join(name))?;
            }
        }
        Ok(())
    }

    fn programs(&self) -> io::Result<Vec<Program>> {
        Ok(names(&self.folder)?
            .iter()
            .filter_map(|name| {
                let rest = name.strip_prefix(BACK);
                Some(Program {
                    version: named(rest.unwrap_or(name), ".exe")?,
                    back: rest.is_some(),
                })
            })
            .collect())
    }

    /// Out of his sight, not deleted.
    fn step_down(&self, p: &Program) -> io::Result<()> {
        fs::create_dir_all(self.internal())?;
        self.rename(&p.path(self), &self.below(&p.version))
    }

    /// A second copy of the way back under the plain name.
    fn step_down_if_there(&self, version: &Version) -> io::Result<()> {
        if !self.top(version, false).is_file() || !self.top(version, true).is_file() {
            return Ok(());
        }
        self.step_down(&Program {
            version: version.clone(),
            back: false,
        })
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if from == to {
            return Ok(());
        }
        self.crash()?;
        fs::rename(from, to)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.crash()?;
        fs::remove_file(path)
    }

    fn crash(&self) -> io::Result<()> {
        #[cfg(test)]
        {
            let left = self.fail_after.get();
            if left <= 1 {
                self.fail_after.set(0);
                return Err(io::Error::other("crash"));
            }
            self.fail_after.set(left - 1);
        }
        Ok(())
    }
}

impl Program {
    fn path(&self, shelf: &Shelf) -> PathBuf {
        shelf.top(&self.version, self.back)
    }
}

/// The version in `HARVEST <version><end>`.
fn named(name: &str, end: &str) -> Option<Version> {
    plain_version(name.strip_prefix("HARVEST ")?.strip_suffix(end)?)
}

/// The names of the files in `folder`; a folder that is not there has none.
fn names(folder: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            names.extend(entry.file_name().into_string().ok());
        }
    }
    Ok(names)
}

/// Writes to the file and hashes what was written.
struct Hashing {
    file: File,
    hash: Sha256,
    length: u64,
}

impl Write for Hashing {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = self.file.write(bytes)?;
        self.hash.update(&bytes[..n]);
        self.length += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn download(
    part: &Path,
    url: &str,
    kept: &Kept,
    from: &dyn Source,
    go_on: &dyn Fn(u64) -> bool,
) -> Result<(), FetchError> {
    let disk = |e: io::Error| FetchError::Disk(e.kind());
    let mut to = Hashing {
        file: File::create(part).map_err(disk)?,
        hash: Sha256::new(),
        length: 0,
    };
    from.get(url, kept.size, &mut to, go_on)?;
    let hash: [u8; 32] = to.hash.finalize().into();
    if to.length != kept.size || hash != kept.sha256 {
        return Err(FetchError::Differs);
    }
    to.file.sync_all().map_err(disk)
}

/// Whether the file at `path` is the installer `kept` describes.
pub fn matches(path: &Path, kept: &Kept) -> bool {
    hold_file(path.to_owned(), kept).is_some()
}

/// Opens `path` so that others may only read it, then hashes it through that same handle.
fn hold_file(path: PathBuf, kept: &Kept) -> Option<Held> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        options.share_mode(FILE_SHARE_READ);
    }
    let mut file = options.open(&path).ok()?;
    let data = file.metadata().ok()?;
    if !data.is_file() || data.len() != kept.size {
        return None;
    }
    let mut hash = Sha256::new();
    let mut block = vec![0; 64 * 1024];
    loop {
        match file.read(&mut block).ok()? {
            0 => break,
            n => hash.update(&block[..n]),
        }
    }
    let hash: [u8; 32] = hash.finalize().into();
    (hash == kept.sha256).then_some(Held { _file: file, path })
}

#[cfg(test)]
mod tests;
