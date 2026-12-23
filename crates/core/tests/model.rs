//! The model end to end. Every value here is invented.
mod common;
use common::*;
use harvest_core::{
    graph::Change,
    journal,
    model::{check, ids::*, lit, lit::Time, vocab::ID, *},
    money::Money,
    read::{Date, Kind, Reading},
    rows::Region,
};
use oxigraph::{
    io::{RdfFormat, RdfParser, RdfSerializer},
    model::{GraphName, Literal, NamedNode, Quad, Term},
    store::Store,
};
use sha2::{Digest, Sha256};

fn node(local: &str) -> NamedNode {
    NamedNode::new(format!("{ID}{local}")).unwrap()
}

/// Puts the literals in a store, takes them out again and writes them as N-Quads, then reads those.
fn round_trip(literals: &[Literal]) -> Vec<(Term, Term)> {
    let store = Store::new().unwrap();
    let mut t = store.start_transaction().unwrap();
    let quads: Vec<Quad> = literals
        .iter()
        .enumerate()
        .map(|(i, l)| Quad::new(node(&format!("n{i}")), node("p"), l.clone(), GraphName::from(node("g/shared"))))
        .collect();
    for q in &quads {
        t.insert(q);
    }
    t.commit().unwrap();
    quads
        .iter()
        .map(|q| {
            let found = store
                .quads_for_pattern(Some(q.subject.as_ref()), Some(q.predicate.as_ref()), None, None)
                .next()
                .unwrap()
                .unwrap();
            let mut w = RdfSerializer::from_format(RdfFormat::NQuads).for_writer(Vec::new());
            w.serialize_quad(&found).unwrap();
            let bytes = w.finish().unwrap();
            let back = RdfParser::from_format(RdfFormat::NQuads).for_slice(&bytes).next().unwrap().unwrap();
            (found.object, back.object)
        })
        .collect()
}

fn same<T: std::fmt::Debug + PartialEq + Copy>(values: &[T], make: impl Fn(T) -> Literal, read: impl Fn(&Term) -> Option<T>) {
    let literals: Vec<Literal> = values.iter().map(|v| make(*v)).collect();
    for ((value, literal), (stored, written)) in values.iter().zip(&literals).zip(round_trip(&literals)) {
        let made = Term::from(literal.clone());
        assert_eq!((&stored, &written), (&made, &made), "{value:?} changed");
        assert_eq!(read(&stored), Some(*value), "{value:?} read back differently");
    }
}

fn money_literal(cents: i64) -> Literal {
    lit::money(Money::from_cents(cents)).expect("in range")
}

/// Seeded numbers, so that a failure can be run again.
fn scrambled(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn amounts(from: u64) {
    let values: Vec<Money> = (from..from + 50_000)
        .map(|i| {
            let r = scrambled(i);
            // Every size of amount, not only large ones.
            let limit = 10_u64.pow(1 + (r % 12) as u32);
            let cents = i64::try_from((r >> 8) % limit).unwrap();
            Money::from_cents(if r & 128 == 0 { cents } else { -cents })
        })
        .collect();
    same(&values, |m| lit::money(m).expect("in range"), lit::read_money);
}

/// T5, in four parts that run side by side.
#[test]
fn literals_come_back_unchanged_amounts_1() {
    amounts(0);
}
#[test]
fn literals_come_back_unchanged_amounts_2() {
    amounts(50_000);
}
#[test]
fn literals_come_back_unchanged_amounts_3() {
    amounts(100_000);
}
#[test]
fn literals_come_back_unchanged_amounts_4() {
    amounts(150_000);
}

#[test]
fn literals_come_back_unchanged_limits_days_and_texts() {
    let limits: Vec<Money> = [0, 1, -1, -7, 1_200, 1_250, lit::MAX_CENTS, -lit::MAX_CENTS].map(Money::from_cents).to_vec();
    same(&limits, |m| lit::money(m).expect("in range"), lit::read_money);
    for (cents, form) in [(1250, "12.5"), (1200, "12"), (-7, "-0.07"), (0, "0"), (999_999_999_999, "9999999999.99")] {
        assert_eq!(money_literal(cents).value(), form);
    }
    for cents in [lit::MAX_CENTS + 1, -lit::MAX_CENTS - 1, i64::MIN, i64::MAX] {
        assert_eq!(lit::money(Money::from_cents(cents)), None);
    }
    let decimal = |s: &str| Term::from(Literal::new_typed_literal(s, oxigraph::model::vocab::xsd::DECIMAL));
    for bad in ["12.505", "1e2", "99999999999.00", "", "-", ".5", "5.", "+5", "NaN", "12,50"] {
        assert_eq!(lit::read_money(&decimal(bad)), None, "{bad}");
    }
    assert_eq!(lit::read_money(&Term::from(Literal::new_simple_literal("12"))), None);

    let mut days = Vec::new();
    for month in 1..=12u8 {
        let last = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][usize::from(month - 1)];
        days.extend((1..=last).map(|day| Date { year: 2024, month, day }));
    }
    assert_eq!(days.len(), 366);
    same(&days, lit::date, lit::read_date);
    assert_eq!(lit::date(Date { year: 2025, month: 12, day: 5 }).value(), "2025-12-05");

    let times = [Time(0), Time(1_767_607_200), Time(4_102_444_799)];
    same(&times, lit::time, lit::read_time);
    assert_eq!(lit::time(times[1]).value(), "2026-01-05T10:00:00Z");
    same(&[0i64, 1, -4, 4, 1 << 40], lit::int, lit::read_int);
    let region = Region { page: 2, left: 5400, top: 12000, right: 9000, bottom: 13100 };
    assert_eq!(lit::region(&region).value(), "2 5400 12000 9000 13100");
    same(&[region, Region { page: 1, left: -5, top: 0, right: 7, bottom: 9 }], |r| lit::region(&r), lit::read_region);

    let texts = [
        "PRAIRIE GAS", "  spaced  ", "", "a \"quoted\" name", "two\nlines\r\nand\ta tab", "back\\slash",
        "e\u{301} is not \u{e9}", "nul \u{0} and \u{fffd}", "12.50",
    ];
    for (stored, written) in texts.iter().zip(round_trip(&texts.map(lit::text))) {
        let made = Term::from(Literal::new_simple_literal(*stored));
        assert_eq!(written, (made.clone(), made));
    }
}

/// T22
#[test]
fn ids_from_the_screen_are_checked() {
    let hex = "0123456789abcdef0123456789abcdef";
    let long = format!("{hex}{hex}");
    macro_rules! check {
        ($type:ty, $good:expr) => {{
            let good: String = $good;
            let id = <$type>::parse(&good).expect("the exact form");
            assert_eq!(id.as_str(), good);
            assert!(!format!("{id:?}").contains("0123"), "Debug prints the value");
            let bad = [
                format!("\"{good}\""), format!("{good} "), format!(" {good}"), format!("{good}>"), format!("<{good}>"),
                good.to_uppercase(), good.replace("abcdef", "ABCDEF"), good[..good.len() - 1].to_owned(), format!("{good}0a"),
                good.replace(ID, "https://example.org/id/"), good.replace("/id/", "/id/z/"), good.replace(ID, ""), String::new(),
            ];
            for text in bad {
                // One digit fewer is still a line number.
                let shorter_line = good.contains("/l/") && text == good[..good.len() - 1];
                assert!(shorter_line || <$type>::parse(&text).is_none(), "{text} was accepted");
            }
        }};
    }
    check!(DocumentId, format!("{ID}d/{long}"));
    check!(ReadingId, format!("{ID}r/{hex}"));
    check!(LineId, format!("{ID}r/{hex}/l/12"));
    check!(AccountId, format!("{ID}a/{hex}"));
    check!(CategoryId, format!("{ID}c/{hex}"));
    check!(TransactionId, format!("{ID}t/{hex}"));
    check!(AnswerId, format!("{ID}x/{hex}"));
    check!(ClickId, format!("{ID}k/{hex}"));
    for bad in ["l/0", "l/012", "l/", "l/1/", "s", "l/1x"] {
        assert_eq!(LineId::parse(&format!("{ID}r/{hex}/{bad}")), None, "{bad}");
    }
    assert_eq!(TransactionId::parse(&format!("{ID}a/{hex}")), None);
    assert_eq!(DocumentId::of(&[0xab; 32]).as_str(), format!("{ID}d/{}", "ab".repeat(32)));
}

// ---- statements, pairing and accounts ----

const MAY: Day = (2025, 5, 21);
const JUNE: Day = (2025, 6, 20);

fn june(lines: &[Ln]) -> Reading {
    card("1111", Some(MAY), JUNE, lines)
}

fn objects(store: &Store, subject: &str, predicate: &str) -> Vec<String> {
    let s = NamedNode::new(subject).unwrap();
    let p = NamedNode::new(predicate).unwrap();
    store
        .quads_for_pattern(Some(s.as_ref().into()), Some(p.as_ref()), None, None)
        .map(|q| match q.unwrap().object {
            Term::Literal(l) => l.value().to_owned(),
            Term::NamedNode(n) => n.into_string(),
            other => other.to_string(),
        })
        .collect()
}
fn h(local: &str) -> String {
    format!("https://github.com/TTTSNB/harvest/ns#{local}")
}

/// Every value node as (fact, value, text, region).
fn values(store: &Store) -> Vec<(String, String, String, String)> {
    let of = NamedNode::new(h("of")).unwrap();
    let mut out = vec![];
    for q in store.quads_for_pattern(None, Some(of.as_ref()), None, None) {
        let value = q.unwrap().subject.to_string().trim_matches(['<', '>']).to_owned();
        for fact in ["made", "posted", "description", "amount", "previousBalance", "newBalance", "printedTotal", "reportTotal", "opening", "closing", "accountEnding"] {
            for found in objects(store, &value, &h(fact)) {
                out.push((fact.to_owned(), found, objects(store, &value, &h("text")).remove(0), objects(store, &value, &h("region")).remove(0)));
            }
        }
    }
    out.sort();
    out
}

fn place(r: &Region) -> String {
    format!("{} {} {} {} {}", r.page, r.left, r.top, r.right, r.bottom)
}

/// T6
#[test]
fn a_statement_is_stored_whole() {
    let mut w = World::new();
    let mut two_rows = on(1_250, (2025, 6, 2)).reference("ABCDEFGH123456789");
    two_rows.description.push("SPRINGFIELD".into());
    let reading = june(&[two_rows, posted(-500, (2025, 6, 3)).kind(Kind::Credit), made(2_000, (2025, 6, 4)), fee(300)]);
    w.add(1, &reading);
    let store = w.model.records().store();
    let found = values(store);
    let mut expected: Vec<(String, String, String, String)> = vec![];
    let mut add = |fact: &str, value: String, text: &str, region: &Region| expected.push((fact.into(), value, text.into(), place(region)));
    let decimal = |m: Money| lit::money(m).unwrap().value().to_owned();
    for l in reading.lines() {
        for (fact, d) in [("made", &l.made), ("posted", &l.posted)] {
            if let Some(d) = d {
                add(fact, lit::date(d.value).value().into(), &d.text, &d.region);
            }
        }
        for d in &l.description {
            add("description", d.value.clone(), &d.text, &d.region);
        }
        add("amount", decimal(l.amount.value), &l.amount.text, &l.amount.region);
    }
    for (_, t) in reading.totals() {
        add("printedTotal", decimal(t.value), &t.text, &t.region);
    }
    for (fact, t) in [("previousBalance", reading.previous()), ("newBalance", reading.new_balance())] {
        let t = t.unwrap();
        add(fact, decimal(t.value), &t.text, &t.region);
    }
    for (fact, d) in [("opening", reading.opening()), ("closing", reading.closing())] {
        let d = d.unwrap();
        add(fact, lit::date(d.value).value().into(), &d.text, &d.region);
    }
    let a = reading.account().unwrap();
    add("accountEnding", a.value.clone(), &a.text, &a.region);
    expected.sort();
    assert_eq!(found, expected);

    let rows = w.rows(2025);
    let cents: Vec<i64> = rows.iter().map(|r| r.amount.cents()).collect();
    assert_eq!(cents, [1_250, -500, 2_000, 300], "by date, the undated fee last");
    assert_eq!(rows[0].description, ["PRAIRIE GAS", "SPRINGFIELD"]);
    assert_eq!(rows[3].date, date(JUNE));
    assert_eq!(rows[1].kind, Kind::Credit);
    let added: i64 = reading.lines().iter().map(|l| l.amount.value.cents()).sum();
    assert_eq!((w.total(2025), added), ((4, 3_050), 3_050));
    assert!(matches!(w.model.document(&doc(1)), Ok(State::In(_))));
    let line = w.model.lines(&rows[0].id).unwrap();
    assert_eq!((line.len(), line[0].1.clone(), line[0].2), (1, doc(1), "new"));
    let Ok(Source::Page { document, region, text, .. }) = w.model.trace(&rows[0].id, Fact::Amount) else { panic!("a place on a page") };
    assert_eq!((document, region, text.as_str()), (doc(1), reading.lines()[0].amount.region, "12.50"));
    assert!(matches!(w.model.trace(&rows[3].id, Fact::Date), Ok(Source::PeriodEnd { region: Some(_), .. })));
    assert_eq!(w.model.trace(&rows[0].id, Fact::Filing), Ok(Source::NotAnswered));
    w.settle();
}

