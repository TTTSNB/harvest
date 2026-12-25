//! The numbers a paper or an export was once given, carried from one set of records to another so
//! that none is given twice (W3-help section 5, W3-export 5.1 and 7.3).
//!
//! A number may be with his accountant. So it goes along when he starts over, goes back, or
//! restores an older backup, and a set of records that cannot know the highest number leaps over
//! what may have been given (`restore_into`). Nothing of his answers is carried but the one
//! setting that must not fall unseen, how sure HARVEST must be.
use super::{
    answer_change, said, undo_change,
    build::{refused_change, Answer, BuildError, Built, Context, Decision, File, Refused, Undo},
    facts,
    ids::DocumentId,
    lit, place,
    view::View,
    vocab::{self, class},
    work::Work,
    ExportKept, Model, QueryError,
};
use std::collections::{BTreeMap, BTreeSet};

/// How far a set of records leaps over the numbers that may have been given where it cannot see.
/// Few exports are made in a day: a thousand is more than can have been given since a backup.
pub const LEAP: i64 = 1_000;

/// A file as one set of records knows it: what is needed to name it again, and its number.
#[derive(Clone, PartialEq, Eq)]
pub struct CarriedFile {
    pub sha256: [u8; 32],
    pub name: String,
    pub added: i64,
    pub bytes: u64,
    pub media_type: String,
    pub pages: Option<u32>,
    /// Given when it first went into an export, never changed.
    pub number: Option<u32>,
    /// The reader did not come back from it, by this version of the reader.
    pub stopped: bool,
}

/// What one set of records says that no other may contradict. Names stay out of `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Carried {
    pub files: Vec<CarriedFile>,
    /// Every export ever stored, an undone one's too, without its figures.
    pub exports: Vec<ExportKept>,
    /// How sure HARVEST must be before it files by itself: 90, 95, 99 or 100.
    pub certainty: u8,
    /// The floor of the set: no number at or below it is given.
    pub above: i64,
}

impl std::fmt::Debug for Carried {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Carried({} files, {} exports, above {})", self.files.len(), self.exports.len(), self.above)
    }
}

/// Whether the certainty goes along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sure {
    /// A restore: his answers are those of the backup, but for the numbers.
    Not,
    /// Going back: his setting of now, when it is not the one of the set he goes to.
    IfDiffers,
    /// Starting over: always written, so that the new journal is never empty. One of no rows
    /// counts as the beginning of every other (`head_at(0)`).
    Always,
}

/// Something could not be carried. Nothing of it is kept but a word: no name or number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BringError(pub &'static str);

fn built(_: BuildError) -> BringError {
    BringError("a change could not be built")
}
fn whole<T>(found: Option<T>) -> Result<T, QueryError> {
    found.ok_or(QueryError::Damaged("a file is not whole"))
}
fn wrote<E>(_: E) -> BringError {
    BringError("a change could not be written")
}
fn read(_: impl std::fmt::Debug) -> BringError {
    BringError("the records could not be read")
}

impl Carried {
    /// What these records carry.
    ///
    /// # Errors
    /// The records could not be read, or a file or an export in them is not whole.
    pub fn of(m: &Model) -> Result<Carried, QueryError> {
        let v = View(m.records().store(), None);
        let stopped_name = Refused::Stopped.name();
        let mut files = vec![];
        for node in v.all_of(class::DOCUMENT)? {
            let id = DocumentId::parse(node.as_str()).ok_or(QueryError::Damaged("a file's name is not in its form"))?;
            let added = whole(v.object(&node, vocab::ADDED_AT)?.and_then(|t| lit::read_time(&t)))?.0;
            let bytes = u64::try_from(whole(v.int(&node, vocab::BYTE_COUNT)?)?).map_err(|_| QueryError::Damaged("a size is out of range"))?;
            let pages = v.int(&node, vocab::PAGE_COUNT)?.map(|p| u32::try_from(p).map_err(|_| QueryError::Damaged("a page count is out of range"))).transpose()?;
            let number = v.int(&node, vocab::PAPER_NUMBER)?.map(|n| u32::try_from(n).map_err(|_| QueryError::Damaged("a number is out of range"))).transpose()?;
            let mut stopped = false;
            for reading in facts::readings(v, &node)? {
                let by_this = v.int(&reading, vocab::READER_VERSION)?.is_some_and(|n| n >= i64::from(m.reader_version));
                stopped |= by_this && v.text(&reading, vocab::REFUSAL)?.as_deref() == Some(stopped_name.as_str());
            }
            files.push(CarriedFile {
                sha256: id.sha256(),
                name: whole(v.text(&node, vocab::FILE_NAME)?)?,
                added,
                bytes,
                media_type: whole(v.text(&node, vocab::MEDIA_TYPE)?)?,
                pages,
                number,
                stopped,
            });
        }
        files.sort_by_key(|f| f.sha256);
        let exports = said::exports_ever(v)?.into_iter().map(|k| ExportKept { figures: vec![], ..k }).collect();
        Ok(Carried { files, exports, certainty: m.answers()?.certainty, above: m.numbers_above()? })
    }

