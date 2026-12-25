//! The reader: one stored document at a time, through `Pages` and `read()`. Nothing else here
//! opens a PDF. A file that crashes or holds the reader is set aside: a started-mark is kept
//! while a read is in hand, and a document started twice without an outcome is not started again.
use super::{locked, other_years, settings::{Chosen, Noted}, write, Code, Failure, Shared};
use harvest_core::{
    docs::{DocError, Small},
    kind,
    model::{self, ids::{AccountId, DocumentId}, BuildError, Model, Refused, State},
    pdf::{Engine, Page, PdfError},
    read::{self, book::{self, Book, BookError}, Reading},
};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet, VecDeque}, panic::{catch_unwind, AssertUnwindSafe}, sync::{atomic::Ordering, Arc}};

/// A read that lasts longer counts as both starts.
pub const LONGEST: i64 = 60;
/// The refusals that ask him something; each is tried again once something has changed.
pub const QUESTIONS: [&str; 6] = ["not-proven", "which-account", "may-repeat", "report-disagrees", "replaces-statement", "overlaps-statement"];

pub trait Pages {
    fn pages(&self, pdf: &[u8]) -> Result<Vec<Page>, PdfError>;
    /// `false`: nothing can be read, and nothing is to be said against any file.
    fn works(&self) -> bool { true }
    /// See `Engine::picture`. A stand-in that only reads has no page to draw.
    fn picture(&self, _: &[u8], _: u32, _: u32) -> Result<Option<Vec<u8>>, PdfError> { Ok(None) }
    /// A workbook's rows. It needs no library, so only a stand-in changes it: to fail or to wait
    /// where the real reader cannot be made to.
    fn book(&self, bytes: &[u8]) -> Result<Book, BookError> { read::book::read(bytes) }
}
/// The PDF library as the installed app has it. One that did not load reads nothing.
pub struct Pdfium(Option<Engine>);
impl Pdfium {
    pub fn load(library: &std::path::Path) -> Pdfium { Pdfium(Engine::load(library).ok()) }
}
impl Pages for Pdfium {
    fn pages(&self, pdf: &[u8]) -> Result<Vec<Page>, PdfError> {
        self.0.as_ref().map_or(Err(PdfError::Damaged), |engine| engine.pages(pdf))
    }
    fn works(&self) -> bool { self.0.is_some() }
    fn picture(&self, pdf: &[u8], page: u32, width: u32) -> Result<Option<Vec<u8>>, PdfError> {
        self.0.as_ref().map_or(Err(PdfError::Damaged), |engine| engine.picture(pdf, page, width))
    }
}
impl Pages for Engine {
    fn pages(&self, pdf: &[u8]) -> Result<Vec<Page>, PdfError> { Engine::pages(self, pdf) }
    fn picture(&self, pdf: &[u8], page: u32, width: u32) -> Result<Option<Vec<u8>>, PdfError> {
        Engine::picture(self, pdf, page, width)
    }
}

/// What reads a kind of file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum With { Pdf, Table, Book }
/// The one place that says which reader takes a stored file; a new reader is added here.
pub fn reader_for(media_type: &str) -> Option<With> {
    match media_type {
        "application/pdf" => Some(With::Pdf),
        "text/csv" => Some(With::Table),
        kind::WORKBOOK | kind::OLD_OFFICE => Some(With::Book),
        _ => None,
    }
}

/// The pages of a PDF, counted, and what its reader made of them; a table has none.
type Outcome = Result<(Option<u32>, Result<Reading, read::Refusal>), PdfError>;
pub(super) fn read_of(pages: &dyn Pages, media_type: &str, bytes: &[u8]) -> Outcome {
    if reader_for(media_type) == Some(With::Table) { return Ok((None, read::read_table(bytes))); }
    pages.pages(bytes).map(|p| (u32::try_from(p.len()).ok(), read::read(&p)))
}

