//! The stored nodes as the rules see them: papers, lines, and what is in force for each.
use super::{state, view::{iri, named, Read, View}, vocab::{self, class}};
use crate::{money::Money, read::{Date, Kind}, rows::Region};
use oxigraph::model::{NamedNode, Term};
use std::collections::HashSet;

/// One proven reading of a document: what statement it found it to be.
#[derive(Clone)]
pub(crate) struct Paper {
    pub document: NamedNode,
    pub reading: NamedNode,
    pub statement: NamedNode,
    pub account: NamedNode,
    pub total_only: bool,
    pub layout: String,
    pub from: Date,
    pub to: Date,
    pub opening: Option<Date>,
    pub ending: Option<String>,
    pub version: i64,
}

impl Paper {
    pub fn period(&self) -> super::pair::Period {
        let first = if self.total_only { Some(self.from) } else { self.opening };
        super::pair::Period { first, last: self.to }
    }
}

/// What a record must say; without it the records are damaged.
fn need<T>(found: Option<T>, what: &'static str) -> Read<T> {
    found.ok_or_else(|| format!("a {what} is missing"))
}

pub(crate) fn paper(v: View<'_>, reading: &NamedNode) -> Read<Option<Paper>> {
    let Some(proof) = v.text(reading, vocab::PROOF)? else { return Ok(None) };
    let mut found = None;
    for p in [vocab::PROV_GENERATED_BY, vocab::CONFIRMED_BY] {
        for node in v.pointing(p, reading)? {
            if found.is_none() && v.is_a(&node, class::STATEMENT)? {
                found = Some(node);
            }
        }
    }
    let statement = need(found, "statement")?;
    let value = |fact: &str| iri(&format!("{}/{}", statement.as_str(), fact.rsplit('#').next().unwrap_or(fact)));
    Ok(Some(Paper {
        document: need(v.node(reading, vocab::PROV_USED)?, "document")?,
        reading: reading.clone(),
        account: need(v.node(&statement, vocab::ACCOUNT)?, "account")?,
        total_only: proof == "total-only",
        layout: v.text(reading, vocab::LAYOUT)?.unwrap_or_default(),
        from: need(v.date(&statement, vocab::FROM)?, "first day")?,
        to: need(v.date(&statement, vocab::TO)?, "last day")?,
        opening: v.date(&value(vocab::OPENING), vocab::OPENING)?,
        ending: v.text(&value(vocab::ACCOUNT_ENDING), vocab::ACCOUNT_ENDING)?,
        version: need(v.int(reading, vocab::READER_VERSION)?, "reader version")?,
        statement,
    }))
}

pub(crate) fn readings(v: View<'_>, document: &NamedNode) -> Read<Vec<NamedNode>> {
    let mut out = vec![];
    for node in v.pointing(vocab::PROV_USED, document)? {
        if v.is_a(&node, class::READING)? {
            out.push(node);
        }
    }
    Ok(out)
}

/// The proven readings of a document, oldest first, each with its number.
pub(crate) fn proven(v: View<'_>, document: &NamedNode) -> Read<Vec<(i64, NamedNode)>> {
    let mut out = vec![];
    for reading in readings(v, document)? {
        if v.text(&reading, vocab::PROOF)?.is_some() {
            out.push((need(v.int(&reading, vocab::NUMBER)?, "number")?, reading));
        }
    }
    out.sort_by(|a, b| (a.0, a.1.as_str()).cmp(&(b.0, b.1.as_str())));
    Ok(out)
}

pub(crate) fn under(v: View<'_>, reading: &NamedNode) -> Read<Vec<NamedNode>> {
    v.nodes(reading, vocab::UNDER)
}

