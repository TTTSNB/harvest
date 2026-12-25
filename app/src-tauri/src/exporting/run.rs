//! The six steps of an export (`docs/specs/W3-export.md` section 6.1), so that no crash leaves a half
//! file with a good name, or an export nobody noted. First the folder is noted in the settings; then
//! both files are written as parts, flushed; then both are read back; then the export is stored, with
//! both hashes and names; then both files are given their names, never over another file; last the
//! note is cleared.
//!
//! The paper numbers are stored before (in the job on the records' thread). Everything that touches
//! this PC goes through [`System`], and everything that touches the records through [`Records`], so
//! that each step has a test for a kill, a full disk, a folder that goes away and a file that a
//! program holds. The thread that runs this never holds the records while it reads papers or writes
//! files: [`Records`] is asked for one quick job at a time.
use super::{
    files::{self, hash_of, name_it, part_name, Names, System, ROOM},
    Code, Progress,
};
use harvest_core::{
    export::{self, Entry, ExportError, Packet, Papers, Plan},
    model::{
        ids::{ClickId, DocumentId},
        ExportKept, KeptFigure,
    },
};
use std::{
    collections::BTreeSet,
    io::{self, Read, Write},
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

/// Where an export is, for a test that stops it there. Each is called when the step it names is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Noted = 1,
    Written,
    ReadBack,
    Stored,
    Named,
    Cleared,
}

/// What the steps ask of the records and the settings: one quick job each.
pub trait Records: Send + Sync {
    /// Step 1: the folder is noted, so that a start after a crash looks there.
    ///
    /// # Errors
    /// Nothing was noted.
    fn note_folder(&self, folder: &Path) -> Result<(), Code>;
    /// Step 4: the export, with both hashes and names. The click that undoes it, if it gives one.
    ///
    /// # Errors
    /// Nothing was stored.
    fn store_export(&self, kept: ExportKept) -> Result<Option<ClickId>, Code>;
    /// Failed at 5: the export is taken back.
    ///
    /// # Errors
    /// It stays stored.
    fn undo_export(&self, click: &ClickId) -> Result<(), Code>;
    /// Step 6, and after a failure once nothing the note speaks of is left.
    ///
    /// # Errors
    /// The note stays; a start looks in the folder again and finds nothing to do.
    fn clear_folder(&self, folder: &Path) -> Result<(), Code>;
}

/// What the steps are given.
pub struct Job<'a> {
    pub plan: &'a Plan,
    /// The folder of the year, which may not be there yet.
    pub folder: &'a Path,
    pub names: &'a Names,
    pub only_sums: bool,
    pub figures: &'a [KeptFigure],
    /// At most what the packet can come to: the stored papers.
    pub room: u64,
}

/// What the steps use of the world.
pub struct Tools<'a> {
    pub sys: &'a dyn System,
    pub records: &'a dyn Records,
    pub papers: &'a dyn Papers,
    pub progress: &'a Progress,
    pub stop: &'a AtomicBool,
    /// Called when a step is done.
    pub after: &'a dyn Fn(Step),
}

/// Why there is no export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    Stopped,
    Code(Code),
    /// No room: about so many megabytes are needed.
    Full(u64),
    /// Papers that could not be opened when the packet was written: both parts are gone, and the plan is
    /// made again with them told as not in the packet.
    Lost(Vec<DocumentId>),
}

/// A kill that a test makes, which nothing tidies after (a panic of any other kind is told and tidied).
#[cfg(test)]
pub(super) struct Killed;

/// The files read back are not what was written.
const NOT_RIGHT: Failed = Failed::Code(Code::ExportCheck);

fn megabytes(bytes: u64) -> u64 { bytes.div_ceil(1024 * 1024) }

pub(super) fn io_failed(e: &io::Error, need: u64) -> Failed {
    let full = matches!(e.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded) || e.raw_os_error() == Some(if cfg!(windows) { 112 } else { 28 });
    if full { Failed::Full(megabytes(need)) } else { Failed::Code(Code::ExportPlace) }
}

