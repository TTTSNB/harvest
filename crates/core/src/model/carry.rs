//! The numbers a paper or an export was once given, so that none is given twice (W3-help section
//! 5, W3-export 5.1 and 7.3).
//!
//! A number may be with his accountant. When he starts over or goes back, the papers, the exports
//! (undone) and the floors of the records he leaves go into the others: `bring`. A restore gives
//! back what the backup held and nothing else, and only raises the two floors over the highest
//! number known; where that cannot be known, the floors leap: `restore_into`. Nothing of his
//! answers is carried but the one setting that must not fall unseen, how sure HARVEST must be.
use super::{
    answer,
    build::{refused_change, Answer, BuildError, Built, Context, Decision, File, Refused, Undo},
    facts,
    ids::{AnswerId, DocumentId},
    lit, place, said,
    view::View,
    vocab::{self, class},
    work::Work,
    ExportKept, Model, QueryError,
};
use crate::graph::Records;
use std::collections::{BTreeMap, BTreeSet};

/// How far the papers leap over what may have been given where a set of records cannot see.
/// Few papers are numbered between two backups: a thousand is more than can have been.
pub const LEAP: i64 = 1_000;
/// And the exports, of which a year has a handful.
pub const LEAP_EXPORTS: i64 = 20;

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

/// What one set of records says that no other may contradict, for starting over and going back.
/// Names stay out of `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Carried {
    pub files: Vec<CarriedFile>,
    /// Every export ever stored, an undone one's too, without its figures.
    pub exports: Vec<ExportKept>,
    /// How sure HARVEST must be before it files by itself: 90, 95, 99 or 100.
    pub certainty: u8,
    /// No paper is given a number at or below this one.
    pub papers_above: i64,
    /// No export of any year is.
    pub exports_above: i64,
}

impl std::fmt::Debug for Carried {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Carried({} files, {} exports, above {} and {})", self.files.len(), self.exports.len(), self.papers_above, self.exports_above)
    }
}

/// Whether the certainty goes along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sure {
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
/// What `BringError` says when the disk has no room: the exchange tells him so.
pub const NO_ROOM: &str = "there is no room to write";
fn wrote(e: super::WriteError) -> BringError {
    use crate::journal::Error::Storage;
    match e {
        super::WriteError::Journal(Storage(ref s)) if s.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull) => BringError(NO_ROOM),
        _ => BringError("a change could not be written"),
    }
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
        Ok(Carried { files, exports, certainty: m.answers()?.certainty, papers_above: m.papers_above()?, exports_above: m.exports_above()? })
    }
}

/// Where a start over looks for what he said, class by class: in which of the numbers `Cleared` gives it, or that it
/// stays (a kind of the records that is no answer of his, or one that is carried). A class that is in no row does not
/// compile into the test that holds this list to `vocab::class::ALL`: whoever adds one has to decide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Sorted,
    Rules,
    Categories,
    Accounts,
    /// The fifth number: what is cleared and no number above counts.
    Other,
    /// Only a thing an answer of his names, such as a company: it counts through that answer.
    Through,
    Stays,
}
pub const KINDS: [(&str, Kind); 36] = [
    ("Document", Kind::Stays), ("Reading", Kind::Stays), ("Statement", Kind::Stays), ("Line", Kind::Stays), ("Value", Kind::Stays),
    ("Account", Kind::Accounts), ("Category", Kind::Categories), ("Transaction", Kind::Stays), ("Part", Kind::Stays),
    // The class of every answer: each answer is of a class of its own as well, and that one decides.
    ("Answer", Kind::Stays),
    ("Filing", Kind::Sorted), ("Override", Kind::Other), ("Pairing", Kind::Other), ("AccountChoice", Kind::Accounts),
    ("Replacement", Kind::Other), ("Removal", Kind::Other),
    // An undo takes an answer back; it is not one more.
    ("Undo", Kind::Stays),
    ("Acceptance", Kind::Other), ("NotAccount", Kind::Other), ("Party", Kind::Through), ("OwnTaxReturn", Kind::Other),
    ("Ownership", Kind::Accounts), ("PaidFrom", Kind::Accounts), ("Always", Kind::Rules), ("Join", Kind::Other), ("SameMoney", Kind::Other),
    ("NotSame", Kind::Other), ("NotJoined", Kind::Other), ("NoStatement", Kind::Other), ("FilesFromHistory", Kind::Other),
    // How sure HARVEST must be is carried, so it is not cleared.
    ("Certainty", Kind::Stays),
    ("PastBook", Kind::Other), ("Heading", Kind::Other), ("AskAgain", Kind::Other), ("Export", Kind::Other),
    ("Figure", Kind::Stays),
];

