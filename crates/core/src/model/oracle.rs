//! The period table and `report-disagrees` as they were first written: every paper read in full.
//! `check.rs` looks up only what can matter, and must say the same on any records.
use super::{
    answer,
    build::*,
    check::{self, same_day, Conflict},
    facts::{self, Line, Paper},
    ids::{AccountId, DocumentId},
    lit::{self, Time},
    pair::{relation, Relation},
    view::{Read, View},
    vocab,
    work::Work,
    DocRow, Model, State,
};
use crate::{
    graph::Records,
    journal::{self, DataKey, Journal},
    money::Money,
    read::{prove, Date, Draft, Kind, Label, Method, Proof, Reading, Rules},
    rows::{Region, Traced},
};
use oxigraph::model::{NamedNode, Term};
use std::collections::{BTreeSet, HashSet};

fn charges(v: View<'_>, paper: &Paper) -> Read<Vec<NamedNode>> {
    facts::lines_of_reading(v, &paper.reading)?.iter().map(|l| facts::membership(v, l)).collect()
}

fn slow_table(v: View<'_>, papers: &[Paper], focus: &BTreeSet<String>) -> Read<Vec<Conflict>> {
    let mut found = BTreeSet::new();
    let mut add = |what, a: &NamedNode, b: &NamedNode| {
        let (a, b) = (a.as_str().to_owned(), b.as_str().to_owned());
        let (a, b) = if focus.contains(&b) && b < a { (b, a) } else { (a, b) };
        found.insert(Conflict { what, document: a, other: b });
    };
    for paper in papers.iter().filter(|p| focus.contains(p.document.as_str())) {
        let mine = charges(v, paper)?;
        let set: HashSet<NamedNode> = mine.iter().cloned().collect();
        if set.len() < mine.len() {
            add("two-lines", &paper.document, &paper.document);
        }
        for tx in &set {
            for line in facts::current_lines(v, tx)? {
                if line.paper.account != paper.account && !check::said(v, tx)? {
                    add("accounts", &paper.document, &line.document);
                }
            }
        }
        let same_account = papers.iter().filter(|o| o.account == paper.account && o.document != paper.document);
        for other in same_account.filter(|o| o.proof == paper.proof && !o.export && !paper.export) {
            let theirs: HashSet<NamedNode> = charges(v, other)?.into_iter().collect();
            let broken = match relation(paper.period(), other.period()) {
                Relation::Overlapping => true,
                Relation::Same => theirs != set,
                Relation::Apart => !theirs.is_disjoint(&set),
            };
            if broken {
                add("periods", &paper.document, &other.document);
            }
        }
    }
    Ok(found.into_iter().collect())
}

/// Every line of a paper: whether it pairs with nothing on the other kind, and is answered.
fn sided(v: View<'_>, paper: &Paper) -> Read<Vec<(Line, bool, bool)>> {
    let mut out = vec![];
    for id in facts::lines_of_reading(v, &paper.reading)? {
        let tx = facts::membership(v, &id)?;
        let (mut alone, mut answered) = (true, false);
        for other in facts::current_lines(v, &tx)? {
            if (other.paper.proof == Proof::TotalOnly) != (paper.proof == Proof::TotalOnly) {
                alone = false;
            } else {
                answered |= facts::answered(v, &other.id)?.is_some();
            }
        }
        out.push((facts::line(v, &id)?, alone, answered));
    }
    out.sort_by_key(|s| s.0.place());
    Ok(out)
}

/// (line, the unpaired lines of its day), by name.
type Said = Vec<(String, Vec<String>)>;

