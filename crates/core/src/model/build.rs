//! Builders: one statement, one answer or one undo becomes one change set. A builder reads the model
//! and writes nothing: it works inside a store transaction that is always rolled back.
use super::{
    answer, check, facts,
    ids::*,
    intake,
    lit::{self, Time},
    same,
    view::{self, View},
    vocab::{self, class},
    work::Work,
    Model,
};
use crate::{
    graph::Change,
    file::days::NoPaper,
    journal,
    money::Money,
    pdf::PdfError,
    read::{book::Outcome, Date, Method, Reading, Refusal},
    rows::Region,
};
use oxigraph::model::NamedNode;
use std::{collections::BTreeMap, fmt};

/// Where ids come from: random in the app, counted in tests.
pub trait Mint {
    fn id(&mut self) -> Result<[u8; 16], journal::Error>;
}

/// Ids from the system's random numbers.
pub struct Random;
impl Mint for Random {
    fn id(&mut self) -> Result<[u8; 16], journal::Error> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|_| journal::Error::Random)?;
        Ok(bytes)
    }
}

pub struct Context<'a> {
    pub now: Time,
    pub mint: &'a mut dyn Mint,
}

/// A change set and the journal length it was built on. Made only here.
pub struct Built {
    pub(super) change: Change,
    pub(super) built_on: i64,
    pub(super) click: Option<ClickId>,
    pub(super) answers: Vec<AnswerId>,
    pub(super) lone: Vec<Lone>,
}

/// A payment that one of two files of an account shows and the other does not, on days both cover.
/// Both count; if it is one payment at two amounts, it counts twice until he says so.
#[derive(Clone, PartialEq, Eq)]
pub struct Lone {
    pub date: Date,
    pub amount: Money,
    /// The words its file prints for it.
    pub text: Option<String>,
    /// The file that shows it, and the one that does not.
    pub file: DocumentId,
    pub other: DocumentId,
    /// The charge the row is on.
    pub charge: TransactionId,
}
impl fmt::Debug for Lone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Lone")
    }
}

impl Built {
    /// After a move: what `report-disagrees` would have asked about. Nothing is refused for it.
    pub fn lone(&self) -> &[Lone] {
        &self.lone
    }
    pub fn click(&self) -> Option<&ClickId> {
        self.click.as_ref()
    }
    pub fn answers(&self) -> &[AnswerId] {
        &self.answers
    }
}

#[derive(Clone, Copy)]
pub struct File<'a> {
    pub sha256: [u8; 32],
    pub name: &'a str,
    pub bytes: u64,
    pub media_type: &'a str,
    pub pages: Option<u32>,
}

/// `New` and `Existing` are his choice, and stored as an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Account {
    ByRule,
    New,
    Existing(AccountId),
}

/// One charge, or a charge of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pair {
    With(TransactionId),
    Own,
}

/// A line of the file being filed, or a charge on a paper already in force.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Which {
    Line(u32),
    Held(TransactionId),
}

#[derive(Clone)]
pub struct Intake<'a> {
    pub file: File<'a>,
    pub reading: &'a Reading,
    pub account: Account,
    pub pairs: &'a [(Which, Pair)],
    /// His word that a list without a total is complete: the figures he was shown.
    pub accepted: Option<Listing>,
    /// One click over several files, each its own change.
    pub click: Option<&'a ClickId>,
}

/// What he is shown of a list without a total before he says it is complete.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Listing {
    pub rows: u32,
    pub out: Money,
    pub into: Money,
    /// The first and last line in the file, the earlier day first.
    pub ends: [u32; 2],
}
impl fmt::Debug for Listing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Listing({} rows)", self.rows)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Reader(Refusal),
    Pdf(PdfError),
    WhichAccount,
    MayRepeat,
    ReportDisagrees,
    Replaces(DocumentId),
    Overlaps(DocumentId),
    Rule(&'static str),
    /// The reader did not come back from this file.
    Stopped,
    /// A list without a total that he has not said is complete.
    NotProven,
    /// A spreadsheet: what it turned out to be, with nothing of what is in it.
    Book(Outcome),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CategoryKind {
    Income,
    Expense,
    NotCounted,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Use {
    Business(CategoryId),
    Personal,
    Transfer,
    SetAside,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Filing {
    Whole(Use),
    Split(Vec<(Use, Money)>),
    Review,
}
impl fmt::Debug for Filing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Filing::Whole(u) => write!(f, "Whole({u:?})"),
            Filing::Split(parts) => write!(f, "Split({} parts)", parts.len()),
            Filing::Review => f.write_str("Review"),
        }
    }
}