/// T7
#[test]
fn same_file_twice_changes_nothing() {
    let mut w = World::new();
    let reading = june(&[on(1_250, (2025, 6, 2))]);
    w.add(1, &reading);
    assert!(w.build(1, &reading, Account::ByRule, &[]).unwrap().is_none());
    let renamed = Intake { file: file(1, "another name.pdf"), reading: &reading, account: Account::ByRule, pairs: &[] };
    let mut mint = Counted(9_000);
    assert!(statement_change(&w.model, &renamed, &mut Context { now: NOW, mint: &mut mint }).unwrap().is_none());
    assert_eq!(objects(w.model.records().store(), doc(1).as_str(), &h("fileName")), ["file-1.pdf"]);
    w.remove(1);
    assert!(w.build(1, &reading, Account::ByRule, &[]).unwrap().is_none(), "taken out stays out");
    w.settle();
}

/// The months of one invented account: a statement each, and the lines a report shows again.
fn months(seed: u64) -> (Vec<Reading>, Vec<Ln>) {
    let (mut statements, mut all, mut r) = (vec![], vec![], seed);
    let mut next = |below: u64| {
        r = scrambled(r);
        r % below
    };
    for month in 5..=8u8 {
        let closing = (2025, month, 20);
        let mut lines: Vec<Ln> = (0..2 + next(5))
            .map(|_| on(100 + next(6) as i64 * 250, (2025, month, 1 + next(19) as u8)))
            .collect();
        // Two equal charges on one day, and a fee printed without a day.
        lines.push(lines[0].clone());
        lines.push(fee(95));
        statements.push(card("1111", Some((2025, month - 1, 21)), closing, &lines));
        all.extend(lines.iter().map(|l| if l.made.is_none() { on(l.cents, closing).kind(Kind::Purchase) } else { l.clone() }));
    }
    let all = all.into_iter().enumerate().map(|(i, mut l)| {
        l.row = Some(i as u32);
        l
    });
    (statements, all.collect())
}

fn by_month(w: &World) -> Vec<(u8, usize, i64)> {
    (1..=12)
        .map(|m| {
            let mine: Vec<i64> = w.counted(2025).iter().filter(|c| c.0 .1 == m).map(|c| c.1).collect();
            (m, mine.len(), mine.iter().sum())
        })
        .filter(|m| m.1 > 0)
        .collect()
}

fn overlap(seeds: std::ops::Range<u64>) {
    for seed in seeds {
        let (statements, lines) = months(seed);
        let year = report("1111", 2025, &lines);
        let mut expected: Vec<(u8, usize, i64)> = vec![];
        for m in 5..=8u8 {
            let mine: Vec<i64> = lines.iter().filter(|l| l.posted.unwrap().1 == m).map(|l| l.cents).collect();
            expected.push((m, mine.len(), mine.iter().sum()));
        }
        let mut alone = World::new();
        for (i, s) in statements.iter().enumerate() {
            alone.add(i as u8 + 1, s);
        }
        assert_eq!(by_month(&alone), expected, "seed {seed}: from statements");
        alone.settle();
        let account = alone.rows(2025)[0].account.clone();
        // The report's layout is new to the account, so he says which account it is.
        assert!(matches!(alone.refusal(9, &year, Account::ByRule, &[]), BuildError::WhichAccount(_)));
        alone.add_as(9, &year, Account::Existing(account), &[]);
        assert_eq!(by_month(&alone), expected, "seed {seed}: statements then report");
        alone.settle();

        let mut first = World::new();
        first.add(9, &year);
        assert_eq!(by_month(&first), expected, "seed {seed}: from the report");
        let account = first.rows(2025)[0].account.clone();
        for (i, s) in statements.iter().enumerate() {
            let choice = if i == 0 { Account::Existing(account.clone()) } else { Account::ByRule };
            first.add_as(i as u8 + 1, s, choice, &[]);
        }
        assert_eq!(by_month(&first), expected, "seed {seed}: report then statements");
        first.settle();
    }
}

/// T8 (gate G1c), in four parts that run side by side.
#[test]
fn overlap_counts_once_1() {
    overlap(0..5);
}
#[test]
fn overlap_counts_once_2() {
    overlap(5..10);
}
#[test]
fn overlap_counts_once_3() {
    overlap(10..15);
}
#[test]
fn overlap_counts_once_4() {
    overlap(15..20);
}

fn account(w: &World, year: i32) -> Account {
    Account::Existing(w.rows(year)[0].account.clone())
}

/// T9, pairing: counts written by hand.
#[test]
fn pairing_by_hand_boundary_charge_is_two() {
    let mut w = World::new();
    let december = card("1111", None, (2025, 12, 31), &[made(290, (2025, 12, 30))]);
    let january = card("1111", None, (2026, 1, 31), &[made(290, (2025, 12, 30))]);
    w.add(1, &december);
    w.add(2, &january);
    assert_eq!(w.total(2025), (2, 580));
    let chosen = account(&w, 2025);
    let year = report("1111", 2025, &[made(290, (2025, 12, 30)), made(290, (2025, 12, 30))]);
    w.add_as(3, &year, chosen, &[]);
    assert_eq!(w.total(2025), (2, 580), "with a report showing both");
    w.settle();
}

#[test]
fn pairing_by_hand_same_and_equal_charges() {
    let mut w = World::new();
    let lines = [on(290, (2025, 6, 2)), on(290, (2025, 6, 2))];
    w.add(1, &june(&lines));
    assert_eq!(w.total(2025), (2, 580), "two equal charges in one document");
    w.add(2, &june(&lines));
    assert_eq!(w.total(2025), (2, 580), "the same statement as other bytes");
    assert_eq!(w.rows(2025).len(), 2);
    assert!(w.model.lines(&w.rows(2025)[0].id).unwrap().iter().any(|l| l.2 == "day"));
    w.settle();
}

#[test]
fn pairing_by_hand_references() {
    let mut w = World::new();
    w.add(1, &june(&[on(290, (2025, 6, 2)).reference("AAAAAAAAAAAAAAAA1")]));
    let chosen = account(&w, 2025);
    let year = report("1111", 2025, &[on(290, (2025, 6, 2)).reference("BBBBBBBBBBBBBBBB2")]);
    let held = Which::Held(w.rows(2025)[0].id.clone());
    let BuildError::ReportDisagrees(asked) = w.refusal(2, &year, chosen.clone(), &[]) else { panic!("different references do not pair") };
    assert_eq!(asked.iter().map(|a| a.0.clone()).collect::<Vec<_>>(), [Which::Line(1), held.clone()]);
    w.add_as(2, &year, chosen, &[(Which::Line(1), Pair::Own), (held, Pair::Own)]);
    assert_eq!(w.total(2025), (2, 580));
    w.settle();
    // The same reference pairs, whatever the days say.
    let mut w = World::new();
    w.add(1, &june(&[on(290, (2025, 6, 2)).reference("AAAAAAAAAAAAAAAA1")]));
    let chosen = account(&w, 2025);
    w.add_as(2, &report("1111", 2025, &[on(290, (2025, 6, 9)).reference("AAAAAAAAAAAAAAAA1")]), chosen, &[]);
    assert_eq!(w.total(2025), (1, 290));
    assert!(w.model.lines(&w.rows(2025)[0].id).unwrap().iter().any(|l| l.2 == "reference"));
    w.settle();
}

#[test]
fn pairing_by_hand_periods() {
    let mut w = World::new();
    w.add(1, &card("1111", None, (2025, 5, 20), &[made(100, (2025, 5, 2))]));
    w.add(2, &card("1111", None, (2025, 6, 20), &[made(100, (2025, 6, 2))]));
    assert_eq!(w.total(2025), (2, 200), "closing days a month apart, no printed opening");
    let overlapping = card("1111", Some((2025, 6, 10)), (2025, 7, 9), &[made(700, (2025, 6, 12))]);
    assert_eq!(w.refusal(3, &overlapping, Account::ByRule, &[]), BuildError::Overlaps(doc(2)));
    let short = card("1111", None, (2025, 6, 25), &[made(700, (2025, 6, 22))]);
    assert_eq!(w.refusal(3, &short, Account::ByRule, &[]), BuildError::Overlaps(doc(2)));
    w.settle();
}

#[test]
fn pairing_by_hand_two_reports_of_one_year() {
    let mut w = World::new();
    w.add(1, &report("1111", 2025, &[on(100, (2025, 3, 2))]));
    let december = report("1111", 2025, &[on(100, (2025, 3, 2)), on(200, (2025, 9, 2))]);
    assert_eq!(w.refusal(2, &december, Account::ByRule, &[]), BuildError::Replaces(doc(1)));
    assert_eq!(w.total(2025), (1, 100));
    w.settle();
}

fn disagreement(statement_first: bool, one_charge: bool) {
    let mut w = World::new();
    let statement = june(&[on(1_250, (2025, 6, 2))]);
    let year = report("1111", 2025, &[on(1_300, (2025, 6, 2))]);
    let (first, second) = if statement_first { (&statement, &year) } else { (&year, &statement) };
    w.add(1, first);
    let chosen = account(&w, 2025);
    let other = w.rows(2025)[0].id.clone();
    let BuildError::ReportDisagrees(asked) = w.refusal(2, second, chosen.clone(), &[]) else { panic!("the amounts differ") };
    assert_eq!(asked, [(Which::Line(1), vec![other.clone()]), (Which::Held(other.clone()), vec![])]);
    if one_charge {
        w.add_as(2, second, chosen, &[(Which::Line(1), Pair::With(other.clone()))]);
        assert_eq!(w.total(2025), (0, 0), "held");
        assert_eq!(w.rows(2025)[0].held, Some(Held::SourcesDisagree));
        w.answer(Decision::Amount(other, money(1_300)));
        assert_eq!(w.total(2025), (1, 1_300));
    } else {
        w.add_as(2, second, chosen, &[(Which::Line(1), Pair::Own), (Which::Held(other), Pair::Own)]);
        assert_eq!(w.total(2025), (2, 2_550));
    }
    w.settle();
}

#[test]
fn pairing_by_hand_corrected_amount_on_report() {
    disagreement(true, true);
    disagreement(true, false);
}
#[test]
fn pairing_by_hand_corrected_amount_on_statement() {
    disagreement(false, true);
    disagreement(false, false);
}

/// The orchestrator's ruling: a charge on the report only, filed in either order.
fn report_only(statement_first: bool) {
    let mut w = World::new();
    let statement = june(&[on(500, (2025, 6, 2))]);
    let year = report("1111", 2025, &[on(500, (2025, 6, 2)), on(700, (2025, 6, 9))]);
    let (first, second) = if statement_first { (&statement, &year) } else { (&year, &statement) };
    w.add(1, first);
    let chosen = account(&w, 2025);
    let BuildError::ReportDisagrees(asked) = w.refusal(2, second, chosen.clone(), &[]) else { panic!("asked") };
    let extra = if statement_first { Which::Line(2) } else { Which::Held(w.id(2025, 700)) };
    assert_eq!(asked, [(extra.clone(), vec![])]);
    if let Which::Held(t) = &extra {
        let with = [(extra.clone(), Pair::With(t.clone()))];
        assert_eq!(w.refusal(2, second, chosen.clone(), &with), BuildError::OwnOnly);
    }
    w.add_as(2, second, chosen.clone(), &[(extra, Pair::Own)]);
    assert_eq!(w.total(2025), (2, 1_200), "answered");
    w.settle();
    // Read again by a later reader: nothing is asked, nothing changes.
    w.model.pretend_reader_version(2);
    w.add(1, first);
    assert_eq!(w.total(2025), (2, 1_200));
    w.add(2, second);
    assert_eq!(w.total(2025), (2, 1_200));
    w.settle();
}

#[test]
fn pairing_by_hand_charge_on_the_report_only() {
    report_only(true);
    report_only(false);
}