fn slow_disagreements(v: View<'_>, statement: &Paper, report: &Paper) -> Read<Said> {
    let (left, right) = (sided(v, statement)?, sided(v, report)?);
    let made_only = !left.is_empty() && left.iter().all(|s| s.0.posted.is_none());
    let late = |d: Date, only_made: bool| only_made && d.number() > statement.to.number() - 10;
    let core = statement.opening.map_or(statement.to.number() - 27, Date::number);
    let others = |line: &Line, side: &[(Line, bool, bool)]| -> Vec<String> {
        side.iter().filter(|s| s.1 && same_day(line, &s.0)).map(|s| s.0.id.as_str().to_owned()).collect()
    };
    let mut out = vec![];
    for s in left.iter().filter(|s| s.1 && !s.2) {
        let same = others(&s.0, &right);
        let day = s.0.posted.or(s.0.made).unwrap_or(statement.to);
        if ((report.from..=report.to).contains(&day) && !late(day, s.0.posted.is_none())) || !same.is_empty() {
            out.push((s.0.id.as_str().to_owned(), same));
        }
    }
    for s in right.iter().filter(|s| s.1 && !s.2) {
        let same = others(&s.0, &left);
        let covered = s.0.posted.or(s.0.made).is_some_and(|d| (core..=statement.to.number()).contains(&d.number()) && !late(d, made_only));
        if covered || !same.is_empty() {
            out.push((s.0.id.as_str().to_owned(), same));
        }
    }
    Ok(out)
}

struct Counted(u128);
impl Mint for Counted {
    fn id(&mut self) -> Result<[u8; 16], journal::Error> {
        self.0 += 1;
        Ok(self.0.to_be_bytes())
    }
}

struct Random(u64);
impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

fn traced<T>(value: T, text: String, row: u32) -> Traced<T> {
    let top = 1_000 * row as i32;
    Traced { value, text, region: Region { page: 1, left: 1, top, right: 9, bottom: top + 900 } }
}

fn paper_of(r: &mut Random) -> Reading {
    let month = 3 + r.below(3) as u8;
    let report = r.below(3) == 0;
    let made_only = r.below(4) == 0;
    let day = |d: u8, row| traced(Date { year: 2025, month, day: d }, format!("{month:02}/{d:02}"), row);
    let amount = |c: i64, row| traced(Money::from_cents(c), Money::from_cents(c).to_string(), row);
    let mut total = 0;
    let lines: Vec<crate::read::Line> = (0..1 + r.below(5) as u32)
        .map(|row| {
            let cents = [500, 999, 1_250][r.below(3) as usize];
            total += cents;
            let d = 1 + r.below(4) as u8;
            let posted = (!made_only).then(|| day(d, row));
            crate::read::Line { kind: Kind::Purchase, made: Some(day(d, row)), posted, description: vec![], amount: amount(cents, row), reference: None, merchant_code: None, card: None, fee: None, through: None }
        })
        .collect();
    let mut draft = Draft { lines, account: Some(traced("1111".into(), "1111".into(), 90)), ..Draft::default() };
    let (proof, required): (_, &'static [Label]) = if report {
        draft.report_total = Some(amount(total, 91));
        draft.opening = Some(traced(Date { year: 2025, month: 1, day: 1 }, "01/01".into(), 92));
        draft.closing = Some(traced(Date { year: 2025, month: 12, day: 31 }, "12/31".into(), 93));
        (Proof::TotalOnly, &[Label::ReportTotal])
    } else {
        draft.totals = vec![(Kind::Purchase, amount(total, 94))];
        draft.previous = Some(amount(0, 95));
        draft.new = Some(amount(total, 96));
        draft.closing = Some(day(20, 97));
        (Proof::Balanced, &[Label::Closing])
    };
    let rules = Rules { proof, required, signed_totals: true };
    prove("invented", &rules, draft).expect("adds up")
}

