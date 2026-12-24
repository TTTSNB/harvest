//! T23: how long he waits, building a change and checking it, on records the size of years of
//! statements with a yearly report for each card and year. Every value is invented. Run in release:
//! `cargo test --release -p harvest-core --test model_speed -- --ignored --nocapture`
mod common;
use common::*;
use harvest_core::{
    model::{ids::TransactionId, *},
    read::Reading,
};
use std::time::{Duration, Instant};

const CARDS: usize = 4;
/// 50 months on each of four cards is 12,000 charges, shown by 200 statements and 20 reports.
const MONTHS: usize = 50;
const LINES: usize = 60;
const WARM: usize = 20;
const RUNS: usize = 300;
/// Months on the reports whose statements are left out, to be filed under the clock.
const LEFT_OUT: std::ops::Range<usize> = 30..35;
/// The card and year whose report is left out: twelve months, 720 lines.
const NEW_REPORT: (usize, i32) = (3, 2018);

fn month(index: usize) -> (i32, u8) {
    (2015 + (index / 12) as i32, 1 + (index % 12) as u8)
}

/// Every tenth line is a subscription-like amount, and every other line has no reference.
fn lines(card_number: usize, index: usize) -> Vec<Ln> {
    let (year, m) = month(index);
    (0..LINES)
        .map(|i| {
            let cents = if i % 10 == 0 { [999, 1_599, 4_900][i / 10 % 3] } else { 100 + ((card_number * 977 + index * 131 + i * 37) % 4_000) as i64 };
            let mut line = on(cents, (year, m, 1 + (i % 19) as u8));
            line.description = vec![format!("INVENTED MERCHANT {i}"), "SPRINGFIELD".into()];
            line.reference = (i % 2 == 1).then(|| format!("{card_number:02}{index:05}{i:05}"));
            line
        })
        .collect()
}

fn statement(card_number: usize, index: usize) -> Reading {
    let (year, m) = month(index);
    let opening = if m == 1 { (year - 1, 12, 20) } else { (year, m - 1, 20) };
    let ending = format!("{}", 1111 * (card_number + 1));
    card(&ending, Some(opening), (year, m, 20), &lines(card_number, index))
}

fn yearly(card_number: usize, year: i32) -> Reading {
    let of_year: Vec<Ln> = (0..MONTHS).filter(|i| month(*i).0 == year).flat_map(|i| lines(card_number, i)).collect();
    report_unnumbered(year, &of_year)
}

fn file_number(n: usize) -> File<'static> {
    let mut sha256 = [0; 32];
    sha256[..8].copy_from_slice(&(n as u64).to_be_bytes());
    File { sha256, name: "statement.pdf", bytes: 90_000, media_type: "application/pdf", pages: Some(3) }
}

