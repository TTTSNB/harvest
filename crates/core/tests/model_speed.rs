//! T23: how long he waits for the checks, on records the size of years of statements. Every value
//! is invented. Run in release:
//! `cargo test --release -p harvest-core --test model_speed -- --ignored --nocapture`
mod common;
use common::*;
use harvest_core::{
    model::{ids::TransactionId, *},
    read::Reading,
};
use std::time::{Duration, Instant};

const CARDS: usize = 4;
/// 50 months on each of four cards is 200 statements of 60 lines: 12,000 charges.
const MONTHS: usize = 50;
const LINES: usize = 60;
const WARM: usize = 20;
const RUNS: usize = 300;

fn month(index: usize) -> (i32, u8) {
    (2015 + (index / 12) as i32, 1 + (index % 12) as u8)
}

/// Sixty lines with every field a statement can print, at about 39 quads a line.
fn statement(card_number: usize, index: usize, salt: usize) -> Reading {
    let (year, m) = month(index);
    let opening = if m == 1 { (year - 1, 12, 21) } else { (year, m - 1, 21) };
    let lines: Vec<Ln> = (0..LINES)
        .map(|i| {
            let cents = 100 + ((salt * 977 + index * 131 + i * 37) % 4_000) as i64;
            let mut line = on(cents, (year, m, 1 + (i % 19) as u8));
            line.description = vec![format!("INVENTED MERCHANT {i}"), "SPRINGFIELD".into()];
            line.reference = Some(format!("{card_number:02}{index:05}{salt:05}{i:05}"));
            line
        })
        .collect();
    let ending = format!("{}", 1111 * (card_number + 1));
    card(&ending, Some(opening), (year, m, 20), &lines)
}

fn file_number(n: usize) -> File<'static> {
    let mut sha256 = [0; 32];
    sha256[..8].copy_from_slice(&(n as u64).to_be_bytes());
    File { sha256, name: "statement.pdf", bytes: 90_000, media_type: "application/pdf", pages: Some(3) }
}

fn change(w: &mut World, n: usize, reading: &Reading, account: Account) -> Built {
    let intake = Intake { file: file_number(n), reading, account, pairs: &[] };
    statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new")
}

/// Nine in ten charges filed, a screenful to a click.
fn file_nine_in_ten(w: &mut World, charges: &[TransactionId], category: &ids::CategoryId) {
    let filed: Vec<Answer> = charges
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 10 != 9)
        .map(|(i, t)| {
            let used = if i % 3 == 0 { Use::Personal } else { Use::Business(category.clone()) };
            Answer { decision: Decision::File(t.clone(), Filing::Whole(used)), reason: None }
        })
        .collect();
    for click in filed.chunks(LINES) {
        w.answers(click);
    }
}

fn records_of_years(w: &mut World) -> Vec<TransactionId> {
    let category = w.category("Fuel", CategoryKind::Expense);
    for card_number in 0..CARDS {
        for index in 0..MONTHS {
            let account = if index == 0 { Account::New } else { Account::ByRule };
            let built = change(w, card_number * MONTHS + index, &statement(card_number, index, card_number), account);
            w.commit(built);
        }
    }
    let years = month(MONTHS - 1).0;
    let charges: Vec<TransactionId> = (2014..=years).flat_map(|y| w.rows(y)).map(|r| r.id).collect();
    file_nine_in_ten(w, &charges, &category);
    charges
}

struct Figures {
    median: Duration,
    p95: Duration,
    slowest: Duration,
}

/// Times each call after the first `WARM`.
fn timed(what: &str, runs: usize, mut call: impl FnMut(usize)) -> Figures {
    let mut times: Vec<Duration> = (0..WARM + runs)
        .map(|i| {
            let start = Instant::now();
            call(i);
            start.elapsed()
        })
        .skip(WARM)
        .collect();
    times.sort_unstable();
    let figures = Figures { median: times[runs / 2], p95: times[runs * 95 / 100 - 1], slowest: times[runs - 1] };
    let ms = |d: Duration| d.as_secs_f64() * 1_000.0;
    println!("{what}: {runs} runs, median {:.2} ms, p95 {:.2} ms, slowest {:.2} ms", ms(figures.median), ms(figures.p95), ms(figures.slowest));
    figures
}

#[test]
#[ignore = "release only: builds 12,000 charges"]
fn check_within_budget() {
    let mut w = World::new();
    let start = Instant::now();
    let charges = records_of_years(&mut w);
    let quads = w.model.records().store().len().expect("a length");
    println!("{} charges, {quads} quads, built in {:.0} s", charges.len(), start.elapsed().as_secs_f64());
    assert_eq!(charges.len(), CARDS * MONTHS * LINES);

    let answers: Vec<Built> = (0..WARM + RUNS)
        .map(|i| {
            let tx = charges[(i * 37 + 9) % charges.len()].clone();
            let answer = Answer { decision: Decision::File(tx, Filing::Whole(Use::Transfer)), reason: None };
            w.try_answers(&[answer]).expect("answers")
        })
        .collect();
    let answer = timed("check, one answer", RUNS, |i| w.model.check(&answers[i]).expect("passes"));

    // The next month of each card, each time with other amounts and references.
    let readings: Vec<Reading> = (0..WARM + RUNS).map(|i| statement(i % CARDS, MONTHS, 100 + i)).collect();
    let mut built = vec![];
    let building = timed("statement_change", RUNS, |i| built.push(change(&mut w, 10_000 + i, &readings[i], Account::ByRule)));
    let statement = timed("check, a 60-line statement", RUNS, |i| w.model.check(&built[i]).expect("passes"));

    let mut removals = vec![];
    timed("remove_change", RUNS, |i| {
        let file = file_number((i * 7) % (CARDS * MONTHS));
        let d = ids::DocumentId::of(&file.sha256);
        removals.push(remove_change(&w.model, &d, None, &mut Context { now: NOW, mint: &mut w.mint }).expect("removes"));
    });
    let removal = timed("check, taking a statement out", RUNS, |i| w.model.check(&removals[i]).expect("passes"));
    println!("median statement_change {:.2} ms, slowest answer {:.2} ms", building.median.as_secs_f64() * 1e3, answer.slowest.as_secs_f64() * 1e3);

    assert!(answer.p95 <= Duration::from_millis(50), "one answer");
    assert!(statement.p95 <= Duration::from_millis(150), "a statement");
    assert!(removal.p95 <= Duration::from_millis(150), "taking one out");
}