/// Files the paper, answering each question, until it is in or refused for good.
fn file_one(m: &mut Model, mint: &mut Counted, r: &mut Random, n: u8, reading: &Reading) {
    let mut account = Account::ByRule;
    let mut pairs: Vec<(Which, Pair)> = vec![];
    for _ in 0..4 {
        let file = File { sha256: [n; 32], name: "x.pdf", bytes: 1, media_type: "application/pdf", pages: None };
        let intake = Intake { file, reading, account: account.clone(), pairs: &pairs, accepted: super::intake::listing(reading).ok(), click: None };
        match statement_change(m, &intake, &mut Context { now: Time(0), mint }) {
            Ok(Some(built)) => {
                m.commit(built).expect("commits");
                return;
            }
            Err(BuildError::WhichAccount(found)) => account = if r.below(5) == 0 { Account::New } else { Account::Existing(found[0].clone()) },
            Err(BuildError::MayRepeat(asked)) => pairs.extend(asked.iter().map(|a| (Which::Line(a.0), Pair::Own))),
            Err(BuildError::ReportDisagrees(asked)) => pairs.extend(asked.iter().map(|a| (a.0.clone(), Pair::Own))),
            _ => return,
        }
        pairs.dedup_by(|a, b| a.0 == b.0);
    }
}

/// Takes a paper out, or undoes an earlier answer whatever that breaks.
fn disturb(m: &mut Model, mint: &mut Counted, r: &mut Random, n: u8, answers: &mut Vec<super::ids::AnswerId>) {
    let mut cx = Context { now: Time(0), mint };
    if r.below(2) == 0 {
        if let Ok(built) = remove_change(m, &DocumentId::of(&[1 + r.below(u64::from(n)) as u8; 32]), None, &mut cx) {
            answers.extend(built.answers().iter().cloned());
            m.commit(built).expect("commits");
        }
    } else if !answers.is_empty() {
        let one = [answers.swap_remove(r.below(answers.len() as u64) as usize)];
        let mut work = Work::new(m).expect("a workbench");
        if answer::undo(&mut work, &mut cx, Undo::Answers(&one), false).is_ok() {
            let built = work.finish();
            // A forced undo may give what the shapes refuse; that is not this test's matter.
            let _ = m.commit(built);
        }
    }
}

fn compare(seeds: std::ops::Range<u64>) -> (usize, usize) {
    let (mut conflicts, mut asked) = (0, 0);
    for seed in seeds {
        let dir = tempfile::tempdir().expect("a folder");
        let journal = Journal::open(&dir.path().join("j"), &DataKey::from_bytes([1; 32])).expect("opens");
        let mut m = Model::open(Records::load(journal).expect("loads")).expect("a model");
        let (mut mint, mut r, mut answers) = (Counted(0), Random(seed + 7), vec![]);
        for n in 1..=9u8 {
            let reading = paper_of(&mut r);
            file_one(&mut m, &mut mint, &mut r, n, &reading);
            if r.below(3) == 0 {
                disturb(&mut m, &mut mint, &mut r, n, &mut answers);
            }
            let v = View(m.records().store(), None);
            let papers = facts::papers(v).expect("papers");
            let all: BTreeSet<String> = papers.iter().map(|p| p.document.as_str().to_owned()).collect();
            let slow = slow_table(v, &papers, &all).expect("slow");
            assert!(check::table(v, &papers, &all).expect("fast") == slow, "seed {seed}, paper {n}: the table");
            conflicts += slow.len();
            let mut sides = check::Sides::default();
            for (statement, report) in papers.iter().flat_map(|a| papers.iter().filter_map(move |b| check::meet(a, b))) {
                let fast: Said = check::disagreements(v, &papers, &mut sides, statement, report)
                    .expect("fast")
                    .iter()
                    .map(|a| (a.line.id.as_str().to_owned(), a.same_day.iter().map(|l| l.id.as_str().to_owned()).collect()))
                    .collect();
                let slow = slow_disagreements(v, statement, report).expect("slow");
                assert_eq!(fast, slow, "seed {seed}, paper {n}");
                asked += slow.len();
            }
        }
    }
    (conflicts, asked)
}

fn both_found_something(found: (usize, usize)) {
    assert!(found.0 > 0 && found.1 > 0, "conflicts {} and questions {}: the test compares nothing", found.0, found.1);
}

