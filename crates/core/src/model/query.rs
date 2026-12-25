//! Reads. Every number leads back to a place on a page or to an answer with a reason.
use super::{
    build::{Filing, Offer, Use},
    facts,
    ids::*,
    lit::{self, Time},
    place,
    view::{Papers, View},
    vocab::{self, class},
    Model,
};
use crate::{money::Money, read::{Date, Kind}, rows::Region};
use oxigraph::model::NamedNode;
use std::{collections::BTreeMap, fmt};

#[derive(PartialEq, Eq, thiserror::Error)]
pub enum QueryError {
    #[error("there is no such item")]
    Unknown,
    #[error("a total is too large")]
    Overflow,
    #[error("the records are damaged: {0}")]
    Damaged(&'static str),
    #[error("the records could not be read: {0}")]
    Graph(String),
}
impl fmt::Debug for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    Amount,
    Date,
    Filing,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Current {
    Amount(Money),
    Date(Date),
    Filing(Option<Filing>),
    NoSource,
}
impl fmt::Debug for Current {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Current::Amount(_) => f.write_str("Amount(..)"),
            Current::Date(_) => f.write_str("Date(..)"),
            Current::Filing(x) => write!(f, "Filing({x:?})"),
            Current::NoSource => f.write_str("NoSource"),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum Source {
    Page { document: DocumentId, line: LineId, region: Region, text: String },
    /// A cell of a table: `row` and `column` from 1.
    Cell { document: DocumentId, line: LineId, row: u32, column: u32, text: String },
    /// An undated fee; the region of the closing date, if printed.
    PeriodEnd { document: DocumentId, region: Option<Region> },
    Owner { answer: AnswerId, at: Time, reason: Option<String>, instead_of: Option<Box<Source>> },
    /// `Fact::Filing` only.
    NotAnswered,
}
impl fmt::Debug for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Source::Page { .. } => "Page",
            Source::Cell { .. } => "Cell",
            Source::PeriodEnd { .. } => "PeriodEnd",
            Source::Owner { .. } => "Owner",
            Source::NotAnswered => "NotAnswered",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Held {
    SourcesDisagree,
    SplitDiffers,
    /// His "one charge" is gone and nothing says what this is instead.
    NotAnswered,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Row {
    pub id: TransactionId,
    pub date: Date,
    pub amount: Money,
    pub account: AccountId,
    pub kind: Kind,
    pub description: Vec<String>,
    pub filing: Option<Filing>,
    pub held: Option<Held>,
    /// The first description row of every current line, the first line's first.
    pub texts: Vec<String>,
    pub card: Option<String>,
    pub through: Option<String>,
    pub fee: Option<Money>,
    pub reference: Option<String>,
    pub layout: String,
    /// The amount as printed, never a corrected one.
    pub printed: Money,
    /// The earliest days printed on its current lines.
    pub made: Option<Date>,
    pub posted: Option<Date>,
    /// He filed it as "look again": `filing` is empty, as with no answer.
    pub sent_back: bool,
    /// The answer in force that filed it, or sent it back.
    pub filed_by: Option<AnswerId>,
    /// He accepted the filing from this sort of suggestion.
    pub offered: Option<Offer>,
    pub payee: Option<String>,
    /// Where the money of a filing, or of each moved part, went.
    pub to: Vec<(Money, AccountId)>,
}
impl fmt::Debug for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Row({:?}, {:?}, {:?})", self.kind, self.filing, self.held)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Filed(Use),
    NotFiled(Kind),
    Held,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    In(ReadingId),
    Refused { name: String, against: Option<DocumentId> },
    /// The removal, replacement or undo that keeps it out.
    Out(AnswerId),
    /// Stored, with no reading yet.
    Waiting,
}

impl From<String> for QueryError {
    fn from(why: String) -> Self {
        QueryError::Graph(why)
    }
}

fn used(v: View<'_>, node: &NamedNode) -> Result<Use, QueryError> {
    Ok(match v.text(node, vocab::USE)?.as_deref() {
        Some("business") => {
            let category = v.node(node, vocab::CATEGORY)?.and_then(|c| CategoryId::parse(c.as_str()));
            Use::Business(category.ok_or(QueryError::Damaged("a category is missing"))?)
        }
        Some("personal") => Use::Personal,
        Some("transfer") => Use::Transfer,
        Some("set-aside") => Use::SetAside,
        _ => return Err(QueryError::Damaged("a use is unknown")),
    })
}

/// The filing in force, its parts in one fixed order.
fn filing_of(v: View<'_>, tx: &NamedNode) -> Result<Option<Filing>, QueryError> {
    v.node(tx, vocab::FILING)?.map(|answer| filing_from(v, &answer)).transpose()
}

/// What a filing answer says.
fn filing_from(v: View<'_>, answer: &NamedNode) -> Result<Filing, QueryError> {
    match v.text(answer, vocab::USE)?.as_deref() {
        Some("review") => return Ok(Filing::Review),
        Some("split") => {}
        _ => return Ok(Filing::Whole(used(v, answer)?)),
    }
    let mut parts = vec![];
    for part in facts::parts(v, answer)? {
        let money = v.money(&part, vocab::AMOUNT)?.ok_or(QueryError::Damaged("a part has no amount"))?;
        parts.push((used(v, &part)?, money));
    }
    parts.sort();
    Ok(Filing::Split(parts))
}

fn id<T>(node: &NamedNode, parse: fn(&str) -> Option<T>) -> Result<T, QueryError> {
    parse(node.as_str()).ok_or(QueryError::Damaged("a name is not in its form"))
}

/// The stored region of a printed value; none rather than one that marks nothing.
pub(super) fn spot(r: Region, export: bool) -> Option<Spot> {
    if export {
        let cell = |n: i32| u32::try_from(n).ok().filter(|n| *n > 0);
        return Some(Spot::Cell { row: cell(r.top)?, column: cell(r.left)? });
    }
    (r.page > 0 && r.right > r.left && r.bottom > r.top).then_some(Spot::Page(r))
}

/// When it was stored; none where the records do not say, so that no day is made up.
pub(super) fn time_of(v: View<'_>, node: &NamedNode) -> Result<Option<Time>, QueryError> {
    Ok(v.object(node, vocab::PROV_ENDED_AT)?.and_then(|t| lit::read_time(&t)))
}

/// When the first reading of its file that found this line was made: a newer reader writes the
/// line anew, after the one it follows.
fn first_read(v: View<'_>, line: &facts::Line) -> Result<Option<Time>, QueryError> {
    let mut found = vec![];
    for older in facts::chain(v, &line.id)? {
        for (_, reading) in facts::showing(v, &older)? {
            if v.node(&reading, vocab::PROV_USED)?.as_ref() == Some(&line.document) {
                found.extend(time_of(v, &reading)?);
            }
        }
    }
    Ok(found.into_iter().min())
}

/// An answer as it stands in the history, and whether he gave it: what HARVEST stored by itself
/// is no answer of his. Whether it holds is for the caller to say.
fn past(v: View<'_>, answer: &NamedNode, did: Did) -> Result<(Past, bool), QueryError> {
    let mut gone = None;
    if !v.live(answer)? {
        for undo in v.pointing(vocab::UNDOES, answer)? {
            if v.live(&undo)? {
                let at = time_of(v, &undo)?;
                gone = Some(gone.flatten().into_iter().chain(at).min());
            }
        }
    }
    let number = v.int(answer, vocab::NUMBER)?.unwrap_or_default();
    let his = v.text(answer, vocab::BY)?.as_deref() == Some("owner");
    let answer_id = id(answer, AnswerId::parse)?;
    let past = Past { answer: answer_id, number, at: time_of(v, answer)?, reason: v.text(answer, vocab::REASON)?, gone, holds: false, did };
    Ok((past, his))
}

/// The filing answer in force for a charge: the one it is filed by, or that sent it back. None
/// while a split is set aside because the amount is another now.
fn filing_in_force(v: View<'_>, tx: &NamedNode) -> Result<Option<NamedNode>, QueryError> {
    if let Some(answer) = v.node(tx, vocab::FILING)? {
        return Ok(Some(answer));
    }
    let Some(answer) = v.winner(tx, class::FILING)? else { return Ok(None) };
    let sent_back = v.text(&answer, vocab::USE)?.as_deref() == Some("review");
    Ok(sent_back.then_some(answer))
}

/// The answer whose amount, or day, the charge has.
fn mended_by(v: View<'_>, tx: &NamedNode, fact: &str) -> Result<Option<NamedNode>, QueryError> {
    let mut found = None;
    for answer in v.answers(tx, class::OVERRIDE)? {
        if v.object(&answer, fact)?.is_some() {
            found = Some(answer);
        }
    }
    Ok(found)
}

/// Amount before day, so that the two of one click keep their places.
fn rank(did: &Did) -> u8 {
    match did {
        Did::Amount(_) => 0,
        Did::Date(_) => 1,
        _ => 2,
    }
}

/// The pairing answers that name this charge, or are about a line that is or was filed as it.
fn pairings(v: View<'_>, tx: &NamedNode) -> Result<Vec<NamedNode>, QueryError> {
    let mut lines = v.pointing(vocab::PAIRED_WITH, tx)?;
    lines.extend(facts::lines_of(v, tx)?);
    let mut found = v.pointing(vocab::TO, tx)?;
    for line in lines {
        found.extend(v.pointing(vocab::ABOUT, &line)?);
    }
    found.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    found.dedup();
    let mut out = vec![];
    for answer in found {
        if v.is_a(&answer, class::PAIRING)? {
            out.push(answer);
        }
    }
    Ok(out)
}

/// What a pairing said, as seen from this charge.
fn paired(v: View<'_>, tx: &NamedNode, answer: &NamedNode) -> Result<Did, QueryError> {
    let lacks = QueryError::Damaged("an answer lacks something");
    let (Some(line), Some(to)) = (v.node(answer, vocab::ABOUT)?, v.node(answer, vocab::TO)?) else { return Err(lacks) };
    let line = facts::line(v, &line)?;
    let original = line.paired_with.clone();
    // The line stays with the charge it was filed as: he said it is a payment of its own.
    if to == original && original == *tx {
        return Ok(Did::NotSame(None));
    }
    if to == *tx {
        return Ok(Did::SamePayment(Some(Other::Line {
            charge: id(&original, TransactionId::parse)?,
            date: line.made.or(line.posted).unwrap_or(line.paper.to),
            amount: line.amount,
            account: id(&line.paper.account, AccountId::parse)?,
            text: description(v, &line.id)?.into_iter().next(),
        })));
    }
    // A charge no line was ever filed as is one he made by saying "a payment of its own".
    if original == *tx && v.pointing(vocab::PAIRED_WITH, &to)?.is_empty() {
        // A new charge, made for the line he took out of this one.
        return Ok(Did::NotSame(None));
    }
    Ok(Did::SamePayment(Some(Other::Charge(id(&to, TransactionId::parse)?))))
}

/// A printed value of a line as a place on a page.
fn page(v: View<'_>, line: &facts::Line, fact: &str) -> Result<Source, QueryError> {
    let value = facts::values(v, &line.id)?.remove(fact).ok_or(QueryError::Damaged("a value is missing"))?.0;
    let document = id(&line.document, DocumentId::parse)?;
    let region = facts::region(v, &value)?.ok_or(QueryError::Damaged("a value has no place"))?;
    let text = v.text(&value, vocab::TEXT)?.ok_or(QueryError::Damaged("a value has no text"))?;
    let line_id = id(&line.id, LineId::parse)?;
    if !line.paper.export {
        return Ok(Source::Page { document, line: line_id, region, text });
    }
    let number = |n: i32| u32::try_from(n).map_err(|_| QueryError::Damaged("a cell has no number"));
    Ok(Source::Cell { document, line: line_id, row: number(region.top)?, column: number(region.left)?, text })
}

/// Where a date comes from without his correction.
fn printed_date(v: View<'_>, lines: &[facts::Line]) -> Result<Source, QueryError> {
    if let Some(line) = lines.iter().find(|l| l.made.is_some()) {
        return page(v, line, vocab::MADE);
    }
    if let Some(line) = lines.iter().find(|l| l.posted.is_some()) {
        return page(v, line, vocab::POSTED);
    }
    let line = lines.first().ok_or(QueryError::Unknown)?;
    let region = match facts::values(v, &line.paper.statement)?.get(vocab::CLOSING) {
        Some(closing) => facts::region(v, &closing.0)?,
        None => None,
    };
    Ok(Source::PeriodEnd { document: id(&line.document, DocumentId::parse)?, region })
}

fn owner(v: View<'_>, answer: &NamedNode, instead_of: Option<Source>) -> Result<Source, QueryError> {
    let at = v.object(answer, vocab::PROV_ENDED_AT)?.and_then(|t| lit::read_time(&t));
    Ok(Source::Owner {
        answer: id(answer, AnswerId::parse)?,
        at: at.ok_or(QueryError::Damaged("an answer has no time"))?,
        reason: v.text(answer, vocab::REASON)?,
        instead_of: instead_of.map(Box::new),
    })
}

/// Where a printed value stands in its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// On a page as shown, in hundredths of a point.
    Page(Region),
    /// A cell of a table, from 1.
    Cell { row: u32, column: u32 },
}

/// One file that shows a charge: what it prints of it, and where.
#[derive(Clone, PartialEq, Eq)]
pub struct OnPaper {
    pub document: DocumentId,
    pub name: String,
    pub pages: Option<u32>,
    /// The printed row.
    pub whole: Option<Spot>,
    pub amount: Money,
    pub amount_at: Option<Spot>,
    /// The day it was made, else posted; none for a fee without a day.
    pub date: Option<Date>,
    pub date_at: Option<Spot>,
    /// When the line was first read from this file.
    pub read: Option<Time>,
}
impl fmt::Debug for OnPaper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OnPaper({:?} {:?} {:?})", self.whole, self.amount_at, self.date_at)
    }
}