/// The reading that should be in force, worked out from the answers.
pub(crate) fn current_reading(v: View<'_>, document: &NamedNode) -> Read<Option<NamedNode>> {
    let mut found = vec![];
    for (number, reading) in proven(v, document)? {
        let mut holds = true;
        for answer in under(v, &reading)? {
            holds &= v.live(&answer)?;
        }
        found.push((number, reading, holds));
    }
    Ok(state::current_reading(v.kept_out(document)?.is_some(), found))
}

/// The paper in force, as stored.
pub(crate) fn in_force(v: View<'_>, document: &NamedNode) -> Read<Option<Paper>> {
    match v.node(document, vocab::CURRENT_READING)? {
        Some(reading) => paper(v, &reading),
        None => Ok(None),
    }
}

pub(crate) fn papers(v: View<'_>) -> Read<Vec<Paper>> {
    let mut out = vec![];
    for document in v.all_of(class::DOCUMENT)? {
        out.extend(in_force(v, &document)?);
    }
    Ok(out)
}

#[derive(Clone)]
pub(crate) struct Line {
    pub id: NamedNode,
    pub document: NamedNode,
    /// The reading that wrote it, and its place in that reading.
    pub number: i64,
    pub n: u32,
    pub kind: Kind,
    pub made: Option<Date>,
    pub posted: Option<Date>,
    pub amount: Money,
    pub amount_region: Region,
    pub region: Region,
    pub reference: Option<String>,
    pub paired_with: NamedNode,
    pub rule: String,
    pub current: bool,
    /// The paper in force if the line is current, else the last that showed it.
    pub paper: Paper,
    /// The highest number of a reading that showed it.
    pub last_shown: i64,
}

pub(crate) fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Purchase => "purchase",
        Kind::CashAdvance => "cash-advance",
        Kind::BalanceTransfer => "balance-transfer",
        Kind::Fee => "fee",
        Kind::Interest => "interest",
        Kind::Payment => "payment",
        Kind::Credit => "credit",
        Kind::PaymentOrCredit => "payment-or-credit",
    }
}
fn kind_of(name: &str) -> Option<Kind> {
    use Kind::{BalanceTransfer, CashAdvance, Credit, Fee, Interest, Payment, PaymentOrCredit, Purchase};
    [Purchase, CashAdvance, BalanceTransfer, Fee, Interest, Payment, Credit, PaymentOrCredit].into_iter().find(|k| kind_name(*k) == name)
}

pub(crate) fn value_of(line: &NamedNode, fact: &str) -> NamedNode {
    iri(&format!("{}/{}", line.as_str(), fact.rsplit('#').next().unwrap_or(fact)))
}

pub(crate) fn region(v: View<'_>, node: &NamedNode) -> Read<Option<Region>> {
    Ok(v.object(node, vocab::REGION)?.and_then(|t| super::lit::read_region(&t)))
}

pub(crate) fn line(v: View<'_>, id: &NamedNode) -> Read<Line> {
    let written = need(v.node(id, vocab::PROV_GENERATED_BY)?, "reading")?;
    let document = need(v.node(&written, vocab::PROV_USED)?, "document")?;
    let in_force = v.node(&document, vocab::CURRENT_READING)?;
    let number = need(v.int(&written, vocab::NUMBER)?, "number")?;
    let mut shown = (number, written.clone());
    let mut current = in_force.as_ref() == Some(&written);
    for reading in v.nodes(id, vocab::CONFIRMED_BY)? {
        current |= in_force.as_ref() == Some(&reading);
        let at = need(v.int(&reading, vocab::NUMBER)?, "number")?;
        if at > shown.0 {
            shown = (at, reading);
        }
    }
    let reading = in_force.filter(|_| current).unwrap_or(shown.1);
    let amount = value_of(id, vocab::AMOUNT);
    Ok(Line {
        id: id.clone(),
        document,
        number,
        n: need(id.as_str().rsplit('/').next().and_then(|n| n.parse().ok()), "line number")?,
        kind: need(v.text(id, vocab::PRINTED_KIND)?.and_then(|k| kind_of(&k)), "kind")?,
        made: v.date(&value_of(id, vocab::MADE), vocab::MADE)?,
        posted: v.date(&value_of(id, vocab::POSTED), vocab::POSTED)?,
        amount: need(v.money(&amount, vocab::AMOUNT)?, "amount")?,
        amount_region: need(region(v, &amount)?, "region")?,
        region: need(region(v, id)?, "region")?,
        reference: v.text(id, vocab::REFERENCE)?,
        paired_with: need(v.node(id, vocab::PAIRED_WITH)?, "charge")?,
        rule: v.text(id, vocab::PAIRED_BY)?.unwrap_or_default(),
        current,
        paper: need(paper(v, &reading)?, "statement")?,
        last_shown: shown.0,
    })
}

