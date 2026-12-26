//! The export in the app (`docs/specs/W3-export.md` sections 6.1, 9 and 10): where the files go, in
//! which order, and what survives a crash or a full disk. The core makes the plan and the two files;
//! this module is the folder, the six steps (`run.rs`), what a start does after a crash, and the
//! state the page asks about. No path and no name of a folder leaves it but the last two names of
//! one; nothing private is in a log or an error.
//!
//! The export thread never holds the records while it reads papers or writes files: the plan is made
//! in one job on the records' thread, and the steps ask for one quick job each.
pub mod files;
pub mod run;
#[cfg(test)]
mod tests;

use crate::{
    clock,
    intake::{engine::{label, Intake}, write, Failure},
};
use files::{System, Roots};
use harvest_core::{
    docs::{DocError, Docs},
    export::{self, Asked, Entry, ExportRows, Group, Layout, Mark, Of, Papers, Plan},
    file::ledger::{Books, Place},
    model::{
        self,
        ids::{ClickId, DocumentId},
        lit::Time,
        Answer, CategoryKind, Decision, ExportKept, KeptFigure, Undo,
    },
    read::Date,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// What the page reads of why there is no export or no answer (section 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    ExportFull,
    ExportPlace,
    ExportOverlap,
    ExportTooLarge,
    ExportCheck,
    ExportFault,
    ExportMoved,
    /// He chose a folder that is copied to the internet: he is asked first.
    ExportSynced,
    /// The files are not in the folder any more.
    ExportGone,
    /// One export at a time, or nothing to ask about.
    WrongState,
    /// The records are not open.
    Fault,
    Updating,
}

/// The stage of the export in hand, as the page asks for it once a second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Stage {
    pub done: u32,
    pub of: u32,
    /// `idle`, `workbook`, `papers`, `checking`, `stopping`, `stopped`, `done` or `failed`.
    pub step: &'static str,
}

/// How far an export is. Progress never goes back.
#[derive(Default)]
pub struct Progress(Mutex<Option<Stage>>);

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(PoisonError::into_inner) }

impl Progress {
    pub fn get(&self) -> Stage { locked(&self.0).unwrap_or(Stage { done: 0, of: 0, step: "idle" }) }
    pub fn set(&self, step: &'static str) {
        let mut stage = locked(&self.0);
        let (done, of) = stage.map_or((0, 0), |s| (s.done, s.of));
        *stage = Some(Stage { done, of, step });
    }
    /// A new export: nothing is done yet.
    pub fn reset(&self) { *locked(&self.0) = Some(Stage { done: 0, of: 0, step: "workbook" }); }
    /// Nothing is in hand.
    pub fn idle(&self) { *locked(&self.0) = None; }
    /// Papers done of papers to do; what was said is not taken back.
    pub fn papers(&self, done: u32, of: u32) {
        let mut stage = locked(&self.0);
        let was = stage.unwrap_or(Stage { done: 0, of: 0, step: "papers" });
        *stage = Some(Stage { done: was.done.max(done), of: was.of.max(of), step: if was.step == "stopping" { "stopping" } else { "papers" } });
    }
}

/// What a finished export says, from what was written and read back (section 9, "Done").
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportDone {
    /// File names of papers that could not be put in.
    pub missing: Vec<String>,
    /// Papers HARVEST did not read, in the packet.
    pub not_read: u32,
    pub number: u32,
    /// Lines of "Still open".
    pub open: u32,
    /// The names of the two files.
    pub packet: String,
    /// Papers in the packet.
    pub papers: u32,
    pub sheets: u32,
    pub workbook: String,
    pub year: i32,
}

/// Why it failed: the code, and what the sentence names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub code: Code,
    /// The last two names of the folder; only for `export_place`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// About so many megabytes; only for `export_full`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mb: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Outcome {
    Done(ExportDone),
    Failed(Problem),
}

/// What `export_status` answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Status {
    pub done: u32,
    pub of: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Outcome>,
    pub step: &'static str,
}

/// What `export_start` answers: nothing wrong, or a code. `service` names who copies the folder
/// that he was going to use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Started {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<Code>,
    /// The last two names of the folder; only for `export_place`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// About so many megabytes; only for `export_full`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mb: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<&'static str>,
}

fn refused(code: Code) -> Started { Started { code: Some(code), ..Started::default() } }

