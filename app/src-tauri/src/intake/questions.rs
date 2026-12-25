//! What he is asked, and what he answers, removes and takes back. What a question needs is not
//! stored: it is worked out by reading the document again.
use super::{settings::{Chosen, Noted}, engine::Intake, locked, other_years, read::{self, QUESTIONS}, write, Code, Failure};
use crate::filing;
use harvest_core::{
    docs::DocError,
    file::ledger,
    money::Money,
    model::{self, ids::{AccountId, ClickId, DocumentId, TransactionId}, Answer, BuildError, Current, Decision, Fact, Model, Pair, Queued, State, Undo, Which},
    read::{Date, Method, Reading},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{atomic::{AtomicBool, Ordering}, Arc, Condvar, Mutex, PoisonError},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AccountChoice {
    pub id: String,
    pub ending: Option<String>,
    /// The layout of the account's newest paper.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The name the papers print for the account. No layout read so far keeps one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub name: Option<String>,
    /// The first and last day of its papers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Charge {
    pub id: String,
    pub date: String,
    pub amount: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub text: Option<String>,
}
/// A charge the question is about: a line of the file, or one already held.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Asked {
    pub line: Option<u32>,
    pub charge: Option<String>,
    pub date: String,
    pub amount: String,
    /// The description printed on the paper, to tell two charges of one amount apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub text: Option<String>,
    /// What it may be one with; "its own" is always an answer.
    pub may_be: Vec<Charge>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Question {
    /// The document, or for a held charge the charge.
    pub id: String,
    pub code: Code,
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub name: String,
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub other: Option<String>,
    pub ending: Option<String>,
    pub files: u32,
    pub accounts: Option<Vec<AccountChoice>>,
    pub lines: Option<Vec<Asked>>,
    /// The exports it is about, each with what he must see to count it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch: Option<Vec<ListFile>>,
    /// For two accounts that look like one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub twin: Option<Box<Alike>>,
    /// Stands for the question as it was shown: an answer sends it back.
    pub ask: String,
    /// The document `other` names.
    #[serde(skip)]
    pub other_id: Option<String>,
}

/// What he is shown of two accounts that look like one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Alike {
    /// The files asked about, which are on the account `from`.
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub files: Vec<String>,
    pub from: AccountChoice,
    pub to: AccountChoice,
    /// Of the file's rows compared, how many are on the other account; for several files, together.
    pub same: u32,
    pub rows: u32,
    pub examples: Vec<[Charge; 2]>,
    /// The files of `to` on the same days, which name it where the two accounts read alike.
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub others: Vec<String>,
    /// How many files "yes" files again.
    pub moved: u32,
}
/// A payment one list shows and the other does not.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OnlyOne {
    pub date: String,
    pub amount: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub text: Option<String>,
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub file: String,
    pub charge: String,
    /// The rows of the other list that this one may be: "this is that payment".
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub may_be: Vec<Charge>,
}
/// What the document's panel says of payments that only this file shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OnlyHere {
    /// In the order of the paper.
    pub only: Vec<OnlyOne>,
    /// The files that cover the same days without them.
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub others: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListFile {
    pub id: String,
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub name: String,
    pub ask: String,
    /// Set for a list that prints no total: he says whether it is complete.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub complete: Option<Complete>,
}
/// The figures and both ends of a list, as he is shown them. No amount has a sign.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Complete {
    pub rows: u32,
    pub out: String,
    pub into: String,
    pub first: End,
    pub last: End,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct End {
    pub date: String,
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub text: String,
    pub amount: String,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FileReply {
    pub id: String,
    pub ask: String,
    /// For a list without a total: count it, or leave it out. One not sent is left for later.
    pub count: Option<bool>,
}

/// What stands for a question: what an answer would act on. The number of files is not part of
/// it, so that an intake that goes on does not make every answer late.
fn token(q: &Question) -> String {
    let said = serde_json::to_vec(&(q.code, &q.id, &q.other_id, &q.ending, &q.accounts, &q.lines)).unwrap_or_default();
    digest(&said)
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LineReply {
    pub line: Option<u32>,
    pub charge: Option<String>,
    /// The charge it is one with; none: a charge of its own.
    pub one: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    /// `new`, or an account.
    Account(String),
    /// This one replaces the other, or is left out.
    Replace(bool),
    Lines(Vec<LineReply>),
    /// For a held charge.
    One(Option<String>),
    /// For exports: the account of those he ticked, where it was asked, and his word on each.
    Files { account: Option<String>, files: Vec<FileReply> },
    /// Whether the two accounts are one.
    Same(bool),
}

/// What an answer, a removal or an undo gives.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Done {
    Click {
        click: Option<String>,
        /// What a removal or an undo changed, for each year.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        changed: Vec<filing::Change>,
    },
    /// Some of it was done, as one click, and then this stood in the way.
    Partly { click: String, code: Code },
    /// "Yes" was carried out, and these payments stand on one of the two lists only.
    Joined { click: String, count: u32, only: Vec<OnlyOne> },
    /// "Yes" could not be carried out because of `file`, and `other` where two are the cause.
    NotJoined {
        code: Code,
        #[serde(serialize_with = "crate::filing::cut_paper")]
        file: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[serde(serialize_with = "crate::filing::cut_paper")]
        other: Option<String>,
    },
    /// The question is no longer the one he answered; nothing was written.
    Changed { code: Code, question: Box<Question> },
    Refused { code: Code },
    /// An undo or a removal made while he sorts a year.
    Sorting(filing::Done),
}

/// What a question needs of a stored file.
#[derive(Clone)]
pub struct Known {
    name: String,
    bytes: u64,
    media_type: &'static str,
    /// `None`: it cannot be read.
    reading: Option<Arc<Reading>>,
}
#[cfg(test)]
impl Known {
    pub fn of(name: &str, bytes: u64, reading: Reading) -> Known { Known { name: name.to_owned(), bytes, media_type: "application/pdf", reading: Some(Arc::new(reading)) } }
}

/// How long one part of a comparison holds the records.
const PART: Duration = Duration::from_millis(20);
/// The name of a question about two accounts.
const SAME: &str = "same:";

/// One file of his answer about exports.
struct Job {
    document: DocumentId,
    known: Known,
    count: Option<bool>,
    was: Answered,
}

pub struct Questions {
    /// The readings of documents with a question. Only the reader thread makes them.
    pub(super) readings: Mutex<HashMap<[u8; 32], Known>>,
    /// The readings asked of the reader thread.
    wanted: Mutex<VecDeque<[u8; 32]>>,
    served: Condvar,
    /// How long a command waits for the reader thread.
    pub(super) patience: Mutex<Duration>,
    /// The reader thread runs. Without it, as in a test of one turn, the caller serves itself.
    pub(super) threaded: AtomicBool,
    /// What he said of a document that then asked something else: its account, and his word.
    /// Accounts that look like one, as last compared; not stored.
    twins: Mutex<Vec<model::Twin>>,
    /// Something was filed, answered or undone since.
    pub(super) compare: AtomicBool,
    /// A comparison under way.
    scan: Mutex<Option<model::Scan>>,
}
impl Default for Questions {
    fn default() -> Self {
        Questions {
            readings: Mutex::default(), wanted: Mutex::default(), served: Condvar::new(),
            patience: Mutex::new(Duration::from_secs(5)), threaded: AtomicBool::new(false),
            twins: Mutex::default(), compare: AtomicBool::new(true), scan: Mutex::default(),
        }
    }
}

fn day(d: Date) -> String { format!("{:04}-{:02}-{:02}", d.year, d.month, d.day) }
fn code_of(name: &str) -> Option<Code> {
    Some(match name {
        "which-account" => Code::WhichAccount,
        "not-proven" => Code::NotProven,
        "may-repeat" => Code::MayRepeat,
        "report-disagrees" => Code::ReportDisagrees,
        "replaces-statement" => Code::Replaces,
        "overlaps-statement" => Code::Overlaps,
        _ => return None,
    })
}
fn charge(m: &Model, t: &TransactionId) -> Option<Charge> {
    let (Ok(Current::Amount(amount)), Ok(Current::Date(date))) = (m.current(t, Fact::Amount), m.current(t, Fact::Date)) else { return None };
    Some(Charge { id: t.as_str().to_owned(), date: day(date), amount: amount.to_string(), text: m.charge_text(t) })
}
fn asks(state: &State) -> Option<(Code, Option<&DocumentId>)> {
    match state {
        State::Refused { name, against } if QUESTIONS.contains(&name.as_str()) => code_of(name).map(|c| (c, against.as_ref())),
        _ => None,
    }
}

/// What stands in the way of filing a stored file as `account`.
fn dry_run(m: &Model, now: i64, sha256: [u8; 32], known: &Known, account: model::Account, accepted: Option<model::Listing>) -> Option<Option<BuildError>> {
    let reading = known.reading.as_deref()?;
    let file = model::File { sha256, name: &known.name, bytes: known.bytes, media_type: known.media_type, pages: None };
    let intake = model::Intake { file, reading, account, pairs: &[], accepted, click: None };
    let mut mint = model::Random;
    Some(model::statement_change(m, &intake, &mut model::Context { now: model::lit::Time(now), mint: &mut mint }).err())
}

/// His account for a file, and his word on it.
type Answered = (model::Account, Option<model::Listing>);
/// What he said of files that ask something else now, by file.
type Kept = Vec<([u8; 32], Answered)>;

/// What a click over several files came to.
struct Filed {
    click: Option<ClickId>,
    /// Filed or left out.
    done: Vec<[u8; 32]>,
    /// What he said of files that ask something else now, or that a failure did not reach.
    kept: Kept,
    failed: Option<Failure>,
    /// What files changed of years they are not of.
    told: Vec<Option<filing::Told>>,
}

/// Files or leaves out each, in one job so that the reader comes between none of them. A file
/// that then asks something else is noted, with what he said of it.
fn file_all(m: &mut ledger::Books, now: i64, commit: super::Commit, account: Option<model::Account>, jobs: Vec<Job>) -> Filed {
    let mut filed = Filed { click: None, done: Vec::new(), kept: Vec::new(), failed: None, told: Vec::new() };
    let mut created: Option<AccountId> = None;
    let mut jobs = jobs.into_iter();
    for Job { document, known, count, was } in jobs.by_ref() {
        let sha256 = document.sha256();
        let account = match (&account, &created) {
            (Some(model::Account::New), Some(made)) => model::Account::Existing(made.clone()),
            (Some(chosen), _) => chosen.clone(),
            (None, _) => was.0,
        };
        let mut accepted = was.1;
        let click = filed.click.clone();
        let done = if count == Some(false) {
            write(m, now, commit, |m, cx| model::leave_out_change_in(m, &document, click.as_ref(), cx).map(Some))
        } else {
            if count == Some(true) {
                if let Some(Some(BuildError::NotProven(shown))) = dry_run(m, now, sha256, &known, account.clone(), None) {
                    accepted = Some(shown);
                }
            }
            let Some(reading) = known.reading.as_deref() else { continue };
            write(m, now, commit, |m, cx| {
                let file = model::File { sha256, name: &known.name, bytes: known.bytes, media_type: known.media_type, pages: None };
                let intake = model::Intake { file, reading, account: account.clone(), pairs: &[], accepted, click: click.as_ref() };
                model::statement_change(m, &intake, cx)
            })
        };
        match done {
            Ok(made) => {
                if made.is_some() && count != Some(false) {
                    filed.told.push(other_years(m, &document, made.as_ref().and_then(Option::as_ref)));
                }
                filed.click = filed.click.take().or(made.flatten());
                filed.done.push(sha256);
                if count != Some(false) && account == model::Account::New {
                    created = m.rows_of(std::slice::from_ref(&document)).into_iter().next().and_then(|r| r.account);
                }
            }
            Err(failure) => {
                // Full or broken: what is in stays in, and can be undone.
                let why = match read::refusal_of(failure) {
                    Ok(why) => why,
                    Err(failure) => {
                        filed.kept.push((sha256, (account, accepted)));
                        filed.failed = Some(failure);
                        break;
                    }
                };
                filed.kept.push((sha256, (account, accepted)));
                let noted = write(m, now, commit, |m, cx| {
                    let file = model::File { sha256, name: &known.name, bytes: known.bytes, media_type: known.media_type, pages: None };
                    model::refused_change(m, &file, why.clone(), cx)
                });
                if let Err(failure) = noted {
                    filed.failed = Some(failure);
                    break;
                }
            }
        }
    }
    // Once the new account is there, what is not in yet is noted with it.
    if let Some(made) = created {
        if account == Some(model::Account::New) {
            filed.kept.extend(jobs.filter(|j| j.count != Some(false)).map(|j| (j.document.sha256(), (model::Account::New, j.was.1))));
        }
        for (_, chosen) in &mut filed.kept {
            if chosen.0 == model::Account::New { chosen.0 = model::Account::Existing(made.clone()); }
        }
    }
    filed
}

fn list_file(row: &Queued, reading: &Reading, shown: Option<model::Listing>) -> ListFile {
    let end = |n: u32| {
        let line = reading.lines().get((n as usize).checked_sub(1)?)?;
        let date = line.made.as_ref().or(line.posted.as_ref()).map(|d| day(d.value)).unwrap_or_default();
        let text = line.description.iter().map(|d| d.value.as_str()).collect::<Vec<_>>().join(" ");
        Some(End { date, text, amount: unsigned(line.amount.value) })
    };
    let complete = shown.and_then(|l| {
        Some(Complete { rows: l.rows, out: unsigned(l.out), into: unsigned(l.into), first: end(l.ends[0])?, last: end(l.ends[1])? })
    });
    let said = serde_json::to_vec(&(&row.id.as_str(), complete.as_ref().map(|c| (c.rows, &c.out, &c.into, &c.first.date, &c.last.date)))).unwrap_or_default();
    ListFile { id: row.id.as_str().to_owned(), name: row.name.clone(), ask: digest(&said), complete }
}

fn unsigned(m: Money) -> String {
    m.to_string().trim_start_matches('-').to_owned()
}

/// A row only one list shows; money that came in has a minus.
fn only_one(l: &model::Lone, names: &HashMap<DocumentId, String>) -> OnlyOne {
    OnlyOne {
        date: day(l.date), amount: l.amount.to_string(), text: l.text.clone(), file: names.get(&l.file).cloned().unwrap_or_default(),
        charge: l.charge.as_str().to_owned(), may_be: Vec::new(),
    }
}

/// The rows of the other file that only it shows, of money going the same way and at most 15 days
/// apart: the nearest amount first, then the nearest day, and eight at most.
fn may_be_that(m: &Model, lone: &model::Lone) -> Vec<Charge> {
    let mut others = m.only_here(&lone.other).unwrap_or_default();
    let sign = |a: Money| a.cents().signum();
    let days = |d: Date| d.number().abs_diff(lone.date.number());
    others.retain(|o| o.other == lone.file && o.charge != lone.charge && sign(o.amount) == sign(lone.amount) && days(o.date) <= 15);
    others.sort_by_key(|o| (o.amount.cents().abs_diff(lone.amount.cents()), days(o.date), o.date));
    others.iter().take(8).filter_map(|o| charge(m, &o.charge)).collect()
}

fn digest(said: &[u8]) -> String {
    Sha256::digest(said).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// How many questions there are: one for each layout and ending that asks for its account.
fn held_charges(m: &Model) -> Vec<(TransactionId, String)> {
    m.not_answered().into_iter().map(|t| {
        let name = m.lines(&t).ok().and_then(|l| l.first().map(|l| l.1.clone()));
        let name = name.and_then(|d| m.queue().into_iter().find(|q| q.id == d)).map_or_else(String::new, |q| q.name);
        (t, name)
    }).collect()
}

impl Intake {
    /// Asks the reader thread for the readings not yet made, and waits a little for them. No
    /// command calls the PDF library: behind a read that hangs it would wait for ever.
    fn fetch(&self, wanted: &[[u8; 32]]) {
        let missing: Vec<[u8; 32]> = {
            let known = locked(&self.questions.readings);
            wanted.iter().filter(|d| !known.contains_key(*d)).copied().collect()
        };
        if missing.is_empty() || read::stuck(&self.shared) { return; }
        {
            let mut queue = locked(&self.questions.wanted);
            for document in &missing {
                if !queue.contains(document) { queue.push_back(*document); }
            }
        }
        if !self.questions.threaded.load(Ordering::SeqCst) {
            while self.serve() {}
            return;
        }
        self.nudge();
        let deadline = Instant::now() + *locked(&self.questions.patience);
        let mut known = locked(&self.questions.readings);
        while missing.iter().any(|d| !known.contains_key(d)) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() { break; }
            known = self.questions.served.wait_timeout(known, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// The reader thread's part: one reading that was asked for. `false`: none was.
    pub(super) fn serve(&self) -> bool {
        let Some(sha256) = locked(&self.questions.wanted).pop_front() else { return false };
        if locked(&self.questions.readings).contains_key(&sha256) { return true; }
        let sealed = match self.shared.docs.get(&sha256) {
            Ok(sealed) => sealed,
            Err(e) => {
                if matches!(e, DocError::Missing | DocError::Damaged) { locked(&self.shared.missing).insert(sha256); }
                return true;
            }
        };
        let media_type = super::take::media_type(&sealed.name, &sealed.bytes);
        let reading = if self.pages.works() {
            // A read that hangs is seen as any other.
            *locked(&self.shared.reading) = Some(read::InHand::begun(sha256, self.shared.now()));
            let reading = catch_unwind(AssertUnwindSafe(|| {
                read::read_of(&*self.pages, media_type, &sealed.bytes).ok().and_then(|r| r.1.ok())
            })).ok().flatten().map(Arc::new);
            *locked(&self.shared.reading) = None;
            reading
        } else {
            None
        };
        let known = Known { name: sealed.name, bytes: sealed.bytes.len() as u64, media_type, reading };
        locked(&self.questions.readings).insert(sha256, known);
        self.questions.served.notify_all();
        true
    }

    fn known(&self, sha256: &[u8; 32]) -> Option<Known> { locked(&self.questions.readings).get(sha256).cloned() }

    /// What he said of each of these files, from one look at the papers. One whose account is that
    /// of another file, not filed yet, has no entry.
    fn chosen(&self, files: &[[u8; 32]]) -> HashMap<[u8; 32], Answered> {
        let noted: Vec<_> = files.iter().map(|d| (*d, read::noted(&self.shared, d))).collect();
        self.shared.desk.his(move |m| {
            let papers = m.paper_accounts();
            noted.into_iter().filter_map(|(sha256, ((account, word), first_waits))| {
                Some((sha256, (read::account_of(m, &papers, &account, first_waits)?, word)))
            }).collect()
        }).unwrap_or_default()
    }
    /// Keeps what he said, on this PC, so that a restart does not lose it.
    fn remember(&self, sha256: [u8; 32], chosen: Chosen) {
        let mut seen = locked(&self.shared.seen);
        if seen.note_choice(&sha256, &chosen) { self.shared.save_seen(&seen); }
    }
    fn forget(&self, sha256: &[u8; 32]) {
        let mut seen = locked(&self.shared.seen);
        if seen.forget_choice(sha256) { self.shared.save_seen(&seen); }
    }

    /// Builds the filing of a document, writes nothing, and gives what stands in the way.
    fn stands_against(&self, sha256: [u8; 32], known: &Known, (account, accepted): Answered) -> Option<Option<BuildError>> {
        let (known, now) = (known.clone(), self.shared.now());
        self.shared.desk.his(move |m| dry_run(m, now, sha256, &known, account, accepted)).flatten()
    }

    /// Counts the questions again.
    pub fn recount(&self) {
        let found = self.shared.desk.his(|m| {
            let asking = m.queue().iter().filter(|d| asks(&d.state).is_some()).count();
            asking + m.not_answered().len()
        }).map(|n| n + locked(&self.questions.twins).len());
        if let Some(found) = found {
            locked(&self.counts).questions = u32::try_from(found).unwrap_or(u32::MAX);
        }
    }

    /// The question one document asks, from what the reader thread has made of it.
    fn question_of(&self, row: &Queued, names: &HashMap<DocumentId, String>, chosen: &HashMap<[u8; 32], Answered>) -> Option<Question> {
        let (code, against) = asks(&row.state)?;
        let mut question = Question {
            id: row.id.as_str().to_owned(), code, name: row.name.clone(), ending: None, files: 1, accounts: None, lines: None,
            other: None, other_id: None, batch: None, twin: None, ask: String::new(),
        };
        let mut other = against.cloned();
        let sha256 = row.id.sha256();
        match self.known(&sha256) {
            None if !locked(&self.shared.missing).contains(&sha256) => question.code = Code::StillReading,
            Some(known) => {
                let chosen = chosen.get(&sha256)?.clone();
                question.ending = known.reading.as_ref().and_then(|r| r.account()).map(|a| a.value.clone());
                let export = known.reading.as_ref().is_some_and(|r| r.method() == Method::Table);
                match (self.stands_against(sha256, &known, chosen), known.reading.as_ref()) {
                    (Some(Some(BuildError::WhichAccount(accounts))), Some(reading)) if export => {
                        question.code = Code::WhichAccount;
                        question.accounts = Some(self.choices(accounts));
                        question.batch = Some(vec![self.list_file(row, &known, reading)]);
                    }
                    (Some(Some(BuildError::NotProven(shown))), Some(reading)) => {
                        question.code = Code::NotProven;
                        question.batch = Some(vec![list_file(row, reading, Some(shown))]);
                    }
                    (Some(Some(BuildError::WhichAccount(accounts))), _) => question.accounts = Some(self.choices(accounts)),
                    (Some(Some(BuildError::MayRepeat(lines))), Some(reading)) => {
                        let lines = lines.into_iter().map(|(n, t)| (Which::Line(n), vec![t])).collect();
                        question.lines = Some(self.asked(reading, lines));
                    }
                    (Some(Some(BuildError::ReportDisagrees(lines))), Some(reading)) => question.lines = Some(self.asked(reading, lines)),
                    // What it stands against now, which is what "replace" would act on.
                    (Some(Some(BuildError::Replaces(d) | BuildError::Overlaps(d) | BuildError::WouldConflict(d))), _) => other = Some(d),
                    // Nothing stands in the way now: the next round files it.
                    (Some(None), _) => {
                        self.shared.changed.store(true, Ordering::Relaxed);
                        // An export with nothing in its way has nothing to ask.
                        if export { return None; }
                    }
                    _ => {}
                }
            }
            None => {}
        }
        if matches!(question.code, Code::Replaces | Code::Overlaps) {
            question.other = other.as_ref().and_then(|d| names.get(d).cloned());
            question.other_id = other.map(|d| d.as_str().to_owned());
        }
        question.ask = token(&question);
        Some(question)
    }

    /// The question about a charge that is held until he answers.
    fn held_question(&self, t: &TransactionId, name: String) -> Option<Question> {
        let id = t.clone();
        let line = self.shared.desk.his(move |m| {
            let with = m.may_be_one_with(&id).ok()?;
            let own = charge(m, &id)?;
            let mut may_be: Vec<Charge> = with.iter().filter_map(|t| charge(m, t)).collect();
            may_be.sort_by(|a, b| a.id.cmp(&b.id));
            Some(Asked { line: None, charge: Some(own.id), date: own.date, amount: own.amount, text: own.text, may_be })
        }).flatten()?;
        let mut question = Question {
            id: t.as_str().to_owned(), code: Code::MayRepeat, name, other: None, ending: None, files: 1, accounts: None,
            lines: Some(vec![line]), ask: String::new(), other_id: None, batch: None, twin: None,
        };
        question.ask = token(&question);
        Some(question)
    }

    pub fn questions(&self) -> Vec<Question> {
        let Some((rows, held)) = self.shared.desk.his(|m| (m.queue(), held_charges(m))) else { return Vec::new() };
        let asking: Vec<[u8; 32]> = rows.iter().filter(|r| asks(&r.state).is_some()).map(|r| r.id.sha256()).collect();
        self.fetch(&asking);
        let chosen = self.chosen(&asking);
        let names: HashMap<DocumentId, String> = rows.iter().map(|r| (r.id.clone(), r.name.clone())).collect();
        let mut out: Vec<Question> = Vec::new();
        // One question for each layout and printed ending, put with the oldest document.
        let mut cards: BTreeMap<(&'static str, String), usize> = BTreeMap::new();
        // One question for the exports of one layout that print no name.
        let mut exports: BTreeMap<&'static str, usize> = BTreeMap::new();
        for row in &rows {
            if let Some((Code::WhichAccount, _)) = asks(&row.state) {
                let card = self.known(&row.id.sha256()).and_then(|k| k.reading)
                    .and_then(|r| r.account().map(|a| (r.layout(), a.value.clone())));
                if let Some(card) = card {
                    if let Some(at) = cards.get(&card) {
                        out[*at].files += 1;
                        continue;
                    }
                    cards.insert(card, out.len());
                }
            }
            let Some(mut question) = self.question_of(row, &names, &chosen) else { continue };
            let layout = self.known(&row.id.sha256()).and_then(|k| k.reading)
                .filter(|r| question.code == Code::WhichAccount && question.batch.is_some() && r.holder().is_none())
                .map(|r| r.layout());
            if let Some(layout) = layout {
                if let Some(at) = exports.get(layout) {
                    out[*at].files += 1;
                    out[*at].batch.get_or_insert_default().extend(question.batch.take().unwrap_or_default());
                    continue;
                }
                exports.insert(layout, out.len());
            }
            out.push(question);
        }
        for (t, name) in held {
            if let Some(question) = self.held_question(&t, name) { out.push(question); }
        }
        let twins = locked(&self.questions.twins).clone();
        out.extend(twins.iter().filter_map(|t| self.twin_question(t, &names)));
        out
    }

    fn choices(&self, accounts: Vec<AccountId>) -> Vec<AccountChoice> {
        self.shared.desk.his(move |m| {
            let mut out: Vec<AccountChoice> = accounts.iter().map(|a| {
                let papers = m.account_papers(a);
                AccountChoice {
                    id: a.as_str().to_owned(),
                    ending: m.account_ending(a),
                    kind: papers.as_ref().map(|p| p.kind.clone()),
                    name: None,
                    from: papers.as_ref().map(|p| day(p.from)),
                    to: papers.as_ref().map(|p| day(p.to)),
                }
            }).collect();
            out.sort_by(|a, b| a.id.cmp(&b.id));
            out
        }).unwrap_or_default()
    }
    fn asked(&self, reading: &Arc<Reading>, lines: Vec<(Which, Vec<TransactionId>)>) -> Vec<Asked> {
        let reading = Arc::clone(reading);
        self.shared.desk.his(move |m| {
            let mut out: Vec<Asked> = lines.into_iter().filter_map(|(which, same)| {
                let mut may_be: Vec<Charge> = same.iter().filter_map(|t| charge(m, t)).collect();
                may_be.sort_by(|a, b| a.id.cmp(&b.id));
                Some(match which {
                    Which::Line(n) => {
                        let line = reading.lines().get((n as usize).checked_sub(1)?)?;
                        let date = line.made.as_ref().or(line.posted.as_ref()).map(|d| day(d.value)).unwrap_or_default();
                        let rows: Vec<&str> = line.description.iter().map(|d| d.value.as_str()).collect();
                        let text = (!rows.is_empty()).then(|| rows.join(" "));
                        Asked { line: Some(n), charge: None, date, amount: line.amount.value.to_string(), text, may_be }
                    }
                    Which::Held(t) => {
                        let own = charge(m, &t)?;
                        Asked { line: None, charge: Some(own.id), date: own.date, amount: own.amount, text: own.text, may_be }
                    }
                })
            }).collect();
            // In one order, so that the same question has the same token.
            out.sort_by(|a, b| (a.line, &a.charge).cmp(&(b.line, &b.charge)));
            out
        }).unwrap_or_default()
    }

    /// His change, committed; the questions are then worth another try.
    fn his_change(
        &self,
        build: impl Fn(&Model, &mut model::Context) -> Result<Option<model::Built>, BuildError> + Send + 'static,
    ) -> Result<Option<ClickId>, Failure> {
        self.his_change_then(build, |_, _| ()).map(|done| done.0)
    }
    /// The same, and `then` looks at what was committed, in the same job: no other commit can
    /// come in between.
    fn his_change_then<T: Send + 'static>(
        &self,
        build: impl Fn(&Model, &mut model::Context) -> Result<Option<model::Built>, BuildError> + Send + 'static,
        then: impl FnOnce(&ledger::Books, Option<&ClickId>) -> T + Send + 'static,
    ) -> Result<(Option<ClickId>, Option<T>), Failure> {
        let (commit, now) = (self.shared.commit, self.shared.now());
        let job = move |m: &mut ledger::Books| -> Result<(Option<ClickId>, Option<T>), Failure> {
            let made = write(m, now, commit, build)?;
            let after = made.as_ref().map(|click| then(m, click.as_ref()));
            Ok((made.flatten(), after))
        };
        let done = self.shared.desk.his(job).unwrap_or_else(|| Err(self.why_not_run()))?;
        self.after_his_change();
        Ok(done)
    }
    /// A removal, an undo or "count again": the click, and what it changed of each year. One that
    /// moves a year he has begun is stored once `seen` says he has read how.
    fn told_change(
        &self,
        year: Option<i32>,
        seen: Option<String>,
        build: impl Fn(&Model, &mut model::Context) -> Result<Option<model::Built>, BuildError> + Send + 'static,
    ) -> Done {
        type Made = Result<(Option<ClickId>, Vec<filing::Change>), filing::Done>;
        let (commit, now) = (self.shared.commit, self.shared.now());
        let job = move |m: &mut ledger::Books| -> Result<Made, Failure> {
            let mut mint = model::Random;
            let mut cx = model::Context { now: model::lit::Time(now), mint: &mut mint };
            let Some(built) = build(m, &mut cx).map_err(Failure::Asked)? else { return Ok(Ok((None, Vec::new()))) };
            match filing::asks_first(m, &built, year, seen.as_deref()) {
                Ok(None) => {}
                Ok(Some(asks)) | Err(asks) => return Ok(Err(asks)),
            }
            let made = write(m, now, commit, &build)?;
            let names = made.as_ref().and_then(|_| filing::Names::of(m).ok());
            let changed = names.map(|names| filing::figures(m.last_changed(), &names)).unwrap_or_default();
            Ok(Ok((made.flatten(), changed)))
        };
        match self.shared.desk.his(job).unwrap_or_else(|| Err(self.why_not_run())) {
            Ok(Ok((click, changed))) => {
                self.after_his_change();
                Done::Click { click: click.map(|c| c.as_str().to_owned()), changed }
            }
            Ok(Err(asks)) => Done::Sorting(asks),
            Err(failure) => self.finished(Err(failure)),
        }
    }
    /// Why a job of his was not run.
    fn why_not_run(&self) -> Failure {
        if self.shared.desk.shut() { Failure::Shut } else { Failure::Broken }
    }
    fn finished(&self, done: Result<Option<ClickId>, Failure>) -> Done {
        match done {
            Ok(click) => Done::Click { click: click.map(|c| c.as_str().to_owned()), changed: Vec::new() },
            Err(failure) => Done::Refused { code: match failure {
                Failure::Full => Code::DiskFull,
                Failure::TooLarge => Code::TableTooLarge,
                Failure::Shut => Code::Updating,
                Failure::Broken => {
                    self.shared.set_trouble(Some(Code::Io));
                    Code::Io
                }
                Failure::Rejected(_) => Code::Rule,
                Failure::Asked(BuildError::Replaces(_)) => Code::Replaces,
                Failure::Asked(BuildError::Overlaps(_) | BuildError::WouldConflict(_)) => Code::Overlaps,
                Failure::Asked(BuildError::WhichAccount(_)) => Code::WhichAccount,
                Failure::Asked(BuildError::MayRepeat(_)) => Code::MayRepeat,
                Failure::Asked(BuildError::ReportDisagrees(_)) => Code::ReportDisagrees,
                Failure::Asked(_) => Code::WrongState,
            } },
        }
    }

    /// His answer to the question `ask` stands for. If the question is another one by now,
    /// nothing is written and he is given the new one.
    pub fn answer(&self, id: &str, ask: &str, reply: Reply) -> Done {
        if let Some(closed) = self.closed() { return closed; }
        let wrong = Done::Refused { code: Code::WrongState };
        let changed = |question: Question| Done::Changed { code: Code::QuestionChanged, question: Box::new(question) };
        if id.starts_with(SAME) { return self.answer_twin(id, ask, &reply); }
        if let Some(held) = TransactionId::parse(id) {
            let t = held.clone();
            let asked = self.shared.desk.his(move |m| m.not_answered().contains(&t)) == Some(true);
            let name = self.shared.desk.his(|m| held_charges(m)).and_then(|all| all.into_iter().find(|h| h.0 == held).map(|h| h.1));
            let Some(question) = asked.then(|| self.held_question(&held, name.unwrap_or_default())).flatten() else { return wrong };
            if question.ask != ask { return changed(question); }
            let Reply::One(one) = reply else { return wrong };
            let Ok(with) = one.map(|t| TransactionId::parse(&t).ok_or(())).transpose() else { return wrong };
            let done = self.his_change(move |m, cx| {
                if !m.not_answered().contains(&held) { return Err(BuildError::Unknown); }
                let line = m.lines(&held).ok().and_then(|l| l.first().map(|l| l.0.clone())).ok_or(BuildError::Unknown)?;
                let said = with.clone().map_or(Pair::Own, Pair::With);
                model::answer_change(m, &[Answer { decision: Decision::Pair(line, said), reason: None }], cx).map(Some)
            });
            return self.finished(done);
        }
        if let Reply::Files { account, files } = reply { return self.answer_files(id, ask, account, files); }
        let Some(document) = DocumentId::parse(id) else { return wrong };
        let sha256 = document.sha256();
        let Some(rows) = self.shared.desk.his(|m| m.queue()) else { return wrong };
        let Some(row) = rows.iter().find(|r| r.id == document) else { return wrong };
        if asks(&row.state).is_none() { return wrong; }
        self.fetch(&[sha256]);
        let names: HashMap<DocumentId, String> = rows.iter().map(|r| (r.id.clone(), r.name.clone())).collect();
        let chosen = self.chosen(&[sha256]);
        let Some(question) = self.question_of(row, &names, &chosen) else { return wrong };
        if question.code == Code::StillReading {
            return Done::Refused { code: if read::stuck(&self.shared) { Code::ReaderStuck } else { Code::StillReading } };
        }
        if question.ask != ask { return changed(question); }
        // The answer must be one to the kind of question that is asked.
        let fits = matches!(
            (&reply, question.code),
            (Reply::Account(_), Code::WhichAccount)
                | (Reply::Replace(_), Code::Replaces | Code::Overlaps)
                | (Reply::Lines(_), Code::MayRepeat | Code::ReportDisagrees)
        );
        if !fits { return wrong; }
        let was = row.state.clone();
        let Some(Known { name, bytes, media_type, reading }) = self.known(&sha256) else { return wrong };
        if reply == Reply::Replace(false) {
            let done = self.his_change(move |m, cx| {
                if m.document(&document).ok().as_ref() != Some(&was) { return Err(BuildError::Unknown); }
                model::leave_out_change(m, &document, cx).map(Some)
            });
            if done.is_ok() { self.forget(&sha256); }
            return self.finished(done);
        }
        let Some(reading) = reading else { return wrong };
        let Some((mut account, accepted)) = chosen.get(&sha256).cloned() else { return wrong };
        let mut pairs = Vec::new();
        let mut other = None;
        match reply {
            Reply::Account(chosen) => account = match chosen.as_str() {
                "new" => model::Account::New,
                a => match AccountId::parse(a) {
                    Some(a) => model::Account::Existing(a),
                    None => return wrong,
                },
            },
            Reply::Replace(_) => match question.other_id.as_deref().and_then(DocumentId::parse) {
                Some(old) => other = Some(old),
                None => return wrong,
            },
            Reply::Lines(lines) => {
                for line in lines {
                    let which = match (line.line, line.charge.as_deref().and_then(TransactionId::parse)) {
                        (Some(n), None) => Which::Line(n),
                        (None, Some(t)) => Which::Held(t),
                        _ => return wrong,
                    };
                    let Ok(with) = line.one.map(|t| TransactionId::parse(&t).ok_or(())).transpose() else { return wrong };
                    pairs.push((which, with.map_or(Pair::Own, Pair::With)));
                }
                // One answer says both: a held charge a line is one with needs none of its own.
                let joined: Vec<TransactionId> = pairs.iter().filter_map(|p| match &p.1 { Pair::With(t) => Some(t.clone()), Pair::Own => None }).collect();
                pairs.retain(|p| !matches!(&p.0, Which::Held(t) if joined.contains(t)));
            }
            Reply::One(_) | Reply::Files { .. } | Reply::Same(_) => return wrong,
        }
        let chosen = account.clone();
        let filed = document.clone();
        // Noted before it is tried: a full disk or a stop must not lose it.
        self.remember(sha256, (Noted::Account(chosen.clone()), accepted));
        let build = move |m: &Model, cx: &mut model::Context| {
            // Checked again where nothing can come between.
            if m.document(&document).ok().as_ref() != Some(&was) { return Err(BuildError::Unknown); }
            let file = model::File { sha256, name: &name, bytes, media_type, pages: None };
            let intake = model::Intake { file, reading: &reading, account: account.clone(), pairs: &pairs, accepted, click: None };
            match &other {
                Some(old) => model::replace_change(m, old, &intake, None, cx).map(Some),
                None => model::statement_change(m, &intake, cx),
            }
        };
        let done = self.his_change_then(build, move |books, click| other_years(books, &filed, click));
        let done = done.map(|(click, told)| {
            self.shared.tell(told.flatten());
            click
        });
        match &done {
            Ok(_) => self.forget(&sha256),
            // His account stands; the file now asks something else, and the records say what.
            Err(Failure::Asked(e)) => {
                self.remember(sha256, (Noted::Account(chosen), accepted));
                self.ask_instead(sha256, e);
            }
            Err(_) => {}
        }
        self.finished(done)
    }

    /// His one answer about several exports: the account, where it was asked, and his word on
    /// each file he ticked. All of it is one click.
    fn answer_files(&self, id: &str, ask: &str, account: Option<String>, files: Vec<FileReply>) -> Done {
        let wrong = Done::Refused { code: Code::WrongState };
        let changed = |question: Question| Done::Changed { code: Code::QuestionChanged, question: Box::new(question) };
        let asked = self.questions().into_iter().find(|q| q.batch.iter().flatten().any(|f| f.id == id));
        let Some(question) = asked else { return wrong };
        if question.ask != ask { return changed(question); }
        if account.is_some() != (question.code == Code::WhichAccount) || files.is_empty() { return wrong; }
        let account = match account.as_deref() {
            None => None,
            Some("new") => Some(model::Account::New),
            Some(a) => match AccountId::parse(a) {
                Some(a) => Some(model::Account::Existing(a)),
                None => return wrong,
            },
        };
        let mut jobs = Vec::new();
        // The first file that is filed; "a new one" is its account for the others.
        let mut first: Option<DocumentId> = None;
        let ids: Vec<[u8; 32]> = files.iter().filter_map(|f| DocumentId::parse(&f.id)).map(|d| d.sha256()).collect();
        let said = self.chosen(&ids);
        for reply in files {
            let Some(shown) = question.batch.iter().flatten().find(|f| f.id == reply.id) else { return changed(question) };
            if shown.ask != reply.ask { return changed(question); }
            if shown.complete.is_some() != reply.count.is_some() { return wrong; }
            let Some(document) = DocumentId::parse(&reply.id) else { return wrong };
            let sha256 = document.sha256();
            let Some(known) = self.known(&sha256) else { return wrong };
            let mut was = said.get(&sha256).cloned().unwrap_or((model::Account::ByRule, None));
            if reply.count == Some(true) {
                if let Some(Some(BuildError::NotProven(figures))) = self.stands_against(sha256, &known, (model::Account::New, None)) {
                    was.1 = Some(figures);
                }
            }
            // Noted before it is tried: a full disk or a stop must not lose it.
            if reply.count != Some(false) {
                let noted = match (&account, &first) {
                    (Some(model::Account::New), Some(first)) => Noted::As(first.clone()),
                    _ => Noted::Account(account.clone().unwrap_or_else(|| was.0.clone())),
                };
                self.remember(sha256, (noted, was.1));
                first.get_or_insert_with(|| document.clone());
            }
            jobs.push(Job { document, known, count: reply.count, was });
        }
        let (commit, now) = (self.shared.commit, self.shared.now());
        let Some(filed) = self.shared.desk.his(move |m| file_all(m, now, commit, account, jobs)) else {
            return self.finished(Err(self.why_not_run()));
        };
        // Only what is in, or left out, is done with: what was not reached keeps what he said.
        for sha256 in &filed.done { self.forget(sha256); }
        for told in filed.told { self.shared.tell(told); }
        for (sha256, (account, word)) in filed.kept {
            // "That of the first file" stays so: no new account of its own is noted over it.
            let shared = account == model::Account::New && matches!(locked(&self.shared.seen).choice(&sha256).0, Noted::As(_));
            if !shared { self.remember(sha256, (Noted::Account(account), word)); }
        }
        self.after_his_change();
        match filed.failed {
            None => self.finished(Ok(filed.click)),
            Some(failure) => match (self.finished(Err(failure)), filed.click) {
                (Done::Refused { code }, Some(click)) => Done::Partly { click: click.as_str().to_owned(), code },
                (done, _) => done,
            },
        }
    }

    fn list_file(&self, row: &Queued, known: &Known, reading: &Reading) -> ListFile {
        // What a list has to be shown with, asked as for an account of its own.
        let shown = match self.stands_against(row.id.sha256(), known, (model::Account::New, None)) {
            Some(Some(BuildError::NotProven(shown))) => Some(shown),
            _ => None,
        };
        list_file(row, reading, shown)
    }

    pub(super) fn after_his_change(&self) {
        self.shared.changed.store(true, Ordering::Relaxed);
        self.shared.due_again.store(true, Ordering::SeqCst);
        // What was compared stays shown until it has been compared again.
        self.questions.compare.store(true, Ordering::SeqCst);
        self.recount();
        self.nudge();
    }

    /// One part of a comparison of the accounts, which the reader thread makes when there is
    /// nothing to read. `false`: there was nothing to compare.
    pub(super) fn compare_step(&self) -> bool {
        let under_way = locked(&self.questions.scan).take();
        let scan = if self.questions.compare.swap(false, Ordering::SeqCst) {
            // Its papers in a job of their own, so that no job does both.
            let begun = self.shared.desk.ask(|m| m.scan().ok()).flatten();
            let Some(begun) = begun else { return false };
            *locked(&self.questions.scan) = Some(begun);
            return true;
        } else {
            under_way
        };
        let Some(mut scan) = scan else { return false };
        let read = self.shared.desk.ask(move |m| m.scan_on(&mut scan, PART).map(|done| (scan, done)).ok()).flatten();
        let Some((scan, done)) = read else { return false };
        if done {
            // Compared outside the worker.
            let twins = scan.twins();
            let pairs: Vec<[AccountId; 2]> = twins.iter().map(|t| [t.from.clone(), t.to.clone()]).collect();
            let asked = pairs.concat();
            let found = self.shared.desk.ask(move |m| ask_about(m, &pairs, ledger::Books::set_asked));
            // A line whose question has gone has nothing left to ask.
            let open = |b: &filing::Because| asked.iter().any(|a| a.as_str() == b.account) && asked.iter().any(|a| a.as_str() == b.other);
            locked(&self.shared.told).retain(|t| t.because.as_ref().is_none_or(open));
            for told in found.unwrap_or_default() { self.shared.tell(Some(told)); }
            *locked(&self.questions.twins) = twins;
            self.recount();
        } else {
            *locked(&self.questions.scan) = Some(scan);
        }
        true
    }

    fn twin_question(&self, twin: &model::Twin, names: &HashMap<DocumentId, String>) -> Option<Question> {
        let name = |d: &DocumentId| names.get(d).cloned().unwrap_or_default();
        let from = self.choices(vec![twin.from.clone()]).into_iter().next()?;
        let to = self.choices(vec![twin.to.clone()]).into_iter().next()?;
        let pairs: Vec<[TransactionId; 2]> = twin.files.iter().flat_map(|f| f.examples.clone()).take(5).collect();
        let examples = self.shared.desk.his(move |m| {
            pairs.iter().filter_map(|[a, b]| Some([charge(m, a)?, charge(m, b)?])).collect::<Vec<_>>()
        })?;
        let alike = Alike {
            files: twin.files.iter().map(|f| name(&f.file)).collect(),
            from, to, examples,
            same: twin.files.iter().map(|f| f.same).sum(),
            rows: twin.files.iter().map(|f| f.lines[0]).sum(),
            others: twin.there.iter().map(name).collect(),
            moved: u32::try_from(twin.moves.len()).unwrap_or(u32::MAX),
        };
        let mut question = Question {
            id: format!("{SAME}{} {}", twin.from.as_str(), twin.to.as_str()), code: Code::SameAccount,
            name: alike.files.first().cloned().unwrap_or_default(), other: None, ending: None,
            files: u32::try_from(alike.files.len()).unwrap_or(u32::MAX), accounts: None, lines: None, other_id: None,
            batch: None, ask: String::new(), twin: None,
        };
        let said: Vec<&str> = twin.files.iter().map(|f| f.file.as_str()).chain(twin.moves.iter().map(DocumentId::as_str)).collect();
        question.ask = digest(&serde_json::to_vec(&(&question.id, said, alike.same, alike.rows)).unwrap_or_default());
        question.twin = Some(Box::new(alike));
        Some(question)
    }

    /// The question about these two is gone from what was last compared.
    fn answered_twin(&self, a: &AccountId, b: &AccountId) {
        locked(&self.questions.twins).retain(|t| !(t.from == *a && t.to == *b || t.from == *b && t.to == *a));
        self.recount();
    }

    /// "Yes" files the other account's papers again under this one; "No" says of each file asked
    /// about that it is not from there. Either is one click.
    fn answer_twin(&self, id: &str, ask: &str, reply: &Reply) -> Done {
        let wrong = Done::Refused { code: Code::WrongState };
        let Reply::Same(same) = reply else { return wrong };
        let Some(pair) = id.strip_prefix(SAME).and_then(|i| i.split_once(' ')) else { return wrong };
        let (Some(a), Some(b)) = (AccountId::parse(pair.0), AccountId::parse(pair.1)) else { return wrong };
        // The two accounts compared again here, a part at a time, so that the answer is to what
        // the records say now and waits for no other comparison.
        let accounts = [a.clone(), b.clone()];
        let Some(Some(mut scan)) = self.shared.desk.his(move |m| m.scan_of(&accounts).ok()) else { return wrong };
        loop {
            let read = self.shared.desk.his(move |m| m.scan_on(&mut scan, PART).map(|done| (scan, done)).ok()).flatten();
            let Some((read, done)) = read else { return wrong };
            scan = read;
            if done { break; }
        }
        let Some(rows) = self.shared.desk.his(|m| m.queue()) else { return wrong };
        let names: HashMap<DocumentId, String> = rows.iter().map(|r| (r.id.clone(), r.name.clone())).collect();
        let found = scan.twins();
        let found = found.iter().filter_map(|t| Some((t, self.twin_question(t, &names)?))).find(|q| q.1.id == id);
        let Some((twin, question)) = found else {
            self.answered_twin(&a, &b);
            return wrong;
        };
        if question.ask != ask { return Done::Changed { code: Code::QuestionChanged, question: Box::new(question) }; }
        let to = twin.to.clone();
        if !*same {
            let answers: Vec<Answer> = twin.not_from.iter()
                .map(|(file, account)| Answer { decision: Decision::NotAccount(file.clone(), account.clone()), reason: None })
                .collect();
            let done = self.his_change(move |m, cx| model::answer_change(m, &answers, cx).map(Some));
            if done.is_ok() { self.answered_twin(&a, &b); }
            return self.finished(done);
        }
        let wanted: Vec<[u8; 32]> = twin.moves.iter().map(DocumentId::sha256).collect();
        self.fetch(&wanted);
        let files: Vec<([u8; 32], Known)> = wanted.iter().filter_map(|d| Some((*d, self.known(d)?))).collect();
        if files.len() != wanted.len() || files.iter().any(|f| f.1.reading.is_none()) {
            return Done::Refused { code: Code::StillReading };
        }
        // What the move found on one list only, kept from the change that is written.
        let lone = Arc::new(Mutex::new(Vec::new()));
        let found = Arc::clone(&lone);
        // Which of the files could not move, and why.
        let stopped = Arc::new(Mutex::new(None));
        let blamed = Arc::clone(&stopped);
        let done = self.his_change(move |m, cx| {
            let intakes: Vec<model::Intake> = files.iter().filter_map(|(sha256, k)| {
                let file = model::File { sha256: *sha256, name: &k.name, bytes: k.bytes, media_type: k.media_type, pages: None };
                let reading = k.reading.as_deref()?;
                Some(model::Intake { file, reading, account: model::Account::ByRule, pairs: &[], accepted: None, click: None })
            }).collect();
            let built = model::move_change(m, &intakes, &to, cx).map_err(|(at, e)| {
                *locked(&blamed) = intakes.get(at).map(|i| DocumentId::of(&i.file.sha256));
                e
            })?;
            *locked(&found) = built.lone().to_vec();
            Ok(Some(built))
        });
        if done.is_ok() { self.answered_twin(&a, &b); }
        match done {
            // Nothing was written.
            Err(Failure::Asked(why)) => {
                let name = |d: &DocumentId| names.get(d).cloned().unwrap_or_default();
                let (code, other) = match &why {
                    BuildError::Overlaps(d) | BuildError::Replaces(d) => (Code::SameDays, Some(name(d))),
                    BuildError::OtherReading => (Code::ReadsAnew, None),
                    BuildError::AlreadyIn => (Code::ReadNewer, None),
                    _ => (Code::NotJoined, None),
                };
                let file = locked(&stopped).as_ref().map(name).unwrap_or_default();
                Done::NotJoined { code, file, other }
            }
            // A check of the records refused the change: a fault, and nothing he can put right.
            Err(Failure::Rejected(_) | Failure::TooLarge) => {
                let file = twin.moves.first().and_then(|d| names.get(d)).cloned().unwrap_or_default();
                Done::NotJoined { code: Code::NotJoined, file, other: None }
            }
            Ok(Some(click)) if !locked(&lone).is_empty() => {
                let lone = locked(&lone);
                let only = lone.iter().take(5).map(|l| only_one(l, &names)).collect();
                Done::Joined { click: click.as_str().to_owned(), count: u32::try_from(lone.len()).unwrap_or(u32::MAX), only }
            }
            done => self.finished(done),
        }
    }

    /// The payments of a counted file that another file of its account does not show, though it
    /// covers those days. `None`: none, or the records could not be read.
    pub fn only_here(&self, id: &str) -> Option<OnlyHere> {
        let document = DocumentId::parse(id)?;
        self.shared.desk.his(move |m| {
            let found = m.only_here(&document).ok()?;
            let others: BTreeSet<&DocumentId> = found.iter().map(|l| &l.other).collect();
            let rows = m.queue();
            let names: HashMap<DocumentId, String> = rows.into_iter().map(|r| (r.id, r.name)).collect();
            let others: Vec<String> = others.iter().filter_map(|d| names.get(*d).cloned()).collect();
            let only = found.iter().map(|l| OnlyOne { may_be: may_be_that(m, l), ..only_one(l, &names) }).collect();
            (!found.is_empty()).then_some(OnlyHere { only, others })
        }).flatten()
    }

    fn ask_instead(&self, sha256: [u8; 32], error: &BuildError) {
        use model::Refused as R;
        let why = match error {
            BuildError::MayRepeat(_) => R::MayRepeat,
            BuildError::ReportDisagrees(_) => R::ReportDisagrees,
            BuildError::Replaces(d) => R::Replaces(d.clone()),
            BuildError::Overlaps(d) | BuildError::WouldConflict(d) => R::Overlaps(d.clone()),
            _ => return,
        };
        let Some(known) = self.known(&sha256) else { return };
        let _ = self.his_change(move |m, cx| {
            let file = model::File { sha256, name: &known.name, bytes: known.bytes, media_type: known.media_type, pages: None };
            model::refused_change(m, &file, why.clone(), cx)
        });
    }

    /// A click while the records are closed for an update: nothing is looked up.
    fn closed(&self) -> Option<Done> {
        self.shared.desk.shut().then_some(Done::Refused { code: Code::Updating })
    }

    #[cfg(test)]
    pub fn remove_document(&self, id: &str) -> Done {
        self.remove_document_seen(id, None)
    }
    /// `seen`: the figures of begun years he has read.
    pub fn remove_document_seen(&self, id: &str, seen: Option<String>) -> Done {
        if let Some(closed) = self.closed() { return closed; }
        let Some(document) = DocumentId::parse(id) else { return Done::Refused { code: Code::WrongState } };
        self.told_change(None, seen, move |m, cx| model::remove_change(m, &document, None, cx).map(Some))
    }
    #[cfg(test)]
    pub fn count_again(&self, id: &str, ask: Option<&str>) -> Done {
        self.count_again_seen(id, ask, None, None)
    }
    /// "Count again": takes back whatever keeps the file out. Where that would take another file
    /// out, such as a newer copy of it, he is first asked which of the two counts; `ask` is then
    /// that question's, sent back when he chose this one.
    /// `year`: the one he is sorting, if he is; `seen`: the figures of begun years he has read.
    pub fn count_again_seen(&self, id: &str, ask: Option<&str>, year: Option<i32>, seen: Option<String>) -> Done {
        if let Some(closed) = self.closed() { return closed; }
        let wrong = Done::Refused { code: Code::WrongState };
        let Some(document) = DocumentId::parse(id) else { return wrong };
        let d = document.clone();
        let Some(Some((answer, rival, rows))) = self.shared.desk.his(move |m| {
            let Ok(State::Out(answer)) = m.document(&d) else { return None };
            Some((answer, m.rival(&d).ok()?, m.queue()))
        }) else { return wrong };
        if let Some(other) = &rival {
            let name = |id: &DocumentId| rows.iter().find(|r| r.id == *id).map(|r| r.name.clone()).unwrap_or_default();
            let mut question = Question {
                id: id.to_owned(), code: Code::Replaces, name: name(&document), other: Some(name(other)), ending: None, files: 1,
                accounts: None, lines: None, ask: String::new(), other_id: Some(other.as_str().to_owned()), batch: None, twin: None,
            };
            question.ask = token(&question);
            if ask != Some(question.ask.as_str()) {
                let code = if ask.is_some() { Code::QuestionChanged } else { Code::Replaces };
                return Done::Changed { code, question: Box::new(question) };
            }
        }
        self.told_change(year, seen, move |m, cx| {
            // Checked again where nothing can come between.
            if m.document(&document) != Ok(State::Out(answer.clone())) || m.rival(&document).ok().as_ref() != Some(&rival) {
                return Err(BuildError::Unknown);
            }
            model::undo_change(m, Undo::Answers(std::slice::from_ref(&answer)), cx).map(Some)
        })
    }
    /// The papers that changed a year they are not of.
    pub fn told(&self) -> Vec<filing::Told> {
        locked(&self.shared.told).clone()
    }

    /// An undo or a removal made while he sorts `year`: what it changes of another year is shown
    /// first, and stored once `seen` says he has read it.
    pub fn sorting(&self, ask: filing::Ask, year: i32, seen: Option<String>) -> Done {
        self.looking_at(year);
        let now = self.shared.now();
        Done::Sorting(self.his_filing(move |m| filing::change(m, &ask, Some(year), seen.as_deref(), now)))
    }
    #[cfg(test)]
    pub fn undo(&self, click: &str) -> Done {
        self.undo_seen(click, None)
    }
    /// `seen`: the figures of begun years he has read.
    pub fn undo_seen(&self, click: &str, seen: Option<String>) -> Done {
        if let Some(closed) = self.closed() { return closed; }
        let Some(click) = ClickId::parse(click) else { return Done::Refused { code: Code::WrongState } };
        self.told_change(None, seen, move |m, cx| model::undo_change(m, Undo::Click(&click), cx).map(Some))
    }
}

/// No rule files anything on an account while it is asked whether it is another one. What that
/// moved is returned for him to be told, a pair at a time, so that each line names its own two.
/// A total too large to add up leaves the ledger as it was for that pair. Nothing is stored.
fn ask_about(
    books: &mut ledger::Books,
    pairs: &[[AccountId; 2]],
    mut set: impl FnMut(&mut ledger::Books, Vec<AccountId>) -> Result<Vec<ledger::Changed>, model::QueryError>,
) -> Vec<filing::Told> {
    let before = books.ledger().asked().to_vec();
    // First those that were asked about already and still are.
    let mut asked = pairs.concat();
    asked.retain(|a| before.contains(a));
    // Not to be added up: the ledger stays as it was, with those asked about before.
    if set(books, asked.clone()).is_err() {
        asked.clone_from(&before);
    }
    let mut told = Vec::new();
    for pair in pairs {
        if pair.iter().all(|a| asked.contains(a)) { continue; }
        let stood = standing(books.ledger(), pair);
        let had = asked.len();
        asked.extend(pair.iter().cloned());
        // A pair that cannot be added up is left out, and the next is still asked about.
        let Ok(changed) = set(books, asked.clone()) else {
            asked.truncate(had);
            continue;
        };
        let Ok(names) = filing::Names::of(books) else { continue };
        let changes = filing::figures(&changed, &names);
        if changes.is_empty() { continue; }
        let waiting = standing(books.ledger(), pair).iter().zip(&stood).filter(|(now, then)| now != then).count();
        let because = filing::Because {
            account: pair[0].as_str().to_owned(),
            other: pair[1].as_str().to_owned(),
            count: u32::try_from(waiting).unwrap_or(u32::MAX),
        };
        told.push(filing::Told { code: filing::Code::AlsoChanged, why: filing::Cause::Account, document: None, click: None, changes, because: Some(because), moved: None });
    }
    told
}

/// Where each payment of the two accounts stands, in an order that does not move.
fn standing(ledger: &ledger::Ledger, pair: &[AccountId; 2]) -> Vec<Vec<ledger::Place>> {
    let rows = ledger.years().into_iter().flat_map(|y| ledger.rows(y));
    let theirs = rows.filter(|r| pair.contains(&r.account));
    theirs.map(|r| ledger.why(&r.id).into_iter().map(|p| p.0).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intake::fixture::Home;

    /// Would fail if a pair that cannot be added up kept the ones after it from being asked about.
    #[test]
    fn a_pair_that_cannot_be_added_up_does_not_stop_the_next() {
        let home = Home::new();
        let account = |n: u8| AccountId::parse(&format!("https://github.com/TTTSNB/harvest/id/a/{}", format!("{n:02x}").repeat(16))).expect("an id");
        let (bad, good) = ([account(1), account(2)], [account(3), account(4)]);
        let asked = home.look(move |m| {
            let fails = bad.clone();
            let _ = ask_about(m, &[bad, good.clone()], |m, asked| {
                if asked.contains(&fails[0]) {
                    return Err(model::QueryError::Overflow);
                }
                m.set_asked(asked)
            });
            (m.ledger().asked().to_vec(), good)
        });
        assert_eq!(asked.0, asked.1);
    }

    #[test]
    fn only_the_refusals_that_ask_him_are_questions() {
        assert_eq!(code_of("overlaps-statement"), Some(Code::Overlaps));
        assert_eq!(code_of("locked"), None);
    }
}