/// Undoing the answer changes no total; it is asked again when a paper is next read.
#[test]
fn pairing_by_hand_undone_answer_is_asked_at_the_next_reading() {
    let mut w = World::new();
    w.add(1, &june(&[on(500, (2025, 6, 2))]));
    let chosen = account(&w, 2025);
    let year = report("1111", 2025, &[on(500, (2025, 6, 2)), on(700, (2025, 6, 9))]);
    let filed = w.add_as(2, &year, chosen, &[(Which::Line(2), Pair::Own)]);
    let answer = w.try_undo(Undo::Answers(&filed.answers[filed.answers.len() - 1..])).expect("the pairing is undone");
    w.commit(answer);
    assert_eq!(w.total(2025), (2, 1_200));
    w.model.pretend_reader_version(2);
    assert!(matches!(w.refusal(2, &year, Account::ByRule, &[]), BuildError::ReportDisagrees(_)));
}

#[test]
fn pairing_by_hand_last_days_of_a_made_only_statement() {
    for statement_first in [true, false] {
        let mut w = World::new();
        let statement = card("1111", Some(MAY), JUNE, &[made(500, (2025, 6, 2))]);
        let year = report("1111", 2025, &[made(500, (2025, 6, 2)), made(700, (2025, 6, 12))]);
        let (first, second) = if statement_first { (&statement, &year) } else { (&year, &statement) };
        w.add(1, first);
        let chosen = account(&w, 2025);
        w.add_as(2, second, chosen, &[]);
        assert_eq!(w.total(2025), (2, 1_200), "made 8 days before closing: no question");
        w.settle();
    }
}

/// T10
#[test]
fn unlike_days_are_asked() {
    for one_charge in [true, false] {
        for statement_first in [true, false] {
            let mut w = World::new();
            let statement = june(&[made(800, (2025, 6, 3))]);
            let year = report("1111", 2025, &[posted(800, (2025, 6, 5))]);
            let (first, second) = if statement_first { (&statement, &year) } else { (&year, &statement) };
            w.add(1, first);
            let chosen = account(&w, 2025);
            let other = w.rows(2025)[0].id.clone();
            assert_eq!(w.refusal(2, second, chosen.clone(), &[]), BuildError::MayRepeat(vec![(1, other.clone())]));
            let pairs = if one_charge {
                vec![(Which::Line(1), Pair::With(other.clone()))]
            } else {
                vec![(Which::Line(1), Pair::Own), (Which::Held(other.clone()), Pair::Own)]
            };
            let filed = w.add_as(2, second, chosen, &pairs);
            let expected = if one_charge { (1, 800) } else { (2, 1_600) };
            assert_eq!(w.total(2025), expected);
            w.settle();
            // Undo the pairing answers alone: "two" changes nothing; the line of "one" counts no
            // more until he says what it is.
            let pairing = filed.answers[filed.answers.len() - pairs.len()..].to_vec();
            let built = w.try_undo(Undo::Answers(&pairing)).expect("undoes");
            let undo = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
            w.commit(built);
            assert_eq!(w.total(2025), expected, "undone");
            let waiting = w.rows(2025).iter().filter(|r| r.held == Some(Held::NotAnswered)).count();
            assert_eq!(waiting, usize::from(one_charge));
            w.settle();
            w.undo(&undo);
            assert_eq!(w.total(2025), expected, "redone");
            w.settle();
        }
    }
}

/// T11
#[test]
fn corrected_statement() {
    let mut w = World::new();
    let fuel = w.category("Fuel", CategoryKind::Expense);
    w.add(1, &june(&[on(1_250, (2025, 6, 3)), on(2_000, (2025, 6, 5))]));
    let kept = w.id(2025, 2_000);
    w.answer(Decision::File(kept.clone(), Filing::Whole(Use::Business(fuel.clone()))));
    let corrected = june(&[on(1_300, (2025, 6, 3)), on(2_000, (2025, 6, 5))]);
    assert_eq!(w.refusal(2, &corrected, Account::ByRule, &[]), BuildError::Replaces(doc(1)));
    let mut mint = Counted(9_000);
    let why = Refused::Replaces(doc(1));
    let stored = refused_change(&w.model, &file(2, "file-2.pdf"), why.clone(), &mut Context { now: NOW, mint: &mut mint }).unwrap().unwrap();
    w.commit(stored);
    assert_eq!(w.model.document(&doc(2)), Ok(State::Refused { name: "replaces-statement".into(), against: Some(doc(1)) }));
    assert!(refused_change(&w.model, &file(2, "file-2.pdf"), why, &mut Context { now: NOW, mint: &mut mint }).unwrap().is_none());
    w.settle();

    let replaced = w.replace(1, 2, &corrected);
    assert_eq!(w.counted(2025), [((2025, 6, 3), 1_300), ((2025, 6, 5), 2_000)]);
    assert!(w.rows(2025).iter().all(|r| r.amount.cents() != 1_250), "in no list");
    assert_eq!(w.model.current(&kept, Fact::Filing), Ok(Current::Filing(Some(Filing::Whole(Use::Business(fuel))))));
    assert_eq!(w.model.document(&doc(1)), Ok(State::Out(replaced.answers[0].clone())));
    w.settle();

    let undone = w.undo(&replaced);
    assert_eq!(w.counted(2025), [((2025, 6, 3), 1_250), ((2025, 6, 5), 2_000)]);
    assert_eq!(w.model.document(&doc(2)), Ok(State::Out(undone.answers[0].clone())));
    assert!(matches!(w.model.document(&doc(1)), Ok(State::In(_))));
    w.settle();
    w.undo(&undone);
    assert_eq!(w.total(2025), (2, 3_300), "replaced again");
    w.settle();

    let out = w.remove(2);
    assert_eq!(w.total(2025), (0, 0));
    assert_eq!(w.model.current(&kept, Fact::Amount), Ok(Current::NoSource));
    assert_eq!(w.model.current(&kept, Fact::Filing), Ok(Current::NoSource));
    w.settle();
    w.undo(&out);
    assert_eq!(w.total(2025), (2, 3_300));
    assert!(matches!(w.model.current(&kept, Fact::Filing), Ok(Current::Filing(Some(_)))));
    w.settle();
}

fn added(before: &str, after: &str) -> usize {
    let had: std::collections::HashSet<&str> = before.lines().collect();
    after.lines().filter(|l| !had.contains(l)).count()
}

/// T12
#[test]
fn answers_survive_a_new_reading() {
    let mut w = World::new();
    let ten = on(1_000, (2025, 6, 2));
    let twenty = on(2_000, (2025, 6, 3));
    let thirty = on(3_000, (2025, 6, 4));
    let v1 = june(&[ten.clone(), twenty.clone(), thirty.clone()]);
    w.add(1, &v1);
    let id = w.id(2025, 2_000);
    w.answer(Decision::File(id.clone(), Filing::Whole(Use::Personal)));
    let corrected = w.answer(Decision::Amount(id.clone(), money(2_100)));

    w.model.pretend_reader_version(2);
    let before = w.export();
    w.add(1, &v1);
    assert!(added(&before, &w.export()) <= 3 + 15, "nothing changed: {}", added(&before, &w.export()));
    assert_eq!(w.total(2025), (3, 6_100));
    assert!(w.build(1, &v1, Account::ByRule, &[]).unwrap().is_none());
    w.settle();

    w.model.pretend_reader_version(3);
    let changed = june(&[ten.clone(), on(2_500, (2025, 6, 3)), thirty.clone()]);
    w.add(1, &changed);
    assert_eq!(w.id(2025, 2_100), id, "the same charge");
    assert_eq!(w.model.current(&id, Fact::Filing), Ok(Current::Filing(Some(Filing::Whole(Use::Personal)))));
    assert_eq!(w.model.lines(&id).unwrap()[0].2, "follows");
    w.undo(&corrected);
    assert_eq!(w.id(2025, 2_500), id, "the new reading's amount");
    w.settle();

    w.model.pretend_reader_version(4);
    w.add(1, &june(&[ten.clone().row(0), thirty.clone().row(2)]));
    assert_eq!(w.total(2025), (2, 4_000));
    assert_eq!(w.model.current(&id, Fact::Amount), Ok(Current::NoSource));
    w.settle();
    w.model.pretend_reader_version(5);
    w.add(1, &changed);
    assert_eq!(w.id(2025, 2_500), id, "back with its answers");
    assert_eq!(w.model.current(&id, Fact::Filing), Ok(Current::Filing(Some(Filing::Whole(Use::Personal)))));
    w.settle();

    w.model.pretend_reader_version(6);
    let mut mint = Counted(9_000);
    let refused = Refused::Reader(harvest_core::read::Refusal::Balance);
    let built = refused_change(&w.model, &file(1, "file-1.pdf"), refused, &mut Context { now: NOW, mint: &mut mint }).unwrap().unwrap();
    w.commit(built);
    assert_eq!(w.total(2025), (3, 6_500), "a refused reading changes no total");
    assert!(matches!(w.model.document(&doc(1)), Ok(State::In(_))));
    w.settle();

    // A corrected amount is never compared with a later paper's line.
    let ten_id = w.id(2025, 1_000);
    w.answer(Decision::Amount(ten_id.clone(), money(1_100)));
    let chosen = account(&w, 2025);
    let again = [ten.clone(), on(2_500, (2025, 6, 3)), thirty.clone()];
    w.add_as(2, &report("1111", 2025, &again), chosen, &[]);
    assert_eq!(w.total(2025), (3, 6_600));
    assert_eq!(w.model.lines(&ten_id).unwrap().len(), 2);
    w.settle();
}

/// T13
#[test]
fn account_choices() {
    let mut w = World::new();
    let may = card("1111", Some((2025, 4, 21)), (2025, 5, 20), &[on(100, (2025, 5, 2))]);
    let june_new = card("2222", Some(MAY), JUNE, &[on(200, (2025, 6, 2))]);
    let july = card("2222", Some((2025, 6, 21)), (2025, 7, 20), &[on(300, (2025, 7, 2))]);
    w.add(1, &may);
    let first = w.rows(2025)[0].account.clone();
    assert_eq!(w.refusal(2, &june_new, Account::ByRule, &[]), BuildError::WhichAccount(vec![first.clone()]));
    w.add_as(2, &june_new, Account::Existing(first.clone()), &[]);
    w.add(3, &july);
    assert!(w.rows(2025).iter().all(|r| r.account == first), "the next goes there by rule");
    w.settle();

    let august = card("3333", Some((2025, 7, 21)), (2025, 8, 20), &[on(400, (2025, 8, 2))]);
    w.add_as(4, &august, Account::New, &[]);
    let id = w.id(2025, 400);
    let second = w.rows(2025).into_iter().find(|r| r.id == id).unwrap().account;
    assert_ne!(second, first);
    w.answer(Decision::File(id.clone(), Filing::Whole(Use::Transfer)));
    assert!(w.build(4, &august, Account::Existing(second.clone()), &[]).unwrap().is_none(), "the same account");
    let chosen = w.add_as(4, &august, Account::Existing(first.clone()), &[]);
    let row = w.rows(2025).into_iter().find(|r| r.id == id).expect("the same charge");
    assert_eq!((row.account, row.filing), (first.clone(), Some(Filing::Whole(Use::Transfer))));
    w.settle();
    w.undo(&chosen);
    let row = w.rows(2025).into_iter().find(|r| r.id == id).expect("back");
    assert_eq!((row.account, row.filing), (second, Some(Filing::Whole(Use::Transfer))));
    assert_eq!(w.total(2025), (4, 1_000));
    w.settle();

    // No printed ending: he is always asked.
    let bare = card_as(CARD, None, Some((2025, 8, 21)), (2025, 9, 20), &[on(500, (2025, 9, 2))]);
    assert!(matches!(w.refusal(5, &bare, Account::ByRule, &[]), BuildError::WhichAccount(_)));
}

// ---- answers, undo and state ----

/// The invented account the random chains work on: May, June, and June corrected.
const MAY_LINES: [(i64, u8); 3] = [(1_100, 2), (1_200, 3), (1_300, 4)];
const JUNE_LINES: [(i64, u8); 3] = [(2_100, 2), (2_200, 3), (2_300, 4)];
const CORRECTED: i64 = 2_350;

fn may_statement() -> Reading {
    let lines: Vec<Ln> = MAY_LINES.iter().map(|l| on(l.0, (2025, 5, l.1))).collect();
    card("1111", Some((2025, 4, 21)), (2025, 5, 20), &lines)
}
fn june_statement(third: i64) -> Reading {
    june(&[on(2_100, (2025, 6, 2)), on(2_200, (2025, 6, 3)), on(third, (2025, 6, 4))])
}