/// What a workbook came to: why it is stored as it is, and its rows where it teaches something
/// (only a workbook of a past year does). The reader of workbooks is the same as for any other file;
/// it differs in what it hands over.
fn book_of(pages: &dyn Pages, bytes: &[u8]) -> (Refused, Option<Arc<Book>>) {
    match pages.book(bytes) {
        Ok(book) => (Refused::Book(book.outcome), (book.outcome == book::Outcome::Past).then(|| Arc::new(book))),
        Err(BookError::Old) => (Refused::Book(book::Outcome::Old), None),
        Err(BookError::Damaged) => (Refused::Book(book::Outcome::Damaged), None),
        Err(BookError::TooLarge) => (Refused::Book(book::Outcome::TooLarge), None),
        Err(BookError::Resaved) => (Refused::Reader(read::Refusal::Resaved), None),
    }
}

/// The read in hand.
pub struct InHand {
    document: [u8; 32],
    version: u32,
    since: i64,
    stuck: bool,
}
impl InHand {
    /// A read by this reader that starts now.
    pub fn begun(document: [u8; 32], since: i64) -> InHand { InHand { document, version: read::VERSION, since, stuck: false } }
}
/// How long until a stored file that could not be opened is tried again.
const AGAIN: i64 = 60;
#[derive(Serialize, Deserialize)]
struct Mark {
    document: [u8; 32],
    version: u32,
    starts: u8,
}

/// The queue is not stored: it is worked out from the records when it runs out.
pub struct Reader {
    /// The version whose readings count as done.
    pub version: u32,
    queue: VecDeque<[u8; 32]>,
    /// Documents there is nothing more to do with until the next start.
    passed: HashSet<[u8; 32]>,
    /// Documents whose sealed file could not be read, and when to try again.
    later: HashMap<[u8; 32], i64>,
    /// Which of the documents the queue was last filled from are workbooks.
    books: HashSet<[u8; 32]>,
    /// The last look found nothing left to read: every workbook has been read, or has failed in this run.
    settled: bool,
}
impl Default for Reader {
    fn default() -> Self {
        Reader { version: read::VERSION, queue: VecDeque::new(), passed: HashSet::new(), later: HashMap::new(), books: HashSet::new(), settled: false }
    }
}
impl Reader {
    /// One that counts readings by this version as done.
    #[cfg(test)]
    pub fn of(version: u32) -> Reader { Reader { version, ..Reader::default() } }
}

fn mark(shared: &Shared) -> Option<Mark> {
    // A mark that cannot be made out counts no start.
    serde_json::from_slice(&shared.docs.kept(Small::Reading).ok()??).ok()?
}
fn set_mark(shared: &Shared, mark: Option<&Mark>) -> Result<(), DocError> {
    shared.docs.keep(Small::Reading, &serde_json::to_vec(&mark).map_err(|_| DocError::Io)?)
}

/// The workbooks of past years, read by this version, whose rows are not yet in memory: they are
/// read again at each start, and their suggestions come when they are.
fn books_to_load(m: &Model, version: u32) -> Vec<[u8; 32]> {
    let past = |d: &model::Queued| {
        matches!(&d.state, State::Refused { name, .. } if name == book::Outcome::Past.name()) && d.read_by.is_some_and(|v| v >= version)
    };
    m.queue().iter().filter(|d| past(d)).map(|d| d.id.sha256()).collect()
}
/// What still needs reading, oldest first.
fn unread(m: &Model, version: u32) -> Vec<[u8; 32]> {
    let wanted = |d: &model::Queued| {
        reader_for(&d.media_type).is_some() && !matches!(d.state, State::Out(_)) && d.read_by.is_none_or(|v| v < version)
    };
    m.queue().iter().filter(|d| wanted(d)).map(|d| d.id.sha256()).collect()
}
/// The documents set aside with a question.
fn asking(m: &Model) -> Vec<[u8; 32]> {
    let asks = |s: &State| matches!(s, State::Refused { name, .. } if QUESTIONS.contains(&name.as_str()));
    m.queue().iter().filter(|d| asks(&d.state)).map(|d| d.id.sha256()).collect()
}