/// What starting over clears, counted in his words: the payments he sorted, his rules, his categories, and the
/// accounts he said something about. Counted before he is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cleared {
    pub sorted: u32,
    pub rules: u32,
    pub categories: u32,
    pub accounts: u32,
    /// Everything else he said that clearing takes away and no number above counts: how many answers.
    pub other: u32,
}

/// His answers of the kinds that no number counts, as they stand: the live ones that have his hand behind them.
fn others(v: View<'_>) -> Result<usize, QueryError> {
    let mut found = 0;
    for (name, _) in KINDS.iter().filter(|(_, kind)| *kind == Kind::Other) {
        let class = format!("{}{name}", vocab::H);
        for node in v.all_of(&class)? {
            if v.text(&node, vocab::BY)?.as_deref() == Some("owner") && v.live(&node)? {
                found += 1;
            }
        }
    }
    Ok(found)
}

impl Cleared {
    /// Nothing he answered: there is nothing to clear.
    pub fn is_none(&self) -> bool {
        *self == Cleared::default()
    }

    /// # Errors
    /// The records could not be read.
    pub fn of(m: &Model) -> Result<Cleared, QueryError> {
        let v = View(m.records().store(), None);
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        // A payment is sorted while a filing of his is in force on it: a filing that was changed or taken back
        // is not one more, and a split is one. A payment whose paper is gone is not shown, so not counted.
        let (mut sorted, mut other) = (0, 0usize);
        for tx in v.all_of(class::TRANSACTION)? {
            if v.node(&tx, vocab::FILING)?.is_some() {
                // A payment whose paper is gone is not shown: its filing is one more of his answers that goes.
                if v.text(&tx, vocab::HELD)?.as_deref() == Some("no-source") { other += 1 } else { sorted += 1 }
            }
        }
        // Reading a statement makes an account of its own, which is no answer. What he said of one is: whose it is,
        // who paid it, the paper he put on it, or his name for it. Only what still holds.
        let mut accounts: BTreeSet<String> = BTreeSet::new();
        let said = m.answers()?;
        accounts.extend(said.owned.iter().map(|o| o.account.as_str().to_owned()));
        accounts.extend(said.paid_from.iter().filter_map(|p| p.about.as_ref().ok()).map(|a| a.as_str().to_owned()));
        for node in v.all_of(class::ACCOUNT)? {
            if v.text(&node, vocab::LABEL)?.is_some() {
                accounts.insert(node.as_str().to_owned());
            }
        }
        for document in v.all_of(class::DOCUMENT)? {
            if let Some(choice) = v.winner(&document, class::ACCOUNT_CHOICE)? {
                if v.text(&choice, vocab::BY)?.as_deref() == Some("owner") {
                    accounts.extend(v.node(&choice, vocab::TO)?.map(|a| a.as_str().to_owned()));
                }
            }
        }
        Ok(Cleared {
            sorted,
            rules: count(said.rules.len()),
            // Categories are all his own: the program brings none.
            categories: count(v.all_of(class::CATEGORY)?.len()),
            accounts: count(accounts.len()),
            other: count(other + others(v)?),
        })
    }
}

/// The highest numbers of a set of records, and nothing else: what a restore has to know of the
/// records here and of every newer file of the backup.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Numbers {
    /// The highest number a paper has.
    pub papers: i64,
    pub papers_above: i64,
    /// The highest number of an export, by year.
    pub exports: BTreeMap<i32, i64>,
    pub exports_above: i64,
}