#[test]
fn the_fast_checks_say_what_the_slow_ones_said_1() {
    both_found_something(compare(0..12));
}
#[test]
fn the_fast_checks_say_what_the_slow_ones_said_2() {
    both_found_something(compare(12..24));
}
#[test]
fn the_fast_checks_say_what_the_slow_ones_said_3() {
    both_found_something(compare(24..36));
}

/// The rule for two papers of which one is an export, with every line read afresh and nothing kept.
fn slow_between(v: View<'_>, a: &Paper, b: &Paper) -> Read<Said> {
    let lone = |x: &Paper, y: &Paper| -> Read<(Vec<(Line, bool)>, bool)> {
        let mut out = vec![];
        let mut made_only = true;
        let mut ids = facts::lines_of_reading(v, &x.reading)?;
        ids.sort_by_key(|id| facts::line(v, id).map(|l| l.place()).unwrap_or_default());
        for id in ids {
            let line = facts::line(v, &id)?;
            made_only &= line.posted.is_none();
            let others = facts::current_lines(v, &facts::membership(v, &id)?)?;
            if others.iter().any(|o| o.paper.reading == y.reading) {
                continue;
            }
            let mut answered = false;
            for other in &others {
                answered |= facts::answered(v, &other.id)?.is_some();
            }
            out.push((line, answered));
        }
        Ok((out, made_only))
    };
    let (left, right) = (lone(a, b)?, lone(b, a)?);
    let day = |l: &Line| l.posted.or(l.made).unwrap_or(l.paper.to);
    let mut out = vec![];
    for (mine, theirs, paper) in [(&left, &right, b), (&right, &left, a)] {
        let first = match (paper.export, paper.proof == Proof::TotalOnly) {
            (true, _) => paper.from.number() + 1,
            (false, true) => paper.from.number(),
            (false, false) => paper.opening.map_or(paper.to.number() - 27, Date::number),
        };
        let mut last = paper.to.number() - i64::from(paper.export);
        if theirs.1 {
            last = last.min(paper.to.number() - 10);
        }
        let mut used = HashSet::new();
        for (line, answered) in &mine.0 {
            if matches!(line.kind, Kind::Hold | Kind::Pending) {
                continue;
            }
            let hold = theirs.0.iter().map(|h| &h.0).find(|h| h.kind == Kind::Hold && h.amount == line.amount && day(h) == day(line) && !used.contains(&h.id));
            if let Some(hold) = hold {
                used.insert(hold.id.clone());
                continue;
            }
            if *answered {
                continue;
            }
            let same: Vec<String> = theirs
                .0
                .iter()
                .map(|o| &o.0)
                .filter(|o| (o.kind == Kind::Transfer) == (line.kind == Kind::Transfer) && (o.kind == Kind::Hold) == (line.kind == Kind::Hold))
                .filter(|o| line.reference.is_none() || o.reference.is_none() || line.reference == o.reference)
                .filter(|o| same_day(line, o))
                .map(|o| o.id.as_str().to_owned())
                .collect();
            if (first..=last).contains(&day(line).number()) || !same.is_empty() {
                out.push((line.id.as_str().to_owned(), same));
            }
        }
    }
    Ok(out)
}

/// A running export or a card's list of a few rows that repeat days and amounts.
fn export_of(r: &mut Random) -> Reading {
    let month = 3 + r.below(3);
    let mut days: Vec<u64> = (0..2 + r.below(5)).map(|_| 1 + r.below(6)).collect();
    days.sort_unstable();
    let cents = |r: &mut Random| [500, 999, 1_250][r.below(3) as usize];
    let money = |c: i64| format!("-{}.{:02}", c / 100, c % 100);
    let text = if r.below(3) == 0 {
        let rows: String = days.iter().map(|d| format!("{month:02}/{d:02}/2025,{month:02}/{d:02}/2025,A SHOP,Gas,Sale,{},\n", money(cents(r)))).collect();
        format!("Transaction Date,Post Date,Description,Category,Type,Amount,Memo\n{rows}")
    } else {
        let mut held = 900_000;
        let ids = r.below(2) == 0;
        let rows: String = days
            .iter()
            .map(|d| {
                let c = cents(r);
                held -= c;
                let (kind, status) = [("General Payment", "Completed"), ("General Payment", "Completed"), ("General Payment", "Pending"), ("Account Hold for Open Authorization", "Completed"), ("General Card Deposit", "Completed")][r.below(5) as usize];
                let id = if ids { format!("I{}", d * 10 + r.below(3)) } else { String::new() };
                format!("{month:02}/{d:02}/2025,09:00:00,PST,A shop,{kind},{status},USD,{},{}.{:02},{id}\n", money(c), held / 100, held % 100)
            })
            .collect();
        format!("Date,Time,TimeZone,Name,Type,Status,Currency,Amount,Balance,Transaction ID\n{rows}")
    };
    crate::read::read_table(text.as_bytes()).expect("the invented export reads")
}