/// The simple list model: every answer in order, and which of them an undo points to.
#[derive(Clone)]
enum What {
    Filing(usize, Filing),
    Amount(usize, i64),
    Date(usize, Day),
    /// The document and the account chosen.
    Choice(u8, AccountId),
    Remove(u8),
    Replace,
    Pairing,
    Undo(usize),
}

struct Simple {
    answers: Vec<(AnswerId, Option<ClickId>, What)>,
    /// printed cents, printed day, document
    charges: Vec<(i64, Day, u8)>,
    ids: Vec<TransactionId>,
    account: AccountId,
}

#[derive(Debug, PartialEq)]
struct Told {
    day: Day,
    cents: i64,
    filing: Option<Filing>,
    held: Option<Held>,
    account: AccountId,
}

impl Simple {
    fn live(&self, i: usize) -> bool {
        !(0..self.answers.len()).any(|u| matches!(self.answers[u].2, What::Undo(of) if of == i) && self.live(u))
    }
    fn latest<T>(&self, pick: impl Fn(&What) -> Option<T>) -> Option<T> {
        (0..self.answers.len()).rev().filter(|i| self.live(*i)).find_map(|i| pick(&self.answers[i].2))
    }
    fn any(&self, is: impl Fn(&What) -> bool) -> bool {
        self.latest(|w| is(w).then_some(())).is_some()
    }
    /// 1 May, 2 June, 3 June corrected.
    fn in_force(&self, document: u8) -> bool {
        match document {
            1 => !self.any(|w| matches!(w, What::Remove(1))),
            2 => !self.any(|w| matches!(w, What::Remove(2) | What::Replace)),
            _ => {
                self.any(|w| matches!(w, What::Replace)) && !self.any(|w| matches!(w, What::Remove(3))) && self.any(|w| matches!(w, What::Choice(3, _)))
            }
        }
    }
    /// The documents that show a charge. The unchanged June lines are on both June files.
    fn documents(&self, i: usize) -> Vec<u8> {
        match self.charges[i] {
            (CORRECTED, ..) => vec![3],
            (2_100 | 2_200, ..) => vec![2, 3],
            (_, _, document) => vec![document],
        }
    }
    fn told(&self, i: usize) -> Option<Told> {
        let shown: Vec<u8> = self.documents(i).into_iter().filter(|d| self.in_force(*d)).collect();
        let document = *shown.first()?;
        let (printed, day, _) = self.charges[i];
        let cents = self.latest(|w| match w { What::Amount(t, c) if *t == i => Some(*c), _ => None }).unwrap_or(printed);
        let day = self.latest(|w| match w { What::Date(t, d) if *t == i => Some(*d), _ => None }).unwrap_or(day);
        let mut filing = self.latest(|w| match w { What::Filing(t, f) if *t == i => Some(f.clone()), _ => None });
        let mut held = None;
        if let Some(Filing::Split(parts)) = &mut filing {
            parts.sort();
            if parts.iter().map(|p| p.1.cents()).sum::<i64>() != cents {
                held = Some(Held::SplitDiffers);
                filing = None;
            }
        }
        if filing == Some(Filing::Review) {
            filing = None;
        }
        let account = self.latest(|w| match w { What::Choice(d, a) if *d == document => Some(a.clone()), _ => None }).unwrap_or_else(|| self.account.clone());
        Some(Told { day, cents, filing, held, account })
    }
    fn push(&mut self, built: &Built0, what: What) {
        for id in &built.answers {
            self.answers.push((id.clone(), built.click.clone(), what.clone()));
        }
    }
    fn index(&self, id: &AnswerId) -> usize {
        self.answers.iter().position(|a| a.0 == *id).expect("an answer the list knows")
    }
}

struct Chain {
    w: World,
    s: Simple,
    state: u64,
    categories: [CategoryId; 2],
}

impl Chain {
    fn new(seed: u64) -> Chain {
        let mut w = World::new();
        let categories = [w.category("Fuel", CategoryKind::Expense), w.category("Meals", CategoryKind::Expense)];
        w.add(1, &may_statement());
        w.add(2, &june_statement(2_300));
        let account = w.rows(2025)[0].account.clone();
        let mut charges: Vec<(i64, Day, u8)> = MAY_LINES.iter().map(|l| (l.0, (2025, 5, l.1), 1)).collect();
        charges.extend(JUNE_LINES.iter().map(|l| (l.0, (2025, 6, l.1), 2)));
        let ids = charges.iter().map(|c| w.id(2025, c.0)).collect();
        let s = Simple { answers: vec![], charges, ids, account };
        Chain { w, s, state: seed, categories }
    }
    fn next(&mut self, below: usize) -> usize {
        self.state = scrambled(self.state);
        (self.state % below as u64) as usize
    }
    fn use_of(&mut self) -> Use {
        match self.next(5) {
            0 => Use::Business(self.categories[0].clone()),
            1 => Use::Business(self.categories[1].clone()),
            2 => Use::Personal,
            3 => Use::Transfer,
            _ => Use::SetAside,
        }
    }
    fn filing(&mut self, cents: i64) -> Filing {
        match self.next(4) {
            0 => Filing::Review,
            1 => {
                let first = 1 + self.next(cents as usize - 1) as i64;
                Filing::Split(vec![(self.use_of(), money(first)), (self.use_of(), money(cents - first))])
            }
            _ => Filing::Whole(self.use_of()),
        }
    }
    fn in_force(&mut self) -> Option<usize> {
        let found: Vec<usize> = (0..self.s.charges.len()).filter(|i| self.s.told(*i).is_some()).collect();
        (!found.is_empty()).then(|| found[self.next(found.len())])
    }
    /// One random click, on the records and on the list model alike.
    fn step(&mut self) {
        match self.next(12) {
            0..=2 => {
                let Some(i) = self.in_force() else { return self.undo_one() };
                let filing = self.filing(self.s.told(i).unwrap().cents);
                let built = self.w.answer(Decision::File(self.s.ids[i].clone(), filing.clone()));
                self.s.push(&built, What::Filing(i, filing));
            }
            3 => {
                let Some(i) = self.in_force() else { return self.undo_one() };
                let cents = 500 + self.next(3_000) as i64;
                let built = self.w.answer(Decision::Amount(self.s.ids[i].clone(), money(cents)));
                self.s.push(&built, What::Amount(i, cents));
            }
            4 => {
                let Some(i) = self.in_force() else { return self.undo_one() };
                let day = [(2024, 12, 30), (2025, 1, 2), (2025, 5, 9), (2025, 12, 31)][self.next(4)];
                let built = self.w.answer(Decision::Date(self.s.ids[i].clone(), date(day)));
                self.s.push(&built, What::Date(i, day));
            }
            5 => {
                let document = 1 + self.next(3) as u8;
                if self.s.in_force(document) {
                    let built = self.w.remove(document);
                    self.s.push(&built, What::Remove(document));
                }
            }
            6 => {
                if self.s.charges.len() == 6 && self.s.in_force(2) {
                    self.replace();
                }
            }
            7 => self.choose_account(),
            8 => {
                let Some(i) = self.in_force() else { return self.undo_one() };
                let line = self.w.model.lines(&self.s.ids[i]).unwrap()[0].0.clone();
                let built = self.w.answer(Decision::Pair(line, Pair::Own));
                self.s.push(&built, What::Pairing);
            }
            _ => self.undo_one(),
        }
    }
    fn replace(&mut self) {
        // The account June has now, said again for the corrected file.
        let account = self.s.latest(|w| match w { What::Choice(2, a) => Some(a.clone()), _ => None }).unwrap_or_else(|| self.s.account.clone());
        let reading = june_statement(CORRECTED);
        let intake = Intake { file: file(3, "file-3.pdf"), reading: &reading, account: Account::Existing(account.clone()), pairs: &[] };
        let built = replace_change(&self.w.model, &doc(2), &intake, None, &mut Context { now: NOW, mint: &mut self.w.mint }).expect("replaces");
        let (click, answers) = (built.click().cloned(), built.answers().to_vec());
        self.w.commit(built);
        for id in answers {
            let kind = objects(self.w.model.records().store(), id.as_str(), "http://www.w3.org/1999/02/22-rdf-syntax-ns#type");
            let what = if kind.contains(&h("Replacement")) { What::Replace } else { What::Choice(3, account.clone()) };
            self.s.answers.push((id, click.clone(), what));
        }
        self.s.charges.push((CORRECTED, (2025, 6, 4), 3));
        let id = self.w.model.transactions(2025).unwrap().into_iter().find(|r| !self.s.ids.contains(&r.id)).expect("the corrected charge").id;
        self.s.ids.push(id);
    }
    fn choose_account(&mut self) {
        if !self.s.in_force(1) {
            return;
        }
        let now = self.s.told(0).expect("May is in").account;
        let choice = if now == self.s.account { Account::New } else { Account::Existing(self.s.account.clone()) };
        let built = self.w.add_as(1, &may_statement(), choice, &[]);
        let chosen = self.w.rows(2025).into_iter().chain(self.w.rows(2024)).find(|r| r.id == self.s.ids[0]).map(|r| r.account);
        let chosen = chosen.expect("May's first charge is listed");
        self.s.push(&built, What::Choice(1, chosen));
    }
    fn live_answers(&self) -> Vec<usize> {
        (0..self.s.answers.len()).filter(|i| self.s.live(*i)).collect()
    }
    fn undo_one(&mut self) {
        let live = self.live_answers();
        if live.is_empty() {
            return;
        }
        let picked = live[self.next(live.len())];
        let (id, click) = (self.s.answers[picked].0.clone(), self.s.answers[picked].1.clone().expect("a click"));
        let whole = self.next(2) == 0;
        let built = if whole { self.w.try_undo(Undo::Click(&click)) } else { self.w.try_undo(Undo::Answers(std::slice::from_ref(&id))) };
        let built = built.expect("nothing here can conflict");
        let done = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
        let targets: Vec<usize> = if whole {
            live.into_iter().filter(|i| self.s.answers[*i].1.as_ref() == Some(&click)).collect()
        } else {
            vec![picked]
        };
        assert_eq!(done.answers.len(), targets.len(), "one undo for each live answer");
        let before = self.snapshot();
        self.w.commit(built);
        self.record_undo(&done, &targets);
        // Undone and redone again: nothing has changed.
        let redo = self.w.undo(&done);
        let undos: Vec<usize> = done.answers.iter().map(|a| self.s.index(a)).collect();
        self.record_undo(&redo, &undos);
        assert_eq!(self.snapshot(), before, "undo then redo");
        if self.next(3) > 0 {
            let again = self.w.undo(&redo);
            let redos: Vec<usize> = redo.answers.iter().map(|a| self.s.index(a)).collect();
            self.record_undo(&again, &redos);
        }
    }
    /// The undos come back in the order of their targets.
    fn record_undo(&mut self, undo: &Built0, targets: &[usize]) {
        let store = self.w.model.records().store();
        let found: Vec<(AnswerId, usize)> = undo
            .answers
            .iter()
            .map(|a| {
                let of = objects(store, a.as_str(), &h("undoes")).remove(0);
                (a.clone(), self.s.index(&AnswerId::parse(&of).expect("an answer")))
            })
            .collect();
        let mut undone: Vec<usize> = found.iter().map(|f| f.1).collect();
        undone.sort_unstable();
        let mut targets = targets.to_vec();
        targets.sort_unstable();
        assert_eq!(undone, targets);
        for (id, of) in found {
            self.s.answers.push((id, undo.click.clone(), What::Undo(of)));
        }
    }
    fn snapshot(&self) -> Vec<(i32, Vec<Row>)> {
        [2024, 2025].map(|y| (y, self.w.rows(y))).to_vec()
    }
    /// Facts, graphs and totals against the list model.
    fn compare(&self, step: usize) {
        let store = self.w.model.records().store();
        let mut totals: std::collections::BTreeMap<(i32, Slot), (u32, i64)> = Default::default();
        let listed = self.snapshot();
        for i in 0..self.s.charges.len() {
            let id = &self.s.ids[i];
            let Some(told) = self.s.told(i) else {
                assert_eq!(self.w.model.current(id, Fact::Amount), Ok(Current::NoSource), "step {step}, charge {i}");
                continue;
            };
            let year = told.day.0;
            let in_year = listed.iter().find(|l| l.0 == year).and_then(|l| l.1.iter().find(|r| r.id == *id));
            let row = in_year.unwrap_or_else(|| panic!("step {step}: charge {i} is not in {year}"));
            let got = Told {
                day: (row.date.year, row.date.month, row.date.day),
                cents: row.amount.cents(),
                filing: row.filing.clone(),
                held: row.held,
                account: row.account.clone(),
            };
            assert_eq!(got, told, "step {step}, charge {i}");
            assert_eq!(graphs(store, id.as_str()), [format!("{ID}g/{year}")], "step {step}, charge {i}");
            let slots: Vec<(Slot, i64)> = match (&told.held, &told.filing) {
                (Some(_), _) => vec![(Slot::Held, told.cents)],
                (None, Some(Filing::Whole(u))) => vec![(Slot::Filed(u.clone()), told.cents)],
                (None, Some(Filing::Split(parts))) => {
                    let mut by: std::collections::BTreeMap<Use, i64> = Default::default();
                    for (u, m) in parts {
                        *by.entry(u.clone()).or_default() += m.cents();
                    }
                    by.into_iter().map(|(u, c)| (Slot::Filed(u), c)).collect()
                }
                _ => vec![(Slot::NotFiled(Kind::Purchase), told.cents)],
            };
            for (slot, cents) in slots {
                let entry = totals.entry((year, slot)).or_default();
                *entry = (entry.0 + 1, entry.1 + cents);
            }
        }
        for year in [2024, 2025] {
            let got: std::collections::BTreeMap<(i32, Slot), (u32, i64)> =
                self.w.model.year_totals(year).unwrap().into_iter().map(|(s, (n, m))| ((year, s), (n, m.cents()))).collect();
            let want: std::collections::BTreeMap<_, _> = totals.iter().filter(|t| t.0 .0 == year).map(|t| (t.0.clone(), *t.1)).collect();
            assert_eq!(got, want, "step {step}: the totals of {year}");
        }
    }
}