/// The question, or the fault, that a change that could not be built stands for.
pub(super) fn refusal_of(failure: Failure) -> Result<Refused, Failure> {
    Ok(match failure {
        Failure::Asked(e) => match e {
            BuildError::WhichAccount(_) => Refused::WhichAccount,
            BuildError::NotProven(_) => Refused::NotProven,
            BuildError::MayRepeat(_) => Refused::MayRepeat,
            BuildError::ReportDisagrees(_) => Refused::ReportDisagrees,
            BuildError::Replaces(other) => Refused::Replaces(other),
            // He is asked which of the two counts.
            BuildError::Overlaps(other) | BuildError::WouldConflict(other) => Refused::Overlaps(other),
            BuildError::Graph(_) | BuildError::Random => return Err(Failure::Broken),
            _ => Refused::Rule("NotBuilt"),
        },
        Failure::Rejected(rule) => Refused::Rule(rule),
        Failure::TooLarge => Refused::Reader(read::Refusal::TooLarge),
        other => return Err(other),
    })
}

/// The account a note stands for. `None`: it is that of another document, which is still to be
/// filed. A note of an account that is gone, or of the account of a file that will not be filed by
/// itself, counts for nothing: the file is asked about again. `papers` is the account of every
/// document in force; `first_waits`: a new account is still noted for the other one.
pub(super) fn account_of(m: &Model, papers: &HashMap<DocumentId, AccountId>, noted: &Noted, first_waits: bool) -> Option<model::Account> {
    Some(match noted {
        Noted::Account(model::Account::Existing(a)) if !papers.values().any(|held| held == a) => model::Account::ByRule,
        Noted::Account(account) => account.clone(),
        Noted::As(first) => match papers.get(first) {
            Some(a) => model::Account::Existing(a.clone()),
            None if first_waits && to_be_filed(m, first) => return None,
            None => model::Account::ByRule,
        },
    })
}

/// Whether a stored file will still be filed: it is unread, or he is being asked about it. One that
/// is left out, taken out, gone or set aside for good is not.
fn to_be_filed(m: &Model, d: &DocumentId) -> bool {
    match m.document(d) {
        Ok(model::State::Waiting) => true,
        Ok(model::State::Refused { name, .. }) => QUESTIONS.contains(&name.as_str()),
        _ => false,
    }
}

/// What he said of a file, and whether it waits for another file's new account.
pub(super) fn noted(shared: &Shared, sha256: &[u8; 32]) -> (Chosen, bool) {
    let (chosen, first) = {
        let seen = locked(&shared.seen);
        let chosen = seen.choice(sha256);
        let first = match &chosen.0 {
            Noted::As(first) if seen.new_for(&first.sha256()) => Some(first.sha256()),
            _ => None,
        };
        (chosen, first)
    };
    // A stored file that is not there any more will not be read.
    let waits = first.is_some_and(|d| !locked(&shared.missing).contains(&d));
    (chosen, waits)
}

/// How a read ended.
enum End {
    Reading(Box<Reading>),
    Refused(Refused),
    /// A workbook: why it is stored as it is, and the rows it gives the ledger.
    Book(Refused, Option<Arc<Book>>),
}

/// What the sealed file says of the document. The records keep the name they have.
struct Stored {
    sha256: [u8; 32],
    name: String,
    bytes: u64,
    media_type: &'static str,
}

/// Files the reading, or stores why not. One commit, and no look through the other documents.
fn record(shared: &Shared, stored: Stored, end: End, count: Option<u32>) -> Result<bool, Failure> {
    let (commit, now) = (shared.commit, shared.now());
    // What he has said of it holds after a restart too.
    let sha256 = stored.sha256;
    let ((noted, accepted), first_waits) = noted(shared, &sha256);
    let done = shared.desk.ask(move |m| {
        let file = model::File { sha256: stored.sha256, name: &stored.name, bytes: stored.bytes, media_type: stored.media_type, pages: count };
        let mut rows = None;
        let why = match end {
            End::Refused(why) => why,
            End::Book(why, book) => {
                rows = Some(book);
                why
            }
            End::Reading(reading) => match account_of(m, &m.paper_accounts(), &noted, first_waits) {
                // Once the other one is filed, this one is read again.
                None => Refused::WhichAccount,
                Some(account) => {
                let intake = model::Intake { file, reading: &reading, account, pairs: &[], accepted, click: None };
                match write(m, now, commit, |m, cx| model::statement_change(m, &intake, cx)) {
                    Ok(new) => {
                        let document = DocumentId::of(&stored.sha256);
                        let told = new.as_ref().and_then(|click| other_years(m, &document, click.as_ref()));
                        return Ok((new.is_some(), told));
                    }
                    Err(failure) => refusal_of(failure)?,
                }
                }
            },
        };
        let written = write(m, now, commit, |m, cx| model::refused_change(m, &file, why.clone(), cx)).map(|_| (false, None));
        // After its outcome, and whatever the ledger makes of it: the rows only suggest, so a workbook
        // that cannot be given to it is no fault of the records, and no figure waits for it.
        if let (Ok(_), Some(rows)) = (&written, rows) {
            let _ = m.set_book(DocumentId::of(&file.sha256), rows);
        }
        written
    });
    let done = done.unwrap_or(Err(Failure::Broken)).map(|(new, told)| {
        shared.tell(told);
        new
    });
    if done == Ok(true) {
        let mut seen = locked(&shared.seen);
        if seen.forget_choice(&sha256) { shared.save_seen(&seen); }
    }
    done
}