/// The same papers filed with candidates found by day and by amount give the same records, and the
/// kept sides say of every pair with an export what a fresh reading of everything says.
fn compare_exports(seeds: std::ops::Range<u64>) -> (usize, usize) {
    let (mut pairs, mut asked) = (0, 0);
    for seed in seeds {
        let run = |slow: bool, check_each: &mut dyn FnMut(&Model)| {
            let dir = tempfile::tempdir().expect("a folder");
            let journal = Journal::open(&dir.path().join("j"), &DataKey::from_bytes([1; 32])).expect("opens");
            let mut m = Model::open(Records::load(journal).expect("loads")).expect("a model");
            if slow {
                m.pretend_slow_lookups();
            }
            let (mut mint, mut r, mut answers) = (Counted(0), Random(seed + 11), vec![]);
            for n in 1..=8u8 {
                let reading = if r.below(4) == 0 { paper_of(&mut r) } else { export_of(&mut r) };
                file_one(&mut m, &mut mint, &mut r, n, &reading);
                if r.below(2) == 0 {
                    disturb(&mut m, &mut mint, &mut r, n, &mut answers);
                }
                // Take back some of the answers given while filing, so that questions stand open.
                let said = View(m.records().store(), None).all_of(vocab::class::PAIRING).expect("answers");
                let taken: Vec<_> = said.iter().filter(|_| r.below(2) == 0).filter_map(|a| super::ids::AnswerId::parse(a.as_str())).collect();
                let mut work = Work::new(&m).expect("a workbench");
                if !taken.is_empty() && answer::undo(&mut work, &mut Context { now: Time(0), mint: &mut mint }, Undo::Answers(&taken), false).is_ok() {
                    let built = work.finish();
                    // A forced undo may give what the shapes refuse; that is not this test's matter.
                    let _ = m.commit(built);
                } else {
                    drop(work);
                }
                check_each(&m);
            }
            m.records().export().expect("exports")
        };
        let slow = run(true, &mut |_| {});
        let fast = run(false, &mut |m| {
            let v = View(m.records().store(), None);
            let papers = facts::papers(v).expect("papers");
            let mut sides = check::Sides::default();
            for (x, a) in papers.iter().enumerate() {
                for b in &papers[x + 1..] {
                    let Some((a, b)) = check::meet(a, b).filter(|_| a.export || b.export) else { continue };
                    let fast: Said = check::disagreements(v, &papers, &mut sides, a, b)
                        .expect("fast")
                        .iter()
                        .map(|q| (q.line.id.as_str().to_owned(), q.same_day.iter().map(|l| l.id.as_str().to_owned()).collect()))
                        .collect();
                    let mut slow = slow_between(v, a, b).expect("slow");
                    let mut fast = fast;
                    fast.iter_mut().chain(&mut slow).for_each(|q| q.1.sort());
                    fast.sort();
                    slow.sort();
                    assert_eq!(fast, slow, "seed {seed}");
                    pairs += 1;
                    asked += slow.len();
                }
            }
        });
        assert!(fast == slow, "seed {seed}: by day and by amount file different records");
    }
    (pairs, asked)
}