/// What the page sends to begin.
#[derive(Debug, Clone, Deserialize)]
pub struct Start {
    pub year: i32,
    /// What he saw (`export::seen`).
    pub seen: String,
    pub only_sums: bool,
    /// He has been told that the folder is copied to the internet, and said to go on.
    pub open_ok: bool,
}

/// What a reading command answers: what was asked for, or why there is none.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Reply<T> {
    Answer(T),
    Code { code: Code },
}

// ---- the mark (section 6.3) ----

/// The mark of an export: the year, its number, and the first eight hex digits of
/// `SHA-256("harvest-export-1" || store id || year || number)`. The store id is the records' own, so
/// that another household's export is told apart; the command line, which has no store, uses a word.
pub fn mark_for(store: &[u8], year: i32, number: u32) -> Mark {
    let hash = Sha256::new().chain_update(b"harvest-export-1").chain_update(store).chain_update(year.to_be_bytes()).chain_update(number.to_be_bytes()).finalize();
    Mark { year, number, check: u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) }
}

/// The 16 bytes a store id says in hex.
fn store_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect()
}

// ---- the papers ----

/// The most a paper may be (section 5.5).
const MOST: usize = 100 * 1024 * 1024;

/// The stored papers: one at a time, never kept.
pub struct Shelf(pub Arc<Docs>);

/// The hash a document is stored under: its id ends in it, as 64 hex digits.
pub fn sha_of(id: &DocumentId) -> Option<[u8; 32]> {
    let hex = id.as_str().rsplit('/').next().filter(|h| h.len() == 64)?;
    let mut out = [0; 32];
    for (o, pair) in out.iter_mut().zip(hex.as_bytes().chunks(2)) {
        let digit = |b: u8| char::from(b).to_digit(16).and_then(|d| u8::try_from(d).ok());
        *o = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(out)
}

impl Papers for Shelf {
    fn get(&self, d: &DocumentId) -> Result<Vec<u8>, DocError> {
        let sealed = self.0.get(&sha_of(d).ok_or(DocError::Damaged)?)?;
        if sealed.bytes.len() > MOST { Err(DocError::TooBig) } else { Ok(sealed.bytes) }
    }
}

// ---- the records, as the steps ask for them ----

fn failure_code(f: Failure) -> Code {
    match f {
        Failure::Full => Code::ExportFull,
        Failure::Shut => Code::Updating,
        _ => Code::ExportFault,
    }
}

fn settings_code(code: crate::intake::Code) -> Code {
    match code {
        crate::intake::Code::DiskFull => Code::ExportFull,
        _ => Code::ExportPlace,
    }
}

/// The records and the settings of an open intake.
pub struct Live(pub Arc<Intake>);

impl Live {
    fn job<T: Send + 'static>(&self, job: impl FnOnce(&mut Books) -> Result<T, Code> + Send + 'static) -> Result<T, Code> {
        match self.0.shared.desk.his(job) {
            Some(done) => done,
            None if self.0.shared.desk.shut() => Err(Code::Updating),
            None => Err(Code::Fault),
        }
    }
}

impl run::Records for Live {
    fn note_folder(&self, folder: &Path) -> Result<(), Code> { self.0.note_export_folder(folder).map_err(settings_code) }
    fn store_export(&self, kept: ExportKept) -> Result<Option<ClickId>, Code> {
        let (now, commit) = (self.0.shared.now(), self.0.shared.commit);
        self.job(move |books| {
            let one = [Answer { decision: Decision::Export(kept), reason: None }];
            // Built again if it went stale: the answer is cloned for each try.
            write(books, now, commit, |m, cx| model::answer_change(m, &one, cx).map(Some)).map_err(failure_code)?.ok_or(Code::ExportFault)
        })
    }
    fn undo_export(&self, click: &ClickId) -> Result<(), Code> {
        let (now, commit, click) = (self.0.shared.now(), self.0.shared.commit, click.clone());
        self.job(move |books| write(books, now, commit, |m, cx| model::undo_change(m, Undo::Click(&click), cx).map(Some)).map(|_| ()).map_err(failure_code))
    }
    fn clear_folder(&self, folder: &Path) -> Result<(), Code> { self.0.forget_export_folder(folder).map_err(settings_code) }
}

// ---- the job on the records' thread (the order of an export, from the review of A4) ----