fn graphs(store: &Store, subject: &str) -> Vec<String> {
    let s = NamedNode::new(subject).unwrap();
    let mut out: Vec<String> = store
        .quads_for_pattern(Some(s.as_ref().into()), None, None, None)
        .map(|q| q.unwrap().graph_name.to_string().trim_matches(['<', '>']).to_owned())
        .collect();
    out.sort();
    out.dedup();
    out
}

fn chains(seeds: std::ops::Range<u64>) {
    for seed in seeds {
        let mut chain = Chain::new(seed);
        for step in 0..14 {
            chain.step();
            chain.compare(step);
        }
        chain.w.settle();
    }
}

/// T14: 300 chains in all, in ten parts that run side by side.
#[test]
fn undo_restores_exactly_1() {
    chains(0..30);
}
#[test]
fn undo_restores_exactly_2() {
    chains(30..60);
}
#[test]
fn undo_restores_exactly_3() {
    chains(60..90);
}
#[test]
fn undo_restores_exactly_4() {
    chains(90..120);
}
#[test]
fn undo_restores_exactly_5() {
    chains(120..150);
}
#[test]
fn undo_restores_exactly_6() {
    chains(150..180);
}
#[test]
fn undo_restores_exactly_7() {
    chains(180..210);
}
#[test]
fn undo_restores_exactly_8() {
    chains(210..240);
}
#[test]
fn undo_restores_exactly_9() {
    chains(240..270);
}
#[test]
fn undo_restores_exactly_10() {
    chains(270..300);
}

// ---- T14: pairings given while the paper is filed ----

#[derive(Clone, Copy, PartialEq)]
enum Said {
    One,
    Two,
}

/// What the list knows of one statement line and the report line of the same day.
struct Twin {
    cents: i64,
    /// The report prints this much more.
    more: i64,
    corrected: Option<i64>,
    /// What he said of the report's line, the filing answer first; each with the undo that
    /// takes it back.
    said: Vec<(AnswerId, Said, Option<AnswerId>)>,
    /// The answers in `said` that were given about the statement's line.
    from_statement: Vec<AnswerId>,
    /// "Two" about the statement's line too, given while filing and never taken back here.
    both_two: bool,
}

impl Twin {
    /// A paper is put back only when nothing in the pair would be left unsaid: one charge, or
    /// each of its two lines answered.
    fn restorable(&self) -> bool {
        let live = |statement: bool| self.said.iter().any(|s| s.2.is_none() && self.from_statement.contains(&s.0) == statement);
        self.now() == Some(Said::One) || (live(false) && (self.both_two || live(true)))
    }
    /// `None`: not answered.
    fn now(&self) -> Option<Said> {
        match self.said.iter().rev().find(|s| s.2.is_none()) {
            Some(s) => Some(s.1),
            // A "two" taken back changes nothing; a "one" leaves the question open.
            None => (self.said[0].1 == Said::Two).then_some(Said::Two),
        }
    }
    /// The charges this pair shows, as (amount, held).
    fn rows(&self, statement: bool, report: bool) -> Vec<(i64, Option<Held>)> {
        let mine = self.corrected.unwrap_or(self.cents);
        let theirs = self.cents + self.more;
        match (statement, report, self.now()) {
            (true, true, Some(Said::One)) => vec![(mine, (self.corrected.is_none()).then_some(Held::SourcesDisagree))],
            (true, true, Some(Said::Two)) => vec![(mine, None), (theirs, None)],
            (true, true, None) => vec![(mine, None), (theirs, Some(Held::NotAnswered))],
            (true, false, _) => vec![(mine, None)],
            (false, true, Some(Said::One)) => vec![(self.corrected.unwrap_or(theirs), None)],
            (false, true, _) => vec![(theirs, None)],
            (false, false, _) => vec![],
        }
    }
}

fn twins(seeds: std::ops::Range<u64>) {
    let (mut seen, mut refused) = ([0; 3], 0);
    for seed in seeds {
        let mut state = seed + 77;
        let mut below = |n: u64| {
            state = scrambled(state);
            state % n
        };
        let mut w = World::new();
        let cents = [1_000, 2_000, 3_000];
        let lines = |more: i64| -> Vec<Ln> { (0..3).map(|i| on(cents[i] + more, (2025, 6, 2 + i as u8))).collect() };
        w.add(1, &june(&lines(0)));
        let account = Account::Existing(w.rows(2025)[0].account.clone());
        let there: Vec<TransactionId> = cents.iter().map(|c| w.id(2025, *c)).collect();
        let first: Vec<Said> = (0..3).map(|_| if below(2) == 0 { Said::One } else { Said::Two }).collect();
        let mut pairs: Vec<(Which, Pair)> = (0..3)
            .map(|i| (Which::Line(i as u32 + 1), if first[i] == Said::One { Pair::With(there[i].clone()) } else { Pair::Own }))
            .collect();
        // "Two" is asked about both lines, the statement's by its charge.
        pairs.extend((0..3).filter(|i| first[*i] == Said::Two).map(|i| (Which::Held(there[i].clone()), Pair::Own)));
        let filed = w.add_as(2, &report("1111", 2025, &lines(50)), account, &pairs);
        // The report's line of each pair, and what he said of it while filing.
        let report_lines: Vec<LineId> = (0..3)
            .map(|i| {
                let all = w.rows(2025);
                let lines = all.iter().flat_map(|r| w.model.lines(&r.id).unwrap());
                let mine: Vec<LineId> = lines.filter(|l| l.1 == doc(2)).map(|l| l.0).collect();
                mine.into_iter().find(|l| l.as_str().ends_with(&format!("/l/{}", i + 1))).expect("the report's line")
            })
            .collect();
        let mut twins: Vec<Twin> = (0..3)
            .map(|i| {
                let about = report_lines[i].as_str();
                let answer = filed.answers.iter().find(|a| objects(w.model.records().store(), a.as_str(), &h("about")) == [about]).expect("his answer");
                Twin { cents: cents[i], more: 50, corrected: None, said: vec![(answer.clone(), first[i], None)], from_statement: vec![], both_two: first[i] == Said::Two }
            })
            .collect();
        for (i, twin) in twins.iter_mut().enumerate() {
            if below(2) == 0 {
                w.answer(Decision::Amount(there[i].clone(), money(twin.cents + 7)));
                twin.corrected = Some(twin.cents + 7);
            }
        }
        let mut out: [Option<Built0>; 2] = [None, None];
        for step in 0..16 {
            let i = below(3) as usize;
            match below(6) {
                // A paper out, or back.
                0 => {
                    let n = below(2) as usize;
                    match out[n].take() {
                        Some(removal) => {
                            let may = out[1 - n].is_some() || twins.iter().all(Twin::restorable);
                            let click = removal.click.clone().expect("a click");
                            match w.try_undo(Undo::Click(&click)) {
                                Ok(built) => {
                                    assert!(may, "seed {seed}, step {step}: put back with something unsaid");
                                    w.commit(built);
                                }
                                Err(e) => {
                                    assert!(!may && matches!(e, BuildError::WouldConflict(_)), "seed {seed}, step {step}: {e:?}");
                                    refused += 1;
                                    out[n] = Some(removal);
                                }
                            }
                        }
                        None => out[n] = Some(w.remove(n as u8 + 1)),
                    }
                }
                // Said of the report's line.
                1 | 2 if out[1].is_none() => {
                    let one = below(2) == 0;
                    let pair = if one { Pair::With(there[i].clone()) } else { Pair::Own };
                    if one && out[0].is_some() && twins[i].now() != Some(Said::One) {
                        continue;
                    }
                    let done = w.answer(Decision::Pair(report_lines[i].clone(), pair));
                    twins[i].said.push((done.answers[0].clone(), if one { Said::One } else { Said::Two }, None));
                }
                // "One charge" said from the statement's side, when the report's line waits.
                3 if out[0].is_none() && out[1].is_none() && twins[i].now().is_none() => {
                    let held = w.rows(2025).into_iter().find(|r| r.amount.cents() == twins[i].cents + 50).expect("the held one");
                    let line = w.model.lines(&there[i]).unwrap()[0].0.clone();
                    let done = w.answer(Decision::Pair(line, Pair::With(held.id)));
                    twins[i].from_statement.push(done.answers[0].clone());
                    twins[i].said.push((done.answers[0].clone(), Said::One, None));
                }
                // One of his answers taken back, or redone.
                _ => {
                    let at = below(twins[i].said.len() as u64) as usize;
                    let (answer, _, undone) = twins[i].said[at].clone();
                    let target = undone.clone().unwrap_or(answer);
                    let built = w.try_undo(Undo::Answers(std::slice::from_ref(&target))).unwrap_or_else(|e| panic!("seed {seed}, step {step}: {e:?}, {} {}", twins[i].said.len(), undone.is_some()));
                    let id = built.answers()[0].clone();
                    w.commit(built);
                    twins[i].said[at].2 = undone.is_none().then_some(id);
                }
            }
            let mut expected: Vec<(i64, Option<Held>)> = twins.iter().flat_map(|t| t.rows(out[0].is_none(), out[1].is_none())).collect();
            let mut got: Vec<(i64, Option<Held>)> = w.rows(2025).iter().map(|r| (r.amount.cents(), r.held)).collect();
            let key = |r: &(i64, Option<Held>)| (r.0, r.1.map(|h| h as u8));
            expected.sort_by_key(key);
            got.sort_by_key(key);
            let told: Vec<(u8, bool)> = twins[i].said.iter().map(|s| (s.1 as u8, s.2.is_some())).collect();
            assert_eq!(got, expected, "seed {seed}, step {step}, pair {i}: {told:?}, out {:?}", [out[0].is_some(), out[1].is_some()]);
            let counted: i64 = expected.iter().filter(|r| r.1.is_none()).map(|r| r.0).sum();
            assert_eq!(w.total(2025).1, counted, "seed {seed}, step {step}");
            for t in &twins {
                seen[t.now().map_or(0, |s| s as usize + 1)] += 1;
            }
        }
        w.settle();
    }
    assert!(seen.iter().all(|s| *s > 0) && refused > 0, "each answer and a refusal were seen: {seen:?} {refused}");
}

#[test]
fn pairings_undo_restores_exactly_1() {
    twins(0..15);
}
#[test]
fn pairings_undo_restores_exactly_2() {
    twins(15..30);
}
#[test]
fn pairings_undo_restores_exactly_3() {
    twins(30..45);
}

/// T14: the one undo that is refused.
#[test]
fn undo_that_would_put_contradicting_files_in_force_is_refused() {
    // The same month again with another amount, filed while the first file was out.
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let out = w.remove(1);
    w.add(2, &june(&[on(1_300, (2025, 6, 2))]));
    let click = out.click.clone().unwrap();
    assert_eq!(w.try_undo(Undo::Click(&click)).err(), Some(BuildError::WouldConflict(doc(2))));
    assert_eq!(w.total(2025), (1, 1_300));
    let second = w.remove(2);
    w.undo(&out);
    assert_eq!(w.total(2025), (1, 1_250));
    assert_eq!(w.try_undo(Undo::Click(&second.click.clone().unwrap())).err(), Some(BuildError::WouldConflict(doc(1))));
    w.settle();
    // A report that disagrees, filed while the statement was out.
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let chosen = account(&w, 2025);
    let out = w.remove(1);
    w.add_as(2, &report("1111", 2025, &[on(1_300, (2025, 6, 2))]), chosen, &[]);
    assert_eq!(w.try_undo(Undo::Click(&out.click.clone().unwrap())).err(), Some(BuildError::WouldConflict(doc(2))));
    assert_eq!(w.total(2025), (1, 1_300));
    w.settle();
}