#[test]
fn exports_are_compared_and_found_as_the_slow_ways_would_1() {
    both_found_something(compare_exports(0..10));
}
#[test]
fn exports_are_compared_and_found_as_the_slow_ways_would_2() {
    both_found_something(compare_exports(10..20));
}

// ---- the list of documents ----

/// The lines whose charge another paper in force shows, every line of every charge read in full.
fn slow_known(v: View<'_>, paper: &Paper) -> Read<u32> {
    let mut known = 0;
    for line in facts::lines_of_reading(v, &paper.reading)? {
        let tx = facts::membership(v, &line)?;
        known += u32::from(facts::current_lines(v, &tx)?.iter().any(|l| l.document != paper.document));
    }
    Ok(known)
}

fn slow_left_pending(v: View<'_>, paper: &Paper) -> Read<u32> {
    let mut charges = HashSet::new();
    for line in facts::lines_of_reading(v, &paper.reading)? {
        charges.insert(facts::membership(v, &line)?);
    }
    let mut out = 0;
    'charges: for tx in charges {
        let lines = facts::current_lines(v, &tx)?;
        if lines.iter().any(|l| l.kind != Kind::Pending) || lines.is_empty() || v.node(&tx, vocab::FILING)?.is_some() {
            continue;
        }
        for reference in lines.iter().filter_map(|l| l.reference.as_ref()) {
            for other in v.subjects(vocab::REFERENCE, Term::from(lit::text(reference)).as_ref())? {
                let other = facts::line(v, &other)?;
                if other.current && other.paper.account == paper.account && other.kind.asks() {
                    continue 'charges;
                }
            }
        }
        out += 1;
    }
    Ok(out)
}

/// A row of the list of documents as it was first made.
fn slow_doc_row(m: &Model, id: DocumentId) -> DocRow {
    let v = View(m.records().store(), None);
    let node = id.node();
    let text = |p| v.text(&node, p).ok().flatten().unwrap_or_default();
    let found = facts::in_force(v, &node);
    let counted = |count: fn(View<'_>, &Paper) -> Read<u32>| {
        found.as_ref().ok().and_then(|p| p.as_ref().map_or(Some(0), |p| count(v, p).ok()))
    };
    let (known, pending) = (counted(slow_known), counted(slow_left_pending));
    let paper = found.ok().flatten();
    let readings = facts::readings(v, &node).unwrap_or_default();
    let lines = paper.as_ref().and_then(|p| facts::lines_of_reading(v, &p.reading).ok()).map_or(0, |l| l.len());
    let number = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    DocRow {
        name: text(vocab::FILE_NAME),
        added: v.object(&node, vocab::ADDED_AT).ok().flatten().and_then(|t| lit::read_time(&t)).unwrap_or(Time(0)),
        bytes: v.int(&node, vocab::BYTE_COUNT).ok().flatten().and_then(|n| u64::try_from(n).ok()).unwrap_or(0),
        media_type: text(vocab::MEDIA_TYPE),
        state: m.document(&id).unwrap_or(State::Waiting),
        period: paper.as_ref().map(|p| [p.from, p.to]),
        lines: number(lines),
        account: paper.as_ref().and_then(|p| AccountId::parse(p.account.as_str())),
        read_by: readings.iter().filter_map(|r| v.int(r, vocab::READER_VERSION).ok().flatten()).max().and_then(|n| u32::try_from(n).ok()),
        known,
        aside: paper.as_ref().and_then(|p| v.quads(&p.statement, vocab::SET_ASIDE).ok()).map_or(0, |q| number(q.len())),
        pending,
        method: paper.as_ref().map(|p| if p.export { Method::Table } else { Method::Text }),
        proof: paper.as_ref().map(|p| p.proof),
        // Read the same way: no count is made for it.
        at: super::files::refused_at(v, &readings),
        id,
    }
}

/// How often the records held what the counts turn on, so that the comparison is of something.
#[derive(Default)]
struct Met {
    known: u32,
    pending: u32,
    out: u32,
    replaced: u32,
    filed: u32,
}