/// The other payment an answer about two names.
#[derive(Clone, PartialEq, Eq)]
pub enum Other {
    Charge(TransactionId),
    /// A line that was put on this charge: what it shows, and the charge it was filed as.
    Line { charge: TransactionId, date: Date, amount: Money, account: AccountId, text: Option<String> },
}

/// What one answer of his said of a charge.
#[derive(Clone, PartialEq, Eq)]
pub enum Did {
    Filed(Filing),
    Amount(Money),
    Date(Date),
    /// "This line is this payment": the other one, where there was another.
    SamePayment(Option<Other>),
    SameMoney(TransactionId),
    NotSame(Option<TransactionId>),
    PaidFrom,
}

impl fmt::Debug for Did {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Did::Filed(_) => "Filed",
            Did::Amount(_) => "Amount",
            Did::Date(_) => "Date",
            Did::SamePayment(_) => "SamePayment",
            Did::SameMoney(_) => "SameMoney",
            Did::NotSame(_) => "NotSame",
            Did::PaidFrom => "PaidFrom",
        })
    }
}

/// One stored answer of his about a charge, in force or not.
#[derive(Clone, PartialEq, Eq)]
pub struct Past {
    pub answer: AnswerId,
    /// The order of the click that stored it.
    pub number: i64,
    pub at: Option<Time>,
    pub reason: Option<String>,
    /// Set if it is taken back; within, when.
    pub gone: Option<Option<Time>>,
    /// Whether it is what holds now.
    pub holds: bool,
    pub did: Did,
}
impl fmt::Debug for Past {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Past({}, gone: {})", self.number, self.gone.is_some())
    }
}