/// Undoing an account choice moves a paper back beside a report filed meanwhile.
#[test]
fn undo_that_moves_a_paper_beside_a_disagreeing_report_is_refused() {
    let mut w = World::new();
    w.add(1, &card("1111", Some((2025, 4, 21)), (2025, 5, 20), &[on(100, (2025, 5, 2))]));
    let first = account(&w, 2025);
    let reading = june(&[on(1_250, (2025, 6, 2))]);
    w.add(2, &reading);
    let moved = w.add_as(2, &reading, Account::New, &[]);
    let year = report("1111", 2025, &[on(100, (2025, 5, 2)), on(1_300, (2025, 6, 2))]);
    w.add_as(3, &year, first, &[]);
    let before = (w.export(), w.total(2025));
    assert_eq!(w.try_undo(Undo::Click(&moved.click.clone().unwrap())).err(), Some(BuildError::WouldConflict(doc(3))));
    assert_eq!((w.export(), w.total(2025)), before);
    w.settle();
}

/// T15
#[test]
fn held_split_comes_back() {
    let mut w = World::new();
    let fuel = w.category("Fuel", CategoryKind::Expense);
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let id = w.id(2025, 1_250);
    let split = Filing::Split(vec![(Use::Personal, money(750)), (Use::Business(fuel.clone()), money(500))]);
    w.answer(Decision::File(id.clone(), split.clone()));
    let after_split = w.rows(2025);
    let corrected = w.answer(Decision::Amount(id.clone(), money(1_300)));
    assert_eq!((w.rows(2025)[0].held, w.rows(2025)[0].filing.clone()), (Some(Held::SplitDiffers), None));
    assert_eq!(w.total(2025), (0, 0));
    assert_eq!(w.model.behind(2025, &Slot::Held).unwrap(), [(id.clone(), money(1_300))]);
    w.undo(&corrected);
    assert_eq!(w.rows(2025), after_split);
    let totals = w.model.year_totals(2025).unwrap();
    assert_eq!(totals.get(&Slot::Filed(Use::Personal)), Some(&(1, money(750))));
    assert_eq!(totals.get(&Slot::Filed(Use::Business(fuel))), Some(&(1, money(500))));
    w.settle();
}

#[test]
fn rule_never_outranks_owner() {
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let id = w.id(2025, 1_250);
    w.answer(Decision::File(id.clone(), Filing::Whole(Use::Personal)));
    // A later answer that is not the owner's, as a filing rule will one day write it.
    let (answer, g) = (format!("{ID}x/{}", "f".repeat(32)), format!("{ID}g/2025"));
    let quad = |p: &str, o: Term| Quad::new(NamedNode::new(&answer).unwrap(), NamedNode::new(p).unwrap(), o, NamedNode::new(&g).unwrap());
    let kind = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
    let named = |iri: String| Term::from(NamedNode::new(iri).unwrap());
    let add = vec![
        quad(kind, named(h("Answer"))),
        quad(kind, named(h("Filing"))),
        quad(&h("about"), named(id.as_str().to_owned())),
        quad(&h("use"), Literal::new_simple_literal("transfer").into()),
        quad(&h("by"), Literal::new_simple_literal("rule").into()),
        quad(&h("number"), lit::int(99).into()),
        quad(&h("click"), named(format!("{ID}k/{}", "f".repeat(32)))),
        quad("http://www.w3.org/ns/prov#endedAtTime", lit::time(NOW).into()),
    ];
    let mut raw = records(w.path());
    raw.commit(&Change { remove: vec![], add }).unwrap();
    drop(raw);
    w.model = Model::open(records(w.path())).unwrap();
    // Anything that works the facts out again keeps his filing.
    w.answer(Decision::Amount(id.clone(), money(1_250)));
    assert_eq!(w.model.current(&id, Fact::Filing), Ok(Current::Filing(Some(Filing::Whole(Use::Personal)))));
    w.settle();
}

/// T16
#[test]
fn year_change_moves_the_group() {
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 3))]));
    let id = w.id(2025, 1_250);
    w.answer(Decision::File(id.clone(), Filing::Split(vec![(Use::Personal, money(750)), (Use::Transfer, money(500))])));
    let group = |w: &World, year: &str| -> Vec<String> {
        let g = NamedNode::new(format!("{ID}g/{year}")).unwrap();
        let mut out: Vec<String> = w
            .model
            .records()
            .store()
            .quads_for_pattern(None, None, None, Some(g.as_ref().into()))
            .map(|q| q.unwrap().subject.to_string())
            .collect();
        out.sort();
        out.dedup();
        out
    };
    let before = group(&w, "2025");
    // The charge, its line and its three values, the filing and its two parts.
    assert_eq!(before.len(), 9);
    let moved = w.answer(Decision::Date(id.clone(), date((2024, 12, 30))));
    assert_eq!(group(&w, "2025"), Vec::<String>::new());
    assert_eq!(group(&w, "2024").len(), 10, "with the correction");
    w.settle();
    w.undo(&moved);
    assert_eq!(group(&w, "2024"), Vec::<String>::new());
    assert_eq!(group(&w, "2025").len(), 11, "with the correction and its undo");
    w.settle();

    let january = card("1111", Some((2025, 12, 21)), (2026, 1, 20), &[on(900, (2025, 12, 28))]);
    w.add(2, &january);
    let december = w.id(2025, 900);
    assert_eq!(graphs(w.model.records().store(), december.as_str()), [format!("{ID}g/2025")]);
    w.settle();
}

struct NoNumbers;
impl Mint for NoNumbers {
    fn id(&mut self) -> Result<[u8; 16], journal::Error> {
        Err(journal::Error::Random)
    }
}

/// T17
#[test]
fn bad_answers_are_refused_by_name() {
    use BuildError as E;
    let mut w = World::new();
    w.category("Fuel", CategoryKind::Expense);
    w.add(1, &june(&[on(1_250, (2025, 6, 2)), on(2_000, (2025, 6, 3))]));
    let (a, b) = (w.id(2025, 1_250), w.id(2025, 2_000));
    let line = w.model.lines(&a).unwrap()[0].0.clone();
    let other = card("2222", Some((2025, 4, 21)), (2025, 5, 20), &[on(700, (2025, 5, 2))]);
    w.add_as(2, &other, Account::New, &[]);
    let c = w.id(2025, 700);
    let nobody = TransactionId::parse(&format!("{ID}t/{}", "e".repeat(32))).unwrap();
    let export = w.export();

    let mut refused = |decision: Decision, reason: Option<&str>| {
        w.try_answers(&[Answer { decision, reason: reason.map(Into::into) }]).err().expect("refused")
    };
    let split = |a: i64, b: i64| Filing::Split(vec![(Use::Personal, money(a)), (Use::Transfer, money(b))]);
    assert_eq!(refused(Decision::File(nobody.clone(), Filing::Review), None), E::Unknown);
    let unknown = CategoryId::parse(&format!("{ID}c/{}", "e".repeat(32))).unwrap();
    assert_eq!(refused(Decision::File(a.clone(), Filing::Whole(Use::Business(unknown))), None), E::Unknown);
    assert_eq!(refused(Decision::File(a.clone(), split(700, 550)), None), E::ReasonNeeded);
    assert_eq!(refused(Decision::File(a.clone(), split(700, 550)), Some("  ")), E::ReasonNeeded);
    assert_eq!(refused(Decision::File(a.clone(), Filing::Split(vec![(Use::Personal, money(1_250))])), Some("x")), E::SplitTooFew);
    assert_eq!(refused(Decision::File(a.clone(), split(1_250, 0)), Some("x")), E::SplitZero);
    assert_eq!(refused(Decision::File(a.clone(), split(1_300, -50)), Some("x")), E::SplitSign);
    assert_eq!(refused(Decision::File(a.clone(), split(750, 501)), Some("x")), E::SplitSum { whole: money(1_250), parts: money(1_251) });
    assert_eq!(refused(Decision::File(a.clone(), split(i64::MAX, 1)), Some("x")), E::TooLarge);
    assert_eq!(refused(Decision::Amount(a.clone(), money(1)), None), E::ReasonNeeded);
    assert_eq!(refused(Decision::Amount(a.clone(), money(1_000_000_000_000)), Some("x")), E::TooLarge);
    assert_eq!(refused(Decision::Date(a.clone(), date((2025, 2, 30))), Some("x")), E::TooLarge);
    assert_eq!(refused(Decision::Pair(line.clone(), Pair::With(c.clone())), None), E::OtherAccount);
    assert_eq!(refused(Decision::Pair(line.clone(), Pair::With(b.clone())), None), E::SameDocument);

    assert_eq!(w.try_answers(&[]).err(), Some(E::Empty));
    let twice = Answer { decision: Decision::File(a.clone(), Filing::Review), reason: None };
    assert_eq!(w.try_answers(&[twice.clone(), twice.clone()]).err(), Some(E::SameFactTwice));
    assert_eq!(w.try_undo(Undo::Answers(&[])).err(), Some(E::Empty));
    let no_click = ClickId::parse(&format!("{ID}k/{}", "e".repeat(32))).unwrap();
    assert_eq!(w.try_undo(Undo::Click(&no_click)).err(), Some(E::Unknown));
    assert_eq!(category_change(&w.model, " fuel ", CategoryKind::Income, &mut Context { now: NOW, mint: &mut w.mint }).err(), Some(E::LabelTaken));
    assert_eq!(category_change(&w.model, "  ", CategoryKind::Income, &mut Context { now: NOW, mint: &mut w.mint }).err(), Some(E::Empty));
    assert_eq!(category_change(&w.model, "New", CategoryKind::Income, &mut Context { now: NOW, mint: &mut NoNumbers }).err(), Some(E::Random));
    assert_eq!(remove_change(&w.model, &doc(9), None, &mut Context { now: NOW, mint: &mut w.mint }).err(), Some(E::Unknown));
    let reading = june(&[on(1_250, (2025, 6, 2))]);
    let replace = |w: &mut World, old: u8, n: u8| {
        let intake = Intake { file: file(n, "x.pdf"), reading: &reading, account: Account::ByRule, pairs: &[] };
        replace_change(&w.model, &doc(old), &intake, None, &mut Context { now: NOW, mint: &mut w.mint }).err()
    };
    assert_eq!(replace(&mut w, 1, 2), Some(E::AlreadyIn));
    assert_eq!(replace(&mut w, 1, 1), Some(E::AlreadyIn));
    assert_eq!(replace(&mut w, 9, 8), Some(E::NotIn));
    assert_eq!(w.export(), export, "nothing was written");

    // What needs a question first.
    assert!(matches!(w.refusal(3, &card("3333", Some(MAY), JUNE, &[]), Account::ByRule, &[]), E::WhichAccount(_)));
    assert_eq!(w.refusal(3, &june(&[on(1, (2025, 6, 2))]), Account::ByRule, &[]), E::Replaces(doc(1)));
    assert_eq!(w.refusal(3, &card("1111", Some((2025, 6, 1)), (2025, 6, 30), &[]), Account::ByRule, &[]), E::Overlaps(doc(1)));
    let mine = w.rows(2025).into_iter().find(|r| r.id == a).unwrap().account;
    let may_repeat = report("1111", 2025, &[posted(1_250, (2025, 6, 9))]);
    assert!(matches!(w.refusal(3, &may_repeat, Account::Existing(mine.clone()), &[]), E::MayRepeat(_) | E::ReportDisagrees(_)));
    let disagreeing = report("1111", 2025, &[on(99, (2025, 6, 2))]);
    assert!(matches!(w.refusal(3, &disagreeing, Account::Existing(mine.clone()), &[]), E::ReportDisagrees(_)));
    let held = [(Which::Held(a.clone()), Pair::With(b.clone()))];
    assert_eq!(w.refusal(3, &disagreeing, Account::Existing(mine), &held), E::OwnOnly);

    let gone = w.remove(2);
    assert_eq!(remove_change(&w.model, &doc(2), None, &mut Context { now: NOW, mint: &mut w.mint }).err(), Some(E::NotIn));
    let answer = Answer { decision: Decision::File(c, Filing::Review), reason: None };
    assert_eq!(w.try_answers(&[answer]).err(), Some(E::NoSource));
    let undone = w.undo(&gone);
    let click = gone.click.unwrap();
    assert_eq!(w.try_undo(Undo::Click(&click)).err(), Some(E::NothingToUndo));
    w.undo(&undone);
    w.settle();
    // WouldConflict is in `undo_that_would_put_contradicting_files_in_force_is_refused`.
}

