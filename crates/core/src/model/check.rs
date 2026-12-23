//! What is checked before a change is written, and on the whole store before a backup.
use super::{
    facts::{self, Line, Paper},
    pair::{relation, Relation},
    lit, place, shapes,
    query::QueryError,
    view::{iri, Papers, Read, View},
    vocab::{self, class},
    Model,
};
use crate::{money::Money, read::Date};
use oxigraph::model::{NamedNode, NamedOrBlankNode};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    rc::Rc,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub what: &'static str,
    pub node: String,
}

/// Something two documents in force may not do. `document` is one that was asked about.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Conflict {
    pub what: &'static str,
    pub document: String,
    pub other: String,
}

/// The current lines of a paper with the transaction each belongs to.
fn shown(v: View<'_>, paper: &Paper) -> Read<Vec<(NamedNode, NamedNode)>> {
    let mut out = vec![];
    for line in facts::lines_of_reading(v, &paper.reading)? {
        let tx = facts::membership(v, &line)?;
        out.push((line, tx));
    }
    Ok(out)
}

/// The papers in force, by their readings.
type InForce<'a> = HashMap<&'a NamedNode, &'a Paper>;

fn by_reading(papers: &[Paper]) -> InForce<'_> {
    papers.iter().map(|p| (&p.reading, p)).collect()
}

