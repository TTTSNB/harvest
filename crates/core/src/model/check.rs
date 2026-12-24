//! What is checked before a change is written, and on the whole store before a backup.
use super::{
    facts::{self, Line, Paper},
    ids::DocumentId,
    pair::{class as class_of, relation, Relation},
    lit, place, shapes,
    query::QueryError,
    view::{iri, Papers, Read, View},
    vocab::{self, class},
    Model,
};
use crate::{money::Money, read::{printed, Cell, Date, Kind, Proof}};
use oxigraph::model::{NamedNode, NamedOrBlankNode};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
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
        for other in same_account.filter(|o| o.proof == paper.proof && !o.export && !paper.export) {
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
pub(crate) struct Sides {
    /// What he said of a line before its file came to the account it is in now was said of other
    /// charges, and does not count.
    pub anew: bool,
    /// What a statement or a report holds that no paper of the other kind shows.
    alone: HashMap<(NamedNode, bool), Rc<Sided>>,
    /// For pairs with an export: each line of a reading and the readings that show its charge.
    shown: HashMap<NamedNode, Rc<Whole>>,
}

struct Whole {
    lines: Vec<(Line, NamedNode, HashSet<NamedNode>)>,
    made_only: bool,
}

/// Whether he has said something of a line of `document` that still holds.
fn spoken(v: View<'_>, line: &NamedNode, document: &NamedNode, anew: bool) -> Read<bool> {
    let Some(answer) = facts::answered(v, line)? else { return Ok(false) };
    if !anew {
        return Ok(true);
    }
    let Some(choice) = v.winner(document, class::ACCOUNT_CHOICE)? else { return Ok(true) };
    Ok(v.int(&answer, vocab::NUMBER)? >= v.int(&choice, vocab::NUMBER)?)
}

/// Whether two papers came to their account by one click: what he said between them before it
/// still holds.
fn came_together(v: View<'_>, a: &Paper, b: &Paper) -> Read<bool> {
    let click = |d: &NamedNode| -> Read<Option<NamedNode>> {
        let Some(choice) = v.winner(d, class::ACCOUNT_CHOICE)? else { return Ok(None) };
        v.node(&choice, vocab::CLICK)
    };
    let first = click(&a.document)?;
    Ok(first.is_some() && first == click(&b.document)?)
}

fn sided(v: View<'_>, in_force: &InForce<'_>, paper: &Paper, anew: bool) -> Read<Sided> {
    let mut alone = vec![];
    let mut made_only = None;
    for id in facts::lines_of_reading(v, &paper.reading)? {
        if made_only != Some(false) {
            made_only = Some(!facts::values(v, &id)?.contains_key(vocab::POSTED));
        }
        let tx = facts::membership(v, &id)?;
        let others = current(v, in_force, &tx)?;
        if others.iter().any(|o| !o.1.export && (o.1.proof == Proof::TotalOnly) != (paper.proof == Proof::TotalOnly)) {
            continue;
        }
        let mut answered = false;
        for (other, held) in others {
            // Said of one line of the charge, it is said of the charge.
            answered |= spoken(v, &other, &held.document, anew)?;
        }
        alone.push(Unpaired { line: facts::line(v, &id)?, answered });
    }
    alone.sort_by_key(|s| s.line.place());
    Ok(Sided { alone, made_only: made_only == Some(true) })
}

impl Sides {
    fn of(&mut self, v: View<'_>, in_force: &InForce<'_>, paper: &Paper, anew: bool) -> Read<Rc<Sided>> {
        let key = (paper.reading.clone(), anew);
        if let Some(known) = self.alone.get(&key) {
            return Ok(Rc::clone(known));
        }
        let side = Rc::new(sided(v, in_force, paper, anew)?);
        self.alone.insert(key, Rc::clone(&side));
        Ok(side)
    }

    fn whole(&mut self, v: View<'_>, in_force: &InForce<'_>, paper: &Paper) -> Read<Rc<Whole>> {
        if let Some(known) = self.shown.get(&paper.reading) {
            return Ok(Rc::clone(known));
        }
        let mut lines = vec![];
        let mut made_only = true;
        for id in facts::lines_of_reading(v, &paper.reading)? {
            let line = facts::line(v, &id)?;
            made_only &= line.posted.is_none();
            let tx = facts::membership(v, &id)?;
            let on = current(v, in_force, &tx)?.into_iter().map(|o| o.1.reading.clone()).collect();
            lines.push((line, tx, on));
        }
        lines.sort_by_key(|s| s.0.place());
        let whole = Rc::new(Whole { lines, made_only });
        self.shown.insert(paper.reading.clone(), Rc::clone(&whole));
        Ok(whole)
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

/// The days a paper surely covers. An export may begin or end in the middle of a day; and where
/// only the day made is printed, the last days of a paper may be on the next one.
fn sure(paper: &Paper, made_only: bool) -> (i64, i64) {
    let (mut first, mut last) = (paper.from.number(), paper.to.number());
    if paper.export {
        (first, last) = (first + 1, last - 1);
    } else if paper.proof != Proof::TotalOnly {
        first = paper.opening.map_or(paper.to.number() - MONTH, Date::number);
    }
    if made_only {
        last = last.min(paper.to.number() - LATE);
    }
    (first, last)
}

/// A line one paper shows whose charge the other does not, with the day it stands on.
struct Lone {
    line: Line,
    day: Date,
    answered: bool,
}

fn lone(v: View<'_>, whole: &Whole, paper: &Paper, other: &Paper, anew: bool) -> Read<Vec<Lone>> {
    let mut out = vec![];
    for (line, tx, on) in &whole.lines {
        if on.contains(&other.reading) {
            continue;
        }
        let mut answered = false;
        for id in facts::lines_of(v, tx)? {
            // Said of one line of the charge, it is said of the charge.
            let line = facts::line(v, &id)?;
            answered |= line.current && spoken(v, &id, &line.document, anew)?;
        }
        out.push(Lone { line: line.clone(), day: line.posted.or(line.made).unwrap_or(paper.to), answered });
    }
    Ok(out)
}

/// The rule for two papers of one account of which one is an export.
fn between_exports(v: View<'_>, in_force: &InForce<'_>, sides: &mut Sides, a: &Paper, b: &Paper) -> Read<Vec<Asked>> {
    let (left, right) = (sides.whole(v, in_force, a)?, sides.whole(v, in_force, b)?);
    let anew = sides.anew && !came_together(v, a, b)?;
    let (on_a, on_b) = (lone(v, &left, a, b, anew)?, lone(v, &right, b, a, anew)?);
    let comes_and_goes = |kind: Kind| matches!(kind, Kind::Hold | Kind::Pending);
    let one_charge = |x: &Line, y: &Line| {
        class_of(x.kind) == class_of(y.kind) && x.reference.as_ref().zip(y.reference.as_ref()).is_none_or(|(x, y)| x == y) && same_day(x, y)
    };
    let mut out = vec![];
    for (mine, theirs, paper, whole) in [(&on_a, &on_b, b, &right), (&on_b, &on_a, a, &left)] {
        let (first, last) = sure(paper, whole.made_only);
        // A hold on the other paper became a payment of its amount on its day: one hold, one line.
        let mut holds: Vec<&Lone> = theirs.iter().filter(|h| h.line.kind == Kind::Hold).collect();
        for s in mine.iter().filter(|s| !comes_and_goes(s.line.kind)) {
            if let Some(at) = holds.iter().position(|h| h.line.amount == s.line.amount && h.day == s.day) {
                holds.swap_remove(at);
                continue;
            }
            if s.answered {
                continue;
            }
            let same: Vec<Line> = theirs.iter().filter(|o| one_charge(&s.line, &o.line)).map(|o| o.line.clone()).collect();
            if (first..=last).contains(&s.day.number()) || !same.is_empty() {
                out.push(Asked { line: s.line.clone(), same_day: same });
            }
        }
    }
    Ok(out)
}

/// The rule `report-disagrees` for two papers of an account that `meet`.
pub(crate) fn disagreements(v: View<'_>, papers: &[Paper], sides: &mut Sides, statement: &Paper, report: &Paper) -> Read<Vec<Asked>> {
    let in_force = by_reading(papers);
    if statement.export || report.export {
        return between_exports(v, &in_force, sides, statement, report);
    }
    let anew = sides.anew && !came_together(v, statement, report)?;
    let (left, right) = (sides.of(v, &in_force, statement, anew)?, sides.of(v, &in_force, report, anew)?);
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

/// The words a file prints for a line, row by row.
fn words(v: View<'_>, line: &NamedNode) -> Read<Option<String>> {
    let mut rows = vec![];
    for node in v.pointing(vocab::OF, line)? {
        let row = node.as_str().rsplit('/').next().and_then(|n| n.parse::<u32>().ok());
        if let (Some(row), Some(text)) = (row, v.text(&node, vocab::DESCRIPTION)?) {
            rows.push((row, text));
        }
    }
    rows.sort();
    Ok((!rows.is_empty()).then(|| rows.into_iter().map(|r| r.1).collect::<Vec<_>>().join(" ")))
}

/// What `report-disagrees` would name between these documents and the papers that meet them, each
/// line once. `both`: also the lines of the other paper, all by day; else in the order of the paper.
pub(super) fn lone_rows(v: View<'_>, papers: &[Paper], documents: &[NamedNode], both: bool) -> Read<Vec<super::Lone>> {
    let mut sides = Sides { anew: true, ..Sides::default() };
    let mut found = BTreeMap::new();
    for mine in papers.iter().filter(|p| documents.contains(&p.document)) {
        for (first, second) in papers.iter().filter_map(|other| meet(mine, other)) {
            for asked in disagreements(v, papers, &mut sides, first, second)? {
                let line = asked.line;
                if !both && line.document != mine.document {
                    continue;
                }
                let other = if line.document == first.document { second } else { first };
                let date = line.posted.or(line.made).unwrap_or(line.paper.to);
                let (Some(file), Some(other)) = (DocumentId::parse(line.document.as_str()), DocumentId::parse(other.document.as_str()))
                else {
                    continue;
                };
                let place = if both { (0, 0, 0) } else { line.place() };
                let day = if both { date.number() } else { 0 };
                let key = (day, place, line.amount.cents(), line.id.as_str().to_owned());
                let tx = super::facts::membership(v, &line.id)?;
                let Some(charge) = super::ids::TransactionId::parse(tx.as_str()) else { continue };
                found.insert(key, super::Lone { date, amount: line.amount, text: words(v, &line.id)?, file, other, charge });
            }
        }
    }
    Ok(found.into_values().collect())
}

/// Whether two papers of one account whose days meet are one statement and one report, given in
/// that order, or one of them is an export.
pub(crate) fn meet<'a>(a: &'a Paper, b: &'a Paper) -> Option<(&'a Paper, &'a Paper)> {
    let (statement, report) = match (a.proof == Proof::TotalOnly, b.proof == Proof::TotalOnly) {
        (false, true) => (a, b),
        (true, false) => (b, a),
        _ if (a.export || b.export) && a.document != b.document => (a, b),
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
    let previous = value(vocab::PREVIOUS_BALANCE)?;
    let new = value(vocab::NEW_BALANCE)?;
    // A monthly export's balance leaves out what was paid from elsewhere; a running one starts on
    // the row of its first line.
    let (start, moved) = match paper.proof {
        Proof::Balanced if paper.export => {
            let mut moved = vec![];
            for line in &lines {
                if v.text(&line.id, vocab::THROUGH)?.is_none() {
                    moved.push(line);
                }
            }
            (previous, moved)
        }
        Proof::Running => {
            let top = lines.iter().map(|l| l.region.top).min();
            (value(vocab::FIRST_BALANCE)?, lines.iter().filter(|l| Some(l.region.top) != top).collect())
        }
        _ => (previous, lines.iter().collect()),
    };
    let sum = moved.iter().try_fold(Money::ZERO, |a, l| a.checked_add(l.amount));
    let adds = match paper.proof {
        Proof::TotalOnly => sum.is_some() && value(vocab::REPORT_TOTAL)? == sum,
        Proof::Listed => true,
        Proof::Balanced | Proof::Running => new.is_some() && start.zip(sum).and_then(|(p, s)| p.checked_add(s)) == new,
    };
    let mut sections = true;
    for total in v.pointing(vocab::OF, &paper.statement)? {
        let (Some(kind), Some(printed)) = (v.text(&total, vocab::PRINTED_KIND)?, v.money(&total, vocab::PRINTED_TOTAL)?) else { continue };
        let of_kind = lines.iter().filter(|l| facts::kind_name(l.kind) == kind);
        let sum = of_kind.fold(0i64, |a, l| a.saturating_add(l.amount.cents()));
        // A layout may print payments without their sign.
        sections &= sum.unsigned_abs() == printed.cents().unsigned_abs();
    }
    if paper.proof == Proof::Listed {
        // His word is about the figures of these very lines.
        let out_of = |sign: i64| lines.iter().map(|l| l.amount.cents() * sign).filter(|c| *c > 0).fold(0i64, i64::saturating_add);
        let figures = (i64::try_from(lines.len()).ok(), Some(Money::from_cents(out_of(1))), Some(Money::from_cents(out_of(-1))));
        for answer in facts::under(v, &paper.reading)? {
            if v.is_a(&answer, class::ACCEPTANCE)? && (v.int(&answer, vocab::ROWS)?, v.money(&answer, vocab::OUT)?, v.money(&answer, vocab::INTO)?) != figures {
                out.push(Finding { what: "acceptance", node: answer.into_string() });
            }
        }
    }
    if !(adds && sections) {
        out.push(Finding { what: "totals", node: paper.statement.as_str().to_owned() });
    }
    Ok(())
}

const MONEY: [(&str, Cell); 7] = [
    (vocab::AMOUNT, Cell::Amount),
    (vocab::FEE, Cell::Fee),
    (vocab::PREVIOUS_BALANCE, Cell::Balance),
    (vocab::NEW_BALANCE, Cell::Balance),
    (vocab::FIRST_BALANCE, Cell::Balance),
    (vocab::PRINTED_TOTAL, Cell::Amount),
    (vocab::REPORT_TOTAL, Cell::Amount),
];

/// The printed text of each amount reads back as the value. In a table it is read by the form of
/// its layout and cell, and turned: money that leaves him is positive.
fn texts(v: View<'_>, out: &mut Vec<Finding>) -> Read<()> {
    // The fee lines of a running or a list export print their amount in the fee cell. Of the lines
    // of one row, one at most is read that way.
    let mut fees: HashMap<(NamedNode, i32), usize> = HashMap::new();
    for value in v.all_of(class::VALUE)? {
        for (fact, cell) in MONEY {
            let Some(money) = v.money(&value, fact)? else { continue };
            let text = v.text(&value, vocab::TEXT)?.unwrap_or_default();
            let owner = v.node(&value, vocab::OF)?;
            let reading = match &owner {
                Some(owner) => v.node(owner, vocab::PROV_GENERATED_BY)?,
                None => None,
            };
            let table = match &reading {
                Some(reading) => v.text(reading, vocab::METHOD)?.as_deref() == Some("table"),
                None => false,
            };
            let right = match reading.filter(|_| table) {
                None => text.replace('\u{2212}', "-").parse() == Ok(money),
                Some(reading) => {
                    let layout = v.text(&reading, vocab::LAYOUT)?.unwrap_or_default();
                    let is = |cell| printed(&layout, cell, &text).map(|m| -m) == Some(money);
                    // A monthly export prints every amount of a row in one form.
                    let fee_line = fact == vocab::AMOUNT && !is(cell) && is(Cell::Fee);
                    if fee_line {
                        let row = facts::region(v, &value)?.map_or(0, |r| r.top);
                        *fees.entry((reading, row)).or_default() += 1;
                    }
                    is(cell) || fee_line
                }
            };
            if !right {
                out.push(Finding { what: "text", node: value.as_str().to_owned() });
            }
        }
    }
    for ((reading, _), found) in fees {
        if found > 1 {
            out.push(Finding { what: "text", node: reading.into_string() });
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

/// One set of books for the business and one for himself, or none.
fn books(v: View<'_>, out: &mut Vec<Finding>) -> Read<()> {
    let mut seen = HashSet::new();
    for node in v.all_of(class::PARTY)? {
        let role = v.text(&node, vocab::ROLE)?.unwrap_or_default();
        if role != "other" && !seen.insert(role) {
            out.push(Finding { what: "books", node: node.into_string() });
        }
    }
    Ok(())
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
    books(v, &mut out)?;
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