/// Which suggestion he accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// He has filed the shop so before, and never otherwise.
    Usual,
    /// Only the last time.
    Once,
}

#[derive(Clone)]
pub enum Decision {
    File(TransactionId, Filing),
    Amount(TransactionId, Money),
    Date(TransactionId, Date),
    Pair(LineId, Pair),
    /// "This file is not from that account."
    NotAccount(DocumentId, AccountId),
    Owner(AccountId, super::Owner),
    /// Whether the business has its own tax return.
    OwnTaxReturn(bool),
    PaidFrom(super::PaidFrom),
    Always(TransactionId, super::Always),
    Join(TransactionId, TransactionId),
    /// "Are these the same shop?" answered with no.
    NotJoined(TransactionId, TransactionId),
    SameMoney(TransactionId, TransactionId),
    NotSame(TransactionId, TransactionId),
    NoStatement(NoPaper),
    /// 90, 95, 99, or 100 for never.
    Certainty(u8),
    /// A filing with who the check was written to.
    Check(TransactionId, Filing, String),
    /// A filing he accepted from a suggestion.
    Offered(TransactionId, Filing, Offer),
    /// Moved to that account.
    Moved(TransactionId, AccountId),
    /// A split whose moved parts say where they went.
    SplitTo(TransactionId, Vec<(Use, Money, Option<AccountId>)>),
    /// The same, of a check, with who it was written to.
    SplitCheck(TransactionId, Vec<(Use, Money, Option<AccountId>)>, String),
    /// "This is my workbook of that year"; without a year, "it is not one".
    PastBook(DocumentId, Option<i32>),
    /// What a heading of his workbooks means in all of them, by its compared text; without a
    /// category, "no cost of the business".
    Heading(String, Option<CategoryId>),
    /// "Ask me about this charge again": his workbooks say it is that category; without one, he
    /// said it is personal.
    AskAgain(TransactionId, Option<CategoryId>),
    /// An export that was written and read back: what he may have sent (W3-export 7.3).
    Export(super::ExportKept),
}

#[derive(Clone)]
pub struct Answer {
    pub decision: Decision,
    pub reason: Option<String>,
}

