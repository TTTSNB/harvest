//! The timings of `preview` and `accept` (W3-screens "Speed"): 12,000 payments in 8 accounts. Release build, started by
//! hand on the hosted Windows runner, whose figures the budgets are:
//! `cargo test --release -p harvest-app -- --ignored --nocapture speed_tests`.
use super::*;
use crate::intake::{common, fixture::Home};
use harvest_core::{
    file::ledger::Books,
    model::{self, Account, Answer, Context, Decision, Filing, Intake, Random, Use},
    read::Reading,
};
use std::time::{Duration, Instant};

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

/// The payments of one of his own years, about.
const HIS_YEAR: usize = 1_000;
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

fn statement_of(card: usize, index: usize, lines_in: usize) -> Reading {
    let (year, m) = month(index);
    let opening = if m == 1 { (year - 1, 12, 20) } else { (year, m - 1, 20) };
    let lines: Vec<common::Ln> = (0..lines_in)
        .map(|i| {
            let cents = 100 + ((card * 977 + index * 131 + i * 37) % 4_000) as i64;
            let text = shop_name((card * 15 + i * 3 + index) % 120);
            common::Ln { description: vec![text], ..common::on(cents, (year, m, 1 + (i % 19) as u8)) }
        })
        .collect();
    common::card(&format!("{}", 1111 * (card + 1)), Some(opening), (year, m, 20), &lines)
}

fn commit(books: &mut Books, built: harvest_core::model::Built) { books.commit(built).expect("commits"); }

fn records() -> Home { records_of(MONTHS, LINES) }

/// `months` of 8 cards, each statement of `lines` payments.
fn records_of(months: usize, lines: usize) -> Home {
    let home = Home::new();
    home.look(|books| {
        for index in 0..months {
            for card in 0..CARDS {
                let mut mint = Random;
                let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
                let n = index * CARDS + card;
                let mut file = common::file(0, "statement.pdf");
                file.sha256[..8].copy_from_slice(&(n as u64 + 1).to_be_bytes());
                let reading = statement_of(card, index, lines);
                // The first statement of a card opens its account.
                let account = if index == 0 { Account::New } else { Account::ByRule };
                let intake = Intake { file, reading: &reading, account, pairs: &[], accepted: None, click: None };
                let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
                commit(books, built);
            }
        }
    });
    home
}

fn stored(books: &mut Books, ask: &Ask) -> Option<String> { sorted(books, 2025, ask) }

fn sorted(books: &mut Books, year: i32, ask: &Ask) -> Option<String> {
    match change(books, ask, Some(year), None, NOW) {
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
        // Set up as if he were sorting 2023, where all that he files lies: nothing is asked first.
        sorted(books, 2023, &Ask::Own { accounts: accounts.into_iter().map(owns).collect() });
        let ask = Ask::Category { name: "Supplies".to_owned(), kind: "expense".to_owned() };
        let Done::Stored { id: Some(supplies), .. } = change(books, &ask, Some(2025), None, NOW) else { panic!("made") };
        // Each shop filed once, so that the rest of it is suggested.
        let mut first = std::collections::BTreeMap::new();
        for row in books.ledger().rows(2023) {
            first.entry(row.texts.first().cloned()).or_insert_with(|| row.id.as_str().to_owned());
        }
        let used = |n: usize| Used {
            used: if n.is_multiple_of(2) { "business" } else { "personal" }.to_owned(),
            category: n.is_multiple_of(2).then(|| supplies.clone()),
            to: Vec::new(),
        };
        let shops: Vec<String> = first.into_values().collect();
        for n in [0, 1] {
            let charges = shops.iter().skip(n).step_by(2).cloned().collect();
            sorted(books, 2023, &Ask::File { charges, used: used(n), payee: None, offered: false });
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
            ("would", would_took, 150),
            ("year", year_took, 60),
            ("a click until the note stands", click_took, 600),
            ("accept of 300 until the note stands", times[9], 2_000),
        ]);
        assert!(over.is_empty(), "over budget: {over:?}");
    });
}

/// One payment's page: 100 ms (W3 "Speed"). Every tenth payment of the year, each filed once.
#[test]
#[ignore = "a timing: run in release"]
fn a_detail_within_budget() {
    let home = records();
    home.look(|books| {
        let ids: Vec<String> = books.ledger().rows(2025).iter().step_by(10).map(|r| r.id.as_str().to_owned()).collect();
        let used = Used { used: "personal".to_owned(), category: None, to: Vec::new() };
        sorted(books, 2025, &Ask::File { charges: ids.clone(), used, payee: None, offered: false });
        let missing = std::collections::HashSet::new();
        let took = p95("detail", ids.len().min(200), |i| {
            let found = detail(books, &ids[i], &missing).expect("the detail");
            assert_eq!((found.files.len(), found.history.len()), (1, 1));
        });
        assert_eq!(over(&[("detail", took, 100)]), Vec::<String>::new());
    });
}