pub(super) fn export_failed(e: ExportError, need: u64) -> Failed {
    match e {
        ExportError::Stopped => Failed::Stopped,
        ExportError::Full => Failed::Full(megabytes(need)),
        ExportError::Place => Failed::Code(Code::ExportPlace),
        ExportError::TooLarge => Failed::Code(Code::ExportTooLarge),
        ExportError::Fault(_) => Failed::Code(Code::ExportFault),
        ExportError::Check(_) => Failed::Code(Code::ExportCheck),
    }
}

/// What is left to remove if the export ends before step 5 is whole.
struct Left<'a> {
    folder: &'a Path,
    parts: Vec<PathBuf>,
    /// Files that were given their names in step 5.
    named: Vec<PathBuf>,
    noted: bool,
    /// The export stands without being whole (an undo that failed): nothing is removed, the note stays,
    /// and the next start gives the parts their names.
    keep: bool,
}

impl Left<'_> {
    /// Takes away what this export made. The note goes only when nothing it speaks of is left: a file
    /// that could not be removed (a drive that went away) keeps it, so that a start looks again.
    fn clear(&self, tools: &Tools<'_>) {
        let mut left_over = false;
        for path in self.named.iter().chain(&self.parts) {
            if tools.sys.remove(path).is_err() && tools.sys.exists(path) {
                left_over = true;
            }
        }
        if self.noted && !left_over {
            let _ = tools.records.clear_folder(self.folder);
        }
    }
}

/// Runs the six steps.
///
/// # Errors
/// [`Failed`]; in every case the parts are removed and the note cleared, and a file that was given
/// its name is not left without its export.
pub fn run(job: &Job<'_>, tools: &Tools<'_>) -> Result<(), Failed> {
    let mut left = Left { folder: job.folder, parts: Vec::new(), named: Vec::new(), noted: false, keep: false };
    // A panic is a failure he can read, tidied as any other, and never a step that does not end.
    let made = match catch_unwind(AssertUnwindSafe(|| steps(job, tools, &mut left))) {
        Ok(made) => made,
        Err(_panic) => {
            #[cfg(test)]
            if _panic.is::<Killed>() {
                std::panic::resume_unwind(_panic);
            }
            Err(Failed::Code(Code::ExportFault))
        }
    };
    if made.is_err() && !left.keep {
        left.clear(tools);
    }
    made
}