pub enum Undo<'a> {
    Click(&'a ClickId),
    Answers(&'a [AnswerId]),
}

#[derive(PartialEq, Eq, thiserror::Error)]
pub enum BuildError {
    #[error("he has to say which account this is")]
    WhichAccount(Vec<AccountId>),
    #[error("a charge may be on a paper already filed")]
    MayRepeat(Vec<(u32, TransactionId)>),
    #[error("the yearly report and a statement disagree")]
    ReportDisagrees(Vec<(Which, Vec<TransactionId>)>),
    #[error("another file is the same statement and shows other charges")]
    Replaces(DocumentId),
    #[error("another file covers part of the same period")]
    Overlaps(DocumentId),
    #[error("two files in force would contradict each other")]
    WouldConflict(DocumentId),
    #[error("that file is already in")]
    AlreadyIn,
    #[error("that file is not in")]
    NotIn,
    #[error("those charges are of two accounts")]
    OtherAccount,
    #[error("those are two lines of one file")]
    SameDocument,
    #[error("a list without a total needs his word that it is complete")]
    NotProven(Listing),
    #[error("the file is on that account")]
    OwnAccount,
    #[error("the reading is not of that file")]
    OtherReading,
    #[error("the amount or date is out of range")]
    TooLarge,
    #[error("nothing was given")]
    Empty,
    #[error("there is no such item")]
    Unknown,
    #[error("there is already a category with that name")]
    LabelTaken,
    #[error("the same thing was answered twice")]
    SameFactTwice,
    #[error("a reason is needed")]
    ReasonNeeded,
    #[error("a split needs two parts or more")]
    SplitTooFew,
    #[error("a part cannot be zero")]
    SplitZero,
    #[error("every part has the sign of the whole")]
    SplitSign,
    #[error("the parts do not add up")]
    SplitSum { whole: Money, parts: Money },
    #[error("that charge is not in force")]
    NoSource,
    #[error("a charge on a paper already filed can only be its own")]
    OwnOnly,
    #[error("a check needs who it was written to")]
    PayeeNeeded,
    #[error("those two amounts cannot be one payment")]
    NotEqual,
    #[error("those are on the same account")]
    SameAccount,
    #[error("the first day is after the last")]
    DatesReversed,
    #[error("a rule for this charge from that day is already there")]
    RuleThere,
    #[error("a rule from an earlier day stays")]
    RuleStays,
    #[error("an upper amount is more than nothing")]
    NotPositive,
    #[error("that is not one of the choices")]
    NotAChoice,
    #[error("only a whole filing that was suggested can be accepted")]
    NotOffered,
    #[error("a workbook is of a year from 1990 to 2999")]
    YearOutOfRange,
    #[error("an export of that year has that number")]
    NumberTaken,
    #[error("a file name is a name and no path, with the ending of its kind")]
    BadFileName,
    #[error("a figure is of a category or of a place, once")]
    BadFigure,
    #[error("there is nothing to undo")]
    NothingToUndo,
    #[error("the system could not supply random numbers")]
    Random,
    #[error("the records could not be read: {0}")]
    Graph(String),
}
/// The name of the problem, never an amount.
impl fmt::Debug for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use BuildError as E;
        match self {
            E::WhichAccount(a) => write!(f, "WhichAccount({})", a.len()),
            E::MayRepeat(l) => write!(f, "MayRepeat({})", l.len()),
            E::ReportDisagrees(l) => write!(f, "ReportDisagrees({l:?})"),
            E::NotProven(l) => write!(f, "NotProven({l:?})"),
            E::Replaces(_) => f.write_str("Replaces"),
            E::Overlaps(_) => f.write_str("Overlaps"),
            E::WouldConflict(_) => f.write_str("WouldConflict"),
            E::SplitSum { .. } => f.write_str("SplitSum"),
            E::Graph(why) => write!(f, "Graph({why})"),
            other => write!(f, "{other}"),
        }
    }
}

fn reason_of(reason: Option<&str>) -> Option<&str> {
    reason.filter(|r| !r.trim().is_empty())
}

/// Files again under `to`, all in one change set and one click. A list keeps the word he gave
/// for it while its figures are the same.
///
/// # Errors
/// The file that could not move; nothing is written.
pub fn move_change(m: &Model, files: &[Intake], to: &AccountId, cx: &mut Context) -> Result<Built, (usize, BuildError)> {
    let mut work = Work::new(m).map_err(|e| (0, e))?;
    if let Some(click) = files.first().and_then(|f| f.click) {
        work.use_click(click.node());
    }
    let moving: Vec<_> = files.iter().map(|f| intake::document_of(&f.file.sha256)).collect();
    let mut moved = vec![];
    let papers = facts::papers(work.view()).map_err(|e| (0, e.into()))?;
    let join = same::joins(work.view(), &papers, &to.node(), &moving).map_err(|e| (0, BuildError::Graph(e.to_string())))?;
    // The charge of every line before anything moves, to see which of them joined another.
    let mut before = vec![];
    for (n, document) in moving.iter().enumerate() {
        let found = facts::lines_of_document(work.view(), document).map_err(|e| (n, e.into()))?;
        for line in found {
            before.push((facts::membership(work.view(), &line).map_err(|e| (n, e.into()))?, line));
        }
    }
    for (n, (i, document)) in files.iter().zip(&moving).enumerate() {
        let at = |e: BuildError| (n, e);
        let paper = facts::in_force(work.view(), document).map_err(|e| at(e.into()))?.ok_or_else(|| at(BuildError::NotIn))?;
        if paper.account == to.node() {
            continue;
        }
        // A newer reader's reading is never filed over.
        if paper.version > i64::from(m.reader_version) {
            return Err(at(BuildError::AlreadyIn));
        }
        if !intake::reads_as(work.view(), &paper, i.reading, m.reader_version.into()).map_err(|e| at(e.into()))? {
            return Err(at(BuildError::OtherReading));
        }
        let intake = Intake { account: Account::Existing(to.clone()), ..*i };
        let filing = intake::Filing { intake: &intake, document: document.clone(), old: vec![], reason: None, by_amount: m.by_amount(), moving: &moving, join: &join };
        moved.push((n, document, intake::file(&mut work, cx, &filing, m.reader_version).map_err(at)?));
    }
    if moved.is_empty() {
        return Err((0, BuildError::Empty));
    }
    said_follows(&mut work, cx, &before).map_err(|e| (0, e))?;
    let papers = facts::papers(work.view()).map_err(|e| (0, e.into()))?;
    // Where a report and a list disagree nothing is asked: both rows are counted as before, and
    // he has said that the account is one. What the records may never hold is still refused.
    for (n, document, _) in &moved {
        intake::contradiction(work.view(), &papers, document).map_err(|e| (*n, e))?;
    }
    let documents: Vec<NamedNode> = moved.iter().map(|m| m.1.clone()).collect();
    let lone = check::lone_rows(work.view(), &papers, &documents, true).map_err(|e| (0, e.into()))?;
    let mut built = work.finish();
    built.lone = lone;
    Ok(built)
}