fn change(w: &mut World, n: usize, reading: &Reading, account: Account) -> Built {
    let intake = Intake { file: file_number(n), reading, account, pairs: &[], accepted: None, click: None };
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

fn records_of_years(w: &mut World) -> (Vec<TransactionId>, Vec<ids::AccountId>) {
    let category = w.category("Fuel", CategoryKind::Expense);
    let mut accounts = vec![];
    for card_number in 0..CARDS {
        for index in (0..MONTHS).filter(|i| !LEFT_OUT.contains(i)) {
            let account = if index == 0 { Account::New } else { Account::ByRule };
            let built = change(w, card_number * MONTHS + index, &statement(card_number, index), account);
            w.commit(built);
        }
        let first = w.rows(2015).into_iter().map(|r| r.account).find(|a| !accounts.contains(a)).expect("a new account");
        accounts.push(first);
        for year in 2015..=month(MONTHS - 1).0 {
            if (card_number, year) != NEW_REPORT {
                let account = Account::Existing(accounts[card_number].clone());
                let built = change(w, 1_000 + card_number * 10 + (year - 2015) as usize, &yearly(card_number, year), account);
                w.commit(built);
            }
        }
    }
    let charges: Vec<TransactionId> = (2014..=month(MONTHS - 1).0).flat_map(|y| w.rows(y)).map(|r| r.id).collect();
    file_nine_in_ten(w, &charges, &category);
    (charges, accounts)
}

struct Figures {
    p95: Duration,
}

/// The limits are this Mac's targets; a CI runner is taken to be 3.6 times slower.
fn factor() -> f64 {
    if std::env::var_os("CI").is_some() {
        3.6
    } else {
        1.0
    }
}

/// Times each call after the first `warm`.
fn timed(what: &str, warm: usize, runs: usize, mut call: impl FnMut(usize)) -> Figures {
    let mut times: Vec<Duration> = (0..warm + runs)
        .map(|i| {
            let start = Instant::now();
            call(i);
            start.elapsed()
        })
        .skip(warm)
        .collect();
    times.sort_unstable();
    let ms = |d: Duration| d.as_secs_f64() * 1_000.0;
    let p95 = times[(runs * 95).div_ceil(100) - 1];
    println!("{what}: {runs} runs, median {:.2} ms, p95 {:.2} ms, slowest {:.2} ms", ms(times[runs / 2]), ms(p95), ms(times[runs - 1]));
    Figures { p95 }
}

#[test]
#[ignore = "release only: builds 12,000 charges"]
fn check_within_budget() {
    let mut w = World::new();
    let start = Instant::now();
    let (charges, accounts) = records_of_years(&mut w);
    let quads = w.model.records().store().len().expect("a length");
    println!("{} charges, {quads} quads, built in {:.0} s", charges.len(), start.elapsed().as_secs_f64());

    let answer = timed("build+check, one answer", WARM, RUNS, |i| {
        let tx = charges[(i * 37 + 9) % charges.len()].clone();
        let answer = Answer { decision: Decision::File(tx, Filing::Whole(Use::Transfer)), reason: None };
        let built = w.try_answers(&[answer]).expect("answers");
        w.model.check(&built).expect("passes");
    });

    // Charges a statement and its report both show: "two" about the report's line, and back.
    let shared: Vec<ids::LineId> = charges
        .iter()
        .skip(5)
        .step_by(13)
        .filter_map(|t| w.model.lines(t).expect("lines").get(1).map(|l| l.0.clone()))
        .take(2 * (WARM + RUNS))
        .collect();
    assert_eq!(shared.len(), 2 * (WARM + RUNS), "enough shared charges");
    let two = |line: &ids::LineId| Answer { decision: Decision::Pair(line.clone(), Pair::Own), reason: None };
    let pairing = timed("build+check, a pairing click", WARM, RUNS, |i| {
        let built = w.try_answers(&[two(&shared[i])]).expect("answers");
        w.model.check(&built).expect("passes");
    });
    let said: Vec<Built0> = shared[WARM + RUNS..].iter().map(|l| w.answers(&[two(l)])).collect();
    let undo = timed("build+check, undoing a pairing", WARM, RUNS, |i| {
        let built = w.try_undo(Undo::Click(said[i].click.as_ref().expect("a click"))).expect("undoes");
        w.model.check(&built).expect("passes");
    });

    let left_out: Vec<(usize, Reading)> = (0..CARDS)
        .flat_map(|c| LEFT_OUT.map(move |i| (c * MONTHS + i, statement(c, i))))
        .collect();
    let statement = timed("build+check, a 60-line statement its report already shows", WARM, RUNS, |i| {
        let (n, reading) = &left_out[i % left_out.len()];
        let built = change(&mut w, *n, reading, Account::ByRule);
        w.model.check(&built).expect("passes");
    });

    let report = yearly(NEW_REPORT.0, NEW_REPORT.1);
    let account = accounts[NEW_REPORT.0].clone();
    let report = timed("build+check, a 720-line report", 2, 20, |_| {
        let built = change(&mut w, 5_000, &report, Account::Existing(account.clone()));
        w.model.check(&built).expect("passes");
    });

    let removal = timed("build+check, taking a statement out", WARM, RUNS, |i| {
        let d = ids::DocumentId::of(&file_number((i * 7) % 30).sha256);
        let built = remove_change(&w.model, &d, None, &mut Context { now: NOW, mint: &mut w.mint }).expect("removes");
        w.model.check(&built).expect("passes");
    });

    let whole = timed("check::all", 0, 3, |_| assert_eq!(harvest_core::model::check::all(&w.model).expect("checks"), vec![]));

    // A group of the nine-in-ten's rest, filed in one click.
    let group: Vec<Answer> = charges
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 10 == 9)
        .take(300)
        .map(|(_, t)| Answer { decision: Decision::File(t.clone(), Filing::Whole(Use::Personal)), reason: None })
        .collect();
    assert_eq!(group.len(), 300);
    let grouped = timed("build+check, a click filing 300 charges", 1, 5, |_| {
        let built = w.try_answers(&group).expect("answers");
        w.model.check(&built).expect("passes");
    });

    // 3,000 answers that `answers()` reads: rules, pairs and accounts that did not pay.
    let since = harvest_core::read::Date { year: 2015, month: 1, day: 1 };
    let mut many = vec![];
    for i in 0..1_000 {
        let [a, b, c, d] = [0, 1, 2, 3].map(|k| charges[i * 4 + k].clone());
        let not_from = vec![accounts[0].clone()];
        many.push(Decision::Always(a, Always { used: AlwaysUse::Personal(None), since }));
        many.push(Decision::NotJoined(b, c));
        many.push(Decision::PaidFrom(PaidFrom { about: Err(d), through: None, to: vec![], not_from }));
    }
    let many: Vec<Answer> = many.into_iter().map(|decision| Answer { decision, reason: None }).collect();
    for click in many.chunks(LINES) {
        w.answers(click);
    }
    let said = timed("answers(), 3,000 of them", 2, 20, |_| {
        let found = w.model.answers().expect("reads");
        assert_eq!(found.rules.len() + found.not_joined.len() + found.paid_from.len(), 3_000);
    });

    let within = |f: &Figures, ms: u64| f.p95.as_secs_f64() * 1_000.0 <= ms as f64 * factor();
    let over: Vec<&str> = [
        (within(&answer, 14), "one answer, 14 ms"),
        (within(&pairing, 25), "a pairing click, 25 ms"),
        (within(&undo, 25), "an undo of a pairing, 25 ms"),
        (within(&statement, 60), "a statement, 60 ms"),
        (within(&report, 600), "a report, 600 ms"),
        (within(&removal, 60), "taking one out, 60 ms"),
        (within(&whole, 4_000), "check::all, 4 s"),
        (within(&grouped, 1_500), "a click filing 300, 1.5 s"),
        (within(&said, 20), "answers(), 20 ms"),
    ]
    .into_iter()
    .filter(|c| !c.0)
    .map(|c| c.1)
    .collect();
    assert!(over.is_empty(), "over budget: {over:?}");
}