/// What the job on the records' thread gives back: the rows and what the plan is asked, nothing worked out
/// yet, so that the job a click of his waits behind is as short as it can be.
#[derive(Clone)]
pub struct Early {
    rows: ExportRows,
    asked: Asked,
    stored: Vec<String>,
}

/// What the plan and the figures make of that, off the records' thread.
pub struct Prepared {
    pub plan: Plan,
    pub figures: Vec<KeptFigure>,
    /// Lines of "Still open".
    pub open: u32,
    /// Papers of the packet that HARVEST did not read.
    pub not_read: BTreeSet<DocumentId>,
    /// The names of the exports he has stored: never given again.
    pub stored: Vec<String>,
    /// The tick of "send only their number and sum", as stored with the export.
    pub only_sums: bool,
}

/// What it asks.
pub struct Ask {
    pub year: i32,
    pub seen: String,
    pub only_sums: bool,
    pub now: i64,
    pub today: Date,
    pub gone: BTreeSet<DocumentId>,
    pub commit: crate::intake::Commit,
}

fn figures_of(plan: &Plan) -> Vec<KeptFigure> {
    plan.figures
        .iter()
        .map(|f| match &f.of {
            Of::Category(c) => KeptFigure { category: Some(c.clone()), place: None, count: f.count, amount: f.amount },
            Of::Place(p) => KeptFigure { category: None, place: Some(p.name().to_owned()), count: f.count, amount: f.amount },
        })
        .collect()
}

/// In one job on the records' thread: (1) the rows, and the token he saw against theirs; (2) the
/// numbers of the papers, committed; (3) the rows again, then the plan. Nothing else is committed
/// between (1) and (3). The token never holds a number, so the first export of a paper is not
/// "moved" by the numbers it is about to get, and nothing is stored before the token is compared.
///
/// # Errors
/// `export_moved`; `export_too_large`, `export_fault` and the others the core gives; `export_full`.
pub fn prepare(books: &mut Books, ask: &Ask) -> Result<Early, Code> {
    let fault = |_| Code::ExportFault;
    if !(1990..=2999).contains(&ask.year) {
        return Err(Code::ExportFault);
    }
    let rows = books.export_rows(ask.year).map_err(fault)?;
    if export::seen(&rows) != ask.seen {
        return Err(Code::ExportMoved);
    }
    // Only the papers that may go in are numbered: those never in (5.2 point 3) have none to show.
    let todo: Vec<DocumentId> = rows.papers.iter().filter(|p| p.number.is_none() && p.left_out.is_none()).map(|p| p.document.clone()).collect();
    if !todo.is_empty() {
        write(books, ask.now, ask.commit, |m, cx| model::numbers_change(m, &todo, cx)).map_err(failure_code)?;
    }
    // Only a paper that was numbered just now changes the rows: else the first reading stands.
    let rows = if todo.is_empty() { rows } else { books.export_rows(ask.year).map_err(fault)? };
    let number = books.model().next_export(ask.year).map_err(fault)?;
    let store = books.model().records().store_id().map(|id| store_bytes(&id.hex())).ok_or(Code::ExportFault)?;
    let asked = Asked { year: ask.year, now: Time(ask.now), today: ask.today, only_sums: ask.only_sums, mark: mark_for(&store, ask.year, number), gone: ask.gone.clone() };
    let stored = books.ledger().answers().exports.iter().flat_map(|e| [e.kept.workbook_name.clone(), e.kept.packet_name.clone()]).collect();
    Ok(Early { rows, asked, stored })
}

/// The plan, made from the rows of the job above, on the thread that asked for it: the records are
/// free for a click of his meanwhile.
///
/// # Errors
/// `export_too_large`, or `export_fault` where the figures do not fit together.
pub fn plan_it(early: Early) -> Result<Prepared, Code> {
    let Early { rows, asked, stored } = early;
    let plan = export::plan(&rows, &Layout::Own, &asked).map_err(|e| match e {
        export::ExportError::TooLarge => Code::ExportTooLarge,
        _ => Code::ExportFault,
    })?;
    let not_read = rows.papers.iter().filter(|p| p.group == Group::NotRead).map(|p| p.document.clone()).collect();
    Ok(Prepared { only_sums: asked.only_sums, figures: figures_of(&plan), open: u32::try_from(export::open::open_count(&rows)).unwrap_or(u32::MAX), plan, not_read, stored })
}