/// How he has filed a charge.
#[derive(PartialEq, Eq)]
struct FiledAs {
    used: String,
    category: Option<NamedNode>,
    parts: Vec<(String, Option<NamedNode>, Money)>,
}

fn filed_as(v: View<'_>, tx: &NamedNode) -> Result<Option<(NamedNode, FiledAs)>, BuildError> {
    let Some(answer) = v.winner(tx, class::FILING)? else { return Ok(None) };
    let used = v.text(&answer, vocab::USE)?.ok_or(BuildError::Graph("a filing says nothing".into()))?;
    let mut parts = vec![];
    for part in facts::parts(v, &answer)? {
        let money = v.money(&part, vocab::AMOUNT)?.ok_or(BuildError::Graph("a part has no amount".into()))?;
        parts.push((v.text(&part, vocab::USE)?.unwrap_or_default(), v.node(&part, vocab::CATEGORY)?, money));
    }
    parts.sort_by(|a, b| (&a.0, a.1.as_ref().map(NamedNode::as_str), a.2).cmp(&(&b.0, b.1.as_ref().map(NamedNode::as_str), b.2)));
    let category = v.node(&answer, vocab::CATEGORY)?;
    Ok(Some((answer, FiledAs { used, category, parts })))
}

/// His filing of a charge. "Ask me" is none: it neither goes along nor stands against one.
fn real_filing(v: View<'_>, tx: &NamedNode) -> Result<Option<(NamedNode, FiledAs)>, BuildError> {
    Ok(filed_as(v, tx)?.filter(|f| f.1.used != "review"))
}

/// A figure of his on a charge, with the answer that gave it.
fn corrected<T>(v: View<'_>, tx: &NamedNode, of: impl Fn(View<'_>, &NamedNode) -> view::Read<Option<T>>) -> Result<Option<(NamedNode, T)>, BuildError> {
    let mut found = None;
    for answer in v.answers(tx, class::OVERRIDE)? {
        if let Some(value) = of(v, &answer)? {
            found = Some((answer, value));
        }
    }
    Ok(found)
}