/// Pairings given as answers, and what each is refused with.
#[test]
fn pairing_answers_after_filing() {
    use BuildError as E;
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2)), on(300, (2025, 6, 3))]));
    let chosen = account(&w, 2025);
    w.add_as(2, &report("1111", 2025, &[on(1_250, (2025, 6, 2)), on(300, (2025, 6, 3))]), chosen, &[]);
    let (big, small) = (w.id(2025, 1_250), w.id(2025, 300));
    let lines = w.model.lines(&big).unwrap();
    assert_eq!(lines.iter().map(|l| l.2).collect::<Vec<_>>(), ["new", "day"]);
    let (first, second) = (lines[0].0.clone(), lines[1].0.clone());
    // The report's line is said to be a charge of its own: it leaves the shared one.
    let split = w.answer(Decision::Pair(second.clone(), Pair::Own));
    assert_eq!(w.total(2025), (3, 2_800));
    assert_eq!(w.model.lines(&big).unwrap().len(), 1);
    w.settle();
    w.undo(&split);
    assert_eq!(w.total(2025), (2, 1_550));
    let own = TransactionId::parse(&format!("{ID}t/{}", "e".repeat(32))).unwrap();
    let refused = |w: &mut World, decision: Decision| w.try_answers(&[Answer { decision, reason: None }]).err();
    assert_eq!(refused(&mut w, Decision::Pair(first.clone(), Pair::With(own))), Some(E::Unknown));
    let nobody = LineId::parse(&format!("{ID}r/{}/l/1", "e".repeat(32))).unwrap();
    assert_eq!(refused(&mut w, Decision::Pair(nobody, Pair::Own)), Some(E::Unknown));
    // Two lines of the statement on one charge, one of them by way of the other in the same click.
    let other = w.model.lines(&small).unwrap()[0].0.clone();
    assert_eq!(refused(&mut w, Decision::Pair(other, Pair::With(big.clone()))), Some(E::SameDocument));
    let unknown_answer = AnswerId::parse(&format!("{ID}x/{}", "e".repeat(32))).unwrap();
    assert_eq!(w.try_undo(Undo::Answers(std::slice::from_ref(&unknown_answer))).err(), Some(E::Unknown));
    let twice = [split.answers[0].clone(), split.answers[0].clone()];
    assert_eq!(w.try_undo(Undo::Answers(&twice)).err(), Some(E::SameFactTwice));
    // A split and the amount it splits, in one click.
    let parts = Filing::Split(vec![(Use::Personal, money(800)), (Use::Transfer, money(600))]);
    w.answers(&[
        Answer { decision: Decision::File(big.clone(), parts.clone()), reason: Some("two".into()) },
        Answer { decision: Decision::Amount(big.clone(), money(1_400)), reason: Some("tip".into()) },
    ]);
    assert_eq!(w.model.current(&big, Fact::Filing), Ok(Current::Filing(Some(parts))));
    w.settle();
    w.remove(2);
    assert_eq!(refused(&mut w, Decision::Pair(second, Pair::Own)), Some(E::NoSource));
}

/// Two statements of one month stay one statement: "these are two" cannot split them.
#[test]
fn a_pairing_that_would_break_the_periods_is_refused() {
    let mut w = World::new();
    let reading = june(&[on(1_250, (2025, 6, 2))]);
    w.add(1, &reading);
    w.add(2, &reading);
    let line = w.model.lines(&w.id(2025, 1_250)).unwrap()[1].0.clone();
    let answer = Answer { decision: Decision::Pair(line, Pair::Own), reason: None };
    let before = w.export();
    assert!(matches!(w.try_answers(&[answer]), Err(BuildError::WouldConflict(_))));
    assert_eq!(w.export(), before);
    w.settle();
}

/// Every reason a file can be refused with is stored under its own name, once.
#[test]
fn refusals_are_stored_by_name() {
    use harvest_core::{pdf::PdfError, read::Refusal};
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let region = Region { page: 2, left: 1, top: 2, right: 3, bottom: 4 };
    let cases = [
        (Refused::Reader(Refusal::BadDate(region)), "bad-date"),
        (Refused::Reader(Refusal::UnknownLayout), "unknown-layout"),
        (Refused::Pdf(PdfError::Damaged), "damaged"),
        (Refused::Pdf(PdfError::Locked), "locked"),
        (Refused::Pdf(PdfError::TooLarge), "too-large"),
        (Refused::Pdf(PdfError::NoText), "no-text"),
        (Refused::Pdf(PdfError::HiddenText), "hidden-text"),
        (Refused::WhichAccount, "which-account"),
        (Refused::MayRepeat, "may-repeat"),
        (Refused::ReportDisagrees, "report-disagrees"),
        (Refused::Overlaps(doc(1)), "overlaps-statement"),
        (Refused::Rule("ReadingOutcome"), "rule-reading-outcome"),
    ];
    let mut mint = Counted(9_000);
    for (n, (why, name)) in cases.into_iter().enumerate() {
        let n = 10 + n as u8;
        let against = matches!(why, Refused::Overlaps(_)).then(|| doc(1));
        let built = refused_change(&w.model, &file(n, "x.pdf"), why, &mut Context { now: NOW, mint: &mut mint }).unwrap().unwrap();
        w.commit(built);
        assert_eq!(w.model.document(&doc(n)), Ok(State::Refused { name: name.into(), against }));
    }
    assert_eq!(objects_of(&w, &h("refusedAt")), ["2 1 2 3 4"]);
    assert_eq!(w.total(2025), (1, 1_250));
    w.settle();
    // A file that is out is not stored again as refused; nor can it replace another.
    let out = w.remove(1);
    let again = refused_change(&w.model, &file(1, "x.pdf"), Refused::MayRepeat, &mut Context { now: NOW, mint: &mut mint });
    assert!(again.unwrap().is_none());
    w.add_as(2, &june(&[on(1_250, (2025, 6, 2))]), Account::ByRule, &[]);
    let reading = june(&[on(1_250, (2025, 6, 2))]);
    let intake = Intake { file: file(1, "x.pdf"), reading: &reading, account: Account::ByRule, pairs: &[] };
    let replaced = replace_change(&w.model, &doc(2), &intake, None, &mut Context { now: NOW, mint: &mut w.mint });
    assert_eq!(replaced.err(), Some(BuildError::NotIn));
    assert!(matches!(w.model.document(&doc(1)), Ok(State::Out(a)) if a == out.answers[0]));
    assert_eq!(w.model.document(&doc(99)), Err(QueryError::Unknown));
    let nobody = TransactionId::parse(&format!("{ID}t/{}", "e".repeat(32))).unwrap();
    assert_eq!(w.model.current(&nobody, Fact::Amount), Err(QueryError::Unknown));
    w.settle();
}

fn objects_of(w: &World, predicate: &str) -> Vec<String> {
    let p = NamedNode::new(predicate).unwrap();
    let found = w.model.records().store().quads_for_pattern(None, Some(p.as_ref()), None, None);
    found
        .map(|q| match q.unwrap().object {
            Term::Literal(l) => l.value().to_owned(),
            other => other.to_string(),
        })
        .collect()
}

/// A posting day alone gives the date; nothing printed by `Debug` is an amount or a name.
#[test]
fn sources_kinds_and_quiet_debug() {
    let mut w = World::new();
    w.category("Sales", CategoryKind::Income);
    w.category("Fuel used", CategoryKind::NotCounted);
    let credit = posted(-4_321, (2025, 6, 2)).kind(Kind::PaymentOrCredit);
    w.add(1, &june(&[credit]));
    let row = w.rows(2025).remove(0);
    assert!(matches!(w.model.trace(&row.id, Fact::Date), Ok(Source::Page { ref text, .. }) if text == "06/02"));
    assert_eq!(row.kind, Kind::PaymentOrCredit);
    let said = [
        format!("{row:?}"),
        format!("{:?}", w.model.current(&row.id, Fact::Amount)),
        format!("{:?}", w.model.current(&row.id, Fact::Date)),
        format!("{:?}", w.model.current(&row.id, Fact::Filing)),
        format!("{:?}", w.model.trace(&row.id, Fact::Amount)),
        format!("{:?}", w.model.trace(&row.id, Fact::Filing)),
        format!("{:?}", BuildError::SplitSum { whole: money(4_321), parts: money(1) }),
        format!("{:?}", BuildError::MayRepeat(vec![(1, row.id.clone())])),
        format!("{:?}", BuildError::Replaces(doc(1))),
        format!("{:?}", BuildError::Overlaps(doc(1))),
        format!("{:?}", BuildError::WouldConflict(doc(1))),
        format!("{:?}", BuildError::WhichAccount(vec![row.account.clone()])),
        format!("{:?}", BuildError::Unknown),
        format!("{:?}", BuildError::Graph("why".into())),
        format!("{:?}", QueryError::Overflow),
        format!("{:?}", [Filing::Review, Filing::Whole(Use::Personal), Filing::Split(vec![(Use::Personal, money(4_321))])]),
    ];
    for text in said {
        assert!(!text.contains("43") && !text.contains("PRAIRIE") && !text.contains(ID), "{text}");
    }
    assert!(Random.id().unwrap() != Random.id().unwrap());
    w.settle();
}

// ---- totals, sources, versions, the whole check ----

fn sources(seeds: std::ops::Range<u64>) {
    let mut traced = [0; 3];
    for seed in seeds {
        let mut chain = Chain::new(seed + 1_000);
        for _ in 0..10 {
            chain.step();
        }
        // The totals are those of the list model, which counts its own charges.
        chain.compare(10);
        let m = &chain.w.model;
        for year in [2024, 2025] {
            for (slot, (count, sum)) in m.year_totals(year).unwrap() {
                let behind = m.behind(year, &slot).unwrap();
                assert_eq!(behind.len() as u32, count);
                assert_eq!(behind.iter().map(|b| b.1.cents()).sum::<i64>(), sum.cents());
                for (id, _) in behind {
                    match m.trace(&id, Fact::Amount).unwrap() {
                        Source::Page { text, line, .. } => {
                            let printed = chain.s.charges[chain.s.ids.iter().position(|i| *i == id).unwrap()].0;
                            assert_eq!(text.parse::<Money>().unwrap().cents(), printed);
                            assert!(m.lines(&id).unwrap().iter().any(|l| l.0 == line));
                            traced[0] += 1;
                        }
                        Source::Owner { instead_of: Some(of), reason: Some(_), .. } => {
                            assert!(matches!(*of, Source::Page { .. }));
                            traced[1] += 1;
                        }
                        other => panic!("seed {seed}: {other:?}"),
                    }
                    assert!(matches!(m.trace(&id, Fact::Date).unwrap(), Source::Page { .. } | Source::Owner { .. }));
                    if matches!(slot, Slot::Filed(_)) {
                        assert!(matches!(m.trace(&id, Fact::Filing).unwrap(), Source::Owner { .. }));
                        traced[2] += 1;
                    }
                }
            }
        }
    }
    assert!(traced.iter().all(|t| *t > 0), "each kind of source was seen: {traced:?}");
}

/// T19: what the year shows, worked out by hand.
#[test]
fn the_totals_of_a_year_by_hand() {
    let mut w = World::new();
    let fuel = w.category("Fuel", CategoryKind::Expense);
    let lines = [on(1_250, (2025, 6, 2)), on(700, (2025, 6, 3)), on(2_000, (2025, 6, 4)), on(900, (2025, 6, 5))];
    w.add(1, &june(&lines));
    let account = Account::Existing(w.rows(2025)[0].account.clone());
    // A second paper shows the same four: nothing counts twice.
    w.add_as(2, &report("1111", 2025, &lines), account, &[]);
    let business = Use::Business(fuel);
    w.answer(Decision::File(w.id(2025, 1_250), Filing::Whole(business.clone())));
    let split = Filing::Split(vec![(business.clone(), money(500)), (Use::Personal, money(200))]);
    w.answer(Decision::File(w.id(2025, 700), split));
    let big = w.id(2025, 2_000);
    w.answer(Decision::Amount(big.clone(), money(2_100)));
    w.answer(Decision::File(big, Filing::Whole(Use::Personal)));
    let expected = [
        (Slot::Filed(business), (2, 1_750)),
        (Slot::Filed(Use::Personal), (2, 2_300)),
        (Slot::NotFiled(Kind::Purchase), (1, 900)),
    ];
    let got: std::collections::BTreeMap<Slot, (u32, i64)> = w.model.year_totals(2025).unwrap().into_iter().map(|(s, (n, m))| (s, (n, m.cents()))).collect();
    assert_eq!(got, expected.into_iter().collect());
    assert!(w.model.year_totals(2024).unwrap().is_empty());
    w.settle();
}