/// Whether a live answer about a current line of the charge names it.
pub(crate) fn said(v: View<'_>, tx: &NamedNode) -> Read<bool> {
    for line in facts::lines_of(v, tx)? {
        if facts::said_of(v, &line, tx)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The current lines of a transaction with their papers, without reading what the lines print.
fn current<'a>(v: View<'_>, in_force: &InForce<'a>, tx: &NamedNode) -> Read<Vec<(NamedNode, &'a Paper)>> {
    let mut out = vec![];
    for line in facts::lines_of(v, tx)? {
        let shown = facts::showing(v, &line)?;
        if let Some(paper) = shown.iter().find_map(|s| in_force.get(&s.1)) {
            out.push((line, *paper));
        }
    }
    Ok(out)
}

fn transactions(lines: &[(NamedNode, NamedNode)]) -> HashSet<NamedNode> {
    lines.iter().map(|l| l.1.clone()).collect()
}

/// One charge per document, one account per charge, and the table of periods, for the documents in
/// `focus` against all in force.
pub(crate) fn table(v: View<'_>, papers: &[Paper], focus: &BTreeSet<String>) -> Read<Vec<Conflict>> {
    let mut found = BTreeSet::new();
    let mut add = |what, a: &NamedNode, b: &NamedNode| {
        let (a, b) = (a.as_str().to_owned(), b.as_str().to_owned());
        // A pair is found from either end; keep it once.
        let (a, b) = if focus.contains(&b) && b < a { (b, a) } else { (a, b) };
        found.insert(Conflict { what, document: a, other: b });
    };
    let by_reading = by_reading(papers);
    for paper in papers.iter().filter(|p| focus.contains(p.document.as_str())) {
        let mine = shown(v, paper)?;
        let charges = transactions(&mine);
        if charges.len() < mine.len() {
            add("two-lines", &paper.document, &paper.document);
        }
        // The other documents that show a charge of this paper.
        let mut sharing = HashSet::new();
        for tx in &charges {
            for (_, other) in current(v, &by_reading, tx)? {
                // Two accounts on one charge only where he has said it is one charge.
                if other.account != paper.account && !said(v, tx)? {
                    add("accounts", &paper.document, &other.document);
                }
                sharing.insert(&other.document);
            }
        }
        let same_account = papers.iter().filter(|o| o.account == paper.account && o.document != paper.document);
        for other in same_account.filter(|o| o.total_only == paper.total_only) {
            let broken = match relation(paper.period(), other.period()) {
                Relation::Overlapping => true,
                Relation::Same => transactions(&shown(v, other)?) != charges,
                Relation::Apart => sharing.contains(&other.document),
            };
            if broken {
                add("periods", &paper.document, &other.document);
            }
        }
    }
    Ok(found.into_iter().collect())
}

/// A line one side shows that pairs with nothing on the other, with the unpaired lines of its day.
pub(crate) struct Asked {
    pub line: Line,
    pub same_day: Vec<Line>,
}

/// The days left out at the end of a statement that prints only the day made: such a charge may be
/// on the next statement.
const LATE: i64 = 10;
/// Without a printed first day, the days a monthly statement surely covers.
const MONTH: i64 = 27;

struct Sided {
    /// The lines that pair with no line of the other kind of paper, in reading order.
    alone: Vec<Unpaired>,
    /// No line prints a posting day.
    made_only: bool,
}

struct Unpaired {
    line: Line,
    /// He has said what it is.
    answered: bool,
}

/// The sides already worked out, by reading. One report meets every statement of its year.
#[derive(Default)]
pub(crate) struct Sides(HashMap<NamedNode, Rc<Sided>>);

fn sided(v: View<'_>, in_force: &InForce<'_>, paper: &Paper) -> Read<Sided> {
    let mut alone = vec![];
    let mut made_only = None;
    for id in facts::lines_of_reading(v, &paper.reading)? {
        if made_only != Some(false) {
            made_only = Some(!facts::values(v, &id)?.contains_key(vocab::POSTED));
        }
        let tx = facts::membership(v, &id)?;
        let others = current(v, in_force, &tx)?;
        if others.iter().any(|o| o.1.total_only != paper.total_only) {
            continue;
        }
        let mut answered = false;
        for (other, _) in others {
            // Said of one line of the charge, it is said of the charge.
            answered |= facts::answered(v, &other)?.is_some();
        }
        alone.push(Unpaired { line: facts::line(v, &id)?, answered });
    }
    alone.sort_by_key(|s| s.line.place());
    Ok(Sided { alone, made_only: made_only == Some(true) })
}

impl Sides {
    fn of(&mut self, v: View<'_>, in_force: &InForce<'_>, paper: &Paper) -> Read<Rc<Sided>> {
        if let Some(known) = self.0.get(&paper.reading) {
            return Ok(Rc::clone(known));
        }
        let side = Rc::new(sided(v, in_force, paper)?);
        self.0.insert(paper.reading.clone(), Rc::clone(&side));
        Ok(side)
    }
}

fn days(line: &Line) -> impl Iterator<Item = Date> {
    [line.made, line.posted].into_iter().flatten()
}

pub(crate) fn same_day(a: &Line, b: &Line) -> bool {
    let within = |d: Date, l: &Line| (l.paper.from..=l.paper.to).contains(&d);
    match (days(a).next(), days(b).next()) {
        (Some(_), Some(_)) => days(a).any(|x| days(b).any(|y| x == y)),
        (Some(_), None) => days(a).any(|d| within(d, b)),
        (None, Some(_)) => days(b).any(|d| within(d, a)),
        (None, None) => true,
    }
}

/// The rule `report-disagrees` for one statement and one yearly report of an account.
pub(crate) fn disagreements(v: View<'_>, papers: &[Paper], sides: &mut Sides, statement: &Paper, report: &Paper) -> Read<Vec<Asked>> {
    let in_force = by_reading(papers);
    let (left, right) = (sides.of(v, &in_force, statement)?, sides.of(v, &in_force, report)?);
    let late = |d: Date, only_made: bool| only_made && d.number() > statement.to.number() - LATE;
    let core = statement.opening.map_or(statement.to.number() - MONTH, Date::number);
    let others = |line: &Line, side: &Sided| -> Vec<Line> {
        side.alone.iter().filter(|s| same_day(line, &s.line)).map(|s| s.line.clone()).collect()
    };
    let mut out = vec![];
    for s in left.alone.iter().filter(|s| !s.answered) {
        let same_day = others(&s.line, &right);
        let day = s.line.posted.or(s.line.made).unwrap_or(statement.to);
        let covered = (report.from..=report.to).contains(&day) && !late(day, s.line.posted.is_none());
        if covered || !same_day.is_empty() {
            out.push(Asked { line: s.line.clone(), same_day });
        }
    }
    for s in right.alone.iter().filter(|s| !s.answered) {
        let same_day = others(&s.line, &left);
        let covered = s.line.posted.or(s.line.made).is_some_and(|d| {
            (core..=statement.to.number()).contains(&d.number()) && !late(d, left.made_only)
        });
        if covered || !same_day.is_empty() {
            out.push(Asked { line: s.line.clone(), same_day });
        }
    }
    Ok(out)
}

/// Whether two papers are one statement and one report of one account whose days meet.
pub(crate) fn meet<'a>(a: &'a Paper, b: &'a Paper) -> Option<(&'a Paper, &'a Paper)> {
    let (statement, report) = match (a.total_only, b.total_only) {
        (false, true) => (a, b),
        (true, false) => (b, a),
        _ => return None,
    };
    let overlap = statement.from <= report.to && report.from <= statement.to;
    (statement.account == report.account && overlap).then_some((statement, report))
}

// ---- the whole store ----

fn subjects(model: &Model) -> Read<Vec<NamedNode>> {
    let mut out = vec![];
    for q in model.records.store().iter() {
        if let NamedOrBlankNode::NamedNode(n) = q.map_err(|e| e.to_string())?.subject {
            out.push(n);
        }
    }
    out.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    out.dedup();
    Ok(out)
}

/// Facts in force equal what the rules work out from what is stored.
fn stale_facts(v: View<'_>, out: &mut Vec<Finding>) -> Read<()> {
    for document in v.all_of(class::DOCUMENT)? {
        if v.nodes(&document, vocab::CURRENT_READING)? != facts::current_reading(v, &document)?.into_iter().collect::<Vec<_>>() {
            out.push(Finding { what: "facts", node: document.into_string() });
        }
    }
    for tx in v.all_of(class::TRANSACTION)? {
        let worked_out = facts::statements(&facts::of_transaction(v, &tx)?);
        let mut differs = false;
        for (p, mut expected) in worked_out {
            let mut stored = v.objects(&tx, p)?;
            stored.sort_by_key(ToString::to_string);
            expected.sort_by_key(ToString::to_string);
            differs |= stored != expected;
        }
        if differs {
            out.push(Finding { what: "facts", node: tx.into_string() });
        }
    }
    Ok(())
}