/// A charge that lost every line to another takes there what he said of it: how he filed it, and
/// the amount and date he corrected, each with its reason. Where the charge that stays says
/// otherwise, it goes back to review. All of it is part of the click, so that one undo takes it
/// back.
fn said_follows(work: &mut Work<'_>, cx: &mut Context, before: &[(NamedNode, NamedNode)]) -> Result<(), BuildError> {
    let mut joined = BTreeMap::new();
    for (old, line) in before {
        if !facts::current_lines(work.view(), old)?.is_empty() {
            continue;
        }
        for follower in facts::followers(work.view(), line)? {
            let now = facts::membership(work.view(), &follower)?;
            if now != *old && facts::line(work.view(), &follower)?.current {
                joined.insert((old.as_str().to_owned(), now.as_str().to_owned()), (old.clone(), now));
            }
        }
    }
    let mut touched = vec![];
    for (old, stays) in joined.into_values() {
        let mut review = false;
        let amount = corrected(work.view(), &old, |v, a| v.money(a, vocab::AMOUNT))?;
        let date = corrected(work.view(), &old, |v, a| v.date(a, vocab::DATE))?;
        if let Some((answer, mine)) = amount {
            match corrected(work.view(), &stays, |v, a| v.money(a, vocab::AMOUNT))? {
                Some((_, theirs)) => review |= theirs != mine,
                None => {
                    let reason = work.view().text(&answer, vocab::REASON)?;
                    let copy = work.answer(cx, class::OVERRIDE, Some(&stays), reason.as_deref())?;
                    work.state(&copy, vocab::AMOUNT, lit::money(mine).ok_or(BuildError::TooLarge)?)?;
                    touched.push(stays.clone());
                }
            }
        }
        if let Some((answer, mine)) = date {
            match corrected(work.view(), &stays, |v, a| v.date(a, vocab::DATE))? {
                Some((_, theirs)) => review |= theirs != mine,
                None => {
                    let reason = work.view().text(&answer, vocab::REASON)?;
                    let copy = work.answer(cx, class::OVERRIDE, Some(&stays), reason.as_deref())?;
                    work.state(&copy, vocab::DATE, lit::date(mine))?;
                    touched.push(stays.clone());
                }
            }
        }
        let mut copy_of = None;
        if let Some((answer, mine)) = real_filing(work.view(), &old)? {
            let reason = work.view().text(&answer, vocab::REASON)?;
            match real_filing(work.view(), &stays)? {
                None => copy_of = Some((mine, reason)),
                // The same, but only the one that leaves says why.
                Some((theirs_answer, theirs)) if theirs == mine => {
                    if reason.is_some() && work.view().text(&theirs_answer, vocab::REASON)?.is_none() {
                        copy_of = Some((mine, reason));
                    }
                }
                Some(_) => review = true,
            }
        }
        if review {
            let why = match filed_as(work.view(), &stays)? {
                Some((answer, _)) => work.view().text(&answer, vocab::REASON)?,
                None => None,
            };
            let asked = work.answer(cx, class::FILING, Some(&stays), why.as_deref())?;
            work.state(&asked, vocab::USE, lit::text("review"))?;
            touched.push(stays.clone());
        } else if let Some((mine, reason)) = copy_of {
            let copy = work.answer(cx, class::FILING, Some(&stays), reason.as_deref())?;
            work.state(&copy, vocab::USE, lit::text(&mine.used))?;
            if let Some(category) = mine.category {
                work.state(&copy, vocab::CATEGORY, category)?;
            }
            for (used, category, money) in mine.parts {
                let part = work.mint(cx, "p")?;
                work.typed(&part, class::PART)?;
                work.state(&part, vocab::PART_OF, copy.clone())?;
                work.state(&part, vocab::AMOUNT, lit::money(money).ok_or(BuildError::TooLarge)?)?;
                work.state(&part, vocab::USE, lit::text(&used))?;
                if let Some(category) = category {
                    work.state(&part, vocab::CATEGORY, category)?;
                }
            }
            touched.push(stays);
        }
    }
    if !touched.is_empty() {
        work.derive(&[], &touched)?;
    }
    Ok(())
}

/// `None`: nothing new. A filed document with another account given is filed again under it.
///
/// # Errors
/// What has to be asked of him before the file can be stored.
pub fn statement_change(m: &Model, i: &Intake, cx: &mut Context) -> Result<Option<Built>, BuildError> {
    let mut work = Work::new(m)?;
    let document = intake::document_of(&i.file.sha256);
    if work.view().kept_out(&document)?.is_some() {
        return Ok(None);
    }
    if let Some(paper) = facts::in_force(work.view(), &document)? {
        let same_account = match &i.account {
            Account::ByRule => true,
            Account::Existing(a) => a.node() == paper.account,
            Account::New => false,
        };
        // A newer reader's reading is never filed over, whatever account is given.
        let reader = i64::from(m.reader_version);
        if paper.version > reader || (paper.version == reader && same_account) {
            return Ok(None);
        }
    }
    if let Some(click) = i.click {
        work.use_click(click.node());
    }
    let filing = intake::Filing { intake: i, document, old: vec![], reason: None, by_amount: m.by_amount(), moving: &[], join: &BTreeMap::new() };
    intake::file(&mut work, cx, &filing, m.reader_version)?;
    Ok(Some(work.finish()))
}