/// The lines a reading wrote or confirmed.
pub(crate) fn lines_of_reading(v: View<'_>, reading: &NamedNode) -> Read<Vec<NamedNode>> {
    let mut out = vec![];
    for p in [vocab::PROV_GENERATED_BY, vocab::CONFIRMED_BY] {
        for node in v.pointing(p, reading)? {
            if v.is_a(&node, class::LINE)? {
                out.push(node);
            }
        }
    }
    Ok(out)
}

/// Every line any reading of a document wrote.
pub(crate) fn lines_of_document(v: View<'_>, document: &NamedNode) -> Read<Vec<NamedNode>> {
    let mut out = vec![];
    for reading in readings(v, document)? {
        for node in v.pointing(vocab::PROV_GENERATED_BY, &reading)? {
            if v.is_a(&node, class::LINE)? {
                out.push(node);
            }
        }
    }
    Ok(out)
}

/// The line and every line it takes the place of.
pub(crate) fn chain(v: View<'_>, line: &NamedNode) -> Read<Vec<NamedNode>> {
    let mut out = vec![line.clone()];
    let mut seen: HashSet<NamedNode> = out.iter().cloned().collect();
    while let Some(older) = match out.last() { Some(last) => v.node(last, vocab::FOLLOWS)?, None => None } {
        if !seen.insert(older.clone()) {
            break;
        }
        out.push(older);
    }
    Ok(out)
}

/// The line and every line that takes its place.
pub(crate) fn followers(v: View<'_>, line: &NamedNode) -> Read<Vec<NamedNode>> {
    let mut out = vec![line.clone()];
    let mut seen: HashSet<NamedNode> = out.iter().cloned().collect();
    let mut at = 0;
    while let Some(node) = out.get(at).cloned() {
        at += 1;
        out.extend(v.pointing(vocab::FOLLOWS, &node)?.into_iter().filter(|n| seen.insert(n.clone())));
    }
    Ok(out)
}

/// The live pairing answer about a line or a line it follows.
pub(crate) fn answered(v: View<'_>, line: &NamedNode) -> Read<Option<NamedNode>> {
    let mut found = vec![];
    for node in chain(v, line)? {
        for answer in v.answers(&node, class::PAIRING)? {
            let owner = v.text(&answer, vocab::BY)?.as_deref() == Some("owner");
            found.push((owner, v.int(&answer, vocab::NUMBER)?, answer));
        }
    }
    Ok(found.into_iter().max_by(|a, b| (a.0, a.1, a.2.as_str()).cmp(&(b.0, b.1, b.2.as_str()))).map(|a| a.2))
}

/// The transaction a line belongs to.
pub(crate) fn membership(v: View<'_>, line: &NamedNode) -> Read<NamedNode> {
    let chosen = match answered(v, line)? {
        Some(answer) => v.node(&answer, vocab::TO)?,
        None => None,
    };
    match chosen {
        Some(tx) => Ok(tx),
        None => need(v.node(line, vocab::PAIRED_WITH)?, "charge"),
    }
}