/// `todo`, with the question about each account and what it decides about, and `answers`, with
/// all of 12,000 payments in one year (2023): the budgets of `todo` (300 ms) and `year` (60 ms).
#[test]
#[ignore = "a timing: run in release"]
fn a_todo_of_one_year_of_12000_payments_within_budget() {
    // 12 months of 8 cards, 126 payments on each statement: 12,096 in 2023.
    let home = records_of(12, 126);
    home.look(|books| {
        println!("speed: {} payments of 2023 in {CARDS} accounts", books.ledger().rows(2023).len());
        let asked = todo(books, 2023).expect("a list");
        let with_counts = asked.first.iter().filter(|i| !i.per_year.is_empty()).count();
        println!("speed: {with_counts} questions with counts");
        let todo_took = p95("todo, 12,000 in one year", 20, |_| drop(todo(books, 2023).expect("a list")));
        let year_took = p95("year, 12,000 in one year", 20, |_| drop(year(books, 2023).expect("a year")));
        let accounts: Vec<String> = year(books, 2023).expect("a year").accounts.into_iter().map(|a| a.id).collect();
        let owns = |account| Owns { account, card: None, choice: "both".to_owned(), name: None };
        sorted(books, 2023, &Ask::Own { accounts: accounts.into_iter().map(owns).collect() });
        let answers_took = p95("answers, 8 owners", 20, |_| drop(answers(books).expect("answers")));
        // The records' part of "the rows show": the page's part is measured by `app/smoke/walk.mjs`
        // and the two together are 1 s (docs/measurements/sorting-screens.md).
        let found = transactions(books, 2023).expect("lists");
        assert!(found.len() >= 12_000, "{} payments", found.len());
        let transactions_took = p95("transactions, 12,000 in one year", 20, |_| drop(transactions(books, 2023).expect("lists")));
        assert_eq!(
            over(&[("todo", todo_took, 300), ("year", year_took, 60), ("answers", answers_took, 300), ("transactions", transactions_took, 1_000)]),
            Vec::<String>::new()
        );
    });
}

/// Changing the year until Needs review can show (700 ms): the records' part, which is the list of
/// work and the year's figures of the year he moves to. 12,000 payments over three years in 8 accounts.
/// The page's part is measured by `app/smoke/walk.mjs`.
#[test]
#[ignore = "a timing: run in release"]
fn changing_the_year_within_budget() {
    let home = records();
    home.look(|books| {
        let accounts: Vec<String> = year(books, 2025).expect("a year").accounts.into_iter().map(|a| a.id).collect();
        let owns = |account| Owns { account, card: None, choice: "both".to_owned(), name: None };
        sorted(books, 2023, &Ask::Own { accounts: accounts.into_iter().map(owns).collect() });
        // Each run moves to the next of the three years, as the year box does.
        let took = p95("a change of year: todo and year", 21, |i| {
            let to = 2023 + (i % 3) as i32;
            drop(todo(books, to).expect("a list"));
            drop(year(books, to).expect("a year"));
        });
        assert_eq!(over(&[("changing the year", took, 700)]), Vec::<String>::new());
    });
}