/// Files the new document and takes the old one out, in one change.
///
/// # Errors
/// As for a statement; also when the old one is not in force or the new one already is.
pub fn replace_change(m: &Model, old: &DocumentId, i: &Intake, reason: Option<&str>, cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    let (old, document) = (old.node(), intake::document_of(&i.file.sha256));
    if facts::in_force(work.view(), &old)?.is_none() {
        return Err(BuildError::NotIn);
    }
    if document == old || facts::in_force(work.view(), &document)?.is_some() {
        return Err(BuildError::AlreadyIn);
    }
    // An answer keeps the new file out: that answer is undone first.
    if work.view().kept_out(&document)?.is_some() {
        return Err(BuildError::NotIn);
    }
    let mut olds = vec![old.clone()];
    olds.extend(intake::copies(work.view(), &old, &document)?);
    if let Some(click) = i.click {
        work.use_click(click.node());
    }
    let filing = intake::Filing { intake: i, document, old: olds, reason: reason_of(reason), by_amount: m.by_amount(), moving: &[], join: &BTreeMap::new() };
    intake::file(&mut work, cx, &filing, m.reader_version)?;
    Ok(work.finish())
}

/// # Errors
/// The document is unknown or not in force.
pub fn remove_change(m: &Model, d: &DocumentId, reason: Option<&str>, cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    let document = d.node();
    if !work.view().is_a(&document, class::DOCUMENT)? {
        return Err(BuildError::Unknown);
    }
    if facts::in_force(work.view(), &document)?.is_none() {
        return Err(BuildError::NotIn);
    }
    work.answer(cx, class::REMOVAL, Some(&document), reason_of(reason))?;
    let charges = work.charges_of(std::slice::from_ref(&document))?;
    work.derive(std::slice::from_ref(&document), &charges)?;
    Ok(work.finish())
}

impl Refused {
    /// The name a refusal is stored under.
    pub fn name(&self) -> String {
        match self {
            Refused::Reader(r) => r.name().to_owned(),
            Refused::Pdf(e) => match e {
                PdfError::Damaged => "damaged",
                PdfError::Locked => "locked",
                PdfError::TooLarge => "too-large",
                PdfError::NoText => "no-text",
                PdfError::HiddenText => "hidden-text",
            }
            .to_owned(),
            Refused::Book(outcome) => outcome.name().to_owned(),
            Refused::Stopped => "reader-stopped".to_owned(),
            Refused::NotProven => "not-proven".to_owned(),
            Refused::WhichAccount => "which-account".to_owned(),
            Refused::MayRepeat => "may-repeat".to_owned(),
            Refused::ReportDisagrees => "report-disagrees".to_owned(),
            Refused::Replaces(_) => "replaces-statement".to_owned(),
            Refused::Overlaps(_) => "overlaps-statement".to_owned(),
            Refused::Rule(shape) => shape.chars().enumerate().fold("rule-".to_owned(), |mut out, (i, c)| {
                if c.is_ascii_uppercase() && i > 0 {
                    out.push('-');
                }
                out.push(c.to_ascii_lowercase());
                out
            }),
        }
    }
    fn at(&self) -> Option<Region> {
        match self {
            Refused::Reader(
                Refusal::BadDate(r)
                | Refusal::DateOutsidePeriod(r)
                | Refusal::BadAmount(r)
                | Refusal::UnreadRow(r)
                | Refusal::BadTable(r)
                | Refusal::UnknownWord(r)
                | Refusal::RowSum(r)
                | Refusal::BrokenChain(r),
            ) => Some(*r),
            _ => None,
        }
    }
    /// A refusal that only a table gets.
    fn of_a_table(&self) -> bool {
        use Refusal as R;
        matches!(self, Refused::NotProven | Refused::Book(_))
            || matches!(self, Refused::Reader(R::NoRows | R::CutShort | R::BadTable(_) | R::Resaved | R::UnknownWord(_) | R::RowSum(_) | R::BrokenChain(_)))
    }
    fn against(&self) -> Option<&DocumentId> {
        match self {
            Refused::Replaces(d) | Refused::Overlaps(d) => Some(d),
            _ => None,
        }
    }
}

