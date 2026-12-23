//! The stored nodes as the rules see them: papers, lines, and what is in force for each.
use super::{lit, place, state, view::{iri, named, Read, View}, vocab::{self, class}};
use crate::{money::Money, read::{Date, Kind, Proof}, rows::Region};
use oxigraph::model::{NamedNode, Term};
use std::collections::{HashMap, HashSet};

/// One proven reading of a document: what statement it found it to be.
#[derive(Clone, PartialEq)]
pub(crate) struct Paper {
    pub document: NamedNode,
    pub reading: NamedNode,
    pub statement: NamedNode,
    pub account: NamedNode,
    pub proof: Proof,
    /// An export: its days are those of its rows, and another may hold the same ones.
    pub export: bool,
    /// His name in the app, where the export prints it.
    pub name: Option<String>,
    pub layout: String,
    pub from: Date,
    pub to: Date,
    pub opening: Option<Date>,
    pub ending: Option<String>,
    pub version: i64,
}

impl Paper {
    pub fn period(&self) -> super::pair::Period {
        let first = if self.proof == Proof::TotalOnly || self.export { Some(self.from) } else { self.opening };
        super::pair::Period { first, last: self.to }
    }
}

/// What a record must say; without it the records are damaged.
fn need<T>(found: Option<T>, what: &'static str) -> Read<T> {
    found.ok_or_else(|| format!("a {what} is missing"))
}

/// The statement a reading made or confirmed. Statements are filed in the shared graph and the
/// lines of the reading in the year graphs, so this does not walk the lines.
fn statement_of(v: View<'_>, reading: &NamedNode) -> Read<Option<NamedNode>> {
    for p in [vocab::PROV_GENERATED_BY, vocab::CONFIRMED_BY] {
        for node in v.pointing_in(p, reading, &place::shared())? {
            if v.is_a(&node, class::STATEMENT)? {
                return Ok(Some(node));
            }
        }
    }
    Ok(None)
}

pub(crate) fn paper(v: View<'_>, reading: &NamedNode) -> Read<Option<Paper>> {
    if let Some(known) = v.1.and_then(|c| c.borrow().get(reading).cloned()) {
        // A statement is never rewritten, so what was kept is what is there.
        debug_assert!(read_paper(v, reading)?.as_ref() == Some(&known), "a kept paper differs from the records");
        return Ok(Some(known));
    }
    let found = read_paper(v, reading)?;
    if let Some((cache, paper)) = v.1.zip(found.as_ref()) {
        cache.borrow_mut().insert(reading.clone(), paper.clone());
    }
    Ok(found)
}