fn steps(job: &Job<'_>, tools: &Tools<'_>, left: &mut Left<'_>) -> Result<(), Failed> {
    let (sys, plan) = (tools.sys, job.plan);
    let stopped = || tools.stop.load(Ordering::SeqCst);
    // The workbook is made in memory first: a plan that is too large is refused before any file is.
    tools.progress.set("workbook");
    let workbook = export::workbook(plan).map_err(|e| export_failed(e, job.room))?;
    let need = job.room.saturating_add(workbook.len() as u64).saturating_add(ROOM);

    // 1. The folder, room for it, and the note.
    sys.make_folder(job.folder).map_err(|e| io_failed(&e, need))?;
    if sys.free_space(job.folder).is_some_and(|free| free < need) {
        return Err(Failed::Full(megabytes(need)));
    }
    if stopped() {
        return Err(Failed::Stopped);
    }
    tools.records.note_folder(job.folder).map_err(Failed::Code)?;
    left.noted = true;
    (tools.after)(Step::Noted);

    // 2. Both files as parts, flushed.
    let part = |left: &mut Left<'_>| -> Result<(PathBuf, std::fs::File), Failed> {
        let path = job.folder.join(part_name(sys.unique()));
        let file = sys.create(&path).map_err(|e| io_failed(&e, need))?;
        left.parts.push(path.clone());
        Ok((path, file))
    };
    let (workbook_part, mut file) = part(left)?;
    file.write_all(&workbook).and_then(|()| file.sync_all()).map_err(|e| io_failed(&e, need))?;
    drop(file);
    tools.progress.set("papers");
    let (packet_part, file) = part(left)?;
    let step = |done: u32, of: u32| {
        tools.progress.papers(done, of);
        !stopped()
    };
    let packet = export::packet::write(plan, &BTreeSet::new(), tools.papers, file, &step).map_err(|e| export_failed(e, need))?;
    // A paper that could not be opened is told as such everywhere, the workbook too: the plan is made again.
    if !packet.missing.is_empty() {
        return Err(Failed::Lost(packet.missing));
    }
    (tools.after)(Step::Written);

    // 3. Both read back from the disk, and proved against the plan.
    tools.progress.set("checking");
    if stopped() {
        return Err(Failed::Stopped);
    }
    let mut read = Vec::with_capacity(workbook.len());
    sys.open(&workbook_part).and_then(|mut f| f.read_to_end(&mut read)).map_err(|e| io_failed(&e, need))?;
    if read != workbook {
        return Err(NOT_RIGHT);
    }
    export::prove(plan, &read).map_err(|e| export_failed(e, need))?;
    packet_ok(sys, &packet_part, plan, &packet).map_err(|e| e.unwrap_or(NOT_RIGHT))?;
    let workbook_hash = sha_of(&read);
    drop((read, workbook));
    (tools.after)(Step::ReadBack);

    // 4. The export is stored, with both hashes and both names.
    let kept = ExportKept {
        year: plan.year,
        number: plan.mark.number,
        workbook: workbook_hash,
        packet: packet.hash,
        workbook_name: job.names.workbook.clone(),
        packet_name: job.names.packet.clone(),
        only_sums: job.only_sums,
        figures: job.figures.to_vec(),
    };
    if stopped() {
        return Err(Failed::Stopped);
    }
    let click = tools.records.store_export(kept).map_err(Failed::Code)?;
    (tools.after)(Step::Stored);

    // 5. Both are given their names, never over another file. A failure takes the export back.
    let (workbook_path, packet_path) = (job.folder.join(&job.names.workbook), job.folder.join(&job.names.packet));
    let named = name_it(sys, &workbook_part, &workbook_path).and_then(|()| {
        left.named.push(workbook_path.clone());
        name_it(sys, &packet_part, &packet_path)
    });
    if let Err(e) = named {
        // The export stands only with both of its files. If it cannot be taken back, nothing is removed:
        // both hashes are stored, and the next start gives the parts their names.
        if !click.as_ref().is_some_and(|click| tools.records.undo_export(click).is_ok()) {
            left.keep = true;
        }
        return Err(io_failed(&e, need));
    }
    left.named.push(packet_path.clone());
    left.parts.clear();
    (tools.after)(Step::Named);

    // 6. Nothing is being written any more.
    let _ = tools.records.clear_folder(job.folder);
    left.noted = false;
    (tools.after)(Step::Cleared);
    Ok(())
}

/// Hash of bytes.
fn sha_of(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).into()
}

/// The packet on the disk is the one that was written, and its first entry and its index say what the
/// plan says. `Err(None)`: it does not. `Err(Some(_))`: the disk could not be read.
fn packet_ok(sys: &dyn System, part: &Path, plan: &Plan, packet: &Packet) -> Result<(), Option<Failed>> {
    let mut file = sys.open(part).map_err(|e| Some(io_failed(&e, 0)))?;
    if hash_of(&mut file).map_err(|e| Some(io_failed(&e, 0)))? != packet.hash {
        return Err(None);
    }
    let mark = plan.mark.text();
    if files::first_entry(&mut file, 1024).as_deref() != Some(mark.as_str()) {
        return Err(None);
    }
    let (entries, index) = files::last_entry(&mut file, INDEX_LIMIT).ok_or(None)?;
    if entries != u64::from(packet.entries) || !index_says(plan, &packet.missing, &index) {
        return Err(None);
    }
    Ok(())
}

/// An index longer than this is no index.
const INDEX_LIMIT: u64 = 64 * 1024 * 1024;

/// Whether the index starts with the mark and names each paper of the plan as it should: a paper that
/// is in stands twice (in the list and among the checksums), one that could not be opened or is
/// never in once.
pub fn index_says(plan: &Plan, missing: &[DocumentId], index: &str) -> bool {
    if !index.starts_with(&format!("{}\r\n", plan.mark.text())) {
        return false;
    }
    let lines: Vec<&str> = index.split("\r\n").collect();
    let times = |n: u32| {
        let lead = format!("P{n}: ");
        lines.iter().filter(|l| l.starts_with(&lead)).count()
    };
    plan.papers.iter().all(|p| match p.entry {
        Entry::In(n) => times(n) == if missing.contains(&p.document) { 1 } else { 2 },
        Entry::Out { number: Some(n), .. } => times(n) == 1,
        Entry::Out { number: None, .. } => true,
    })
}