/// Stores a file that was refused, and why. `None`: that is already stored.
///
/// # Errors
/// The records could not be read.
pub fn refused_change(m: &Model, f: &File, why: Refused, cx: &mut Context) -> Result<Option<Built>, BuildError> {
    let mut work = Work::new(m)?;
    let document = intake::document_of(&f.sha256);
    if work.view().kept_out(&document)?.is_some() {
        return Ok(None);
    }
    let (name, against) = (why.name(), why.against().map(DocumentId::node));
    for reading in facts::readings(work.view(), &document)? {
        let v = work.view();
        let same = v.int(&reading, vocab::READER_VERSION)?.is_some_and(|n| n >= i64::from(m.reader_version))
            && v.text(&reading, vocab::REFUSAL)?.as_deref() == Some(name.as_str())
            && v.node(&reading, vocab::AGAINST)? == against;
        if same {
            return Ok(None);
        }
    }
    intake::add_document(&mut work, cx, f, &document)?;
    let method = if why.of_a_table() || f.media_type == "text/csv" { Method::Table } else { Method::Text };
    let id = intake::reading_node(&mut work, cx, &document, m.reader_version, 0, method)?;
    work.state(&id, vocab::REFUSAL, lit::text(&name))?;
    if let Some(region) = why.at() {
        work.state(&id, vocab::REFUSED_AT, lit::region(&region))?;
    }
    if let Some(other) = against {
        work.state(&id, vocab::AGAINST, other)?;
    }
    Ok(Some(work.finish()))
}

pub(super) fn kind_word(kind: CategoryKind) -> &'static str {
    match kind {
        CategoryKind::Income => "income",
        CategoryKind::Expense => "expense",
        CategoryKind::NotCounted => "not-counted",
    }
}

pub(super) fn add_category(work: &mut Work<'_>, cx: &mut Context, label: &str, kind: CategoryKind) -> Result<CategoryId, BuildError> {
    let plain = |s: &str| s.trim().to_lowercase();
    if label.trim().is_empty() {
        return Err(BuildError::Empty);
    }
    for other in work.view().all_of(class::CATEGORY)? {
        if work.view().text(&other, vocab::LABEL)?.is_some_and(|l| plain(&l) == plain(label)) {
            return Err(BuildError::LabelTaken);
        }
    }
    let node = work.mint(cx, "c")?;
    work.typed(&node, class::CATEGORY)?;
    work.state(&node, vocab::LABEL, lit::text(label))?;
    work.state(&node, vocab::KIND, lit::text(kind_word(kind)))?;
    CategoryId::parse(node.as_str()).ok_or(BuildError::Random)
}

/// # Errors
/// The name is blank or taken.
pub fn category_change(m: &Model, label: &str, kind: CategoryKind, cx: &mut Context) -> Result<(CategoryId, Built), BuildError> {
    let mut work = Work::new(m)?;
    let id = add_category(&mut work, cx, label, kind)?;
    Ok((id, work.finish()))
}

/// One click: all its answers, or none.
///
/// # Errors
/// The first answer that cannot be taken.
pub fn answer_change(m: &Model, answers: &[Answer], cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    answer::answers(&mut work, cx, answers)?;
    Ok(work.finish())
}

/// What his word about a heading is, for `headings_change`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeadingTo {
    Existing(CategoryId),
    /// A category of this name, made in the same change.
    New(String),
    /// No cost of the business.
    NoCost,
}

/// The category of costs with this name, if there is one. A category of another kind with the name
/// is not found: making one of that name is refused as ever.
fn expense_named(work: &Work<'_>, label: &str) -> Result<Option<CategoryId>, BuildError> {
    let plain = |s: &str| s.trim().to_lowercase();
    let v = work.view();
    for node in v.all_of(class::CATEGORY)? {
        if v.text(&node, vocab::LABEL)?.is_some_and(|l| plain(&l) == plain(label)) && v.text(&node, vocab::KIND)?.as_deref() == Some("expense") {
            return Ok(CategoryId::parse(node.as_str()));
        }
    }
    Ok(None)
}

/// One screen's answers about headings, with the categories they make: all, or none.
///
/// # Errors
/// The list is empty or names a heading twice; a new name is blank or taken; a category is not there.
pub fn headings_change(m: &Model, list: &[(String, HeadingTo)], cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    if list.is_empty() {
        return Err(BuildError::Empty);
    }
    let plain = |s: &str| s.trim().to_lowercase();
    // Two headings that name one new category share it.
    let mut made: Vec<(String, CategoryId)> = Vec::new();
    let mut answers = Vec::new();
    for (text, to) in list {
        let category = match to {
            HeadingTo::Existing(category) => Some(category.clone()),
            HeadingTo::NoCost => None,
            HeadingTo::New(name) => match made.iter().find(|(n, _)| *n == plain(name)) {
                Some((_, id)) => Some(id.clone()),
                None => {
                    // A name he already has is that category, if it is one of costs.
                    let id = match expense_named(&work, name)? {
                        Some(id) => id,
                        None => add_category(&mut work, cx, name, CategoryKind::Expense)?,
                    };
                    made.push((plain(name), id.clone()));
                    Some(id)
                }
            },
        };
        answers.push(Answer { decision: Decision::Heading(text.clone(), category), reason: None });
    }
    answer::answers(&mut work, cx, &answers)?;
    Ok(work.finish())
}