fn read_paper(v: View<'_>, reading: &NamedNode) -> Read<Option<Paper>> {
    let Some(proof) = v.text(reading, vocab::PROOF)? else { return Ok(None) };
    let statement = need(statement_of(v, reading)?, "statement")?;
    let values = values(v, &statement)?;
    Ok(Some(Paper {
        document: need(v.node(reading, vocab::PROV_USED)?, "document")?,
        reading: reading.clone(),
        account: need(v.node(&statement, vocab::ACCOUNT)?, "account")?,
        proof: need(proof_of(&proof), "proof")?,
        export: v.text(reading, vocab::METHOD)?.as_deref() == Some("table"),
        name: values.get(vocab::ACCOUNT_NAME).and_then(|x| lit::read_text(&x.1).map(str::to_owned)),
        layout: v.text(reading, vocab::LAYOUT)?.unwrap_or_default(),
        from: need(v.date(&statement, vocab::FROM)?, "first day")?,
        to: need(v.date(&statement, vocab::TO)?, "last day")?,
        opening: values.get(vocab::OPENING).and_then(|x| lit::read_date(&x.1)),
        ending: values.get(vocab::ACCOUNT_ENDING).and_then(|x| lit::read_text(&x.1).map(str::to_owned)),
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
    /// The reading that wrote it.
    pub number: i64,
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
}

const PROOFS: [(Proof, &str); 4] =
    [(Proof::Balanced, "balanced"), (Proof::Running, "running"), (Proof::TotalOnly, "total-only"), (Proof::Listed, "listed")];

pub(crate) fn proof_name(proof: Proof) -> &'static str {
    PROOFS.iter().find(|p| p.0 == proof).map_or("balanced", |p| p.1)
}
fn proof_of(name: &str) -> Option<Proof> {
    PROOFS.iter().find(|p| p.1 == name).map(|p| p.0)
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
        Kind::Paid => "paid",
        Kind::Received => "received",
        Kind::Transfer => "transfer",
        Kind::Hold => "hold",
        Kind::Pending => "pending",
        Kind::Other => "other",
    }
}
fn kind_of(name: &str) -> Option<Kind> {
    use Kind::{BalanceTransfer, CashAdvance, Credit, Fee, Hold, Interest, Other, Paid, Payment, PaymentOrCredit, Pending, Purchase, Received, Transfer};
    [Purchase, CashAdvance, BalanceTransfer, Fee, Interest, Payment, Credit, PaymentOrCredit, Paid, Received, Transfer, Hold, Pending, Other].into_iter().find(|k| kind_name(*k) == name)
}

impl Line {
    /// Where it is printed, which is the order of the lines of one reading.
    pub fn place(&self) -> (u32, i32, i32) {
        (self.region.page, self.region.top, self.region.left)
    }
}

/// The values printed for a line or a statement, by fact: the node and what it says. Found
/// through `h:of`, never by their names.
pub(crate) fn values(v: View<'_>, of: &NamedNode) -> Read<HashMap<String, (NamedNode, Term)>> {
    let mut out = HashMap::new();
    for node in v.pointing(vocab::OF, of)? {
        for quad in v.about(&node)? {
            let fact = quad.predicate.into_string();
            if vocab::FACTS.contains(&fact.as_str()) {
                out.insert(fact, (node.clone(), quad.object));
            }
        }
    }
    Ok(out)
}

pub(crate) fn region(v: View<'_>, node: &NamedNode) -> Read<Option<Region>> {
    Ok(v.object(node, vocab::REGION)?.and_then(|t| lit::read_region(&t)))
}

/// The readings that wrote or confirmed a line, each with its number; the writer first.
pub(crate) fn showing(v: View<'_>, id: &NamedNode) -> Read<Vec<(i64, NamedNode)>> {
    let written = need(v.node(id, vocab::PROV_GENERATED_BY)?, "reading")?;
    let mut out = vec![];
    for reading in std::iter::once(written).chain(v.nodes(id, vocab::CONFIRMED_BY)?) {
        out.push((need(v.int(&reading, vocab::NUMBER)?, "number")?, reading));
    }
    Ok(out)
}

pub(crate) fn line(v: View<'_>, id: &NamedNode) -> Read<Line> {
    let shown = showing(v, id)?;
    let (number, written) = shown[0].clone();
    let document = need(v.node(&written, vocab::PROV_USED)?, "document")?;
    let in_force = v.node(&document, vocab::CURRENT_READING)?;
    let current = in_force.as_ref().is_some_and(|r| shown.iter().any(|s| s.1 == *r));
    let last = shown.into_iter().max_by_key(|s| s.0).map_or(written, |s| s.1);
    let reading = in_force.filter(|_| current).unwrap_or(last);
    let values = values(v, id)?;
    let day = |fact: &str| values.get(fact).and_then(|x| lit::read_date(&x.1));
    let amount = need(values.get(vocab::AMOUNT), "amount")?;
    Ok(Line {
        id: id.clone(),
        document,
        number,
        kind: need(v.text(id, vocab::PRINTED_KIND)?.and_then(|k| kind_of(&k)), "kind")?,
        made: day(vocab::MADE),
        posted: day(vocab::POSTED),
        amount: need(lit::read_money(&amount.1), "amount")?,
        amount_region: need(region(v, &amount.0)?, "region")?,
        region: need(region(v, id)?, "region")?,
        reference: v.text(id, vocab::REFERENCE)?,
        paired_with: need(v.node(id, vocab::PAIRED_WITH)?, "charge")?,
        rule: v.text(id, vocab::PAIRED_BY)?.unwrap_or_default(),
        current,
        paper: need(paper(v, &reading)?, "statement")?,
    })
}

/// The charges a line may be one with and is not yet said to be: what a line held as not answered
/// asks. A line waits after the "one charge" it was filed with is taken back, or after an account
/// choice parted it from a charge. Empty once he has said something about it or about its charge,
/// and when the other charge is shown by no other paper, for then nothing can count twice.
pub(crate) fn counterparts(v: View<'_>, id: &NamedNode) -> Read<Vec<NamedNode>> {
    if answered(v, id)?.is_some() {
        return Ok(vec![]);
    }
    let mut named = vec![];
    for line in chain(v, id)? {
        named.extend(v.node(&line, vocab::PARTED_FROM)?);
        let own = v.node(&line, vocab::PAIRED_WITH)?;
        let filed: Vec<i64> = showing(v, &line)?.into_iter().map(|s| s.0).collect();
        for answer in v.pointing(vocab::ABOUT, &line)? {
            // Given while the paper was filed: it shares that reading's journal row.
            let with_it = v.int(&answer, vocab::NUMBER)?.is_some_and(|n| filed.contains(&n));
            if with_it && v.is_a(&answer, class::PAIRING)? {
                named.extend(v.node(&answer, vocab::TO)?.filter(|to| Some(to) != own.as_ref()));
            }
        }
    }
    if named.is_empty() {
        return Ok(named);
    }
    let mine = membership(v, id)?;
    // "One charge" said of another line of this charge settles it too.
    for other in lines_of(v, &mine)? {
        if other != *id && said_of(v, &other, &mine)? {
            return Ok(vec![]);
        }
    }
    let document = need(v.node(&showing(v, id)?[0].1, vocab::PROV_USED)?, "document")?;
    let mut out = vec![];
    for tx in named {
        if tx != mine && !out.contains(&tx) && shown_elsewhere(v, &tx, &document)? {
            out.push(tx);
        }
    }
    Ok(out)
}

/// Whether a live answer about this current line names this charge.
pub(crate) fn said_of(v: View<'_>, line: &NamedNode, tx: &NamedNode) -> Read<bool> {
    let Some(answer) = answered(v, line)? else { return Ok(false) };
    Ok(v.node(&answer, vocab::TO)?.as_ref() == Some(tx) && self::line(v, line)?.current)
}

/// Whether another document than this one shows the charge now.
fn shown_elsewhere(v: View<'_>, tx: &NamedNode, document: &NamedNode) -> Read<bool> {
    for id in lines_of(v, tx)? {
        let line = line(v, &id)?;
        if line.current && line.document != *document {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The lines of a charge that wait for his answer, each with the charges it may be one with.
pub(crate) fn waiting(v: View<'_>, tx: &NamedNode) -> Read<Vec<(NamedNode, Vec<NamedNode>)>> {
    let mut out = vec![];
    for line in current_lines(v, tx)? {
        let others = counterparts(v, &line.id)?;
        if !others.is_empty() {
            out.push((line.id, others));
        }
    }
    Ok(out)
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
        // Other answers name a charge with `h:to` too, and are about no line.
        if !v.is_a(&answer, class::PAIRING)? {
            continue;
        }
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
        asks: line.kind.asks(),
        provisional: matches!(line.kind, Kind::Hold | Kind::Pending),
        proof: line.paper.proof,
        number: line.number,
        place: line.place(),
        unanswered: false,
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
    let mut lines = vec![];
    for line in current_lines(v, tx)? {
        lines.push(state::Shown { unanswered: !counterparts(v, &line.id)?.is_empty(), ..shown(&line) });
    }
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
        (vocab::DATE, facts.date.map(|d| lit::date(d).into()).into_iter().collect()),
        (vocab::AMOUNT, facts.amount.and_then(lit::money).map(Term::from).into_iter().collect()),
        (vocab::FILING, facts.filing.iter().map(node).collect()),
        (vocab::HELD, facts.held.map(|h| lit::text(h).into()).into_iter().collect()),
    ];
    if let Some(account) = &facts.account {
        out.push((vocab::ACCOUNT, vec![node(account)]));
    }
    out
}

pub(crate) fn target(v: View<'_>, answer: &NamedNode) -> Read<Option<NamedNode>> {
    Ok(v.object(answer, vocab::ABOUT)?.and_then(named))
}