/// What orders a row: its date, then its place on the page.
type Placed = ((Date, u32, i32, i32), Row);

pub(super) fn description(v: View<'_>, line: &NamedNode) -> Result<Vec<String>, QueryError> {
    let mut rows = vec![];
    for value in v.pointing(vocab::OF, line)? {
        if let Some(text) = v.text(&value, vocab::DESCRIPTION)? {
            let place = facts::region(v, &value)?.ok_or(QueryError::Damaged("a value has no place"))?;
            rows.push(((place.page, place.top, place.left), value.into_string(), text));
        }
    }
    rows.sort();
    Ok(rows.into_iter().map(|r| r.2).collect())
}

pub(super) fn row(v: View<'_>, tx: &NamedNode) -> Result<Option<Placed>, QueryError> {
    let held = match v.text(tx, vocab::HELD)?.as_deref() {
        Some("no-source") => return Ok(None),
        Some("sources-disagree") => Some(Held::SourcesDisagree),
        Some("split-differs") => Some(Held::SplitDiffers),
        Some("not-answered") => Some(Held::NotAnswered),
        Some(_) => return Err(QueryError::Damaged("a charge is held for no known reason")),
        None => None,
    };
    let lines = facts::current_lines(v, tx)?;
    let first = lines.first().ok_or(QueryError::Damaged("a charge has no line"))?;
    let account = v.node(tx, vocab::ACCOUNT)?.ok_or(QueryError::Damaged("a charge has no account"))?;
    let date = v.date(tx, vocab::DATE)?.ok_or(QueryError::Damaged("a charge has no date"))?;
    let (mut texts, mut card, mut through, mut fee, mut reference) = (vec![], None, None, None, None);
    for line in &lines {
        texts.extend(description(v, &line.id)?.into_iter().next());
        if card.is_none() {
            card = v.text(&line.id, vocab::CARD)?;
        }
        if through.is_none() {
            through = v.text(&line.id, vocab::THROUGH)?;
        }
        // Only a row of an export prints a fee inside its amount.
        if fee.is_none() && line.paper.export {
            fee = facts::values(v, &line.id)?.get(vocab::FEE).and_then(|x| lit::read_money(&x.1));
        }
        reference = reference.or_else(|| line.reference.clone());
    }
    let (mut sent_back, mut offered, mut payee, mut to) = (false, None, None, vec![]);
    let amount = v.money(tx, vocab::AMOUNT)?.ok_or(QueryError::Damaged("a charge has no amount"))?;
    // What a filing says beside its use holds only while the filing is in force.
    let filed = v.node(tx, vocab::FILING)?;
    let mut filed_by = filed.as_ref().map(|a| id(a, AnswerId::parse)).transpose()?;
    if filed.is_none() {
        if let Some(answer) = v.winner(tx, class::FILING)? {
            sent_back = v.text(&answer, vocab::USE)?.as_deref() == Some("review");
            if sent_back {
                filed_by = Some(id(&answer, AnswerId::parse)?);
            }
        }
    }
    if let Some(answer) = filed {
        offered = match v.text(&answer, vocab::OFFERED)?.as_deref() {
            None => None,
            Some("usual") => Some(Offer::Usual),
            Some("once") => Some(Offer::Once),
            Some(_) => return Err(QueryError::Damaged("a suggestion is unknown")),
        };
        payee = v.text(&answer, vocab::PAYEE)?;
        if let Some(account) = v.node(&answer, vocab::TO)? {
            to.push((amount, id(&account, AccountId::parse)?));
        }
        for part in facts::parts(v, &answer)? {
            if let Some(account) = v.node(&part, vocab::TO)? {
                let money = v.money(&part, vocab::AMOUNT)?.ok_or(QueryError::Damaged("a part has no amount"))?;
                to.push((money, id(&account, AccountId::parse)?));
            }
        }
        to.sort();
    }
    let row = Row {
        id: id(tx, TransactionId::parse)?,
        date,
        amount,
        account: id(&account, AccountId::parse)?,
        kind: first.kind,
        description: description(v, &first.id)?,
        filing: filing_of(v, tx)?,
        held,
        texts,
        card,
        through,
        fee,
        reference,
        layout: first.paper.layout.clone(),
        printed: first.amount,
        made: lines.iter().filter_map(|l| l.made).min(),
        posted: lines.iter().filter_map(|l| l.posted).min(),
        sent_back,
        filed_by,
        offered,
        payee,
        to,
    };
    Ok(Some(((date, first.region.page, first.region.top, first.region.left), row)))
}