    /// Whether a restore (`Sure::Not`) of these into `target` could write anything. A little more than it does:
    /// a number that stays where it is counts too.
    pub fn adds_to(&self, target: &Carried) -> bool {
        let held: BTreeMap<[u8; 32], Option<u32>> = target.files.iter().map(|f| (f.sha256, f.number)).collect();
        let files = self.files.iter().any(|f| f.stopped || (f.number.is_some() && held.get(&f.sha256).is_none_or(|n| *n != f.number)));
        let exports = self.exports.iter().any(|e| !target.exports.iter().any(|t| (t.year, t.number) == (e.year, e.number)));
        files || exports || self.above > target.above
    }

    /// The highest number these records show or promise: of a paper, an export of any year, or
    /// their floor.
    pub fn highest(&self) -> i64 {
        let papers = self.files.iter().filter_map(|f| f.number).max().map_or(0, i64::from);
        let exports = self.exports.iter().map(|e| i64::from(e.number)).max().unwrap_or(0);
        papers.max(exports).max(self.above)
    }
}

impl Model {
    /// The floor of the numbers: none at or below it is given.
    ///
    /// # Errors
    /// The records could not be read.
    pub fn numbers_above(&self) -> Result<i64, QueryError> {
        Ok(View(self.records().store(), None).int(&place::records_node(), vocab::NUMBERS_ABOVE)?.unwrap_or(0))
    }

    /// The highest number of a paper or an export of any year, or the floor.
    ///
    /// # Errors
    /// The records could not be read.
    pub fn highest_number(&self) -> Result<i64, QueryError> {
        let papers = self.paper_numbers()?.into_values().max().map_or(0, i64::from);
        let exports = said::exports_ever(View(self.records().store(), None))?.iter().map(|e| i64::from(e.number)).max().unwrap_or(0);
        Ok(papers.max(exports).max(self.numbers_above()?))
    }
}

/// The files these records lack, and the numbers they lack, in one change. The number returned is
/// the highest that could not be placed because its file has another here: it is not held by
/// anyone here, so the floor has to keep it.
fn files_change(m: &Model, from: &Carried, all: bool) -> Result<(Option<Built>, i64), BuildError> {
    let mut work = Work::new(m)?;
    let mut held: BTreeSet<i64> = BTreeSet::new();
    {
        let v = work.view();
        for node in v.all_of(class::DOCUMENT)? {
            held.extend(v.int(&node, vocab::PAPER_NUMBER)?);
        }
    }
    let mut unplaced = 0;
    for file in &from.files {
        let node = DocumentId::of(&file.sha256).node();
        let there = work.view().is_a(&node, class::DOCUMENT)?;
        // A restore brings only what must not be lost: a file with a number. The others are as he left them.
        if !there && !all && file.number.is_none() {
            continue;
        }
        if !there {
            work.typed(&node, class::DOCUMENT)?;
            work.state(&node, vocab::FILE_NAME, lit::text(&file.name))?;
            work.state(&node, vocab::ADDED_AT, lit::time(lit::Time(file.added)))?;
            work.state(&node, vocab::BYTE_COUNT, lit::int(i64::try_from(file.bytes).map_err(|_| BuildError::TooLarge)?))?;
            work.state(&node, vocab::MEDIA_TYPE, lit::text(&file.media_type))?;
            if let Some(pages) = file.pages {
                work.state(&node, vocab::PAGE_COUNT, lit::int(pages.into()))?;
            }
        }
        let Some(number) = file.number.map(i64::from) else { continue };
        let own = if there { work.view().int(&node, vocab::PAPER_NUMBER)? } else { None };
        match own {
            Some(own) if own == number => {}
            // The file has a number here, and it never changes: the other one is kept by the floor.
            Some(_) => unplaced = unplaced.max(number),
            // Another file has it here: the one that is there stands, and the number stays taken.
            None if held.contains(&number) => {}
            None => {
                work.state(&node, vocab::PAPER_NUMBER, lit::int(number))?;
                held.insert(number);
            }
        }
    }
    let change = work.finish();
    let nothing = change.change.add.is_empty() && change.change.remove.is_empty();
    Ok(((!nothing).then_some(change), unplaced))
}

