//! F6: `settle` and `cover` on 12,000 charges, and everything of the ledger. Release build,
//! started by hand.
#[path = "common/house.rs"]
mod house;

use harvest_core::{
    file::{
        days::{cover, PaperDays},
        ledger::Ledger,
        links::{settle, Charge, Relation, Said},
        merchant,
    },
    model::{ids::{AccountId, TransactionId}, Filing, Use},
    money::Money,
    read::{Date, Kind},
};
use harvest_synth::household::{household, Day, Speaks, Type, CARD_TEXT, ENDINGS};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

fn account(n: usize) -> AccountId {
    AccountId::parse(&format!("https://github.com/TTTSNB/harvest/id/a/{n:032x}")).unwrap()
}

fn date((year, month, day): Day) -> Date {
    Date { year, month, day }
}

#[test]
#[ignore = "a timing: run in release"]
fn settle_and_cover_within_budget() {
    // Four years, busy enough for 12,000 charges.
    let h = (1..).map(|scale| household(1, 2022, 48, scale)).find(|h| h.rows.len() >= 12_000).unwrap();
    let charges: Vec<Charge> = h
        .rows
        .iter()
        .enumerate()
        .map(|(n, r)| Charge {
            id: TransactionId::parse(&format!("https://github.com/TTTSNB/harvest/id/t/{n:032x}")).unwrap(),
            account: account(r.account),
            day: Some(date(r.day)),
            printed: Money::from_cents(r.cents),
            fee: r.fee.map(Money::from_cents),
            kind: match r.kind {
                Type::Paid => Kind::Paid,
                Type::Received => Kind::Received,
                Type::Purchase => Kind::Purchase,
                Type::Payment => Kind::Payment,
                Type::Credit => Kind::Credit,
                Type::Transfer => Kind::Transfer,
                Type::PaymentOrCredit => Kind::PaymentOrCredit,
            },
            speaks: r.speaks.map(|s| match s {
                Speaks::Load => Relation::Load,
                Speaks::Card => Relation::Card,
                Speaks::Behind => Relation::Behind,
            }),
            through: r.through.clone(),
            merchant: (r.text == CARD_TEXT).then_some(0),
            carrier: None,
            digits: vec![],
            filed: None,
            held: false,
            reference: r.reference.clone(),
        })
        .collect();
    let papers: Vec<PaperDays> = h
        .papers
        .iter()
        .map(|p| PaperDays {
            account: account(p.account),
            export: p.export,
            opening: p.opening.map(date),
            first: date(p.first),
            last: date(p.last),
            balances: p.balances.map(|b| b.map(Money::from_cents)),
        })
        .collect();
    let said = Said {
        endings: ENDINGS.iter().enumerate().filter_map(|(n, e)| e.map(|e| (e.to_owned(), account(n)))).collect(),
        routes: [(0, vec![(Date { year: 2000, month: 1, day: 1 }, vec![account(1), account(2)])])].into(),
        ..Said::default()
    };
    let mut times: Vec<Duration> = (0..20)
        .map(|_| {
            let start = Instant::now();
            let covered = cover(&papers, &[], &[], Date { year: 2026, month: 3, day: 1 });
            let links = settle(&charges, &said, &covered);
            let took = start.elapsed();
            assert!(!links.is_empty());
            took
        })
        .collect();
    times.sort();
    println!("{} charges: 95th percentile {:?}", charges.len(), times[18]);
    // The same code took between 8.0 and 15.01 ms on different hosted machines.
    let limit = Duration::from_millis(if std::env::var_os("CI").is_some() { 25 } else { 15 });
    assert!(times[18] <= limit, "{:?}", times[18]);
}

/// 3,000 equal amounts on each side within one month, every one a candidate of hundreds.
#[test]
#[ignore = "a timing: run in release"]
fn equal_amounts_within_a_second() {
    let charge = |n: usize, on: usize, day: usize| Charge {
        id: TransactionId::parse(&format!("https://github.com/TTTSNB/harvest/id/t/{n:032x}")).unwrap(),
        account: account(on),
        day: Some(date((2025, 3, 1 + (day % 28) as u8))),
        printed: Money::from_cents(5_000),
        fee: None,
        kind: Kind::Paid,
        speaks: None,
        through: None,
        merchant: None,
        carrier: None,
        digits: vec![],
        filed: None,
        held: false,
        reference: None,
    };
    let charges: Vec<Charge> = (0..3_000)
        .flat_map(|i| {
            let app = Charge { speaks: Some(Relation::Behind), through: Some("x-1010".to_owned()), ..charge(2 * i, 3, i) };
            [app, charge(2 * i + 1, 0, i * 7)]
        })
        .collect();
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let covered = cover(&[], &[], &[], Date { year: 2026, month: 3, day: 1 });
    let start = Instant::now();
    let links = settle(&charges, &said, &covered);
    let took = start.elapsed();
    assert_eq!(links.len(), 6_000);
    println!("3,000 equal amounts a side: {took:?}");
    assert!(took <= Duration::from_secs(1), "{took:?}");
}