/// What one charge adds to each slot it lands in.
fn slots(row: &Row) -> Result<BTreeMap<Slot, Money>, QueryError> {
    let mut out = BTreeMap::new();
    let mut add = |slot, money| {
        let sum: &mut Money = out.entry(slot).or_insert(Money::ZERO);
        *sum = sum.checked_add(money).ok_or(QueryError::Overflow)?;
        Ok::<_, QueryError>(())
    };
    match (&row.held, &row.filing) {
        (Some(_), _) => add(Slot::Held, row.amount)?,
        (None, Some(Filing::Whole(u))) => add(Slot::Filed(u.clone()), row.amount)?,
        (None, Some(Filing::Split(parts))) => parts.iter().try_for_each(|(u, m)| add(Slot::Filed(u.clone()), *m))?,
        (None, Some(Filing::Review) | None) => add(Slot::NotFiled(row.kind), row.amount)?,
    }
    Ok(out)
}

impl Model {
    fn view(&self) -> View<'_> {
        View(self.records().store(), None)
    }

    pub(super) fn charge(&self, t: &TransactionId) -> Result<NamedNode, QueryError> {
        let node = t.node();
        if self.view().is_a(&node, class::TRANSACTION)? {
            Ok(node)
        } else {
            Err(QueryError::Unknown)
        }
    }

    /// # Errors
    /// The charge is unknown, or the records are damaged.
    pub fn current(&self, t: &TransactionId, f: Fact) -> Result<Current, QueryError> {
        let (v, tx) = (self.view(), self.charge(t)?);
        if v.text(&tx, vocab::HELD)?.as_deref() == Some("no-source") {
            return Ok(Current::NoSource);
        }
        Ok(match f {
            Fact::Amount => Current::Amount(v.money(&tx, vocab::AMOUNT)?.ok_or(QueryError::Damaged("a charge has no amount"))?),
            Fact::Date => Current::Date(v.date(&tx, vocab::DATE)?.ok_or(QueryError::Damaged("a charge has no date"))?),
            Fact::Filing => Current::Filing(filing_of(v, &tx)?),
        })
    }

    /// Where a fact in force comes from.
    ///
    /// # Errors
    /// `Unknown` also for the amount or date of a charge without a source.
    pub fn trace(&self, t: &TransactionId, f: Fact) -> Result<Source, QueryError> {
        let (v, tx) = (self.view(), self.charge(t)?);
        let fact = match f {
            Fact::Filing => {
                return match v.node(&tx, vocab::FILING)? {
                    Some(answer) => owner(v, &answer, None),
                    None => Ok(Source::NotAnswered),
                };
            }
            Fact::Amount => vocab::AMOUNT,
            Fact::Date => vocab::DATE,
        };
        let lines = facts::current_lines(v, &tx)?;
        let first = lines.first().ok_or(QueryError::Unknown)?;
        let printed = if f == Fact::Amount { page(v, first, vocab::AMOUNT)? } else { printed_date(v, &lines)? };
        let mut corrected = None;
        for answer in v.answers(&tx, class::OVERRIDE)? {
            if v.object(&answer, fact)?.is_some() {
                corrected = Some(answer);
            }
        }
        match corrected {
            Some(answer) => owner(v, &answer, Some(printed)),
            None => Ok(printed),
        }
    }

    /// Every file that shows a charge now, the one its values are taken from first.
    ///
    /// # Errors
    /// The charge is unknown, or the records are damaged.
    pub fn on_paper(&self, t: &TransactionId) -> Result<Vec<OnPaper>, QueryError> {
        let (v, tx) = (self.view(), self.charge(t)?);
        let mut out: Vec<OnPaper> = vec![];
        for line in facts::current_lines(v, &tx)? {
            let document = id(&line.document, DocumentId::parse)?;
            if out.iter().any(|f| f.document == document) {
                continue;
            }
            let export = line.paper.export;
            let day = line.made.map(|d| (d, vocab::MADE)).or_else(|| line.posted.map(|d| (d, vocab::POSTED)));
            let date_at = match day {
                Some((_, fact)) => match facts::values(v, &line.id)?.get(fact) {
                    Some(value) => facts::region(v, &value.0)?.and_then(|r| spot(r, export)),
                    None => None,
                },
                None => None,
            };
            out.push(OnPaper {
                name: v.text(&line.document, vocab::FILE_NAME)?.unwrap_or_default(),
                pages: v.int(&line.document, vocab::PAGE_COUNT)?.and_then(|n| u32::try_from(n).ok()),
                whole: spot(line.region, export),
                amount: line.amount,
                amount_at: spot(line.amount_region, export),
                date: day.map(|d| d.0),
                date_at,
                read: first_read(v, &line)?,
                document,
            });
        }
        Ok(out)
    }

    /// Every answer of his about a charge, the newest first: also those taken back.
    ///
    /// # Errors
    /// The charge is unknown, or the records are damaged.
    pub fn history(&self, t: &TransactionId) -> Result<Vec<Past>, QueryError> {
        let (v, tx) = (self.view(), self.charge(t)?);
        let mut out = vec![];
        let filed = filing_in_force(v, &tx)?;
        let (amount_of, date_of) = (mended_by(v, &tx, vocab::AMOUNT)?, mended_by(v, &tx, vocab::DATE)?);
        let held = |mut found: (Past, bool), holds: bool| {
            found.0.holds = holds;
            found
        };
        for answer in v.pointing(vocab::ABOUT, &tx)? {
            if v.is_a(&answer, class::FILING)? {
                let holds = filed.as_ref() == Some(&answer);
                out.push(held(past(v, &answer, Did::Filed(filing_from(v, &answer)?))?, holds));
            } else if v.is_a(&answer, class::OVERRIDE)? {
                if let Some(amount) = v.money(&answer, vocab::AMOUNT)? {
                    out.push(held(past(v, &answer, Did::Amount(amount))?, amount_of.as_ref() == Some(&answer)));
                }
                if let Some(day) = v.date(&answer, vocab::DATE)? {
                    out.push(held(past(v, &answer, Did::Date(day))?, date_of.as_ref() == Some(&answer)));
                }
            } else if v.is_a(&answer, class::PAID_FROM)? {
                let found = past(v, &answer, Did::PaidFrom)?;
                let holds = found.0.gone.is_none();
                out.push(held(found, holds));
            }
        }
        // "The same money" and "not the same" name two charges, this one on either side. Of those
        // about one pair that are not taken back, the latest holds.
        let mut pairs = vec![];
        for (near, far) in [(vocab::ABOUT, vocab::WITH), (vocab::WITH, vocab::ABOUT)] {
            for answer in v.pointing(near, &tx)? {
                let same = v.is_a(&answer, class::SAME_MONEY)?;
                if !same && !v.is_a(&answer, class::NOT_SAME)? {
                    continue;
                }
                let other = v.node(&answer, far)?.ok_or(QueryError::Damaged("an answer lacks something"))?;
                let other = id(&other, TransactionId::parse)?;
                let did = if same { Did::SameMoney(other.clone()) } else { Did::NotSame(Some(other.clone())) };
                pairs.push((other, past(v, &answer, did)?));
            }
        }
        let mut latest = BTreeMap::new();
        for (other, (found, his)) in &pairs {
            if *his && found.gone.is_none() {
                let at = latest.entry(other.clone()).or_insert(found.number);
                *at = found.number.max(*at);
            }
        }
        for (other, found) in pairs {
            let holds = found.0.gone.is_none() && latest.get(&other) == Some(&found.0.number);
            out.push(held(found, holds));
        }
        for answer in pairings(v, &tx)? {
            let line = v.node(&answer, vocab::ABOUT)?.ok_or(QueryError::Damaged("an answer lacks something"))?;
            let newest = facts::followers(v, &line)?.pop().unwrap_or(line);
            let holds = facts::answered(v, &newest)?.as_ref() == Some(&answer);
            out.push(held(past(v, &answer, paired(v, &tx, &answer)?)?, holds));
        }
        out.retain(|p| p.1);
        let mut out: Vec<Past> = out.into_iter().map(|p| p.0).collect();
        out.sort_by(|a, b| (b.number, rank(&a.did), &a.answer).cmp(&(a.number, rank(&b.did), &b.answer)));
        Ok(out)
    }

    /// The current lines of a charge, with the rule or answer that put each there.
    ///
    /// # Errors
    /// The charge is unknown, or the records are damaged.
    pub fn lines(&self, t: &TransactionId) -> Result<Vec<(LineId, DocumentId, &'static str)>, QueryError> {
        let (v, tx) = (self.view(), self.charge(t)?);
        let mut out = vec![];
        for line in facts::current_lines(v, &tx)? {
            let rule = if facts::answered(v, &line.id)?.is_some() {
                "answer"
            } else {
                let known = ["follows", "reference", "day", "undated", "new", "parted"].into_iter().find(|r| *r == line.rule);
                known.ok_or(QueryError::Damaged("a rule is unknown"))?
            };
            out.push((id(&line.id, LineId::parse)?, id(&line.document, DocumentId::parse)?, rule));
        }
        Ok(out)
    }

    /// The question a charge held as not answered asks: the charges it may be one with.
    ///
    /// # Errors
    /// The charge is unknown, or the records are damaged.
    pub fn may_be_one_with(&self, t: &TransactionId) -> Result<Vec<TransactionId>, QueryError> {
        let (v, tx) = (self.view(), self.charge(t)?);
        let mut out = vec![];
        for (_, others) in facts::waiting(v, &tx)? {
            for other in others {
                out.push(id(&other, TransactionId::parse)?);
            }
        }
        out.dedup();
        Ok(out)
    }

    /// The charges of a year that have a source, by date, then place on the page.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn transactions(&self, year: i32) -> Result<Vec<Row>, QueryError> {
        let papers = Papers::default();
        let v = View(self.records().store(), Some(&papers));
        let graph = place::year_graph(year);
        let mut found = vec![];
        for tx in v.all_of(class::TRANSACTION)? {
            if place::graph_of(v, &tx)?.as_ref() == Some(&graph) {
                found.extend(row(v, &tx)?);
            }
        }
        found.sort_by(|a, b| (a.0, &a.1.id).cmp(&(b.0, &b.1.id)));
        Ok(found.into_iter().map(|f| f.1).collect())
    }

    /// (charges, their sum) for every slot of a year.
    ///
    /// # Errors
    /// The records are damaged, or a total is too large.
    pub fn year_totals(&self, year: i32) -> Result<BTreeMap<Slot, (u32, Money)>, QueryError> {
        let mut out: BTreeMap<Slot, (u32, Money)> = BTreeMap::new();
        for row in self.transactions(year)? {
            for (slot, money) in slots(&row)? {
                let total = out.entry(slot).or_insert((0, Money::ZERO));
                total.0 = total.0.checked_add(1).ok_or(QueryError::Overflow)?;
                total.1 = total.1.checked_add(money).ok_or(QueryError::Overflow)?;
            }
        }
        Ok(out)
    }

    /// What a figure of `year_totals` is made of; it sums to it exactly.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn behind(&self, year: i32, s: &Slot) -> Result<Vec<(TransactionId, Money)>, QueryError> {
        let mut out = vec![];
        for row in self.transactions(year)? {
            if let Some(money) = slots(&row)?.remove(s) {
                out.push((row.id, money));
            }
        }
        Ok(out)
    }

    /// The document in force that counting `d` again would take out: the one that replaced it, or
    /// the one it had replaced before that was undone.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn rival(&self, d: &DocumentId) -> Result<Option<DocumentId>, QueryError> {
        let (v, node) = (self.view(), d.node());
        let in_force = |n: &NamedNode| -> Result<bool, QueryError> { Ok(v.node(n, vocab::CURRENT_READING)?.is_some()) };
        // Forward from `d` through what replaced it, to the copy that counts now.
        let mut seen = vec![node.clone()];
        let mut at = node.clone();
        while let Some(answer) = v.kept_out(&at)? {
            if !v.is_a(&answer, class::REPLACEMENT)? {
                break;
            }
            let Some(newer) = v.node(&answer, vocab::TO)? else { break };
            if seen.contains(&newer) {
                break;
            }
            if in_force(&newer)? {
                return Ok(Some(id(&newer, DocumentId::parse)?));
            }
            seen.push(newer.clone());
            at = newer;
        }
        // Back: what `d` took the place of, and which counts again.
        for answer in v.pointing(vocab::TO, &node)? {
            if !v.is_a(&answer, class::REPLACEMENT)? {
                continue;
            }
            if let Some(older) = v.node(&answer, vocab::ABOUT)? {
                if older != node && in_force(&older)? {
                    return Ok(Some(id(&older, DocumentId::parse)?));
                }
            }
        }
        Ok(None)
    }

    /// # Errors
    /// The document is unknown, or the records are damaged.
    pub fn document(&self, d: &DocumentId) -> Result<State, QueryError> {
        let (v, node) = (self.view(), d.node());
        if !v.is_a(&node, class::DOCUMENT)? {
            return Err(QueryError::Unknown);
        }
        if let Some(reading) = v.node(&node, vocab::CURRENT_READING)? {
            return Ok(State::In(id(&reading, ReadingId::parse)?));
        }
        if let Some(answer) = v.kept_out(&node)? {
            return Ok(State::Out(id(&answer, AnswerId::parse)?));
        }
        // Else the later of: the undo that took away what a reading held under, and a refusal.
        let mut latest: Option<(i64, State)> = None;
        let readings = facts::readings(v, &node)?;
        if readings.is_empty() {
            return Ok(State::Waiting);
        }
        for reading in readings {
            if let Some(found) = out_or_refused(v, &reading)? {
                if latest.as_ref().is_none_or(|l| found.0 >= l.0) {
                    latest = Some(found);
                }
            }
        }
        latest.map(|l| l.1).ok_or(QueryError::Damaged("a document is in no state"))
    }
}

/// Why this reading keeps its document out of force, and when that was decided.
fn out_or_refused(v: View<'_>, reading: &NamedNode) -> Result<Option<(i64, State)>, QueryError> {
    let number = |n: &NamedNode| v.int(n, vocab::NUMBER)?.ok_or(QueryError::Damaged("a number is missing"));
    if let Some(name) = v.text(reading, vocab::REFUSAL)? {
        let against = v.node(reading, vocab::AGAINST)?.map(|a| id(&a, DocumentId::parse)).transpose()?;
        return Ok(Some((number(reading)?, State::Refused { name, against })));
    }
    for answer in facts::under(v, reading)? {
        for undo in v.pointing(vocab::UNDOES, &answer)? {
            if v.live(&undo)? {
                return Ok(Some((number(&undo)?, State::Out(id(&undo, AnswerId::parse)?))));
            }
        }
    }
    Ok(None)
}