impl Numbers {
    /// # Errors
    /// The records could not be read, or an export in them is not whole.
    pub fn of(m: &Model) -> Result<Numbers, QueryError> {
        Numbers::of_records(m.records())
    }

    /// The same without a model: the graph alone is enough, and building the rest is not asked.
    ///
    /// # Errors
    /// The records could not be read, or an export in them is not whole.
    pub fn of_records(records: &Records) -> Result<Numbers, QueryError> {
        let v = View(records.store(), None);
        let mut papers = 0;
        for node in v.all_of(class::DOCUMENT)? {
            papers = papers.max(v.int(&node, vocab::PAPER_NUMBER)?.unwrap_or(0));
        }
        let mut exports: BTreeMap<i32, i64> = BTreeMap::new();
        for node in v.all_of(class::EXPORT)? {
            let year = i32::try_from(whole(v.int(&node, vocab::YEAR)?)?).map_err(|_| QueryError::Damaged("a year is out of range"))?;
            let number = whole(v.int(&node, vocab::EXPORT_NUMBER)?)?;
            let held = exports.entry(year).or_insert(0);
            *held = (*held).max(number);
        }
        let floor = |p: &str| -> Result<i64, QueryError> { Ok(v.int(&place::records_node(), p)?.unwrap_or(0)) };
        Ok(Numbers { papers, papers_above: floor(vocab::PAPERS_ABOVE)?, exports, exports_above: floor(vocab::EXPORTS_ABOVE)? })
    }

    /// The highest number that is not to be given again to a paper.
    pub fn highest_paper(&self) -> i64 {
        self.papers.max(self.papers_above)
    }
    /// The same for the exports of any year.
    pub fn highest_export(&self) -> i64 {
        self.exports.values().copied().max().unwrap_or(0).max(self.exports_above)
    }
    /// The highest number that is not to be given again to an export of this year.
    fn highest_export_of(&self, year: i32) -> i64 {
        self.exports.get(&year).copied().unwrap_or(0).max(self.exports_above)
    }
}

impl Model {
    /// The floor of the paper numbers: none at or below it is given.
    ///
    /// # Errors
    /// The records could not be read.
    pub fn papers_above(&self) -> Result<i64, QueryError> {
        Ok(View(self.records().store(), None).int(&place::records_node(), vocab::PAPERS_ABOVE)?.unwrap_or(0))
    }
    /// The floor of the export numbers, of every year.
    ///
    /// # Errors
    /// The records could not be read.
    pub fn exports_above(&self) -> Result<i64, QueryError> {
        Ok(View(self.records().store(), None).int(&place::records_node(), vocab::EXPORTS_ABOVE)?.unwrap_or(0))
    }
}