/// Takes answers back; undoing an undo brings them back.
///
/// # Errors
/// Nothing to undo, or it would put two files in force that contradict each other.
pub fn undo_change(m: &Model, what: Undo, cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    answer::undo(&mut work, cx, what, true)?;
    Ok(work.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        graph::Records,
        journal::{DataKey, Journal},
        model::check,
        read::{prove, Draft, Kind, Label, Line, Proof, Rules},
        rows::Traced,
    };

    struct Counted(u128);
    impl Mint for Counted {
        fn id(&mut self) -> Result<[u8; 16], journal::Error> {
            self.0 += 1;
            Ok(self.0.to_be_bytes())
        }
    }

    fn traced<T>(value: T, text: &str) -> Traced<T> {
        Traced { value, text: text.to_owned(), region: Region { page: 1, left: 1, top: 1, right: 9, bottom: 9 } }
    }

    fn statement(cents: i64) -> Reading {
        let day = |day| Date { year: 2025, month: 6, day };
        let amount = || traced(Money::from_cents(cents), &Money::from_cents(cents).to_string());
        let line = Line {
            kind: Kind::Purchase,
            made: None,
            posted: Some(traced(day(2), "06/02")),
            description: vec![],
            amount: amount(),
            reference: None,
            merchant_code: None,
            card: None,
            fee: None,
            through: None,
        };
        let draft = Draft {
            lines: vec![line],
            totals: vec![(Kind::Purchase, amount())],
            previous: Some(traced(Money::ZERO, "0.00")),
            new: Some(amount()),
            closing: Some(traced(day(20), "06/20")),
            account: Some(traced("1111".to_owned(), "1111")),
            ..Draft::default()
        };
        let rules = Rules { proof: Proof::Balanced, required: &[Label::Closing], signed_totals: true };
        prove("invented", &rules, draft).expect("adds up")
    }

    fn file_one(m: &mut Model, mint: &mut Counted, n: u8, cents: i64) {
        let reading = statement(cents);
        let file = File { sha256: [n; 32], name: "x.pdf", bytes: 1, media_type: "application/pdf", pages: None };
        let intake = Intake { file, reading: &reading, account: Account::ByRule, pairs: &[], accepted: None, click: None };
        let built = statement_change(m, &intake, &mut Context { now: Time(0), mint }).expect("builds").expect("new");
        m.commit(built).expect("commits");
    }

    /// T14: the refused undo, forced through, leaves records the whole check faults.
    #[test]
    fn the_refused_undo_would_have_failed_the_whole_check() {
        let dir = tempfile::tempdir().expect("a folder");
        let journal = Journal::open(&dir.path().join("j"), &DataKey::from_bytes([1; 32])).expect("opens");
        let mut m = Model::open(Records::load(journal).expect("loads")).expect("a model");
        let mut mint = Counted(0);
        file_one(&mut m, &mut mint, 1, 1_250);
        let removal = remove_change(&m, &DocumentId::of(&[1; 32]), None, &mut Context { now: Time(0), mint: &mut mint }).expect("removes");
        let click = removal.click().cloned().expect("a click");
        m.commit(removal).expect("commits");
        file_one(&mut m, &mut mint, 2, 1_300);
        let mut cx = Context { now: Time(0), mint: &mut mint };
        assert!(matches!(undo_change(&m, Undo::Click(&click), &mut cx), Err(BuildError::WouldConflict(_))));
        assert_eq!(check::all(&m).expect("checks"), vec![]);
        let mut work = Work::new(&m).expect("a workbench");
        answer::undo(&mut work, &mut cx, Undo::Click(&click), false).expect("forced");
        let forced = work.finish();
        m.commit(forced).expect("the shapes allow it");
        let found = check::all(&m).expect("checks");
        assert!(found.iter().any(|f| f.what == "periods"), "{found:?}");
    }
}