/// Raises the floor to `to`, never lowers it.
fn raise_floor(m: &mut Model, to: i64) -> Result<(), BringError> {
    if to <= m.numbers_above().map_err(read)? {
        return Ok(());
    }
    let change = {
        let mut work = Work::new(m).map_err(built)?;
        work.set(&place::records_node(), vocab::NUMBERS_ABOVE, vec![lit::int(to).into()]).map_err(read)?;
        work.finish()
    };
    m.commit(change).map(drop).map_err(wrote)
}

/// Adds to these records what they lack of what `from` carries: the files (for a restore, `Sure::Not`, only those with a number), their numbers, and each
/// export that is not here, **followed by its undo**, so that it keeps its number and counts for
/// nothing. A number that is held here already stands, and the other file gets a new one at its
/// next export; a number that cannot be placed raises the floor above it. What is here is never
/// changed. Several commits, each whole; the caller says what a stop between them means.
///
/// # Errors
/// A change was refused or could not be written. What was written before stays.
pub fn bring(m: &mut Model, from: &Carried, sure: Sure, cx: &mut Context) -> Result<(), BringError> {
    let (change, unplaced) = files_change(m, from, sure != Sure::Not).map_err(built)?;
    if let Some(change) = change {
        m.commit(change).map_err(wrote)?;
    }
    // A file the reader did not come back from stays set aside, or it would close the app again.
    for file in from.files.iter().filter(|f| f.stopped) {
        let named = File { sha256: file.sha256, name: &file.name, bytes: file.bytes, media_type: &file.media_type, pages: file.pages };
        if let Some(change) = refused_change(m, &named, Refused::Stopped, cx).map_err(built)? {
            m.commit(change).map_err(wrote)?;
        }
    }
    for kept in &from.exports {
        let held = said::exports_ever(View(m.records().store(), None)).map_err(read)?.iter().any(|e| (e.year, e.number) == (kept.year, kept.number));
        if held {
            continue;
        }
        let said = ExportKept { figures: vec![], ..kept.clone() };
        let change = answer_change(m, &[Answer { decision: Decision::Export(said), reason: None }], cx).map_err(built)?;
        let ids = change.answers.clone();
        m.commit(change).map_err(wrote)?;
        let undo = undo_change(m, Undo::Answers(&ids), cx).map_err(built)?;
        m.commit(undo).map_err(wrote)?;
    }
    if sure != Sure::Not && (sure == Sure::Always || m.answers().map_err(read)?.certainty != from.certainty) {
        let change = answer_change(m, &[Answer { decision: Decision::Certainty(from.certainty), reason: None }], cx).map_err(built)?;
        m.commit(change).map_err(wrote)?;
    }
    raise_floor(m, unplaced.max(from.above))
}

/// Brings into the records of a restore what the records here and the newer files of the backup
/// carry. A source that could not be read (`None`) is one whose numbers cannot be known, and so is
/// a bringing that failed: then the numbers **leap** over everything known, by `LEAP`. So a
/// restore never fails for numbers, and no number is given twice, but where a source is unknown a
/// gap opens that means nothing (W3-export 5.1). `false`: it leapt.
pub fn restore_into(m: &mut Model, sources: &[Option<Carried>], cx: &mut Context) -> bool {
    let (mut whole, mut seen) = (true, 0);
    for source in sources {
        match source {
            Some(carried) => {
                seen = seen.max(carried.highest());
                whole &= bring(m, carried, Sure::Not, cx).is_ok();
            }
            None => whole = false,
        }
    }
    if !whole {
        let known = m.highest_number().unwrap_or(0).max(seen);
        // If even this cannot be written, the restore goes on: nothing else can be done here.
        let _ = raise_floor(m, known.saturating_add(LEAP));
    }
    whole
}