/// 12,000 charges over four years, one in three filed, with the routes and sources answered.
#[test]
#[ignore = "a timing: run in release"]
fn everything_of_the_ledger_within_budget() {
    let h = (1..).map(|scale| household(1, 2022, 48, scale)).find(|h| h.rows.len() >= 12_000).unwrap();
    let mut input = house::input(&h, 0);
    house::routes_and_sources(&mut input);
    for row in input.rows.values_mut().step_by(3) {
        Arc::make_mut(row).filing = Some(Filing::Whole(Use::Business(house::category())));
    }
    // As the records hand it over: each text's merchant already read.
    let texts = input.rows.values().flat_map(|r| &r.texts).chain(input.gone.iter().flat_map(|g| &g.texts));
    let texts: Vec<String> = texts.cloned().collect();
    input.keys = Arc::new(texts.iter().map(|t| (t.clone(), merchant::key(t))).collect());
    input.carriers = Arc::new(texts.iter().map(|t| (t.clone(), merchant::carrier(t))).collect());
    // What `commit` adds to the records' own work: a copy of the input and the whole ledger again.
    let mut times: Vec<Duration> = (0..20)
        .map(|_| {
            let start = Instant::now();
            let ledger = Ledger::new(input.clone(), Date { year: 2026, month: 3, day: 1 }).unwrap();
            let took = start.elapsed();
            assert!(!ledger.year(2023).unwrap().places.is_empty());
            took
        })
        .collect();
    times.sort();
    println!("{} charges, a commit's ledger: 95th percentile {:?}", input.rows.len(), times[18]);
    // This Mac's target; a CI runner is taken to be 3.6 times slower.
    let factor = if std::env::var_os("CI").is_some() { 3.6 } else { 1.0 };
    assert!(times[18].as_secs_f64() * 1_000.0 <= 40.0 * factor, "{:?}", times[18]);
}

/// K19: the same ledger with 6,000 rows of workbooks, one for each of four years. What the labels
/// add to a commit's ledger is the join in full, and it may take 30 ms on top of the 40.
#[test]
#[ignore = "a timing: run in release"]
fn book_speed() {
    use harvest_core::{
        file::past::compared,
        model::{HeadingSaid, PastBook},
        read::book::{Book, Outcome, PastRow, Sheet, Shape, Sort},
        rows::Region,
    };
    let h = (1..).map(|scale| household(1, 2022, 48, scale)).find(|h| h.rows.len() >= 12_000).unwrap();
    let mut input = house::input(&h, 0);
    house::routes_and_sources(&mut input);
    for row in input.rows.values_mut().step_by(3) {
        Arc::make_mut(row).filing = Some(Filing::Whole(Use::Business(house::category())));
    }
    let texts = input.rows.values().flat_map(|r| &r.texts).chain(input.gone.iter().flat_map(|g| &g.texts));
    let texts: Vec<String> = texts.cloned().collect();
    input.keys = Arc::new(texts.iter().map(|t| (t.clone(), merchant::key(t))).collect());
    input.carriers = Arc::new(texts.iter().map(|t| (t.clone(), merchant::carrier(t))).collect());
    let today = Date { year: 2026, month: 3, day: 1 };
    let p95 = |input: &harvest_core::file::ledger::Input| {
        let mut times: Vec<Duration> = (0..20)
            .map(|_| {
                let start = Instant::now();
                let ledger = Ledger::new(input.clone(), today).unwrap();
                let took = start.elapsed();
                assert!(!ledger.year(2023).unwrap().places.is_empty());
                took
            })
            .collect();
        times.sort();
        times[18]
    };
    let before = p95(&input);

    // Four workbooks of 1,500 rows: payments of the charges themselves, about as the bank prints
    // them, a day each, in the year of the charge.
    let mut by_year: std::collections::BTreeMap<i32, Vec<PastRow>> = Default::default();
    let mut charges: Vec<_> = input.rows.values().filter(|r| r.amount.cents() > 0).collect();
    charges.sort_by(|a, b| (a.date, &a.id).cmp(&(b.date, &b.id)));
    for r in charges.iter().step_by((charges.len() / 6_000).max(1)) {
        let rows = by_year.entry(r.date.year).or_default();
        if rows.len() >= 1_500 {
            continue;
        }
        let line = i32::try_from(rows.len()).unwrap() + 1;
        rows.push(PastRow {
            at: Region { page: 1, left: 2, top: line, right: 3, bottom: line + 1 },
            name: Some(r.texts[0].clone()),
            day: Some(r.date),
            day_text: None,
            paid_with: vec![],
            heading: "Supplies".to_owned(),
            amount: r.amount,
            times: 1,
            sort: Sort::Payment,
        });
    }
    let mut rows_in_books = 0;
    for (n, (year, rows)) in by_year.into_iter().enumerate() {
        rows_in_books += rows.len();
        let document = harvest_core::model::ids::DocumentId::of(&[n as u8 + 1; 32]);
        let sheet = Sheet { number: 1, name: "Costs".into(), shape: Shape::Columns, rows, totals: vec![], outside: vec![] };
        input.books.insert(document.clone(), Arc::new(Book { outcome: Outcome::Past, sheets: vec![sheet] }));
        input.answers.past_books.push(PastBook { id: house::answer_id(900 + n as u32), number: 900 + n as u32, document, year: Some(year) });
    }
    input.answers.headings.push(HeadingSaid { id: house::answer_id(990), number: 990, text: compared("Supplies"), category: Some(house::category()) });
    let taught = Ledger::new(input.clone(), today).unwrap().labels().all().len();
    assert!(taught > rows_in_books / 4, "{taught} labels from {rows_in_books} rows: the books do teach");
    let after = p95(&input);
    println!("{} charges, {rows_in_books} rows of workbooks, {taught} labels: a commit's ledger {before:?} before, {after:?} after", input.rows.len());
    let factor = if std::env::var_os("CI").is_some() { 3.6 } else { 1.0 };
    assert!(after.as_secs_f64() * 1_000.0 <= 70.0 * factor, "{after:?}");
    assert!(after.saturating_sub(before).as_secs_f64() * 1_000.0 <= 30.0 * factor, "the books add {:?}", after.saturating_sub(before));
}