/// What intake asks of the worker, at 12,000 charges and 400 documents.
#[test]
#[ignore = "release only: builds 12,000 charges"]
fn listing_at_400_documents() {
    let mut w = World::new();
    records_of_years(&mut w);
    let held = w.model.documents().len();
    for n in held..400 {
        let built = store_change(&w.model, &file_number(20_000 + n), &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
        w.commit(built);
    }
    assert_eq!(w.model.documents().len(), 400);
    let mut over = vec![];
    let mut limit = |what: String, f: Figures, ms: u64| {
        if f.p95.as_secs_f64() * 1_000.0 > ms as f64 * factor() {
            over.push(format!("{what}, {ms} ms"));
        }
    };
    // On the hosted Windows machine: 1 s, 50 ms for a part, 200 ms for one with yearly reports.
    let all = timed("documents()", 1, 20, |_| assert_eq!(w.model.documents().len(), 400));
    limit("documents()".into(), all, 275);
    timed("queue()", 1, 20, |_| assert_eq!(w.model.queue().len(), 400));
    // The list for the page takes the worker a part at a time.
    let ids: Vec<_> = w.model.queue().into_iter().map(|d| d.id).collect();
    for (n, part) in ids.chunks(40).enumerate() {
        let what = format!("rows_of() part {n}");
        let reports = w.model.rows_of(part).iter().any(|row| row.lines as usize > LINES);
        let figures = timed(&what, 1, 20, |_| assert_eq!(w.model.rows_of(part).len(), part.len()));
        // The same code took 46 to 58 ms on the hosted machine from one run to the next.
        limit(what, figures, if reports { 90 } else { 18 });
    }
    timed("not_answered()", 1, 20, |_| assert!(w.model.not_answered().is_empty()));
    assert!(over.is_empty(), "over budget: {over:?}");
}

/// W2 section 11: what the ledger reads at the start.
#[test]
#[ignore = "release only: builds 12,000 charges"]
fn the_ledger_starts_within_budget() {
    let mut w = World::new();
    records_of_years(&mut w);
    let World { dir: _dir, model, .. } = w;
    let start = Instant::now();
    let books = harvest_core::file::ledger::Books::open(model, harvest_core::read::Date { year: 2026, month: 3, day: 1 }).expect("opens");
    let took = start.elapsed();
    assert!(!books.ledger().year(2015).expect("a year").places.is_empty());
    println!("the start read and the ledger: {:.0} ms", took.as_secs_f64() * 1_000.0);
    let factor = if std::env::var_os("CI").is_some() { 3.6 } else { 1.0 };
    assert!(took.as_secs_f64() <= 1.5 * factor, "{took:?}");
}

/// W2 Part D: a paper is taken in while he waits for the screen, its ledger with it.
#[test]
#[ignore = "release only: builds 12,000 charges"]
fn one_more_statement_with_its_ledger() {
    let mut w = World::new();
    records_of_years(&mut w);
    let World { dir: _dir, model, mut mint } = w;
    let today = harvest_core::read::Date { year: 2026, month: 3, day: 1 };
    let mut books = harvest_core::file::ledger::Books::open(model, today).expect("opens");
    let left_out: Vec<(usize, Reading)> = (0..CARDS)
        .flat_map(|c| LEFT_OUT.map(move |i| (c * MONTHS + i, statement(c, i))))
        .collect();
    let taken = timed("a statement taken in, ledger included", 1, left_out.len() - 1, |i| {
        let (n, reading) = &left_out[i];
        let intake = Intake { file: file_number(*n), reading, account: Account::ByRule, pairs: &[], accepted: None, click: None };
        let cx = &mut Context { now: NOW, mint: &mut mint };
        let built = statement_change(&books, &intake, cx).expect("builds").expect("new");
        books.commit(built).expect("commits");
    });
    assert!(taken.p95.as_secs_f64() * 1_000.0 <= 300.0 * factor(), "over 300 ms: {:?}", taken.p95);
}