impl Reader {
    /// How many are still queued.
    pub fn pending(&self) -> usize { self.queue.len() }
    /// How many of them are workbooks.
    pub fn books_waiting(&self) -> usize { self.queue.iter().filter(|d| self.books.contains(*d)).count() }
    /// Nothing is left to read, and no workbook waits to be tried again.
    pub fn settled(&self) -> bool { self.settled && self.queue.is_empty() }

    /// The next document of the queue, filling it first if it has run out.
    fn next(&mut self, shared: &Shared) -> Option<[u8; 32]> {
        if self.queue.is_empty() {
            let version = self.version;
            // The workbooks of past years first: their rows are what the unread papers are then sorted by.
            let (mut found, books) = shared.desk.ask(move |m| {
                let mut found = books_to_load(m, version);
                found.extend(unread(m, version));
                let books = m.queue().iter().filter(|d| reader_for(&d.media_type) == Some(With::Book)).map(|d| d.id.sha256()).collect();
                (found, books)
            })?;
            self.books = books;
            let now = shared.now();
            found.retain(|d| !self.passed.contains(d) && !locked(&shared.missing).contains(d) && self.later.get(d).is_none_or(|at| *at <= now));
            // A round without him: something has changed since the questions were asked.
            if found.is_empty() && shared.changed.swap(false, Ordering::Relaxed) {
                found = shared.desk.ask(|m| asking(m))?;
                found.retain(|d| !locked(&shared.missing).contains(d));
            }
            self.queue = found.into();
            self.settled = self.queue.is_empty();
        }
        self.queue.pop_front()
    }