/// What his workbooks cost the records thread (W2-workbooks section 7): 12,000 payments on eight
/// personal cards and four workbooks of 1,500 rows each. His clicks wait for `past_due`, for the
/// reader's step for one year (it asks, builds and commits), for `past()` (read after every click:
/// no figures, 100 ms) and for `past_year` (the figures of one year, read when he opens that question.
/// It is a preview of moving all its payments at once, so 2 s, as for `accept`). The reader's step is
/// one turn for each year, after his workbooks were read or a paper came in, never on a click, and gives
/// way to a click that is waiting: 2 s for a year of 4,000 payments (it was 1 s until 2026-12-25, when the
/// maintainer raised it: one year is one change, which one Undo takes back), and 1 s for a year of his size.
#[test]
#[ignore = "a timing: run in release"]
fn his_workbooks_within_budget() {
    use harvest_core::{
        kind,
        model::{ids::DocumentId, Refused},
        money::Money,
        read::book::{Book, Outcome, PastRow, Sheet, Shape, Sort},
        rows::Region,
    };
    use std::{collections::BTreeSet, sync::Arc};
    let home = records();
    home.look(|books| {
        let accounts: Vec<String> = year(books, 2025).expect("a year").accounts.into_iter().map(|a| a.id).collect();
        let owns = |account| Owns { account, card: None, choice: "personal".to_owned(), name: None };
        sorted(books, 2023, &Ask::Own { accounts: accounts.into_iter().map(owns).collect() });
        // Four workbooks of past years, each of 1,500 rows at the shops of the papers.
        let mut documents = Vec::new();
        for n in 0..4u8 {
            let rows: Vec<PastRow> = (0..1_500usize)
                .map(|i| PastRow {
                    at: Region { page: 1, left: 2, top: i as i32 + 1, right: 3, bottom: i as i32 + 2 },
                    name: Some(shop_name((i * 7 + n as usize) % 120)),
                    day: None,
                    day_text: None,
                    paid_with: vec![],
                    heading: "Goods".to_owned(),
                    amount: Money::from_cents(100 + i as i64),
                    times: 1,
                    sort: Sort::Payment,
                })
                .collect();
            let sheet = Sheet { number: 1, name: "Costs".into(), shape: Shape::Columns, rows, totals: vec![], outside: vec![] };
            let name = format!("costs {}.xlsx", 2019 + i32::from(n));
            let file = model::File { sha256: [200 + n; 32], name: &name, bytes: 10, media_type: kind::WORKBOOK, pages: None };
            let mut mint = Random;
            let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
            let built = model::refused_change(books, &file, Refused::Book(Outcome::Past), &mut cx).expect("builds").expect("new");
            commit(books, built);
            let id = DocumentId::of(&[200 + n; 32]);
            books.set_book(id.clone(), Some(Arc::new(Book { outcome: Outcome::Past, sheets: vec![sheet] }))).expect("set");
            documents.push((id.as_str().to_owned(), 2019 + i32::from(n)));
        }
        let said = documents.iter().map(|(document, y)| BookChoice { document: document.clone(), year: Some(*y) }).collect();
        assert!(matches!(change(books, &Ask::ChooseBooks { books: said, last: vec![] }, None, None, NOW), Done::Stored { .. }));
        let goods = HeadingChoice { heading: "GOODS".to_owned(), to: Some(Meaning::New("Goods".to_owned())) };
        assert!(matches!(change(books, &Ask::SetHeadings { headings: vec![goods] }, None, None, NOW), Done::Stored { .. }));
        // He has begun 2025: it is asked about, so `past` works out its figures.
        let one = books.ledger().rows(2025)[0].id.as_str().to_owned();
        sorted(books, 2025, &Ask::File { charges: vec![one], used: Used { used: "personal".to_owned(), category: None, to: Vec::new() }, payee: None, offered: false });

        let due = books.past_due(&BTreeSet::new()).expect("reads");
        println!("speed: due in {} years, {} payments", due.len(), due.iter().map(|d| d.charges.len()).sum::<usize>());
        let due_took = p95("past_due", 5, |_| drop(books.past_due(&BTreeSet::new()).expect("reads")));
        let asked = BTreeSet::from([2025]);
        let past_took = p95("past", 5, |_| assert!(!past(books, 0, &asked).expect("reads").again.is_empty()));
        let year_took = p95("past_year", 5, |_| assert!(past_year(books, 0, &asked, 2025).expect("reads").is_some()));
        // The reader's whole step for one year: it asks, builds and commits. A year can be moved once.
        let others: Vec<_> = due.into_iter().filter(|d| d.year != 2025).collect();
        let mut step = |year: i32, most: usize| {
            let due = books.past_due(&BTreeSet::new()).expect("reads");
            let found = due.iter().find(|d| d.year == year).expect("still due");
            let charges = &found.charges[..found.charges.len().min(most)];
            let mut mint = Random;
            let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
            let built = model::past_due_change(books, charges, &mut cx).expect("builds");
            commit(books, built);
            charges.len()
        };
        // A whole year of this house, four times his own; and then a year of his own size, among the same 12,000.
        assert!(others[0].charges.len() >= 3_900 && others[1].charges.len() >= 3 * HIS_YEAR, "{} and {} payments", others[0].charges.len(), others[1].charges.len());
        let step_took = p95("the reader's step for one year", 1, |_| assert!(step(others[0].year, usize::MAX) >= 3_900));
        let his_took = p95("the reader's step for a year of his size", 3, |_| assert_eq!(step(others[1].year, HIS_YEAR), HIS_YEAR));
        assert_eq!(over(&[("past_due", due_took, 300), ("past", past_took, 100), ("past_year", year_took, 2_000), ("the reader's step", step_took, 2_000), ("the reader's step, his size", his_took, 1_000)]), Vec::<String>::new());
    });
}