/// Every line that belongs to a transaction, now or when last current.
pub(crate) fn lines_of(v: View<'_>, tx: &NamedNode) -> Read<Vec<NamedNode>> {
    let mut possible = v.pointing(vocab::PAIRED_WITH, tx)?;
    for answer in v.pointing(vocab::TO, tx)? {
        if let Some(line) = v.node(&answer, vocab::ABOUT)? {
            possible.extend(followers(v, &line)?);
        }
    }
    possible.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    possible.dedup();
    let mut out = vec![];
    for line in possible {
        if membership(v, &line)? == *tx {
            out.push(line);
        }
    }
    Ok(out)
}

/// The current lines of a transaction, in the order the facts are taken from them.
pub(crate) fn current_lines(v: View<'_>, tx: &NamedNode) -> Read<Vec<Line>> {
    let mut found = vec![];
    for id in lines_of(v, tx)? {
        let line = line(v, &id)?;
        if line.current {
            found.push(line);
        }
    }
    let mut shown: Vec<state::Shown> = found.iter().map(shown).collect();
    state::order(&mut shown);
    Ok(shown.iter().filter_map(|s| found.iter().find(|l| l.id.as_str() == s.id).cloned()).collect())
}

pub(crate) fn shown(line: &Line) -> state::Shown {
    state::Shown {
        id: line.id.as_str().to_owned(),
        balanced: !line.paper.total_only,
        number: line.number,
        line: line.n,
        made: line.made,
        posted: line.posted,
        amount: line.amount,
        end: line.paper.to,
        account: line.paper.account.as_str().to_owned(),
    }
}

pub(crate) fn parts(v: View<'_>, filing: &NamedNode) -> Read<Vec<NamedNode>> {
    v.pointing(vocab::PART_OF, filing)
}

/// What the records should say of a transaction.
pub(crate) fn of_transaction(v: View<'_>, tx: &NamedNode) -> Read<state::Facts> {
    let lines = current_lines(v, tx)?.iter().map(shown).collect();
    let (mut amount, mut day) = (None, None);
    for answer in v.answers(tx, class::OVERRIDE)? {
        amount = v.money(&answer, vocab::AMOUNT)?.or(amount);
        day = v.date(&answer, vocab::DATE)?.or(day);
    }
    let filing = match v.winner(tx, class::FILING)? {
        Some(id) => {
            let used = v.text(&id, vocab::USE)?;
            let mut split = None;
            if used.as_deref() == Some("split") {
                let mut sum = Money::ZERO;
                for part in parts(v, &id)? {
                    let money = need(v.money(&part, vocab::AMOUNT)?, "amount")?;
                    sum = sum.checked_add(money).ok_or("a split is too large")?;
                }
                split = Some(sum);
            }
            Some(state::Chosen { id: id.as_str().to_owned(), review: used.as_deref() == Some("review"), split })
        }
        None => None,
    };
    Ok(state::transaction(lines, amount, day, filing))
}

/// The statements of facts about a transaction, as (predicate, objects). The account of a
/// transaction without a source is what it last was, so it is left alone then.
pub(crate) fn statements(facts: &state::Facts) -> Vec<(&'static str, Vec<Term>)> {
    let node = |s: &String| Term::from(iri(s));
    let mut out = vec![
        (vocab::LINE, facts.lines.iter().map(node).collect()),
        (vocab::DATE, facts.date.map(|d| super::lit::date(d).into()).into_iter().collect()),
        (vocab::AMOUNT, facts.amount.and_then(super::lit::money).map(Term::from).into_iter().collect()),
        (vocab::FILING, facts.filing.iter().map(node).collect()),
        (vocab::HELD, facts.held.map(|h| super::lit::text(h).into()).into_iter().collect()),
    ];
    if let Some(account) = &facts.account {
        out.push((vocab::ACCOUNT, vec![node(account)]));
    }
    out
}

pub(crate) fn target(v: View<'_>, answer: &NamedNode) -> Read<Option<NamedNode>> {
    Ok(v.object(answer, vocab::ABOUT)?.and_then(named))
}