    /// Reads the next document. `false`: there is nothing to do, or nothing can be written.
    pub fn step(&mut self, shared: &Shared, pages: &dyn Pages) -> bool {
        self.settled = false;
        if shared.trouble().is_some() {
            return false;
        }
        let Some(document) = self.next(shared) else {
            shared.books_left.store(0, Ordering::Relaxed);
            return false;
        };
        // The one in hand is still to be read until it has been.
        let in_hand = u32::from(self.books.contains(&document));
        shared.books_left.store(u32::try_from(self.books_waiting()).unwrap_or(u32::MAX) + in_hand, Ordering::Relaxed);
        // Outside the worker: opening a document takes as long as it is large.
        let sealed = match shared.docs.get(&document) {
            Ok(sealed) => sealed,
            Err(e) => {
                // A missing one waits until it has been stored again.
                if matches!(e, DocError::Missing | DocError::Damaged) {
                    locked(&shared.missing).insert(document);
                } else {
                    self.later.insert(document, shared.now() + AGAIN);
                }
                return true;
            }
        };
        let bytes = sealed.bytes;
        *locked(&shared.in_hand) = Some(sealed.name.clone());
        let stored_name = sealed.name.clone();
        let stored = Stored { sha256: document, name: sealed.name, bytes: bytes.len() as u64, media_type: super::take::media_type(&stored_name, &bytes) };
        let starts = mark(shared).filter(|m| m.document == document && m.version == self.version).map_or(0, |m| m.starts);
        let (count, end) = if starts >= 2 {
            (None, End::Refused(Refused::Stopped))
        } else {
            // Before the read: a crash must find it there.
            if let Err(e) = set_mark(shared, Some(&Mark { document, version: self.version, starts: starts + 1 })) {
                if e == DocError::Full { shared.set_trouble(Some(Code::DiskFull)); }
                self.queue.push_front(document);
                return false;
            }
            *locked(&shared.reading) = Some(InHand { document, version: self.version, since: shared.now(), stuck: false });
            if reader_for(stored.media_type) == Some(With::Book) {
                match catch_unwind(AssertUnwindSafe(|| book_of(pages, &bytes))) {
                    Err(_) => (None, End::Refused(Refused::Stopped)),
                    Ok((why, rows)) => (None, End::Book(why, rows)),
                }
            } else {
                let read = catch_unwind(AssertUnwindSafe(|| read_of(pages, stored.media_type, &bytes)));
                match read {
                    Err(_) => (None, End::Refused(Refused::Stopped)),
                    Ok(Err(e)) => (None, End::Refused(Refused::Pdf(e))),
                    Ok(Ok((count, Err(e)))) => (count, End::Refused(Refused::Reader(e))),
                    Ok(Ok((count, Ok(reading)))) => (count, End::Reading(Box::new(reading))),
                }
            }
        };
        let done = record(shared, stored, end, count);
        *locked(&shared.in_hand) = None;
        *locked(&shared.reading) = None;
        shared.books_left.store(u32::try_from(self.books_waiting()).unwrap_or(u32::MAX), Ordering::Relaxed);
        // There is an outcome, so the start does not count, whether it could be written or not.
        let _ = set_mark(shared, None);
        match done {
            Ok(filed) => {
                if filed { shared.changed.store(true, Ordering::Relaxed); }
                // Nothing new to say of it: it is not taken up again in this run.
                self.passed.insert(document);
                true
            }
            Err(failure) => {
                shared.set_trouble(Some(if failure == Failure::Full { Code::DiskFull } else { Code::Io }));
                self.queue.push_front(document);
                false
            }
        }
    }
}

/// Whether the read in hand has lasted too long; then its mark says so.
pub fn stuck(shared: &Shared) -> bool {
    let mut hand = locked(&shared.reading);
    let Some(hand) = hand.as_mut() else { return false };
    if !hand.stuck && shared.now() - hand.since > LONGEST {
        let _ = set_mark(shared, Some(&Mark { document: hand.document, version: hand.version, starts: 2 }));
        hand.stuck = true;
    }
    hand.stuck
}
/// An ordinary close: the read in hand does not count, unless it is stuck.
pub fn close(shared: &Shared) {
    if locked(&shared.reading).as_ref().is_some_and(|h| !h.stuck) {
        let _ = set_mark(shared, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intake::Failure as F;
    use harvest_core::model::ids::DocumentId;

    #[test]
    fn what_stops_a_filing_is_the_question_it_asks() {
        let other = || DocumentId::of(&[1; 32]);
        let asked = |e| refusal_of(F::Asked(e));
        assert_eq!(asked(BuildError::WhichAccount(vec![])), Ok(Refused::WhichAccount));
        assert_eq!(asked(BuildError::MayRepeat(vec![])), Ok(Refused::MayRepeat));
        assert_eq!(asked(BuildError::ReportDisagrees(vec![])), Ok(Refused::ReportDisagrees));
        assert_eq!(asked(BuildError::Replaces(other())), Ok(Refused::Replaces(other())));
        assert_eq!(asked(BuildError::Overlaps(other())), Ok(Refused::Overlaps(other())));
        assert_eq!(asked(BuildError::WouldConflict(other())), Ok(Refused::Overlaps(other())));
        assert_eq!(asked(BuildError::TooLarge), Ok(Refused::Rule("NotBuilt")));
        assert_eq!(asked(BuildError::Graph("x".into())), Err(F::Broken));
        assert_eq!(asked(BuildError::Random), Err(F::Broken));
        assert_eq!(refusal_of(F::Rejected("OneFact")), Ok(Refused::Rule("OneFact")));
        assert_eq!(refusal_of(F::TooLarge), Ok(Refused::Reader(read::Refusal::TooLarge)));
        assert_eq!(refusal_of(F::Full), Err(F::Full));
    }
}
