//! The only code that makes something in his Google Drive (docs/specs/W5-first-start.md 5.4, step 2 to 4). It makes exactly
//! the two folders of `Name`, one level in the place it is given, each by the one call of `Real::make`: no file, no
//! deeper folder, nothing taken away, nothing changed. It touches no settings, and it runs only inside a call with a limit.
use crate::intake::{engine::DrivePlan, settings, Code};
use harvest_core::backup::sheets_in;
use std::{fs, io, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering}};

/// The two folders. No other name is ever made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Name { Papers, Backup }

impl Name {
    const fn as_str(self) -> &'static str {
        match self {
            Name::Papers => "HARVEST papers",
            Name::Backup => "HARVEST backup",
        }
    }
}

/// What a name is in a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Folder,
    /// A file, or anything else that is not a folder.
    Other,
    Gone,
    /// It cannot be told now.
    Unknown,
}

/// The two calls that reach the drive, so that a test can stand in for it.
pub(super) trait Disk: Send + Sync {
    fn kind(&self, path: &Path) -> Kind;
    /// Makes the one folder `path`, whose parent is there. An error says what the system said: it never makes a parent.
    fn make(&self, path: &Path) -> io::Result<()>;
}

pub(super) struct Real;

impl Disk for Real {
    fn kind(&self, path: &Path) -> Kind {
        match fs::metadata(path) {
            Ok(found) if found.is_dir() => Kind::Folder,
            Ok(_) => Kind::Other,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Kind::Gone,
            Err(_) => Kind::Unknown,
        }
    }
    fn make(&self, path: &Path) -> io::Result<()> { fs::create_dir(path) }
}

/// Why nothing was set, and what the page may say of it: a sheet number or one of the two names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Stopped {
    pub code: Code,
    pub about: Option<String>,
}

impl Stopped {
    fn code(code: Code) -> Stopped { Stopped { code, about: None } }
}

/// The folders to set, as the system names them now.
#[derive(Debug, PartialEq)]
pub(super) struct Prepared {
    /// `None`: the papers folder he chose in Settings stays.
    pub papers: Option<PathBuf>,
    pub backup: PathBuf,
}

/// Steps 2 to 4 of 5.4: the other sheet's backup, the two folders, and their places against the rest of HARVEST. Nothing here
/// changes the settings, so that a call that comes back late changes nothing but an empty folder, which the next press finds.
/// `stop` is set when the call has run out of time: the call then makes nothing more.
///
/// # Errors
/// `drive_other_backup` (before anything is made), `drive_name_taken`, `drive_no_folder`, `drive_no_answer`, `place_overlap`, `place_unusable`.
pub(super) fn prepare(disk: &dyn Disk, place: &Path, plan: &DrivePlan, anyway: bool, stop: &AtomicBool) -> Result<Prepared, Stopped> {
    // His papers folder holds the place: the backup folder would lie in it. Nothing is made.
    if let Some(watched) = &plan.watched {
        let holds = fs::canonicalize(place).is_ok_and(|found| same_file::is_same_file(watched, &found).unwrap_or(false) || found.ancestors().any(|above| same_file::is_same_file(above, watched).unwrap_or(false)));
        if holds { return Err(Stopped::code(Code::PlaceOverlap)); }
    }
    let make_papers = plan.watched.is_none();
    let wanted: Vec<Name> = if make_papers { vec![Name::Papers, Name::Backup] } else { vec![Name::Backup] };
    // Both names are looked at before the first folder is made.
    let mut gone = Vec::new();
    for name in wanted {
        match disk.kind(&place.join(name.as_str())) {
            Kind::Folder => {}
            Kind::Gone => gone.push(name),
            Kind::Other => return Err(Stopped { code: Code::DriveNameTaken, about: Some(name.as_str().to_owned()) }),
            Kind::Unknown => return Err(Stopped::code(Code::DriveNoFolder)),
        }
    }
    if !anyway {
        if let Some(sheet) = other_sheet(disk, &place.join(Name::Backup.as_str()), &plan.sheet)? {
            return Err(Stopped { code: Code::DriveOtherBackup, about: Some(sheet) });
        }
    }
    for name in gone { folder(disk, place, name, stop)?; }
    let kept: Vec<&Path> = plan.kept.iter().map(PathBuf::as_path).collect();
    let papers = if make_papers { Some(settings::place(&place.join(Name::Papers.as_str()), &kept).map_err(Stopped::code)?) } else { None };
    let mut others = kept;
    others.extend(papers.as_deref().or(plan.watched.as_deref()));
    let backup = settings::place(&place.join(Name::Backup.as_str()), &others).map_err(Stopped::code)?;
    Ok(Prepared { papers, backup })
}

/// The number of a sheet other than this one whose backup lies in `backup`, when none of this one does. What cannot be told
/// is never "no backup here".
fn other_sheet(disk: &dyn Disk, backup: &Path, own: &str) -> Result<Option<String>, Stopped> {
    match disk.kind(backup) {
        Kind::Folder => {}
        Kind::Gone | Kind::Other => return Ok(None),
        Kind::Unknown => return Err(Stopped::code(Code::DriveNoFolder)),
    }
    let sheets = sheets_in(backup).map_err(|_| Stopped::code(Code::DriveNoFolder))?;
    if sheets.iter().any(|sheet| sheet.eq_ignore_ascii_case(own)) { return Ok(None); }
    Ok(sheets.into_iter().next())
}

/// Makes the folder `name`, which was not there. A call that has run out of time (`stop`) makes nothing.
fn folder(disk: &dyn Disk, place: &Path, name: Name, stop: &AtomicBool) -> Result<(), Stopped> {
    let path = place.join(name.as_str());
    if stop.load(Ordering::SeqCst) { return Err(Stopped::code(Code::DriveNoAnswer)); }
    match disk.make(&path) {
        Ok(()) => Ok(()),
        // Another program made it between the look and the call: a folder is used, anything else is in the way.
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            if disk.kind(&path) == Kind::Folder { Ok(()) } else { Err(Stopped { code: Code::DriveNameTaken, about: Some(name.as_str().to_owned()) }) }
        }
        Err(_) => Err(Stopped::code(Code::DriveNoFolder)),
    }
}