/// The files these records lack, and the numbers they lack, in one change. The number returned is
/// the highest that could not be placed because its file has another here: it is not held by
/// anyone here, so the floor has to keep it.
fn files_change(m: &Model, from: &Carried) -> Result<(Option<Built>, i64), BuildError> {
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

/// An export that is not here, and its undo, in one change: a stop leaves both or neither.
fn export_change(m: &Model, kept: &ExportKept, cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    let said = ExportKept { figures: vec![], ..kept.clone() };
    answer::answers(&mut work, cx, &[Answer { decision: Decision::Export(said), reason: None }])?;
    let ids: Vec<AnswerId> = work.answered().iter().filter_map(|n| AnswerId::parse(n.as_str())).collect();
    answer::undo(&mut work, cx, Undo::Answers(&ids), true)?;
    Ok(work.finish())
}

/// The floors raised to these, each only if it is higher than it is, in one change.
///
/// # Errors
/// The change was refused or could not be written. Nothing is written then.
pub fn apply_floors(m: &mut Model, papers: Option<i64>, exports: Option<i64>) -> Result<(), BringError> {
    let (now_papers, now_exports) = (m.papers_above().map_err(read)?, m.exports_above().map_err(read)?);
    let papers = papers.filter(|to| *to > now_papers);
    let exports = exports.filter(|to| *to > now_exports);
    if papers.is_none() && exports.is_none() {
        return Ok(());
    }
    let change = {
        let mut work = Work::new(m).map_err(built)?;
        for (term, to) in [(vocab::PAPERS_ABOVE, papers), (vocab::EXPORTS_ABOVE, exports)] {
            if let Some(to) = to {
                work.set(&place::records_node(), term, vec![lit::int(to).into()]).map_err(read)?;
            }
        }
        work.finish()
    };
    m.commit(change).map(drop).map_err(wrote)
}

/// Adds to these records what they lack of what `from` carries: the files, their numbers, each
/// export that is not here **with its undo** (one change), so that it keeps its number and counts
/// for nothing, and the floors. A number that is held here already stands, and the other file
/// gets a new one at its next export; a number that cannot be placed raises the floor above it.
/// What is here is never changed. Several commits, each whole.
///
/// This is for starting over and going back. A restore does not bring papers or exports.
///
/// # Errors
/// A change was refused or could not be written. What was written before stays.
pub fn bring(m: &mut Model, from: &Carried, sure: Sure, cx: &mut Context) -> Result<(), BringError> {
    let (change, unplaced) = files_change(m, from).map_err(built)?;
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
        if !held {
            let change = export_change(m, kept, cx).map_err(built)?;
            m.commit(change).map_err(wrote)?;
        }
    }
    if sure == Sure::Always || m.answers().map_err(read)?.certainty != from.certainty {
        let change = super::answer_change(m, &[Answer { decision: Decision::Certainty(from.certainty), reason: None }], cx).map_err(built)?;
        m.commit(change).map_err(wrote)?;
    }
    apply_floors(m, Some(unplaced.max(from.papers_above)), Some(from.exports_above))
}

/// What a restore has to write: the floors, and whether they leapt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub papers: Option<i64>,
    pub exports: Option<i64>,
    /// The number the next new paper gets, when the floors leapt because a source could not be
    /// known. A mere raise says nothing.
    pub leapt: Option<i64>,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.papers.is_none() && self.exports.is_none()
    }
}

/// What the restored records (`target`) must be told of the numbers given elsewhere. A restore
/// brings no paper and no export: it gives back what the backup held. It only raises the floors
/// over the highest number known, and only if the restored records would otherwise give out a
/// number at or under it. Where a source could not be read (`None`), the numbers given there are
/// not known: the floors leap, the papers by `LEAP`, the exports by `LEAP_EXPORTS`. Gaps mean
/// nothing (W3-export 5.1).
pub fn restore_floors(target: &Numbers, sources: &[Option<Numbers>]) -> Plan {
    let known: Vec<&Numbers> = sources.iter().flatten().collect();
    let highest = |of: &dyn Fn(&Numbers) -> i64| known.iter().map(|n| of(n)).max().unwrap_or(0);
    let (papers, exports) = (highest(&Numbers::highest_paper), highest(&Numbers::highest_export));
    if known.len() < sources.len() {
        let (papers, exports) = (papers.max(target.highest_paper()) + LEAP, exports.max(target.highest_export()) + LEAP_EXPORTS);
        return Plan { papers: Some(papers), exports: Some(exports), leapt: Some(papers + 1) };
    }
    let papers_needed = papers > target.highest_paper();
    let exports_needed = exports > target.highest_export() || known.iter().any(|s| s.exports.iter().any(|(year, n)| *n > target.highest_export_of(*year)));
    Plan { papers: papers_needed.then_some(papers), exports: exports_needed.then_some(exports), leapt: None }
}

/// `restore_floors` for these records, written.
///
/// # Errors
/// The records could not be read or the floors not written.
pub fn restore_into(m: &mut Model, sources: &[Option<Numbers>]) -> Result<Plan, BringError> {
    let plan = restore_floors(&Numbers::of(m).map_err(read)?, sources);
    apply_floors(m, plan.papers, plan.exports)?;
    Ok(plan)
}