/// T19 (gate G5), in three parts.
#[test]
fn every_total_has_a_source_1() {
    sources(0..20);
}
#[test]
fn every_total_has_a_source_2() {
    sources(20..40);
}
#[test]
fn every_total_has_a_source_3() {
    sources(40..60);
}

fn shared_quad(subject: &str, predicate: &str, object: Term, graph: &str) -> Quad {
    Quad::new(NamedNode::new(subject).unwrap(), NamedNode::new(predicate).unwrap(), object, node(graph))
}

/// T20; a term marked version 2 is tested beside `Model`.
#[test]
fn versions() {
    let dir = tempfile::tempdir().unwrap();
    let version = |n: i64| shared_quad(&format!("{ID}records"), &h("modelVersion"), lit::int(n).into(), "g/shared");
    let open = |name: &str| Model::open(records(dir.path().join(name)));
    let write = |name: &str, q: Quad| records(dir.path().join(name)).commit(&Change { remove: vec![], add: vec![q] }).unwrap();
    assert_eq!(open("new").unwrap().records().len(), 0);
    assert_eq!(open("new").unwrap().records().len(), 0, "opening writes no row");
    write("newer", version(2));
    assert!(matches!(open("newer"), Err(OpenError::Newer(2))));
    write("none", shared_quad(&format!("{ID}a/{}", "0".repeat(32)), &h("label"), Literal::new_simple_literal("x").into(), "g/shared"));
    assert!(matches!(open("none"), Err(OpenError::NoVersion)));
    let mut w = World::new();
    assert!(w.export().is_empty() && w.model.records().is_empty());
    w.category("Fuel", CategoryKind::Expense);
    let stored = |w: &World| w.export().lines().filter(|l| l.contains("modelVersion")).count();
    assert_eq!((w.model.records().len(), stored(&w)), (1, 1));
    w.category("Meals", CategoryKind::Expense);
    assert_eq!((w.model.records().len(), stored(&w)), (2, 1));
    let again = Model::open(records(w.path())).unwrap();
    assert_eq!(again.records().len(), 2);
}

/// T18
#[test]
fn nothing_is_written_when_refused() {
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let state = |w: &World| (w.model.records().len(), w.export(), w.total(2025));
    let before = state(&w);
    // A full account number never gets in.
    let full = card("9111111111111111", Some((2025, 6, 21)), (2025, 7, 20), &[on(100, (2025, 7, 2))]);
    let built = w.build(2, &full, Account::New, &[]).unwrap().unwrap();
    let Err(WriteError::Rejected(breaches)) = w.model.check(&built) else { panic!("rejected") };
    assert!(breaches.iter().any(|b| b.rule == Rule::Shape("ValueEnding")), "{breaches:?}");
    assert!(matches!(w.model.commit(built), Err(WriteError::Rejected(_))));
    assert_eq!(state(&w), before);
    // A check writes nothing.
    let next = card("1111", Some((2025, 6, 21)), (2025, 7, 20), &[on(100, (2025, 7, 2))]);
    let built = w.build(2, &next, Account::ByRule, &[]).unwrap().unwrap();
    w.model.check(&built).unwrap();
    assert_eq!(state(&w), before);
    // Built before another change: stale.
    w.category("Fuel", CategoryKind::Expense);
    let before = state(&w);
    assert!(matches!(w.model.commit(built), Err(WriteError::Stale)));
    assert_eq!(state(&w), before);
    // The file cannot be written.
    let built = w.build(2, &next, Account::ByRule, &[]).unwrap().unwrap();
    let other = rusqlite::Connection::open(w.path()).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(matches!(w.model.commit(built), Err(WriteError::Journal(_))));
    other.execute_batch("ROLLBACK").unwrap();
    assert_eq!(state(&w), before);
    assert_eq!(records(w.path()).export().unwrap(), before.1);
}

/// Writes damage past the model, then asks the whole check.
fn damaged(w: &World, remove: Vec<Quad>, add: Vec<Quad>) -> Vec<&'static str> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(w.path(), dir.path().join("j")).unwrap();
    for side in ["j-wal", "j-shm"] {
        if w.dir.path().join(side).exists() {
            std::fs::copy(w.dir.path().join(side), dir.path().join(side)).unwrap();
        }
    }
    let mut copy = records(dir.path().join("j"));
    let export = copy.export().unwrap();
    for q in &remove {
        assert!(export.contains(&q.to_string()), "the damage removes what is there: {q}");
    }
    copy.commit(&Change { remove, add }).unwrap();
    drop(copy);
    let model = Model::open(records(dir.path().join("j"))).unwrap();
    check::all(&model).unwrap().into_iter().map(|f| f.what).collect()
}

/// Every quad about a node, or about a node with a predicate.
fn quads_of(w: &World, subject: &str, predicate: Option<&str>) -> Vec<Quad> {
    let s = NamedNode::new(subject).unwrap();
    let found = w.model.records().store().quads_for_pattern(Some(s.as_ref().into()), None, None, None);
    found.map(|q| q.unwrap()).filter(|q| predicate.is_none_or(|p| q.predicate.as_str() == p)).collect()
}
fn with_object(q: &Quad, object: impl Into<Term>) -> Quad {
    Quad { object: object.into(), ..q.clone() }
}

/// T21
#[test]
fn whole_check_finds_damage() {
    let mut w = World::new();
    w.add(1, &card("1111", Some((2025, 4, 21)), (2025, 5, 20), &[on(100, (2025, 5, 2)), on(100, (2025, 5, 2))]));
    w.add(2, &june(&[on(1_250, (2025, 6, 2))]));
    assert_eq!(damaged(&w, vec![], vec![]), Vec::<&str>::new());
    let decimal = |c: i64| lit::money(money(c)).unwrap();

    // A fact in force that nothing stands behind.
    let tx = w.id(2025, 1_250);
    let amount = quads_of(&w, tx.as_str(), Some(&h("amount"))).remove(0);
    assert_eq!(damaged(&w, vec![amount.clone()], vec![with_object(&amount, decimal(1_240))]), ["facts"]);

    // A node in two graphs.
    let name = quads_of(&w, doc(1).as_str(), Some(&h("fileName"))).remove(0);
    let elsewhere = Quad { object: Literal::new_simple_literal("copy").into(), graph_name: node("g/2025").into(), ..name };
    assert_eq!(damaged(&w, vec![], vec![elsewhere]), ["graph"]);

    // Two lines of one document on one charge, with facts that agree.
    let pair: Vec<TransactionId> = w.rows(2025).into_iter().filter(|r| r.amount.cents() == 100).map(|r| r.id).collect();
    let line = w.model.lines(&pair[1]).unwrap()[0].0.clone();
    let paired = quads_of(&w, line.as_str(), Some(&h("pairedWith"))).remove(0);
    let kept = quads_of(&w, pair[0].as_str(), Some(&h("line"))).remove(0);
    let mut remove = vec![paired.clone()];
    for p in ["line", "date", "amount"] {
        remove.extend(quads_of(&w, pair[1].as_str(), Some(&h(p))));
    }
    let account = quads_of(&w, pair[1].as_str(), Some(&h("account"))).remove(0);
    let held = Quad { predicate: NamedNode::new(h("held")).unwrap(), object: Literal::new_simple_literal("no-source").into(), ..account };
    let add = vec![
        with_object(&paired, NamedNode::new(pair[0].as_str()).unwrap()),
        with_object(&kept, NamedNode::new(line.as_str()).unwrap()),
        held,
    ];
    assert_eq!(damaged(&w, remove, add), ["two-lines"]);

    // Two statements in force whose periods overlap.
    let june_document = doc(2);
    let statement = w.export().lines().find(|l| l.contains("ns#from") && l.contains("2025-05-21")).unwrap().to_owned();
    let statement = statement.split(['<', '>']).nth(1).unwrap().to_owned();
    let from = quads_of(&w, &statement, Some(&h("from"))).remove(0);
    let value = format!("{statement}/opening");
    let day = quads_of(&w, &value, Some(&h("opening"))).remove(0);
    let text = quads_of(&w, &value, Some(&h("text"))).remove(0);
    let early = lit::date(date((2025, 5, 10)));
    let add = vec![with_object(&from, early.clone()), with_object(&day, early), with_object(&text, Literal::new_simple_literal("05/10"))];
    assert_eq!(damaged(&w, vec![from, day, text], add), ["periods"], "{june_document:?}");

    // A printed total one cent off.
    let value = format!("{statement}/newBalance");
    let new = quads_of(&w, &value, Some(&h("newBalance"))).remove(0);
    let text = quads_of(&w, &value, Some(&h("text"))).remove(0);
    let add = vec![with_object(&new, decimal(11_251)), with_object(&text, Literal::new_simple_literal("112.51"))];
    assert_eq!(damaged(&w, vec![new.clone(), text], add), ["totals"]);

    // A printed text that does not read back as its value.
    let text = quads_of(&w, &value, Some(&h("text"))).remove(0);
    let wrong = with_object(&text, Literal::new_simple_literal("112.05"));
    assert_eq!(damaged(&w, vec![text], vec![wrong]), ["text"]);
}

/// T24
#[test]
fn a_changed_layout_needs_a_new_version() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic");
    let library = std::env::var_os("HARVEST_PDFIUM").map(std::path::PathBuf::from).unwrap_or_else(|| {
        let (target, name) = if cfg!(windows) { ("x86_64-pc-windows-msvc", "pdfium.dll") } else { ("aarch64-apple-darwin", "libpdfium.dylib") };
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    });
    assert!(library.is_file(), "PDFium is missing; run: python3 tools/fetch_pdfium.py");
    let engine = harvest_core::pdf::Engine::load(&library).expect("the pinned library loads");
    let mut files: Vec<_> = std::fs::read_dir(&root).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "pdf")).collect();
    files.sort();
    assert_eq!(files.len(), 5);
    let mut said = String::new();
    for path in files {
        let pages = engine.pages(&std::fs::read(&path).unwrap()).unwrap();
        let reading = harvest_core::read::read(&pages).expect("a committed statement proves");
        said.push_str(&format!("{}\n{}", path.file_name().unwrap().to_string_lossy(), everything(&reading)));
    }
    let hash: String = Sha256::digest(said.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let line = format!("{} {hash}\n", harvest_core::read::VERSION);
    let pinned = std::fs::read_to_string(root.join("readings.txt")).unwrap_or_default().replace('\r', "");
    assert_eq!(pinned, line, "the files are read differently: raise read::VERSION and write this line into fixtures/synthetic/readings.txt");
}

/// Everything a reading says except the places, which differ a little between systems.
fn everything(r: &Reading) -> String {
    use harvest_core::rows::Traced;
    fn say<T: std::fmt::Debug>(out: &mut String, name: &str, value: Option<(T, &str)>) {
        if let Some((value, text)) = value {
            out.push_str(&format!("{name} {value:?} {text:?}\n"));
        }
    }
    let of = |t: &Option<Traced<String>>| t.as_ref().map(|t| (t.value.clone(), t.text.clone()));
    let mut out = format!("{} {:?} {:?}\n", r.layout(), r.proof(), r.period());
    for l in r.lines() {
        out.push_str(&format!("line {:?}\n", l.kind));
        say(&mut out, "made", l.made.as_ref().map(|d| (d.value, d.text.as_str())));
        say(&mut out, "posted", l.posted.as_ref().map(|d| (d.value, d.text.as_str())));
        for d in &l.description {
            say(&mut out, "description", Some((&d.value, d.text.as_str())));
        }
        say(&mut out, "amount", Some((l.amount.value, l.amount.text.as_str())));
        for (name, t) in [("reference", &l.reference), ("merchant", &l.merchant_code), ("card", &l.card)] {
            out.push_str(&format!("{name} {:?}\n", of(t)));
        }
    }
    for (kind, t) in r.totals() {
        say(&mut out, &format!("total {kind:?}"), Some((t.value, t.text.as_str())));
    }
    for (name, t) in [("report", r.report_total()), ("previous", r.previous()), ("new", r.new_balance())] {
        say(&mut out, name, t.map(|t| (t.value, t.text.as_str())));
    }
    for (name, t) in [("opening", r.opening()), ("closing", r.closing())] {
        say(&mut out, name, t.map(|t| (t.value, t.text.as_str())));
    }
    out.push_str(&format!("account {:?}\nset aside {}\n", of_account(r), r.set_aside().len()));
    out
}
fn of_account(r: &Reading) -> Option<(&str, &str)> {
    r.account().map(|a| (a.value.as_str(), a.text.as_str()))
}