// ---- what the screen reads ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SheetLine {
    pub cents: i64,
    pub count: u32,
    /// `income`, `cost` or `own`: a category only for his own overview.
    pub kind: &'static str,
    pub name: String,
}

/// How many papers go to each folder of the packet (section 5.3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PaperCounts {
    pub left_out: u32,
    pub not_counted: u32,
    pub not_read: u32,
    pub personal_only: u32,
    pub statements: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenLine {
    pub about: &'static str,
    /// The account or the files a line is about.
    pub ids: Vec<String>,
    pub says: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touches: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Earlier {
    /// The answer that takes it back ("It was only a try").
    pub answer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day: Option<String>,
    /// Whether both files are still in the folder.
    pub files_there: bool,
    pub number: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unsorted {
    pub count: u32,
    pub into: i64,
    pub out: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportView {
    /// At most what the packet can come to, in bytes.
    pub bytes: u64,
    /// "What changed since the last export", in the sentences the first sheet has: none before a first export.
    pub changed: Vec<String>,
    pub earlier: Vec<Earlier>,
    /// The last two names of the folder the files go to.
    pub folder: String,
    pub only_sums: bool,
    pub open: Vec<OpenLine>,
    pub papers: PaperCounts,
    /// Files still being read.
    pub reading: u32,
    pub seen: String,
    pub sheets: Vec<SheetLine>,
    /// Files left by a crash that could not be given their names: the one thing a start says.
    pub unnamed: u32,
    pub unsorted: Unsorted,
    pub year: i32,
}

fn open_line(item: export::OpenItem) -> OpenLine {
    use export::About;
    let (about, ids) = match item.about {
        About::Unsorted => ("unsorted", vec![]),
        About::Account(a) => ("account", vec![a.as_str().to_owned()]),
        About::Documents(d) => ("documents", d.iter().map(|d| d.as_str().to_owned()).collect()),
        About::Year => ("year", vec![]),
        About::Pending => ("pending", vec![]),
        About::Nothing => ("nothing", vec![]),
    };
    OpenLine { about, ids, says: item.says, touches: item.touches }
}

fn paper_counts(rows: &ExportRows) -> PaperCounts {
    let mut counts = PaperCounts::default();
    for p in &rows.papers {
        let slot = match (p.left_out, p.group) {
            (Some(_), _) => &mut counts.left_out,
            (None, Group::Counted) if p.personal_only => &mut counts.personal_only,
            (None, Group::Counted) => &mut counts.statements,
            (None, Group::NotCounted | Group::NeedsAnswer | Group::NotProven) => &mut counts.not_counted,
            (None, Group::Empty | Group::NotRead) => &mut counts.not_read,
        };
        *slot += 1;
    }
    counts
}

fn sheet_lines(rows: &ExportRows) -> Vec<SheetLine> {
    let mut lines = Vec::new();
    for kind in [CategoryKind::Income, CategoryKind::Expense, CategoryKind::NotCounted] {
        for (id, name, _) in rows.categories.iter().filter(|c| c.2 == kind) {
            if let Some((count, sum)) = rows.year.places.get(&Place::Business(id.clone())).filter(|(count, _)| *count > 0) {
                let kind_of = kind;
                let kind = match kind {
                    CategoryKind::Income => "income",
                    CategoryKind::Expense => "cost",
                    CategoryKind::NotCounted => "own",
                };
                // As the workbook's sheet adds it up: received money is positive on a sheet of income.
                lines.push(SheetLine { cents: export::builtin::shown(kind_of, *sum).cents(), count: *count, kind, name: name.clone() });
            }
        }
    }
    lines
}

/// What the screen reads of a year, as far as the records alone tell it: the files of the earlier exports
/// and the size of the packet are asked of the disk afterwards, off the records' thread, with the names
/// and the papers this gives back. The numbers the papers will take are not given out: another export of
/// another year could take them first.
///
/// # Errors
/// `export_fault`: the records cannot be read.
pub fn look(books: &Books, year: i32, folder: &Path, (reading, unnamed): (u32, u32)) -> Result<Looked, Code> {
    let rows = books.export_rows(year).map_err(|_| Code::ExportFault)?;
    let exports: Vec<&harvest_core::model::ExportSaid> = books.ledger().answers().exports.iter().filter(|e| e.kept.year == year).collect();
    let earlier = exports
        .iter()
        .map(|e| Earlier { answer: e.id.as_str().to_owned(), day: export::open::day_in_name(&e.kept.workbook_name).map(crate::filing::day_text), files_there: false, number: e.kept.number })
        .collect();
    let names = exports.iter().map(|e| (e.kept.workbook_name.clone(), e.kept.packet_name.clone())).collect();
    let in_packet = rows.papers.iter().filter(|p| p.left_out.is_none()).map(|p| p.document.clone()).collect();
    let open = rows.totals.open;
    let view = ExportView {
        bytes: 0,
        changed: export::changed_since(&rows).unwrap_or_default(),
        earlier,
        folder: label(folder.parent().unwrap_or(folder)),
        only_sums: rows.last.as_ref().is_some_and(|l| l.only_sums),
        open: export::open::open_items(&rows).into_iter().map(open_line).collect(),
        papers: paper_counts(&rows),
        reading,
        seen: export::seen(&rows),
        sheets: sheet_lines(&rows),
        unnamed,
        unsorted: Unsorted { count: open.count, into: open.into.cents(), out: open.out.cents() },
        year,
    };
    Ok(Looked { view, in_packet, names })
}

/// What the job of a look gives back: the view without what the disk says, and what the disk is asked.
pub struct Looked {
    view: ExportView,
    /// The papers that may go into the packet.
    in_packet: Vec<DocumentId>,
    /// The names of the two files of each earlier export.
    names: Vec<(String, String)>,
}

/// What the stored papers come to on the disk: at most what their packet comes to.
fn room_of(docs: &Docs, papers: &[DocumentId]) -> u64 {
    papers.iter().filter_map(sha_of).filter_map(|sha| docs.stored_len(&sha)).sum()
}

/// How long a drive may take to say whether a file is there, before it counts as not there.
const ANSWER: Duration = Duration::from_secs(3);

// ---- the exporter ----

struct Run {
    running: bool,
    result: Option<Outcome>,
}

/// The export in hand, and what the page may ask of it.
pub struct Exporter {
    roots: Roots,
    sys: Arc<dyn System>,
    progress: Arc<Progress>,
    stop: Arc<AtomicBool>,
    run: Mutex<Run>,
    /// Names that could not be given to a part after a crash.
    unnamed: Mutex<u32>,
    /// Where a test gets its papers from; the stored ones otherwise.
    #[cfg(test)]
    papers: Mutex<Option<Arc<dyn Papers + Send + Sync>>>,
}

/// Held while an export runs, or while a start deals with what one left: when it is dropped the update
/// may go on, and another export may begin.
struct Busy {
    exporter: Arc<Exporter>,
    intake: Arc<Intake>,
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.intake.set_exporting(false);
        locked(&self.exporter.run).running = false;
    }
}

impl Exporter {
    pub fn new(roots: Roots, sys: Arc<dyn System>) -> Exporter {
        Exporter { roots, sys, progress: Arc::default(), stop: Arc::default(), run: Mutex::new(Run { running: false, result: None }), unnamed: Mutex::new(0), #[cfg(test)] papers: Mutex::new(None) }
    }

    /// The folder exports go to: the one he chose, or the default.
    fn base(&self, intake: &Intake) -> Option<PathBuf> {
        intake.export_places().0.or_else(|| files::default_base(&*self.sys, &self.roots))
    }

    /// The folder of the year, checked at every export, the default one too.
    fn checked(&self, intake: &Intake, year: i32) -> Result<PathBuf, Started> {
        let base = self.base(intake).ok_or_else(|| refused(Code::ExportPlace))?;
        let away = |base: &Path| Started { code: Some(Code::ExportPlace), folder: Some(label(base)), ..Started::default() };
        self.sys.make_folder(&base).map_err(|_| away(&base))?;
        let found = intake.export_place_ok(&base).map_err(|code| match code {
            crate::intake::Code::PlaceOverlap => refused(Code::ExportOverlap),
            _ => away(&base),
        })?;
        Ok(found.join(year.to_string()))
    }

    /// What the screen reads. The folder is the one an export would go to now.
    pub fn look(&self, intake: &Arc<Intake>, year: i32) -> Reply<ExportView> {
        let Some(base) = self.base(intake) else { return Reply::Code { code: Code::ExportPlace } };
        let folder = base.join(year.to_string());
        let (reading, unnamed) = (intake.status().to_read, self.unnamed());
        let asked = intake.shared.desk.his({
            let folder = folder.clone();
            move |books| look(books, year, &folder, (reading, unnamed))
        });
        match asked {
            Some(Ok(Looked { mut view, in_packet, names })) => {
                view.bytes = room_of(&intake.shared.docs, &in_packet);
                for (earlier, (workbook, packet)) in view.earlier.iter_mut().zip(names) {
                    let there = |name: String| files::exists_within(Arc::clone(&self.sys), folder.join(name), ANSWER);
                    earlier.files_there = there(workbook) && there(packet);
                }
                Reply::Answer(view)
            }
            Some(Err(code)) => Reply::Code { code },
            None if intake.shared.desk.shut() => Reply::Code { code: Code::Updating },
            None => Reply::Code { code: Code::Fault },
        }
    }

    pub fn status(&self) -> Status {
        // The page stops asking at an end, so an end is told only once its result is there.
        let run = locked(&self.run);
        let stage = self.progress.get();
        let early = run.running && run.result.is_none() && matches!(stage.step, "done" | "failed");
        Status { done: stage.done, of: stage.of, result: run.result.clone(), step: if early { "checking" } else { stage.step } }
    }

    /// Stop: looked at before each piece.
    pub fn stop(&self) {
        if locked(&self.run).running {
            self.stop.store(true, Ordering::SeqCst);
            let stage = self.progress.get();
            self.progress.set(if stage.step == "papers" || stage.step == "workbook" { "stopping" } else { stage.step });
        }
    }

    /// Names that could not be given to a part left by a crash.
    pub fn unnamed(&self) -> u32 { *locked(&self.unnamed) }

    /// Begins an export: the folder is checked, the plan is made in one job on the records' thread, and
    /// the rest runs on a thread of its own. Returns when that thread is started.
    pub fn start(self: &Arc<Self>, intake: &Arc<Intake>, ask: Start) -> Started {
        {
            let mut run = locked(&self.run);
            if run.running {
                return refused(Code::WrongState);
            }
            (run.running, run.result) = (true, None);
            // Under the same lock: nobody may see the steps of the export before as those of this one.
            self.progress.reset();
        }
        self.stop.store(false, Ordering::SeqCst);
        intake.set_exporting(true);
        let busy = Busy { exporter: Arc::clone(self), intake: Arc::clone(intake) };
        // An update that began before the flag was set has seen no export, and goes on.
        if intake.is_resting() || intake.shared.desk.shut() {
            return self.no(refused(Code::Updating));
        }
        let folder = match self.checked(intake, ask.year) {
            Ok(folder) => folder,
            Err(refusal) => return self.no(refusal),
        };
        // A folder that is copied to the internet, the default one too: he is asked first.
        if !ask.open_ok {
            if let Some(service) = files::copied_by(&*self.sys, &folder, intake.watched_folder().as_deref()) {
                return self.no(Started { code: Some(Code::ExportSynced), service: Some(service), ..Started::default() });
            }
        }
        // What an earlier export left, in the folders that were away: tried again before this one.
        self.clean_notes(intake);
        let now = intake.shared.now();
        let prepare_for = Ask {
            year: ask.year,
            seen: ask.seen,
            only_sums: ask.only_sums,
            now,
            today: clock::on(now),
            gone: locked(&intake.shared.missing).iter().map(DocumentId::of).collect(),
            commit: intake.shared.commit,
        };
        let today = prepare_for.today;
        let early = match intake.shared.desk.his(move |books| prepare(books, &prepare_for)) {
            Some(Ok(early)) => early,
            Some(Err(code)) => return self.no(refused(code)),
            None if intake.shared.desk.shut() => return self.no(refused(Code::Updating)),
            None => return self.no(refused(Code::Fault)),
        };
        let prepared = match plan_it(early.clone()) {
            Ok(prepared) => prepared,
            Err(code) => return self.no(refused(code)),
        };
        let exporter = Arc::clone(self);
        let intake = Arc::clone(intake);
        std::thread::spawn(move || {
            let _busy = busy;
            // A panic is a failure he can read, never a step that does not end.
            if catch_unwind(AssertUnwindSafe(|| exporter.thread(&intake, &folder, today, early, prepared))).is_err() {
                exporter.progress.set("failed");
                locked(&exporter.run).result = Some(Outcome::Failed(Problem { code: Code::ExportFault, folder: None, mb: None }));
            }
        });
        Started::default()
    }

    #[cfg(not(test))]
    fn shelf(&self, intake: &Intake) -> Arc<dyn Papers + Send + Sync> { Arc::new(Shelf(Arc::clone(&intake.shared.docs))) }
    #[cfg(test)]
    fn shelf(&self, intake: &Intake) -> Arc<dyn Papers + Send + Sync> {
        locked(&self.papers).clone().unwrap_or_else(|| Arc::new(Shelf(Arc::clone(&intake.shared.docs))))
    }

    /// Whether an export is in hand.
    #[cfg(test)]
    pub fn running(&self) -> bool { locked(&self.run).running }

    /// A start that did not begin: nothing is in hand.
    fn no(&self, refusal: Started) -> Started {
        self.progress.idle();
        refusal
    }

    /// The steps, and what the page is told of how they ended. A paper that cannot be opened when the
    /// packet is written sends both parts away and the plan is made again with it told as not in the
    /// packet, so that the workbook, the index and the dialog say the same; each paper can cause it once.
    fn thread(&self, intake: &Arc<Intake>, folder: &Path, today: Date, early: Early, prepared: Prepared) {
        let year = prepared.plan.year;
        let names = files::free_names(&*self.sys, folder, None, year, today, &prepared.stored);
        let live = Live(Arc::clone(intake));
        let shelf = self.shelf(intake);
        let nothing = |_: run::Step| {};
        let (mut early, mut prepared) = (early, prepared);
        let outcome = loop {
            let in_packet: Vec<DocumentId> = prepared.plan.papers.iter().filter(|p| matches!(p.entry, Entry::In(_))).map(|p| p.document.clone()).collect();
            let job = run::Job { plan: &prepared.plan, folder, names: &names, only_sums: prepared.only_sums, figures: &prepared.figures, room: room_of(&intake.shared.docs, &in_packet) };
            let tools = run::Tools { sys: &*self.sys, records: &live, papers: &*shelf, progress: &self.progress, stop: &self.stop, after: &nothing };
            match run::run(&job, &tools) {
                Err(run::Failed::Lost(lost)) => {
                    for paper in lost {
                        if let Some(sha) = sha_of(&paper) {
                            locked(&intake.shared.missing).insert(sha);
                        }
                        early.asked.gone.insert(paper);
                    }
                    match plan_it(early.clone()) {
                        Ok(again) => prepared = again,
                        Err(code) => break Err(run::Failed::Code(code)),
                    }
                }
                other => break other,
            }
        };
        let result = match outcome {
            Ok(()) => {
                self.progress.set("done");
                let missing: Vec<String> = prepared.plan.papers.iter().filter(|p| matches!(p.entry, Entry::Out { why: export::LeftOut::Gone, .. })).map(|p| p.name.clone()).collect();
                let written = |p: &&export::PlanPaper| matches!(p.entry, Entry::In(_));
                Some(Outcome::Done(ExportDone {
                    not_read: u32::try_from(prepared.plan.papers.iter().filter(written).filter(|p| prepared.not_read.contains(&p.document)).count()).unwrap_or(u32::MAX),
                    number: prepared.plan.mark.number,
                    open: prepared.open,
                    packet: names.packet.clone(),
                    papers: u32::try_from(prepared.plan.papers.iter().filter(written).count()).unwrap_or(u32::MAX),
                    sheets: u32::try_from(prepared.plan.sheets.len()).unwrap_or(u32::MAX),
                    workbook: names.workbook.clone(),
                    year,
                    missing,
                }))
            }
            Err(run::Failed::Stopped) => {
                self.progress.set("stopped");
                None
            }
            Err(run::Failed::Full(mb)) => {
                self.progress.set("failed");
                Some(Outcome::Failed(Problem { code: Code::ExportFull, folder: None, mb: Some(mb) }))
            }
            // Papers that are lost are asked again above, so this is none; a plan that is refused is a code.
            Err(run::Failed::Code(code)) => {
                self.progress.set("failed");
                let folder = (code == Code::ExportPlace).then(|| label(folder));
                Some(Outcome::Failed(Problem { code, folder, mb: None }))
            }
            Err(run::Failed::Lost(_)) => {
                self.progress.set("failed");
                Some(Outcome::Failed(Problem { code: Code::ExportFault, folder: None, mb: None }))
            }
        };
        locked(&self.run).result = result;
    }

    /// Opens the folder of a year in the file manager. The page never gets a path.
    ///
    /// # Errors
    /// `export_gone`: there is no such folder; `fault`: it could not be opened.
    pub fn open_folder(&self, intake: &Intake, year: i32, number: u32) -> Result<(), Code> {
        if number == 0 {
            return Err(Code::WrongState);
        }
        let base = self.base(intake).ok_or(Code::ExportGone)?;
        let folder = base.join(year.to_string());
        if !(1990..=2999).contains(&year) || !files::exists_within(Arc::clone(&self.sys), folder.clone(), ANSWER) {
            return Err(Code::ExportGone);
        }
        self.sys.show(&folder).map_err(|_| Code::Fault)
    }

    /// What a start does about the folders that notes name: a part whose hash is that of a stored export
    /// gets its name, every other part goes, and a note is taken back only when nothing it speaks of is
    /// left. A folder that cannot be looked into (the stick is not in) keeps its note, without a word,
    /// and is tried again before the next export.
    fn clean_notes(&self, intake: &Arc<Intake>) {
        let folders = intake.export_places().1;
        if folders.is_empty() {
            return;
        }
        let stored = intake.shared.desk.ask(|books| books.ledger().answers().exports.iter().map(|e| e.kept.clone()).collect::<Vec<_>>());
        // The records are not there: nothing is removed that an export might be waiting for.
        let Some(stored) = stored else { return };
        let mut unnamed = 0;
        for folder in folders {
            if let Some(failed) = name_parts(&*self.sys, &folder, &stored) {
                unnamed += failed;
                if failed == 0 {
                    let _ = intake.forget_export_folder(&folder);
                }
            }
        }
        *locked(&self.unnamed) = unnamed;
    }
}

// ---- after a crash (section 6.1) ----

/// What a start does about parts in a folder an export was writing into: a part whose hash is that of a
/// stored export gets the name that export has, and every other part is removed. Never over another file.
/// How many names could not be given; `None`: the folder cannot be looked into, which is not "nothing to
/// do".
pub fn name_parts(sys: &dyn System, folder: &Path, stored: &[ExportKept]) -> Option<u32> {
    let names = sys.list(folder).ok()?;
    let mut failed = 0;
    for name in names.iter().filter(|n| files::is_part(n)) {
        let part = folder.join(name);
        let Ok(hash) = sys.open(&part).and_then(|mut f| files::hash_of(&mut f)) else {
            failed += 1;
            continue;
        };
        let target = stored.iter().find_map(|e| {
            if e.workbook == hash {
                Some(&e.workbook_name)
            } else if e.packet == hash {
                Some(&e.packet_name)
            } else {
                None
            }
        });
        match target {
            None => {
                if sys.remove(&part).is_err() && sys.exists(&part) {
                    failed += 1;
                }
            }
            Some(target) => match files::name_it(sys, &part, &folder.join(target)) {
                Ok(()) => {}
                // The file is there already: the same bytes, and the part is the one more.
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && same_file_hash(sys, &folder.join(target), hash) => {
                    let _ = sys.remove(&part);
                }
                Err(_) => failed += 1,
            },
        }
    }
    Some(failed)
}

fn same_file_hash(sys: &dyn System, path: &Path, hash: [u8; 32]) -> bool {
    sys.open(path).and_then(|mut f| files::hash_of(&mut f)).is_ok_and(|h| h == hash)
}

/// The recovery at a start, once the records can be asked. The clean-up and an export are never at work
/// together: an export is told `wrong_state` and an update waits while this runs.
pub fn recover(intake: &Arc<Intake>, exporter: &Arc<Exporter>) {
    if intake.export_places().1.is_empty() {
        return;
    }
    {
        let mut run = locked(&exporter.run);
        if run.running {
            return;
        }
        run.running = true;
    }
    intake.set_exporting(true);
    let _busy = Busy { exporter: Arc::clone(exporter), intake: Arc::clone(intake) };
    while !intake.shared.desk.ready() {
        std::thread::sleep(Duration::from_millis(100));
    }
    exporter.clean_notes(intake);
}

/// Starts the recovery on a thread of its own, which waits until the records are open, so that
/// opening them is not held up.
pub fn recover_when_open(open: &crate::intake_commands::Open, exporter: &Arc<Exporter>) {
    let (open, exporter) = (Arc::clone(open), Arc::clone(exporter));
    std::thread::spawn(move || loop {
        if let Some(intake) = open.get() {
            recover(intake, &exporter);
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    });
}