/// A later paper in the place of an earlier one, where the rules allow it.
fn replace_one(m: &mut Model, mint: &mut Counted, r: &mut Random, n: u8, reading: &Reading) -> bool {
    let old = DocumentId::of(&[1 + r.below(u64::from(n - 1)) as u8; 32]);
    let file = File { sha256: [n; 32], name: "x.pdf", bytes: 1, media_type: "application/pdf", pages: None };
    let intake = Intake { file, reading, account: Account::ByRule, pairs: &[], accepted: super::intake::listing(reading).ok(), click: None };
    let Ok(built) = replace_change(m, &old, &intake, None, &mut Context { now: Time(0), mint }) else { return false };
    m.commit(built).is_ok()
}

/// He files one charge of the year, if it lets itself be filed.
fn file_a_charge(m: &mut Model, mint: &mut Counted, r: &mut Random) -> bool {
    let rows = m.transactions(2025).expect("lists");
    if rows.is_empty() {
        return false;
    }
    let tx = rows[r.below(rows.len() as u64) as usize].id.clone();
    let answer = Answer { decision: Decision::File(tx, Filing::Whole(Use::Personal)), reason: None };
    let Ok(built) = answer_change(m, &[answer], &mut Context { now: Time(0), mint }) else { return false };
    m.commit(built).is_ok()
}

fn compare_rows(seeds: std::ops::Range<u64>) {
    let mut met = Met::default();
    for seed in seeds {
        let dir = tempfile::tempdir().expect("a folder");
        let journal = Journal::open(&dir.path().join("j"), &DataKey::from_bytes([1; 32])).expect("opens");
        let mut m = Model::open(Records::load(journal).expect("loads")).expect("a model");
        let (mut mint, mut r, mut answers) = (Counted(0), Random(seed + 13), vec![]);
        for n in 1..=9u8 {
            let reading = if r.below(2) == 0 { paper_of(&mut r) } else { export_of(&mut r) };
            if n > 1 && r.below(5) == 0 && replace_one(&mut m, &mut mint, &mut r, n, &reading) {
                met.replaced += 1;
            } else {
                file_one(&mut m, &mut mint, &mut r, n, &reading);
            }
            if r.below(3) == 0 {
                disturb(&mut m, &mut mint, &mut r, n, &mut answers);
            }
            if r.below(3) == 0 {
                met.filed += u32::from(file_a_charge(&mut m, &mut mint, &mut r));
            }
            let listed = m.documents();
            let ids: Vec<DocumentId> = listed.iter().map(|d| d.id.clone()).collect();
            assert!(m.rows_of(&ids) == listed, "seed {seed}, paper {n}: in parts and at once");
            for row in listed {
                let slow = slow_doc_row(&m, row.id.clone());
                met.known += row.known.unwrap_or(0);
                met.pending += row.pending.unwrap_or(0);
                met.out += u32::from(matches!(row.state, State::Out(_)));
                assert!(
                    row == slow,
                    "seed {seed}, paper {n}: known {:?} for {:?}, pending {:?} for {:?}, lines {} for {}",
                    row.known,
                    slow.known,
                    row.pending,
                    slow.pending,
                    row.lines,
                    slow.lines
                );
            }
        }
    }
    let Met { known, pending, out, replaced, filed } = met;
    assert!(
        known > 0 && pending > 0 && out > 0 && replaced > 0 && filed > 0,
        "known {known}, pending {pending}, out {out}, replaced {replaced}, filed {filed}: the test compares too little"
    );
}

#[test]
fn a_row_of_the_list_says_what_it_said_when_every_line_was_read_1() {
    compare_rows(0..20);
}
#[test]
fn a_row_of_the_list_says_what_it_said_when_every_line_was_read_2() {
    compare_rows(20..40);
}
#[test]
fn a_row_of_the_list_says_what_it_said_when_every_line_was_read_3() {
    compare_rows(40..60);
}
