//! The timings of W3-screens "Speed": 12,000 payments in 8 accounts. Release build, started by
//! hand on the hosted Windows runner, whose figures the budgets are:
//! `cargo test --release -p harvest-app -- --ignored --nocapture speed_tests`.
#[path = "../../../../crates/core/tests/common/house.rs"]
mod house;

use super::*;
use crate::intake::{common, fixture::Home};
use harvest_core::{
    file::ledger::{Books, Ledger},
    model::{self, Account, Answer, Context, Decision, Filing, Intake, Random, Use},
    read::{Date, Reading},
};
use harvest_synth::household::household;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const NOW: i64 = 1_900_000_000;

/// The 95th percentile; of 20 runs or fewer, all but the slowest or the slowest itself.
fn p95(what: &str, runs: usize, mut call: impl FnMut(usize)) -> Duration {
    let mut times: Vec<Duration> = (0..runs)
        .map(|i| {
            let start = Instant::now();
            call(i);
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    let found = times[(runs * 95).div_ceil(100) - 1];
    println!("speed: {what}: {runs} runs, median {:?}, p95 {found:?}, slowest {:?}", times[runs / 2], times[runs - 1]);
    found
}

fn over(found: &[(&str, Duration, u64)]) -> Vec<String> {
    let over = found.iter().filter(|f| f.1 > Duration::from_millis(f.2));
    over.map(|f| format!("{}: {:?}, budget {} ms", f.0, f.1, f.2)).collect()
}

/// The list of work where much is held and routed, which the records below have none of: a busy
/// invented household of four years, before and after its routes and sources are answered.
#[test]
#[ignore = "a timing: run in release"]
fn the_list_of_work_within_budget() {
    let h = (1..).map(|scale| household(1, 2022, 48, scale)).find(|h| h.rows.len() >= 12_000).expect("a household");
    let mut found = Vec::new();
    for (name, answered) in [("todo, nothing answered", false), ("todo, routes and sources answered, a third filed", true)] {
        let mut input = house::input(&h, 0);
        if answered {
            house::routes_and_sources(&mut input);
            for row in input.rows.values_mut().step_by(3) {
                Arc::make_mut(row).filing = Some(harvest_core::model::Filing::Whole(Use::Business(house::category())));
            }
        }
        let ledger = Ledger::new(input, Date { year: 2026, month: 3, day: 1 }).expect("a ledger");
        let view = todo_of(&ledger, 2024);
        let asked: usize = view.first.iter().chain(&view.then).map(|i| i.charges.len()).sum();
        println!("speed: {name}: {} payments, {} asked one by one or in questions of 2024", h.rows.len(), asked);
        found.push((name, p95(name, 20, |_| drop(todo_of(&ledger, 2024))), 300));
    }
    let over = over(&found);
    assert!(over.is_empty(), "over budget: {over:?}");
}

const CARDS: usize = 8;
const MONTHS: usize = 36;
/// 8 cards, 36 months, 42 lines: 12,096 payments.
const LINES: usize = 42;

fn month(index: usize) -> (i32, u8) { (2023 + (index / 12) as i32, 1 + (index % 12) as u8) }

/// 120 shops, their names without digits.
fn shop_name(n: usize) -> String {
    let letter = |i: usize| char::from(b'A' + (i % 26) as u8);
    format!("INVENTED {}{}{} GOODS", letter(n / 26), letter(n), letter(n * 7))
}

fn statement(card: usize, index: usize) -> Reading {
    let (year, m) = month(index);
    let opening = if m == 1 { (year - 1, 12, 20) } else { (year, m - 1, 20) };
    let lines: Vec<common::Ln> = (0..LINES)
        .map(|i| {
            let cents = 100 + ((card * 977 + index * 131 + i * 37) % 4_000) as i64;
            let text = shop_name((card * 15 + i * 3 + index) % 120);
            common::Ln { description: vec![text], ..common::on(cents, (year, m, 1 + (i % 19) as u8)) }
        })
        .collect();
    common::card(&format!("{}", 1111 * (card + 1)), Some(opening), (year, m, 20), &lines)
}

fn commit(books: &mut Books, built: harvest_core::model::Built) { books.commit(built).expect("commits"); }

fn records() -> Home {
    let home = Home::new();
    home.look(|books| {
        for index in 0..MONTHS {
            for card in 0..CARDS {
                let mut mint = Random;
                let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
                let n = index * CARDS + card;
                let mut file = common::file(0, "statement.pdf");
                file.sha256[..8].copy_from_slice(&(n as u64 + 1).to_be_bytes());
                let reading = statement(card, index);
                let intake = Intake { file, reading: &reading, account: Account::ByRule, pairs: &[], accepted: None, click: None };
                let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
                commit(books, built);
            }
        }
    });
    home
}

fn stored(books: &mut Books, ask: &Ask) -> Option<String> {
    match change(books, ask, Some(2025), None, NOW) {
        Done::Stored { click, .. } => click,
        other => panic!("{other:?}"),
    }
}

/// What the page reads again after a click.
fn read_again(books: &Books) {
    drop(todo(books, 2025).expect("a list"));
    drop(year(books, 2025).expect("a year"));
}

#[test]
#[ignore = "a timing: run in release"]
fn a_click_within_budget() {
    let home = records();
    home.look(|books| {
        let accounts: Vec<String> = year(books, 2025).expect("a year").accounts.into_iter().map(|a| a.id).collect();
        assert_eq!(accounts.len(), CARDS);
        let owns = |account| Owns { account, card: None, choice: "both".to_owned(), name: None };
        stored(books, &Ask::Own { accounts: accounts.into_iter().map(owns).collect() });
        let ask = Ask::Category { name: "Supplies".to_owned(), kind: "expense".to_owned() };
        let Done::Stored { id: Some(supplies), .. } = change(books, &ask, Some(2025), None, NOW) else { panic!("made") };
        // Each shop filed once, so that the rest of it is suggested.
        let mut first = std::collections::BTreeMap::new();
        for row in books.ledger().rows(2023) {
            first.entry(row.texts.first().cloned()).or_insert_with(|| row.id.as_str().to_owned());
        }
        let used = |n: usize| Used {
            used: if n % 2 == 0 { "business" } else { "personal" }.to_owned(),
            category: (n % 2 == 0).then(|| supplies.clone()),
            to: Vec::new(),
        };
        let shops: Vec<String> = first.into_values().collect();
        for n in [0, 1] {
            let charges = shops.iter().skip(n).step_by(2).cloned().collect();
            stored(books, &Ask::File { charges, used: used(n), payee: None, offered: false });
        }
        println!("speed: {} payments of 2025 in {CARDS} accounts", books.ledger().rows(2025).len());

        let todo_took = p95("todo", 20, |_| drop(todo(books, 2025).expect("a list")));
        let year_took = p95("year", 20, |_| drop(year(books, 2025).expect("a year")));
        let open: Vec<String> = books.ledger().rows(2025).iter().filter(|r| r.filing.is_none()).map(|r| r.id.as_str().to_owned()).collect();
        let personal = used(1);
        let would_took = p95("would", 20, |_| drop(would(books, &open[0], &personal, 2025).expect("would")));

        let id = harvest_core::model::ids::TransactionId::parse(&open[0]).expect("an id");
        let mut mint = Random;
        let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
        let answer = Answer { decision: Decision::File(id, Filing::Whole(Use::Personal)), reason: None };
        let built = model::answer_change(books, &[answer], &mut cx).expect("builds");
        p95("preview, one filing", 20, |_| drop(books.preview(&built).expect("previews")));

        let click_took = p95("one filing, then todo and year", 20, |i| {
            let ask = Ask::File { charges: vec![open[i].clone()], used: used(1), payee: None, offered: false };
            stored(books, &ask);
            read_again(books);
        });

        // 300 of the suggested, by the use suggested for each.
        let found = transactions(books, 2025).expect("lists");
        let mut groups: std::collections::BTreeMap<(&str, Option<String>), Vec<String>> = std::collections::BTreeMap::new();
        let suggested = found.iter().filter(|t| t.charge.filed.is_none()).filter_map(|t| {
            let used = t.suggestion.used?;
            Some((used, t.suggestion.category.clone(), t.charge.id.clone()))
        });
        for (used, category, charge) in suggested.take(300) {
            groups.entry((used, category)).or_default().push(charge);
        }
        assert_eq!(groups.values().map(Vec::len).sum::<usize>(), 300);
        let groups: Vec<Accepted> = groups
            .into_iter()
            .map(|((used, category), charges)| Accepted { charges, used: Used { used: used.to_owned(), category, to: Vec::new() } })
            .collect();
        let ask = Ask::Accept { groups };
        let mut times = Vec::new();
        for _ in 0..10 {
            let start = Instant::now();
            let click = stored(books, &ask).expect("a click");
            read_again(books);
            times.push(start.elapsed());
            stored(books, &Ask::Undo { click });
        }
        times.sort_unstable();
        println!("speed: accept of 300, then todo and year: 10 runs, median {:?}, slowest {:?}", times[5], times[9]);

        let over = over(&[
            ("todo", todo_took, 300),
            ("year", year_took, 60),
            ("would", would_took, 150),
            ("a click until the note stands", click_took, 600),
            ("accept of 300 until the note stands", times[9], 2_000),
        ]);
        assert!(over.is_empty(), "over budget: {over:?}");
    });
}