/// The lines of each statement in force add up to its printed totals.
fn totals(v: View<'_>, paper: &Paper, out: &mut Vec<Finding>) -> Read<()> {
    let values = facts::values(v, &paper.statement)?;
    let value = |fact: &str| Ok::<_, String>(values.get(fact).and_then(|x| lit::read_money(&x.1)));
    let mut lines = vec![];
    for id in facts::lines_of_reading(v, &paper.reading)? {
        lines.push(facts::line(v, &id)?);
    }
    let sum = lines.iter().try_fold(Money::ZERO, |a, l| a.checked_add(l.amount));
    let adds = if paper.total_only {
        sum.is_some() && value(vocab::REPORT_TOTAL)? == sum
    } else {
        let previous = value(vocab::PREVIOUS_BALANCE)?;
        let new = value(vocab::NEW_BALANCE)?;
        new.is_some() && previous.zip(sum).and_then(|(p, s)| p.checked_add(s)) == new
    };
    let mut sections = true;
    for total in v.pointing(vocab::OF, &paper.statement)? {
        let (Some(kind), Some(printed)) = (v.text(&total, vocab::PRINTED_KIND)?, v.money(&total, vocab::PRINTED_TOTAL)?) else { continue };
        let of_kind = lines.iter().filter(|l| facts::kind_name(l.kind) == kind);
        let sum = of_kind.fold(0i64, |a, l| a.saturating_add(l.amount.cents()));
        // A layout may print payments without their sign.
        sections &= sum.unsigned_abs() == printed.cents().unsigned_abs();
    }
    if !(adds && sections) {
        out.push(Finding { what: "totals", node: paper.statement.as_str().to_owned() });
    }
    Ok(())
}

/// The printed text of each amount reads back as the value.
fn texts(v: View<'_>, out: &mut Vec<Finding>) -> Read<()> {
    const MONEY: [&str; 5] = [vocab::AMOUNT, vocab::PREVIOUS_BALANCE, vocab::NEW_BALANCE, vocab::PRINTED_TOTAL, vocab::REPORT_TOTAL];
    for value in v.all_of(class::VALUE)? {
        for fact in MONEY {
            let Some(money) = v.money(&value, fact)? else { continue };
            let text = v.text(&value, vocab::TEXT)?.unwrap_or_default();
            if text.replace('\u{2212}', "-").parse() != Ok(money) {
                out.push(Finding { what: "text", node: value.as_str().to_owned() });
            }
        }
    }
    Ok(())
}

/// The shapes and the other checks only read, and each takes seconds on years of records, so
/// they run side by side.
fn everything(model: &Model) -> Read<Vec<Finding>> {
    let (rules, store) = (shapes::rules()?, model.records.store());
    std::thread::scope(|scope| {
        let shapes = scope.spawn(move || rules.whole(store));
        let rest = others(model);
        let shaped = shapes.join().map_err(|_| "the shapes could not be checked".to_owned())??;
        let mut out: Vec<Finding> = shaped.into_iter().map(|b| Finding { what: b.1, node: b.0 }).collect();
        out.extend(rest?);
        Ok(out)
    })
}

/// What the shapes cannot say.
fn others(model: &Model) -> Read<Vec<Finding>> {
    let papers = Papers::default();
    let v = View(model.records.store(), Some(&papers));
    let mut out = vec![];
    for node in subjects(model)? {
        if place::misplaced(v, &node)? {
            out.push(Finding { what: "graph", node: node.into_string() });
        }
    }
    stale_facts(v, &mut out)?;
    let papers = facts::papers(v)?;
    for paper in &papers {
        totals(v, paper, &mut out)?;
    }
    let all: BTreeSet<String> = papers.iter().map(|p| p.document.as_str().to_owned()).collect();
    for conflict in table(v, &papers, &all)? {
        out.push(Finding { what: conflict.what, node: conflict.document });
    }
    texts(v, &mut out)?;
    Ok(out)
}

/// Empty: all is well.
///
/// # Errors
/// The records could not be read.
pub fn all(model: &Model) -> Result<Vec<Finding>, QueryError> {
    everything(model).map_err(QueryError::Graph)
}

/// The number of values of each fact a node carries.
pub(crate) fn fact_counts(v: View<'_>, value: &NamedNode) -> Read<HashMap<&'static str, usize>> {
    let mut out = HashMap::new();
    for fact in vocab::FACTS {
        let n = v.quads(value, fact)?.len();
        if n > 0 {
            out.insert(fact, n);
        }
    }
    Ok(out)
}

pub(crate) fn amounts_of_line(v: View<'_>, line: &NamedNode) -> Read<usize> {
    let mut n = 0;
    for value in v.pointing(vocab::OF, line)? {
        n += v.quads(&value, &iri(vocab::AMOUNT).into_string())?.len();
    }
    Ok(n)
}
