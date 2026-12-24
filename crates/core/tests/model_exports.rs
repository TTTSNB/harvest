//! W1-exports Part B: exports of apps, a bank and a card filed beside statements. Every value is invented.
mod common;
use common::*;
use harvest_core::{
    model::{check, ids::*, vocab, *},
    pdf::Engine,
    read::{printed, read, read_table, Cell, Kind, Method, Proof, Reading},
    table,
};
use harvest_synth::table::{card_family, fed_app, make_table, split, TableFlaw, TablePlan, TableShape, TableTrait};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

// ---- invented exports, by hand ----

#[derive(Clone, Copy)]
struct Row {
    day: (u8, u8),
    name: &'static str,
    kind: &'static str,
    status: &'static str,
    /// Money that leaves him is positive.
    cents: i64,
    id: &'static str,
}

fn paid(day: (u8, u8), cents: i64, id: &'static str) -> Row {
    Row { day, name: "Invented Shop", kind: "General Payment", status: "Completed", cents, id }
}
impl Row {
    fn pending(self) -> Row {
        Row { status: "Pending", ..self }
    }
    fn hold(self) -> Row {
        Row { kind: "Account Hold for Open Authorization", ..self }
    }
    fn transfer(self) -> Row {
        Row { kind: "General Card Deposit", name: "", ..self }
    }
}

fn plain(cents: i64) -> String {
    format!("{}{}.{:02}", if cents < 0 { "-" } else { "" }, cents.abs() / 100, cents.abs() % 100)
}

/// A running export of the year 2025; the app holds 9,000.00 before its first row.
fn running(rows: &[Row]) -> Reading {
    let mut held = 900_000;
    let mut text = "Date,Time,TimeZone,Name,Type,Status,Currency,Amount,Balance,Transaction ID\n".to_owned();
    for r in rows {
        held -= r.cents;
        text += &format!("{:02}/{:02}/2025,09:00:00,PST,{},{},{},USD,{},{},{}\n", r.day.0, r.day.1, r.name, r.kind, r.status, plain(-r.cents), plain(held), r.id);
    }
    read_table(text.as_bytes()).expect("the invented export reads")
}

/// A card's own list: (day of June, cents he spent).
fn card_list(rows: &[((u8, u8), i64)]) -> Reading {
    let mut text = "Transaction Date,Post Date,Description,Category,Type,Amount,Memo\n".to_owned();
    for ((m, d), cents) in rows {
        text += &format!("{m:02}/{d:02}/2025,{m:02}/{d:02}/2025,PRAIRIE GAS,Gas,Sale,{},\n", plain(-cents));
    }
    read_table(text.as_bytes()).expect("the invented list reads")
}

fn bank_list(rows: &[((u8, u8), i64)]) -> Reading {
    let mut text = "Transaction Date,Transaction Description,Amount\n".to_owned();
    for ((m, d), cents) in rows {
        text += &format!("2025-{m:02}-{d:02},INVENTED PAYEE,{}${}\n", if *cents > 0 { "- " } else { "+ " }, plain(cents.abs()));
    }
    read_table(text.as_bytes()).expect("the invented list reads")
}

fn june(lines: &[Ln]) -> Reading {
    card("1111", Some((2025, 5, 21)), (2025, 6, 20), lines)
}

// ---- filing ----

/// The figures he is shown of a list, which is his word when he gives it.
fn word(r: &Reading) -> Option<Listing> {
    let sum = |sign: i64| money(r.lines().iter().map(|l| l.amount.value.cents() * sign).filter(|c| *c > 0).sum());
    let rows = r.lines().len() as u32;
    Some(Listing { rows, out: sum(1), into: sum(-1), ends: [1, rows] })
}

fn try_file(w: &mut World, n: u8, reading: &Reading, account: Account, accepted: bool, pairs: &Pairs) -> Result<bool, BuildError> {
    let name = format!("file-{n}");
    let intake = Intake { file: file(n, &name), reading, account, pairs, accepted: accepted.then(|| word(reading)).flatten(), click: None };
    let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint })?;
    Ok(built.map(|b| w.commit(b)).is_some())
}

/// Files it with his word where a list needs it, choosing `other` where the account is asked.
fn put(w: &mut World, n: u8, reading: &Reading, other: Option<&AccountId>) -> Result<(), BuildError> {
    match try_file(w, n, reading, Account::ByRule, true, &[]) {
        Err(BuildError::WhichAccount(found)) => {
            let account = other.cloned().unwrap_or_else(|| found[0].clone());
            try_file(w, n, reading, Account::Existing(account), true, &[]).map(drop)
        }
        done => done.map(drop),
    }
}

#[track_caller]
fn filed(w: &mut World, n: u8, reading: &Reading) {
    let done = put(w, n, reading, None);
    assert!(done.is_ok(), "file {n} was not filed: {done:?}");
}

fn accounts(w: &World, n: u8) -> AccountId {
    let row = w.model.documents().into_iter().find(|d| d.id == doc(n)).expect("listed");
    row.account.expect("has an account")
}

fn doc_row(w: &World, n: u8) -> DocRow {
    w.model.documents().into_iter().find(|d| d.id == doc(n)).expect("listed")
}

/// (date, cents, kind) of every charge of 2025 that counts.
fn charges(w: &World) -> Vec<((u8, u8), i64, Kind)> {
    let mut out: Vec<_> = w.rows(2025).iter().filter(|r| r.held.is_none()).map(|r| ((r.date.month, r.date.day), r.amount.cents(), r.kind)).collect();
    out.sort_unstable();
    out
}

// ---- E12 ----

#[test]
fn exports_that_meet_within_a_day_keep_other_ids_apart() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "A2")]));
    filed(&mut w, 2, &running(&[paid((3, 5), 4_000, "B9"), paid((3, 9), 800, "B8")]));
    assert_eq!(charges(&w).iter().filter(|c| c.1 == 4_000).count(), 2);
    assert_eq!(charges(&w).len(), 4);
    w.settle();
}

#[test]
fn a_year_beside_months_and_the_same_export_taken_twice_count_once() {
    let rows = [paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "A2"), paid((4, 2), 900, "A3"), paid((5, 9), 800, "A4")];
    for order in [[0, 1, 2], [2, 1, 0]] {
        let parts = [running(&rows[..2]), running(&rows[2..]), running(&rows)];
        let mut w = World::new();
        for i in order {
            filed(&mut w, i as u8 + 1, &parts[i]);
        }
        assert_eq!(charges(&w).len(), 4);
        w.settle();
    }
    let mut w = World::new();
    filed(&mut w, 1, &running(&rows[..3]));
    filed(&mut w, 2, &running(&rows));
    assert_eq!(charges(&w).len(), 4);
    let row = doc_row(&w, 2);
    assert_eq!((row.lines, row.known, row.aside), (4, Some(3), 0));
    assert_eq!((row.method, row.proof), (Some(Method::Table), Some(Proof::Running)));
    w.settle();
}

#[test]
fn pending_and_its_final_row_are_one_charge_in_either_order() {
    let early = running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "A2").pending()]);
    let late = running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "A2"), paid((3, 9), 800, "A3")]);
    for first_is_early in [true, false] {
        let mut w = World::new();
        let (a, b) = if first_is_early { (&early, &late) } else { (&late, &early) };
        filed(&mut w, 1, a);
        filed(&mut w, 2, b);
        let found = charges(&w);
        assert_eq!(found.len(), 3);
        assert_eq!(found.iter().filter(|c| c.1 == 4_000).map(|c| c.2).collect::<Vec<_>>(), [Kind::Paid]);
        w.settle();
    }
}

#[test]
fn a_hold_that_is_gone_later_asks_nothing() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "H1").hold(), paid((3, 9), 800, "A3")]));
    filed(&mut w, 2, &running(&[paid((3, 1), 700, "A1"), paid((3, 9), 800, "A3")]));
    assert_eq!(charges(&w).len(), 3);
    w.settle();
}

#[test]
fn without_ids_a_payment_is_not_the_hold_of_the_earlier_export() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, ""), paid((3, 5), 4_000, "").hold(), paid((3, 9), 800, "")]));
    filed(&mut w, 2, &running(&[paid((3, 1), 700, ""), paid((3, 5), 4_000, ""), paid((3, 9), 800, "")]));
    let found = charges(&w);
    let forty: Vec<Kind> = found.iter().filter(|c| c.1 == 4_000).map(|c| c.2).collect();
    assert_eq!(forty, [Kind::Paid, Kind::Hold]);
    w.settle();
}

#[test]
fn a_transfer_and_a_payment_of_one_amount_stay_two() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, ""), paid((3, 5), 4_000, "").transfer()]));
    filed(&mut w, 2, &running(&[paid((3, 5), 4_000, ""), paid((3, 9), 800, "")]));
    let forty: Vec<Kind> = charges(&w).iter().filter(|c| c.1 == 4_000).map(|c| c.2).collect();
    assert_eq!(forty, [Kind::Paid, Kind::Transfer]);
    w.settle();
}

#[test]
fn a_final_row_leaves_the_pending_charge_to_the_pending_row() {
    let both = running(&[paid((3, 1), 700, ""), paid((3, 5), 4_000, "").pending(), paid((3, 5), 4_000, ""), paid((3, 9), 800, "")]);
    let one = running(&[paid((3, 1), 700, ""), paid((3, 5), 4_000, ""), paid((3, 9), 800, "")]);
    for first_is_both in [true, false] {
        let mut w = World::new();
        let (a, b) = if first_is_both { (&both, &one) } else { (&one, &both) };
        filed(&mut w, 1, a);
        filed(&mut w, 2, b);
        let forty: Vec<Kind> = charges(&w).iter().filter(|c| c.1 == 4_000).map(|c| c.2).collect();
        assert_eq!(forty, [Kind::Paid, Kind::Pending]);
        w.settle();
    }
}

#[test]
fn a_transfer_pending_then_completed_is_one_transfer() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "T1").transfer().pending()]));
    filed(&mut w, 2, &running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "T1").transfer()]));
    let forty: Vec<Kind> = charges(&w).iter().filter(|c| c.1 == 4_000).map(|c| c.2).collect();
    assert_eq!(forty, [Kind::Transfer]);
    w.settle();
}

#[test]
fn a_list_beside_its_statement() {
    let day = |d| (2025, 6, d);
    let statement = june(&[made(1_250, day(3)), made(1_250, day(3)), made(900, day(7)), made(500, day(9)), made(600, day(10))]);
    let mut w = World::new();
    filed(&mut w, 1, &statement);
    filed(&mut w, 2, &card_list(&[((6, 3), 1_250), ((6, 3), 1_250), ((6, 7), 900), ((6, 9), 500), ((6, 10), 600)]));
    assert_eq!(charges(&w).len(), 5, "two equal charges stay two");
    w.settle();
    // 13.00 where the statement has 12.50 on that day is asked about, in either order.
    let other = card_list(&[((6, 1), 100), ((6, 3), 1_250), ((6, 3), 1_300), ((6, 7), 900), ((6, 9), 500), ((6, 10), 600), ((6, 19), 100)]);
    for list_first in [false, true] {
        let mut w = World::new();
        let (a, b) = if list_first { (&other, &statement) } else { (&statement, &other) };
        filed(&mut w, 1, a);
        let account = accounts(&w, 1);
        let asked = try_file(&mut w, 2, b, Account::Existing(account), true, &[]);
        assert!(matches!(asked, Err(BuildError::ReportDisagrees(_))), "{asked:?}");
    }
}

// ---- E11 ----

fn engine() -> Engine {
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from).unwrap_or_else(|| {
        let (target, name) = if cfg!(windows) { ("x86_64-pc-windows-msvc", "pdfium.dll") } else { ("aarch64-apple-darwin", "libpdfium.dylib") };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    });
    Engine::load(&path).expect("the pinned library loads")
}

fn of_pdf(pdf: &[u8]) -> Reading {
    read(&engine().pages(pdf).expect("pages")).expect("it reads")
}

fn months(w: &World) -> BTreeMap<u8, (usize, i64)> {
    let mut out: BTreeMap<u8, (usize, i64)> = BTreeMap::new();
    for c in charges(w) {
        let month = out.entry(c.0 .0).or_default();
        month.0 += 1;
        month.1 += c.1;
    }
    out
}

/// E11 (G1c): statements, report and list of one card, in every order and each covering subset.
#[test]
fn overlap_counts_once() {
    for seed in [3, 4] {
        let family = card_family(2025, seed, 6);
        let statements: Vec<Reading> = family.statements.iter().map(|s| of_pdf(&s.pdf)).collect();
        let report = of_pdf(&family.report.pdf);
        let list = read_table(&family.list.csv).expect("the list reads");
        let mut expected = None;
        for order in [&[0][..], &[1], &[2], &[0, 1], &[1, 0], &[0, 2], &[2, 0], &[1, 2], &[2, 1], &[0, 1, 2], &[0, 2, 1], &[1, 0, 2], &[1, 2, 0], &[2, 0, 1], &[2, 1, 0]] {
            let mut w = World::new();
            let mut account = None;
            for paper in order {
                let papers: Vec<(u8, &Reading)> = match paper {
                    0 => statements.iter().enumerate().map(|(i, r)| (10 + i as u8, r)).collect(),
                    1 => vec![(1, &report)],
                    _ => vec![(2, &list)],
                };
                for (n, reading) in papers {
                    let done = put(&mut w, n, reading, account.as_ref());
                    assert!(done.is_ok(), "seed {seed}, order {order:?}, file {n}: {done:?}");
                    account.get_or_insert_with(|| accounts(&w, n));
                }
            }
            let got = months(&w);
            assert_eq!(*expected.get_or_insert(got.clone()), got, "seed {seed}, order {order:?}");
            w.settle();
        }
    }
}

/// E11: one running export cut by days.
#[test]
fn a_split_export_equals_the_whole() {
    for (seed, traits) in [(1, vec![]), (2, vec![TableTrait::NoId]), (3, vec![TableTrait::EqualRows]), (4, vec![TableTrait::NoId, TableTrait::EqualRows])] {
        let plan = TablePlan { shape: TableShape::AppRunning(41), seed, lines: 30, traits, flaws: vec![] };
        let whole = read_table(&make_table(&plan).csv).expect("whole");
        let mut w = World::new();
        filed(&mut w, 1, &whole);
        let expected = charges(&w);
        let cuts: &[&[[usize; 2]]] = &[&[[0, 3], [4, 9]], &[[0, 5], [3, 9]], &[[0, 2], [3, 6], [7, 9]], &[[0, 6], [2, 4], [5, 9]]];
        for cut in cuts {
            let parts: Vec<Reading> = split(&plan, cut).iter().map(|p| read_table(&p.csv).expect("a part")).collect();
            for reverse in [false, true] {
                let mut w = World::new();
                let mut order: Vec<usize> = (0..parts.len()).collect();
                if reverse {
                    order.reverse();
                }
                for i in &order {
                    filed(&mut w, *i as u8 + 1, &parts[*i]);
                }
                assert_eq!(charges(&w), expected, "seed {seed}, {cut:?}, {reverse}");
                w.settle();
            }
        }
    }
}

// ---- E13 ----

fn month_export(seed: u64, name: &str) -> Reading {
    let plan = TablePlan { shape: TableShape::AppMonth(22), seed, lines: 6, traits: vec![], flaws: vec![] };
    let text = String::from_utf8(make_table(&plan).csv).expect("text").replace("pat-sample-7", name);
    read_table(text.as_bytes()).expect("reads")
}

#[track_caller]
fn asked(w: &mut World, n: u8, reading: &Reading, candidates: usize) {
    let found = try_file(w, n, reading, Account::ByRule, true, &[]);
    assert!(matches!(&found, Err(BuildError::WhichAccount(a)) if a.len() == candidates), "{found:?}");
}

#[test]
fn accounts_of_exports() {
    let mut w = World::new();
    assert!(try_file(&mut w, 1, &month_export(1, "pat-sample-7"), Account::ByRule, false, &[]).expect("new, no question"));
    assert!(try_file(&mut w, 2, &month_export(2, "pat-sample-7"), Account::ByRule, false, &[]).expect("by the name"));
    assert_eq!(accounts(&w, 1), accounts(&w, 2));
    asked(&mut w, 3, &month_export(3, "kim-invented"), 1);
    // A first bank list is a new account; a second is asked about, with one candidate.
    filed(&mut w, 4, &bank_list(&[((3, 1), 100), ((3, 2), 200)]));
    asked(&mut w, 5, &bank_list(&[((4, 1), 300)]), 1);
    w.settle();
}

#[test]
fn a_card_list_goes_to_its_card_by_rule_only_on_enough_pairs() {
    let day = |d| (2025, 6, d);
    let card_lines = [made(1_250, day(3)), made(900, day(7)), made(500, day(9)), made(600, day(10))];
    let three = card_list(&[((6, 3), 1_250), ((6, 7), 900), ((6, 9), 500), ((6, 10), 4_444)]);
    let mut w = World::new();
    filed(&mut w, 1, &june(&card_lines));
    asked(&mut w, 2, &card_list(&[((8, 3), 1_250), ((8, 7), 900)]), 1); // no shared day
    asked(&mut w, 2, &card_list(&[((6, 3), 1_250), ((6, 7), 900)]), 1); // two pairs
    asked(&mut w, 2, &card_list(&[((6, 3), 1_250), ((6, 7), 900), ((6, 9), 500), ((6, 10), 1), ((6, 11), 2)]), 1); // 3 of 5
    // 3 of 4: by rule, and said so. The fourth is asked about by the disagreement rule.
    let found = try_file(&mut w, 2, &card_list(&[((6, 3), 1_250), ((6, 7), 900), ((6, 9), 500)]), Account::ByRule, true, &[]);
    assert!(matches!(found, Ok(true)), "{found:?}");
    assert_eq!(accounts(&w, 2), accounts(&w, 1));
    assert!(w.export().contains(&format!("<{}> \"rule\"", vocab::BY)), "the choice says it was a rule");
    w.settle();
    drop(three);

    // Undone: out, and not taken by rule again.
    let list = card_list(&[((6, 3), 1_250), ((6, 7), 900), ((6, 9), 500)]);
    let mut w = World::new();
    filed(&mut w, 1, &june(&card_lines));
    let intake = Intake { file: file(2, "file-2"), reading: &list, account: Account::ByRule, pairs: &[], accepted: word(&list), click: None };
    let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("files").expect("new");
    let click = built.click().cloned().expect("a click");
    w.commit(built);
    let undo = w.try_undo(Undo::Click(&click)).expect("undoes");
    w.commit(undo);
    assert!(matches!(w.model.document(&doc(2)), Ok(State::Out(_))));
    asked(&mut w, 2, &list, 1);
    w.settle();

    // A pair on a second card.
    let mut w = World::new();
    filed(&mut w, 1, &june(&card_lines));
    let second = card("2222", Some((2025, 5, 21)), (2025, 6, 20), &[made(900, day(7))]);
    try_file(&mut w, 3, &second, Account::New, false, &[]).expect("a second card");
    asked(&mut w, 2, &list, 2);
}

#[test]
fn a_list_that_looks_like_another_account_is_asked() {
    let day = |d| (2025, 6, d);
    let lines = [made(1_250, day(3)), made(900, day(7)), made(500, day(9))];
    let list = card_list(&[((6, 3), 1_250), ((6, 7), 900), ((6, 9), 500)]);
    // Read in full or only where enough lines can match, the answer is the same.
    for slow in [false, true] {
        let mut w = World::new();
        if slow {
            w.model.pretend_slow_lookups();
        }
        filed(&mut w, 1, &june(&lines));
        // A bank account that shows the same three payments: not kin, and still in the way.
        filed(&mut w, 3, &bank_list(&[((6, 3), 1_250), ((6, 7), 900), ((6, 9), 500)]));
        asked(&mut w, 2, &list, 1);
        // One that shares a single equal line among others is not.
        let mut w = World::new();
        if slow {
            w.model.pretend_slow_lookups();
        }
        filed(&mut w, 1, &june(&lines));
        filed(&mut w, 3, &bank_list(&[((6, 3), 1_250), ((6, 7), 1), ((6, 9), 2)]));
        let done = try_file(&mut w, 2, &list, Account::ByRule, true, &[]);
        assert!(matches!(done, Ok(true)), "{done:?}");
        assert_eq!(accounts(&w, 2), accounts(&w, 1));
    }
}

#[test]
fn a_new_card_is_not_asked_about_because_of_an_app() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1")]));
    filed(&mut w, 2, &bank_list(&[((3, 1), 100)]));
    let done = try_file(&mut w, 3, &june(&[on(100, (2025, 6, 3))]), Account::ByRule, false, &[]);
    assert!(matches!(done, Ok(true)), "{done:?}");
    assert_ne!(accounts(&w, 3), accounts(&w, 1));
    w.settle();
}

#[test]
fn he_says_a_file_is_not_from_an_account() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1")]));
    filed(&mut w, 2, &june(&[on(100, (2025, 6, 3))]));
    let (own, other) = (accounts(&w, 1), accounts(&w, 2));
    let not = |a: &AccountId| Answer { decision: Decision::NotAccount(doc(1), a.clone()), reason: None };
    assert_eq!(w.try_answers(&[not(&own)]).err(), Some(BuildError::OwnAccount));
    let built = w.try_answers(&[not(&other)]);
    assert!(built.is_ok(), "{:?}", built.as_ref().err());
    w.commit(built.unwrap());
    w.settle();
}

#[test]
fn a_rule_never_chooses_an_account_he_denied() {
    let day = |d| (2025, 6, d);
    let list = card_list(&[((6, 3), 1_250), ((6, 7), 900), ((6, 9), 500)]);
    let mut w = World::new();
    filed(&mut w, 1, &june(&[made(1_250, day(3)), made(900, day(7)), made(500, day(9))]));
    let account = accounts(&w, 1);
    // Stored, then denied, then filed: asked, although three lines pair.
    let stored = store_change(&w.model, &file(2, "file-2"), &mut Context { now: NOW, mint: &mut w.mint }).expect("stores").expect("new");
    w.commit(stored);
    w.answers(&[Answer { decision: Decision::NotAccount(doc(2), account), reason: None }]);
    asked(&mut w, 2, &list, 1);
    w.settle();
}

#[test]
fn files_move_to_another_account_in_one_click() {
    let rows = [paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "A2"), paid((3, 9), 800, "A3")];
    let (a, b) = (running(&rows), running(&rows[1..]));
    let other = running(&[paid((5, 1), 111, "Z1")]);
    let mut w = World::new();
    filed(&mut w, 3, &other);
    let to = accounts(&w, 3);
    try_file(&mut w, 1, &a, Account::New, true, &[]).ok();
    let from = accounts(&w, 1);
    try_file(&mut w, 2, &b, Account::Existing(from.clone()), true, &[]).ok();
    let before = charges(&w);
    let intakes: Vec<Intake> = [(1, &a), (2, &b)]
        .into_iter()
        .map(|(n, r)| Intake { file: file(n, "moved"), reading: r, account: Account::ByRule, pairs: &[], accepted: word(r), click: None })
        .collect();
    let built = move_change(&w.model, &intakes, &to, &mut Context { now: NOW, mint: &mut w.mint });
    assert!(built.is_ok(), "{:?}", built.as_ref().err());
    let built = built.unwrap();
    let click = built.click().cloned().expect("a click");
    w.commit(built);
    assert_eq!((accounts(&w, 1), accounts(&w, 2)), (to.clone(), to.clone()));
    assert_eq!(charges(&w), before, "no charge is parted, lost or doubled");
    w.settle();
    let undo = w.try_undo(Undo::Click(&click)).expect("one undo");
    w.commit(undo);
    assert_eq!((accounts(&w, 1), accounts(&w, 2), charges(&w)), (from.clone(), from, before));
    w.settle();
}

// ---- E14 ----

#[test]
fn a_list_waits_for_his_word() {
    let list = bank_list(&[((3, 9), 4_050), ((3, 2), -900), ((3, 1), 100)]);
    let mut w = World::new();
    let before = w.export();
    let waiting = try_file(&mut w, 1, &list, Account::ByRule, false, &[]);
    let Err(BuildError::NotProven(shown)) = waiting else { panic!("{waiting:?}") };
    assert_eq!((shown.rows, shown.out.cents(), shown.into.cents(), shown.ends), (3, 4_150, 900, [3, 1]));
    assert_eq!(w.export(), before);
    let intake = Intake { file: file(1, "file-1"), reading: &list, account: Account::ByRule, pairs: &[], accepted: word(&list), click: None };
    let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("files").expect("new");
    let click = built.click().cloned().expect("a click");
    w.commit(built);
    let counted = charges(&w);
    assert_eq!(counted.len(), 3);
    w.settle();
    let undo = w.try_undo(Undo::Click(&click)).expect("undoes");
    let undone = undo.click().cloned().expect("a click");
    w.commit(undo);
    assert!(charges(&w).is_empty());
    let redo = w.try_undo(Undo::Click(&undone)).expect("redoes");
    w.commit(redo);
    assert_eq!(charges(&w), counted);
    w.settle();
    // A newer reader that finds the same figures is not asked about.
    w.model.pretend_reader_version(harvest_core::read::VERSION + 1);
    assert!(try_file(&mut w, 1, &list, Account::ByRule, false, &[]).expect("no question"));
    assert_eq!(charges(&w), counted);
    // With other figures the old reading stays until he answers.
    w.model.pretend_reader_version(harvest_core::read::VERSION + 2);
    let other = bank_list(&[((3, 9), 4_050), ((3, 2), -900), ((3, 1), 101)]);
    assert!(matches!(try_file(&mut w, 1, &other, Account::ByRule, false, &[]), Err(BuildError::NotProven(_))));
    assert_eq!(charges(&w), counted);
    let intake = Intake { file: file(1, "file-1"), reading: &other, account: Account::ByRule, pairs: &[], accepted: word(&other), click: None };
    let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("files").expect("new");
    let click = built.click().cloned().expect("a click");
    w.commit(built);
    assert!(charges(&w).iter().any(|c| c.1 == 101));
    w.settle();
    let undo = w.try_undo(Undo::Click(&click)).expect("undoes");
    w.commit(undo);
    assert_eq!(charges(&w), counted, "the old reading again");
    w.settle();
}

#[test]
fn one_click_over_several_files() {
    let (a, b) = (bank_list(&[((3, 1), 100)]), card_list(&[((4, 1), 200)]));
    let mut w = World::new();
    let click = ClickId::parse(&format!("{}k/{}", vocab::ID, "ab".repeat(16))).expect("a click");
    for (n, r) in [(1, &a), (2, &b)] {
        let intake = Intake { file: file(n, "x"), reading: r, account: Account::New, pairs: &[], accepted: word(r), click: Some(&click) };
        let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint });
        assert!(built.is_ok(), "{:?}", built.as_ref().err());
        let built = built.unwrap().expect("new");
        assert_eq!(built.click(), Some(&click));
        w.commit(built);
    }
    let undo = w.try_undo(Undo::Click(&click)).expect("one undo");
    w.commit(undo);
    assert!(charges(&w).is_empty());
    w.settle();
}

// ---- E15 ----

#[test]
fn kinds_that_do_not_ask() {
    let rows = [
        paid((3, 1), 700, "A1"),
        paid((3, 2), 4_000, "T1").transfer(),
        paid((3, 3), 300, "H1").hold(),
        paid((3, 4), 500, "P1").pending(),
        paid((3, 4), 250, "T2").transfer().pending(),
        paid((3, 5), -900, "R1"),
    ];
    let mut w = World::new();
    filed(&mut w, 1, &running(&rows));
    let totals = w.model.year_totals(2025).expect("totals");
    let slot = |k| totals.get(&Slot::NotFiled(k)).map(|t| (t.0, t.1.cents()));
    assert_eq!(slot(Kind::Paid), Some((1, 700)));
    assert_eq!(slot(Kind::Received), Some((1, -900)));
    assert_eq!(slot(Kind::Transfer), Some((2, 4_250)));
    assert_eq!(slot(Kind::Hold), Some((1, 300)));
    assert_eq!(slot(Kind::Pending), Some((1, 500)));
    assert_eq!(totals.values().map(|t| t.1.cents()).sum::<i64>(), 700 + 4_000 + 300 + 500 + 250 - 900);
    assert_eq!(doc_row(&w, 1).pending, Some(1));
    // He files it: nothing is left pending.
    let tx = w.id(2025, 500);
    let built = w.answer(Decision::File(tx, Filing::Whole(Use::Personal)));
    assert_eq!(doc_row(&w, 1).pending, Some(0));
    w.undo(&built);
    assert_eq!(doc_row(&w, 1).pending, Some(1));
    // A later file shows it final.
    filed(&mut w, 2, &running(&[paid((3, 1), 700, "A1"), paid((3, 4), 500, "P1"), paid((3, 9), 100, "A9")]));
    assert_eq!((doc_row(&w, 1).pending, doc_row(&w, 2).pending), (Some(0), Some(0)));
    w.settle();
}

#[test]
fn a_final_row_with_the_same_id_and_another_amount_ends_the_wait() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1"), paid((3, 4), 500, "P1").pending()]));
    let later = running(&[paid((3, 1), 700, "A1"), paid((3, 4), 550, "P1"), paid((3, 9), 100, "A9")]);
    let account = accounts(&w, 1);
    // Another amount: he is asked, and says it is a charge of its own.
    let asked = try_file(&mut w, 2, &later, Account::Existing(account.clone()), true, &[]);
    assert!(matches!(asked, Err(BuildError::ReportDisagrees(_))), "{asked:?}");
    let own = [(Which::Line(2), Pair::Own)];
    try_file(&mut w, 2, &later, Account::Existing(account), true, &own).expect("filed");
    assert_eq!(doc_row(&w, 1).pending, Some(0));
    w.settle();
}

// ---- E17 ----

/// E17 (G5): every amount leads to its cell, and the cell reads back as the amount.
#[test]
fn every_amount_leads_to_its_cell() {
    use TableShape::{AppList, AppMonth, AppRunning, BankList, CardList, PayList};
    let shapes = [AppMonth(19), AppMonth(22), AppRunning(10), AppRunning(15), AppRunning(41), AppList, BankList, CardList, PayList];
    for shape in shapes {
        for seed in 1..6 {
            let traits = [TableTrait::Fee, TableTrait::PaidByBank, TableTrait::Pending, TableTrait::ZeroRow, TableTrait::YearTurn]
                .into_iter()
                .filter(|t| harvest_synth::table::fits_trait(shape, *t))
                .collect();
            let made = make_table(&TablePlan { shape, seed, lines: 7, traits, flaws: vec![] });
            let reading = read_table(&made.csv).expect("reads");
            let records = table::rows(&made.csv).expect("rows");
            let mut w = World::new();
            filed(&mut w, 1, &reading);
            let mut seen = 0;
            for year in [2024, 2025] {
                for row in w.rows(year) {
                    let Ok(Source::Cell { row: at, column, text, .. }) = w.model.trace(&row.id, Fact::Amount) else { panic!("{shape:?}: a cell") };
                    let cell = &records.iter().find(|r| r.number == at).expect("the row").cells[column as usize - 1];
                    assert_eq!(cell, &text);
                    let found = [Cell::Amount, Cell::Fee].into_iter().filter_map(|c| printed(reading.layout(), c, &text));
                    assert!(found.map(|m| -m).any(|m| m == row.amount), "{shape:?} {seed}");
                    assert!(matches!(w.model.trace(&row.id, Fact::Date), Ok(Source::Cell { .. })));
                    seen += 1;
                }
            }
            assert_eq!(seen, reading.lines().len(), "{shape:?} {seed}");
            assert_eq!(doc_row(&w, 1).aside as usize, reading.set_aside().len());
            w.settle();
        }
    }
    let _ = TableFlaw::Tabs;
}

// ---- E18 ----

/// E18: a changed amount on a line is found by the whole check, for each proof with a sum.
#[test]
fn whole_check_finds_a_changed_amount() {
    use oxigraph::model::{Literal, Quad, Term};
    let month = month_export(1, "pat-sample-7");
    let run = running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "A2")]);
    for (reading, changed) in [(&month, true), (&run, true)] {
        let mut w = World::new();
        filed(&mut w, 1, reading);
        assert_eq!(check::all(&w.model).expect("checks"), vec![]);
        let path = w.path();
        let World { dir, model, .. } = w;
        let amount = oxigraph::model::NamedNode::new(vocab::AMOUNT).expect("an IRI");
        let kind = oxigraph::model::NamedNode::new(vocab::OF).expect("an IRI");
        // The value of a line: a value of an amount that is of a line.
        let quad = model
            .records()
            .store()
            .quads_for_pattern(None, Some(amount.as_ref()), None, None)
            .map(|q| q.expect("a quad"))
            .find(|q| {
                let of = model.records().store().quads_for_pattern(Some(q.subject.as_ref()), Some(kind.as_ref()), None, None).next();
                of.is_some_and(|o| o.expect("a quad").object.to_string().contains("/l/"))
            })
            .expect("a line amount");
        drop(model);
        let Term::Literal(old) = &quad.object else { panic!("a literal") };
        let new = Literal::new_typed_literal("123456", old.datatype().into_owned());
        let mut records = records(path);
        records.commit(&harvest_core::graph::Change { remove: vec![quad.clone()], add: vec![Quad { object: new.into(), ..quad }] }).expect("writes");
        let model = Model::open(records).expect("opens");
        let found = check::all(&model).expect("checks");
        assert_eq!(found.iter().any(|f| f.what == "totals"), changed, "{found:?}");
        assert!(found.iter().any(|f| f.what == "text"), "{found:?}");
        drop(dir);
    }
}

// ---- E16 ----

/// Rows `range` of a year of 700 app rows: two a day, twenty amounts that repeat.
fn year_rows(year: i32, range: std::ops::Range<usize>, shift: i64) -> Reading {
    let mut held = 90_000_000i64;
    let mut text = "Date,Time,TimeZone,Name,Type,Status,Currency,Amount,Balance\n".to_owned();
    for i in range {
        let (month, day) = (1 + i * 12 / 800, 1 + (i * 12 % 800) * 28 / 800);
        let cents = 500 + 100 * (i as i64 * 7 % 20) + shift;
        held -= cents;
        text += &format!("{month:02}/{day:02}/{year},09:00:00,PST,A shop,General Payment,Completed,USD,{},{}\n", plain(-cents), plain(held));
    }
    read_table(text.as_bytes()).expect("the invented export reads")
}

fn statement(card_number: usize, index: usize) -> Reading {
    let (year, m) = (2022 + (index / 12) as i32, 1 + (index % 12) as u8);
    let lines: Vec<Ln> = (0..60)
        .map(|i| {
            let cents = if i % 10 == 0 { 999 } else { 100 + ((card_number * 977 + index * 131 + i * 37) % 4_000) as i64 };
            on(cents, (year, m, 1 + (i % 19) as u8))
        })
        .collect();
    let opening = if m == 1 { (year - 1, 12, 20) } else { (year, m - 1, 20) };
    card(&format!("{}", 1111 * (card_number + 1)), Some(opening), (year, m, 20), &lines)
}

/// E16: on 12,000 charges in 8 accounts, a list of 700 rows is built and checked in time.
#[test]
#[ignore = "release only: builds 12,000 charges"]
fn check_a_year_list() {
    let mut w = World::new();
    let mut n = 0u32;
    let mut add = |w: &mut World, reading: &Reading, account: Account| {
        n += 1;
        let mut sha256 = [0; 32];
        sha256[..4].copy_from_slice(&n.to_be_bytes());
        let file = File { sha256, name: "x", bytes: 1, media_type: "text/csv", pages: None };
        let intake = Intake { file, reading, account, pairs: &[], accepted: word(reading), click: None };
        let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
        w.commit(built);
    };
    for c in 0..4 {
        for index in 0..40 {
            add(&mut w, &statement(c, index), if index == 0 { Account::New } else { Account::ByRule });
        }
    }
    for app in 1..4 {
        add(&mut w, &year_rows(2025, 0..800, app), Account::New);
    }
    add(&mut w, &year_rows(2025, 200..300, 0), Account::New);
    let charges: usize = (2021..=2025).map(|y| w.rows(y).len()).sum();
    assert!(charges >= 12_000, "{charges}");
    // Comparing the accounts, and the longest time one part of it holds the records.
    let start = std::time::Instant::now();
    let mut scan = w.model.scan().expect("begins");
    let mut longest = start.elapsed();
    loop {
        let step = std::time::Instant::now();
        let done = w.model.scan_on(&mut scan, std::time::Duration::from_millis(20)).expect("reads");
        longest = longest.max(step.elapsed());
        if done { break; }
    }
    let read = start.elapsed();
    let as_read = scan.twins();
    println!("look-alikes: read {read:?}, longest part {longest:?}, all {:?}, {} found", start.elapsed(), as_read.len());

    let list = year_rows(2025, 0..700, 0);
    let file = File { sha256: [255; 32], name: "year", bytes: 1, media_type: "text/csv", pages: None };
    let intake = Intake { file, reading: &list, account: Account::ByRule, pairs: &[], accepted: word(&list), click: None };
    let mut times = vec![];
    for _ in 0..22 {
        let start = std::time::Instant::now();
        let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
        w.model.check(&built).expect("passes");
        times.push(start.elapsed().as_secs_f64() * 1_000.0);
    }
    times.drain(..2);
    times.sort_by(f64::total_cmp);
    println!("{charges} charges; a 700-row list by rule: 20 runs, median {:.0} ms, p95 {:.0} ms, slowest {:.0} ms", times[10], times[18], times[19]);
    // The budget is the Windows runner's; W0 takes a runner to be 3.6 times slower than the Mac.
    println!("by that ratio the runner's p95 would be {:.0} ms", times[18] * 3.6);
    assert!(times[18] <= 1_500.0, "over budget");

    // The answer to "are these the same account?": the year list of an app, downloaded a second
    // time and put on an account of its own.
    let again = year_rows(2025, 0..700, 1);
    let second = File { sha256: [254; 32], name: "again", bytes: 1, media_type: "text/csv", pages: None };
    let intake = Intake { file: second, reading: &again, account: Account::New, pairs: &[], accepted: word(&again), click: None };
    let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
    w.commit(built);
    let twin = twins(&w)
        .into_iter()
        .find(|t| t.moves.contains(&DocumentId::of(&[254; 32])) || t.there.contains(&DocumentId::of(&[254; 32])))
        .expect("asked");
    let start = std::time::Instant::now();
    let mut scan = w.model.scan_of(&[twin.from.clone(), twin.to.clone()]).expect("begins");
    let mut part = start.elapsed();
    loop {
        let step = std::time::Instant::now();
        let done = w.model.scan_on(&mut scan, std::time::Duration::from_millis(20)).expect("reads");
        part = part.max(step.elapsed());
        if done { break; }
    }
    assert!(scan.twins().iter().any(|t| t.from == twin.from && t.to == twin.to));
    let compared = start.elapsed();
    if twin.moves == [DocumentId::of(&[254; 32])] {
        let moving = Intake { account: Account::ByRule, accepted: None, ..intake };
        let built = move_change(&w.model, &[moving], &twin.to, &mut Context { now: NOW, mint: &mut w.mint }).expect("moves");
        w.commit(built);
    }
    let answer = start.elapsed();
    println!("the answer: compared {compared:?}, longest part {part:?}, moved and done {answer:?}");
    assert!(part <= std::time::Duration::from_millis(50), "a part of the answer: {part:?}");
    // Moving a list files it again, and 700 rows alone may take 1.5 s: see "Speed" in W1-exports.
    assert!(answer <= std::time::Duration::from_millis(2_500), "the answer: {answer:?}");
}

/// Undoing his word takes a file out; giving it back is checked like any paper that comes back.
#[test]
fn an_acceptance_taken_back_and_redone_is_checked() {
    let day = |d| (2025, 6, d);
    let list = card_list(&[((6, 1), 100), ((6, 3), 1_300), ((6, 19), 100)]);
    let mut w = World::new();
    let intake = Intake { file: file(1, "file-1"), reading: &list, account: Account::New, pairs: &[], accepted: word(&list), click: None };
    let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("files").expect("new");
    let acceptance = built.answers().to_vec();
    w.commit(built);
    let account = accounts(&w, 1);
    let ids: Vec<AnswerId> = acceptance.iter().filter(|a| w.export().lines().any(|l| l.contains(a.as_str()) && l.contains("#Acceptance>"))).cloned().collect();
    assert_eq!(ids.len(), 1);
    let undo = w.try_undo(Undo::Answers(&ids)).expect("undoes");
    let undone = undo.click().cloned().expect("a click");
    w.commit(undo);
    // Meanwhile a statement of that card with 12.50 where the list had 13.00.
    try_file(&mut w, 2, &june(&[made(100, day(1)), made(1_250, day(3)), made(100, day(19))]), Account::Existing(account), false, &[]).expect("filed");
    let redo = w.try_undo(Undo::Click(&undone)).map(drop);
    assert!(matches!(redo, Err(BuildError::WouldConflict(_))), "{redo:?}");
    w.settle();
}

#[test]
fn a_refused_table_is_stored_as_one_with_its_cell() {
    use harvest_core::{read::Refusal, rows::Region};
    let at = Region { page: 1, left: 9, top: 14, right: 10, bottom: 15 };
    let mut w = World::new();
    let whys = [Refused::NotProven, Refused::Reader(Refusal::BrokenChain(at)), Refused::Reader(Refusal::UnknownWord(at)), Refused::Reader(Refusal::CutShort)];
    for (n, why) in (1..).zip(whys) {
        let built = refused_change(&w.model, &file(n, "x.csv"), why, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
        w.commit(built);
    }
    assert!(matches!(w.model.document(&doc(1)), Ok(State::Refused { ref name, .. }) if name == "not-proven"));
    let said = w.export();
    assert_eq!(said.matches(&format!("<{}> \"table\"", vocab::METHOD)).count(), 4);
    assert_eq!(said.matches("\"1 9 14 10 15\"").count(), 2);
    let shown = format!("{:?}", BuildError::NotProven(Listing { rows: 3, out: money(4_150), into: money(900), ends: [3, 1] }));
    assert_eq!(shown, "NotProven(Listing(3 rows))", "no amount");
    w.settle();
}

#[test]
fn a_move_that_cannot_be_made_writes_nothing() {
    let list = bank_list(&[((3, 1), 100)]);
    let mut w = World::new();
    try_file(&mut w, 1, &list, Account::New, true, &[]).expect("filed");
    try_file(&mut w, 2, &bank_list(&[((4, 1), 200)]), Account::New, true, &[]).expect("filed");
    let (own, other) = (accounts(&w, 1), accounts(&w, 2));
    let click = ClickId::parse(&format!("{}k/{}", vocab::ID, "cd".repeat(16))).expect("a click");
    let of = |n| Intake { file: file(n, "x"), reading: &list, account: Account::ByRule, pairs: &[], accepted: None, click: Some(&click) };
    let go = |w: &mut World, n: u8, to: &AccountId| move_change(&w.model, &[of(n)], to, &mut Context { now: NOW, mint: &mut w.mint }).map(|b| b.click().cloned());
    assert!(matches!(go(&mut w, 1, &own), Err((0, BuildError::Empty))), "already there");
    assert!(matches!(go(&mut w, 9, &other), Err((0, BuildError::NotIn))));
    assert_eq!(go(&mut w, 1, &other).expect("moves"), Some(click.clone()));
    w.model.pretend_reader_version(1);
    assert!(matches!(go(&mut w, 1, &other), Err((0, BuildError::AlreadyIn))), "a newer reader's reading");
    w.model.pretend_reader_version(harvest_core::read::VERSION);
    let intake = Intake { account: Account::Existing(other.clone()), accepted: word(&list), ..of(3) };
    let built = replace_change(&w.model, &doc(1), &intake, None, &mut Context { now: NOW, mint: &mut w.mint });
    assert!(built.is_ok(), "{:?}", built.as_ref().err());
    assert_eq!(built.expect("replaces").click(), Some(&click));
    w.settle();
}

// ---- what no rule may choose ----

/// Stores the file, and he says it is not from that account.
fn not_from(w: &mut World, n: u8, account: &AccountId) -> Built0 {
    let name = format!("file-{n}");
    let stored = store_change(&w.model, &file(n, &name), &mut Context { now: NOW, mint: &mut w.mint }).expect("stores").expect("new");
    w.commit(stored);
    w.answers(&[Answer { decision: Decision::NotAccount(doc(n), account.clone()), reason: None }])
}

/// Denied, the rule that would have chosen the account asks; the denial undone, it chooses again.
#[track_caller]
fn denied_then_allowed(w: &mut World, reading: &Reading) {
    let account = accounts(w, 1);
    let said = not_from(w, 2, &account);
    let found = try_file(w, 2, reading, Account::ByRule, true, &[]);
    assert!(matches!(found, Err(BuildError::WhichAccount(_))), "{found:?}");
    w.settle();
    w.undo(&said);
    assert!(try_file(w, 2, reading, Account::ByRule, true, &[]).expect("no question"));
    assert_eq!(accounts(w, 2), account);
    w.settle();
}

#[test]
fn a_printed_name_never_chooses_an_account_he_denied() {
    let mut w = World::new();
    filed(&mut w, 1, &month_export(1, "pat-sample-7"));
    denied_then_allowed(&mut w, &month_export(2, "pat-sample-7"));
}

#[test]
fn a_card_ending_never_chooses_an_account_he_denied() {
    let mut w = World::new();
    filed(&mut w, 1, &june(&[made(1_250, (2025, 6, 3))]));
    denied_then_allowed(&mut w, &card("1111", Some((2025, 6, 21)), (2025, 7, 20), &[made(900, (2025, 7, 7))]));
}

// ---- his word ----

#[test]
fn a_word_for_other_figures_is_refused() {
    let list = bank_list(&[((3, 9), 4_050), ((3, 2), -900), ((3, 1), 100)]);
    let seen = word(&list).expect("figures");
    let mut w = World::new();
    let before = w.export();
    let others = [
        Listing { rows: seen.rows + 1, ..seen },
        Listing { out: money(seen.out.cents() + 1), ..seen },
        Listing { into: money(seen.into.cents() + 1), ..seen },
    ];
    for other in others {
        let intake = Intake { file: file(1, "file-1"), reading: &list, account: Account::ByRule, pairs: &[], accepted: Some(other), click: None };
        let done = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).map(drop);
        let Err(BuildError::NotProven(shown)) = done else { panic!("{done:?}") };
        assert_eq!((shown.rows, shown.out, shown.into), (seen.rows, seen.out, seen.into), "he is shown the new figures");
        assert_eq!(w.export(), before, "nothing is written");
    }
}

#[test]
fn a_moved_list_keeps_his_word_only_for_the_same_figures() {
    let list = bank_list(&[((3, 1), 100)]);
    let other = bank_list(&[((3, 1), 101)]);
    let mut w = World::new();
    filed(&mut w, 1, &list);
    filed(&mut w, 2, &running(&[paid((5, 1), 700, "A1")]));
    let to = accounts(&w, 2);
    w.model.pretend_reader_version(harvest_core::read::VERSION + 1);
    let go = |w: &mut World, reading: &Reading, accepted: Option<Listing>| {
        let intake = Intake { file: file(1, "file-1"), reading, account: Account::ByRule, pairs: &[], accepted, click: None };
        move_change(&w.model, &[intake], &to, &mut Context { now: NOW, mint: &mut w.mint })
    };
    let before = w.export();
    for stale in [None, word(&list)] {
        let done = go(&mut w, &other, stale).map(drop);
        assert!(matches!(done, Err((0, BuildError::NotProven(_)))), "{done:?}");
        assert_eq!(w.export(), before);
    }
    let same = go(&mut w, &list, None).map(drop);
    assert!(same.is_ok(), "the same figures are not asked about: {same:?}");
    let built = go(&mut w, &other, word(&other)).expect("moves on his word");
    w.commit(built);
    assert_eq!(accounts(&w, 1), to);
    w.settle();
}

// ---- a move takes the reading of its file ----

/// Moving `n` with a reading of something else is refused; with its own it moves.
#[track_caller]
fn moves_only_as_itself(w: &mut World, n: u8, own: &Reading, others: &[&Reading], to: &AccountId) {
    let before = w.export();
    for (i, reading) in others.iter().chain([&own]).enumerate() {
        let name = format!("file-{n}");
        let intake = Intake { file: file(n, &name), reading, account: Account::ByRule, pairs: &[], accepted: word(reading), click: None };
        let done = move_change(&w.model, &[intake], to, &mut Context { now: NOW, mint: &mut w.mint });
        if i < others.len() {
            assert!(matches!(done, Err((0, BuildError::OtherReading))), "reading {i}: {:?}", done.map(drop));
            assert_eq!(w.export(), before, "nothing is written");
        } else {
            w.commit(done.expect("moves"));
        }
    }
    assert_eq!(&accounts(w, n), to);
    w.settle();
}

#[test]
fn a_move_refuses_the_reading_of_another_file() {
    let day = |d| (2025, 6, d);
    let elsewhere = running(&[paid((1, 1), 111, "Z1")]);
    // A list.
    let list = bank_list(&[((3, 1), 100)]);
    let mut w = World::new();
    filed(&mut w, 1, &list);
    filed(&mut w, 9, &elsewhere);
    let to = accounts(&w, 9);
    moves_only_as_itself(&mut w, 1, &list, &[&bank_list(&[((3, 1), 101)]), &card_list(&[((3, 1), 100)])], &to);
    // A statement.
    let statement = june(&[made(1_250, day(3)), made(900, day(7)), made(500, day(9))]);
    let mut w = World::new();
    filed(&mut w, 1, &statement);
    filed(&mut w, 9, &elsewhere);
    let to = accounts(&w, 9);
    moves_only_as_itself(&mut w, 1, &statement, &[&june(&[made(1_250, day(3))]), &list], &to);
    // A file whose account a rule chose.
    let cards = card_list(&[((6, 3), 1_250), ((6, 7), 900), ((6, 9), 500)]);
    let mut w = World::new();
    filed(&mut w, 1, &statement);
    assert!(try_file(&mut w, 2, &cards, Account::ByRule, true, &[]).expect("by rule"));
    filed(&mut w, 9, &elsewhere);
    let to = accounts(&w, 9);
    moves_only_as_itself(&mut w, 2, &cards, &[&card_list(&[((6, 3), 1_250)]), &statement], &to);
}

// ---- the whole check and his word ----

#[test]
fn whole_check_finds_a_word_about_other_figures() {
    use oxigraph::model::{Literal, NamedNode, Quad, Term};
    for fact in [vocab::ROWS, vocab::OUT, vocab::INTO] {
        let mut w = World::new();
        filed(&mut w, 1, &bank_list(&[((3, 9), 4_050), ((3, 2), -900)]));
        assert_eq!(check::all(&w.model).expect("checks"), vec![]);
        let path = w.path();
        let World { dir, model, .. } = w;
        let predicate = NamedNode::new(fact).expect("an IRI");
        let quad = model.records().store().quads_for_pattern(None, Some(predicate.as_ref()), None, None).next().expect("his figure").expect("a quad");
        drop(model);
        let Term::Literal(old) = &quad.object else { panic!("a literal") };
        let new = Literal::new_typed_literal("7", old.datatype().into_owned());
        let mut records = records(path);
        records.commit(&harvest_core::graph::Change { remove: vec![quad.clone()], add: vec![Quad { object: new.into(), ..quad }] }).expect("writes");
        let found = check::all(&Model::open(records).expect("opens")).expect("checks");
        assert!(found.iter().any(|f| f.what == "acceptance"), "{fact}: {found:?}");
        drop(dir);
    }
}

// ---- a count that cannot be read ----

#[test]
fn a_damaged_line_is_not_counted_as_nothing() {
    use oxigraph::model::NamedNode;
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1").pending()]));
    let path = w.path();
    let World { dir, model, .. } = w;
    let amount = NamedNode::new(vocab::AMOUNT).expect("an IRI");
    let of = NamedNode::new(vocab::OF).expect("an IRI");
    // The amount of the line, not that of its charge.
    let quad = model
        .records()
        .store()
        .quads_for_pattern(None, Some(amount.as_ref()), None, None)
        .map(|q| q.expect("a quad"))
        .find(|q| model.records().store().quads_for_pattern(Some(q.subject.as_ref()), Some(of.as_ref()), None, None).next().is_some())
        .expect("a line amount");
    drop(model);
    let mut records = records(path);
    records.commit(&harvest_core::graph::Change { remove: vec![quad], add: vec![] }).expect("writes");
    let model = Model::open(records).expect("opens");
    let row = model.documents().into_iter().find(|d| d.id == doc(1)).expect("still listed");
    assert_eq!((row.lines, row.known, row.pending), (1, None, None), "the line is still listed");
    drop(dir);
}

// ---- what he may join ----

/// Files it, saying "its own" to whatever is asked.
fn own_way(w: &mut World, n: u8, reading: &Reading, account: Account) {
    let mut pairs: Vec<(Which, Pair)> = vec![];
    for _ in 0..3 {
        match try_file(w, n, reading, account.clone(), true, &pairs) {
            Err(BuildError::ReportDisagrees(asked)) => pairs = asked.into_iter().map(|a| (a.0, Pair::Own)).collect(),
            done => {
                done.expect("filed");
                return;
            }
        }
    }
    panic!("asked without end");
}

/// The first line of the one charge of that amount.
fn line_of(w: &World, cents: i64) -> LineId {
    let tx = w.id(2025, cents);
    w.model.lines(&tx).expect("its lines")[0].0.clone()
}

#[track_caller]
fn take_back_and_redo(w: &mut World, of: &Built0, without: &[((u8, u8), i64, Kind)], with: &[((u8, u8), i64, Kind)]) {
    let undo = w.undo(of);
    assert_eq!(charges(w), without, "taken back");
    w.settle();
    w.undo(&undo);
    assert_eq!(charges(w), with, "redone");
    w.settle();
}

/// A row that was pending at 5.00 and is final at 5.50, said to be one: it counts once, at 5.50.
#[test]
fn a_pending_row_and_its_final_row_joined_count_the_final_amount() {
    let pending = running(&[paid((3, 1), 700, "A1"), paid((3, 4), 500, "P1").pending()]);
    let done = running(&[paid((3, 1), 700, "A1"), paid((3, 4), 550, "P1"), paid((3, 9), 100, "A9")]);
    let first = ((3, 1), 700, Kind::Paid);
    let (held_back, final_row, last) = (((3, 4), 500, Kind::Pending), ((3, 4), 550, Kind::Paid), ((3, 9), 100, Kind::Paid));
    let joined = [first, final_row, last];
    // Said while the second file is filed.
    for pending_first in [true, false] {
        let mut w = World::new();
        let (a, b) = if pending_first { (&pending, &done) } else { (&done, &pending) };
        filed(&mut w, 1, a);
        let account = Account::Existing(accounts(&w, 1));
        let there = w.id(2025, if pending_first { 500 } else { 550 });
        try_file(&mut w, 2, b, account.clone(), true, &[(Which::Line(2), Pair::With(there))]).expect("filed");
        assert_eq!(charges(&w), joined, "pending first: {pending_first}");
        w.settle();
        // Each file read again.
        for (n, reading, more) in [(1, a, 1), (2, b, 2)] {
            w.model.pretend_reader_version(harvest_core::read::VERSION + more);
            own_way(&mut w, n, reading, account.clone());
            assert_eq!(charges(&w), joined, "read again: {n}, pending first: {pending_first}");
            w.settle();
        }
        // Either file taken out: only the final one left counts, only the pending one left does not.
        let (of_pending, of_final) = if pending_first { (1, 2) } else { (2, 1) };
        for (out, left) in [(of_pending, joined.to_vec()), (of_final, vec![first, held_back])] {
            let removed = w.remove(out);
            assert_eq!(charges(&w), left, "without file {out}, pending first: {pending_first}");
            w.settle();
            w.undo(&removed);
            assert_eq!(charges(&w), joined);
            w.settle();
        }
    }
    // Said after both are in, of either line, and taken back.
    for pending_first in [true, false] {
        for about_pending in [true, false] {
            let mut w = World::new();
            let (a, b) = if pending_first { (&pending, &done) } else { (&done, &pending) };
            filed(&mut w, 1, a);
            let account = Account::Existing(accounts(&w, 1));
            own_way(&mut w, 2, b, account);
            let apart = [first, held_back, final_row, last];
            assert_eq!(charges(&w), apart);
            let (from, to) = if about_pending { (500, 550) } else { (550, 500) };
            let (line, there) = (line_of(&w, from), w.id(2025, to));
            let said = w.answer(Decision::Pair(line, Pair::With(there)));
            assert_eq!(charges(&w), joined, "pending first: {pending_first}, said of the pending line: {about_pending}");
            w.settle();
            take_back_and_redo(&mut w, &said, &apart, &joined);
        }
    }
}

#[test]
fn a_hold_and_a_payment_of_another_amount_joined_count_the_payment() {
    let held = running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "H1").hold()]);
    let payment = running(&[paid((3, 1), 700, "A1"), paid((3, 5), 3_500, "C1")]);
    let joined = [((3, 1), 700, Kind::Paid), ((3, 5), 3_500, Kind::Paid)];
    for hold_first in [true, false] {
        for about_hold in [true, false] {
            let mut w = World::new();
            let (a, b) = if hold_first { (&held, &payment) } else { (&payment, &held) };
            filed(&mut w, 1, a);
            let account = Account::Existing(accounts(&w, 1));
            own_way(&mut w, 2, b, account);
            let apart = charges(&w);
            assert_eq!(apart.len(), 3);
            let (from, to) = if about_hold { (4_000, 3_500) } else { (3_500, 4_000) };
            let (line, there) = (line_of(&w, from), w.id(2025, to));
            let said = w.answer(Decision::Pair(line, Pair::With(there)));
            assert_eq!(charges(&w), joined, "hold first: {hold_first}, said of the hold: {about_hold}");
            w.settle();
            take_back_and_redo(&mut w, &said, &apart, &joined);
        }
    }
}

#[test]
fn a_pending_row_and_a_statement_line_joined_count_the_statement() {
    let statement = june(&[made(1_250, (2025, 6, 3))]);
    let pending = running(&[paid((6, 3), 1_100, "P1").pending()]);
    let joined = [((6, 3), 1_250, Kind::Purchase)];
    for statement_first in [true, false] {
        for about_pending in [true, false] {
            let mut w = World::new();
            let (a, b) = if statement_first { (&statement, &pending) } else { (&pending, &statement) };
            filed(&mut w, 1, a);
            let account = Account::Existing(accounts(&w, 1));
            own_way(&mut w, 2, b, account);
            let apart = charges(&w);
            assert_eq!(apart.len(), 2);
            let (from, to) = if about_pending { (1_100, 1_250) } else { (1_250, 1_100) };
            let (line, there) = (line_of(&w, from), w.id(2025, to));
            let said = w.answer(Decision::Pair(line, Pair::With(there)));
            assert_eq!(charges(&w), joined, "statement first: {statement_first}, said of the pending line: {about_pending}");
            w.settle();
            take_back_and_redo(&mut w, &said, &apart, &joined);
        }
    }
}


#[test]
fn he_says_the_final_row_of_another_amount_is_the_pending_one() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1"), paid((3, 4), 500, "P1").pending()]));
    let later = running(&[paid((3, 1), 700, "A1"), paid((3, 4), 550, "P1"), paid((3, 9), 100, "A9")]);
    let account = accounts(&w, 1);
    let same = [(Which::Line(2), Pair::With(w.id(2025, 500)))];
    try_file(&mut w, 2, &later, Account::Existing(account), true, &same).expect("filed");
    assert_eq!(charges(&w), [((3, 1), 700, Kind::Paid), ((3, 4), 550, Kind::Paid), ((3, 9), 100, Kind::Paid)]);
    assert_eq!(doc_row(&w, 1).pending, Some(0));
    w.settle();
}

#[test]
fn he_joins_a_hold_and_its_payment() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "H1").hold()]));
    filed(&mut w, 2, &running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "C1")]));
    let of = |w: &World, kind| w.rows(2025).into_iter().find(|r| r.amount.cents() == 4_000 && r.kind == kind).expect("that charge").id;
    let (hold, payment) = (of(&w, Kind::Hold), of(&w, Kind::Paid));
    let line = w.model.lines(&payment).expect("its lines")[0].0.clone();
    let apart = charges(&w);
    let joined = w.answer(Decision::Pair(line, Pair::With(hold)));
    assert_eq!(charges(&w), [((3, 1), 700, Kind::Paid), ((3, 5), 4_000, Kind::Paid)]);
    w.settle();
    w.undo(&joined);
    assert_eq!(charges(&w), apart);
    w.settle();
}

// ---- E19, E20: two accounts that look like one ----

fn every_account(w: &World) -> Vec<AccountId> {
    w.model.documents().into_iter().filter_map(|d| d.account).collect()
}

fn alikes(w: &World) -> Vec<LookAlike> {
    w.model.look_alikes(&every_account(w)).expect("compares")
}

fn twins(w: &World) -> Vec<Twin> {
    let mut scan = w.model.scan().expect("begins");
    while !w.model.scan_on(&mut scan, std::time::Duration::from_millis(10)).expect("reads") {}
    scan.twins()
}

/// Files a list under an account of its own, as he does when he says "A new one".
fn apart(w: &mut World, n: u8, reading: &Reading) {
    try_file(w, n, reading, Account::New, true, &[]).expect("files");
}

/// The files of a twin moved to its other account, with the readings by file number.
fn move_them(w: &mut World, twin: &Twin, readings: &[(u8, &Reading)]) -> ClickId {
    let chosen: Vec<&(u8, &Reading)> = readings.iter().filter(|(n, _)| twin.moves.contains(&doc(*n))).collect();
    assert_eq!(chosen.len(), twin.moves.len());
    let names: Vec<String> = chosen.iter().map(|(n, _)| format!("file-{n}")).collect();
    let files: Vec<Intake> = chosen.iter().zip(&names)
        .map(|((n, reading), name)| Intake { file: file(*n, name), reading, account: Account::ByRule, pairs: &[], accepted: None, click: None })
        .collect();
    let built = move_change(&w.model, &files, &twin.to, &mut Context { now: NOW, mint: &mut w.mint }).expect("moves");
    let click = built.click().cloned().expect("a click");
    w.commit(built);
    click
}

fn take_back(w: &mut World, click: &ClickId) {
    let built = w.try_undo(Undo::Click(click)).expect("undoes");
    w.commit(built);
}

fn statement_of_june() -> Reading {
    june(&[on(1_250, (2025, 6, 2)), on(700, (2025, 6, 9)), on(3_015, (2025, 6, 12))])
}

fn list_of_june() -> Reading {
    card_list(&[((6, 2), 1_250), ((6, 9), 700), ((6, 12), 3_015), ((6, 28), 999)])
}

#[test]
fn one_account_twice_is_asked_and_yes_counts_once() {
    let (statement, list) = (statement_of_june(), list_of_june());
    let mut w = World::new();
    filed(&mut w, 1, &statement);
    apart(&mut w, 2, &list);
    let found = alikes(&w);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].file.clone(), found[0].same, found[0].lines), (doc(2), 3, [3, 3]));
    assert_eq!((found[0].accounts.clone(), found[0].examples.len()), ([accounts(&w, 2), accounts(&w, 1)], 3));
    let twin = twins(&w).pop().expect("one");
    assert_eq!((twin.from.clone(), twin.to.clone(), twin.moves.clone()), (accounts(&w, 2), accounts(&w, 1), vec![doc(2)]));
    assert_eq!(charges(&w).len(), 7);
    let click = move_them(&mut w, &twin, &[(2, &list)]);
    assert_eq!(charges(&w).len(), 4);
    assert!(alikes(&w).is_empty());
    w.settle();
    take_back(&mut w, &click);
    assert_eq!((charges(&w).len(), alikes(&w).len()), (7, 1));
}

#[test]
fn no_is_about_that_file_and_a_later_wrong_one_is_still_asked_about() {
    let (statement, list) = (statement_of_june(), list_of_june());
    let mut w = World::new();
    filed(&mut w, 1, &statement);
    apart(&mut w, 2, &list);
    let other = accounts(&w, 1);
    let no = w.answers(&[Answer { decision: Decision::NotAccount(doc(2), other), reason: None }]);
    assert!(alikes(&w).is_empty() && twins(&w).is_empty());
    w.undo(&no);
    assert_eq!(alikes(&w).len(), 1);
}

#[test]
fn two_overlapping_lists_move_together_and_hold_nothing() {
    let statement = statement_of_june();
    let (a, b) = (card_list(&[((6, 2), 1_250), ((6, 9), 700), ((6, 12), 3_015)]), card_list(&[((6, 9), 700), ((6, 12), 3_015)]));
    let mut w = World::new();
    filed(&mut w, 1, &statement);
    apart(&mut w, 2, &a);
    let wrong = accounts(&w, 2);
    try_file(&mut w, 3, &b, Account::Existing(wrong), true, &[]).expect("files");
    let found = twins(&w);
    assert_eq!(found.len(), 1);
    // The statement's account has fewer papers, but none of them can be asked about twice over.
    assert_eq!(found[0].moves.len(), if found[0].from == accounts(&w, 1) { 1 } else { 2 });
    move_them(&mut w, &found[0], &[(1, &statement), (2, &a), (3, &b)]);
    assert!(w.model.not_answered().is_empty());
    assert_eq!(charges(&w).len(), 3);
    w.settle();
}

#[test]
fn accounts_that_differ_are_left_alone() {
    // An app fed by a card: every payment is on both, and the money coming in is on the app.
    let app = running(&[paid((6, 2), 1_250, "A1"), paid((6, 9), 700, "A2"), paid((6, 12), -1_250, "A3"), paid((6, 20), -700, "A4")]);
    let mut w = World::new();
    filed(&mut w, 1, &statement_of_june());
    apart(&mut w, 2, &app);
    assert!(alikes(&w).is_empty());
    // One round amount among many is nothing.
    let many = bank_list(&[((6, 2), 1_250), ((6, 3), 101), ((6, 4), 102), ((6, 5), 103), ((6, 12), 104)]);
    let mut w = World::new();
    filed(&mut w, 1, &statement_of_june());
    apart(&mut w, 2, &many);
    assert!(alikes(&w).is_empty());
    // One line on each side, equal, is all there is: asked.
    let mut w = World::new();
    filed(&mut w, 1, &card_list(&[((6, 2), 1_000)]));
    apart(&mut w, 2, &bank_list(&[((6, 2), 1_000)]));
    assert_eq!(alikes(&w).len(), 2, "each file looks like the other account");
    assert_eq!(twins(&w).len(), 1);
    assert_eq!(twins(&w)[0].from, accounts(&w, 2), "equal papers: the later account moves");
}

// ---- the pending row that comes after its final one ----

#[test]
fn a_pending_row_that_comes_after_its_final_row_is_offered() {
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "A2"), paid((3, 9), 800, "A3")]));
    let early = running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_500, "A2").pending(), paid((3, 9), 800, "A3")]);
    let same = Account::Existing(accounts(&w, 1));
    let asked = match try_file(&mut w, 2, &early, same.clone(), true, &[]) {
        Err(BuildError::ReportDisagrees(asked)) => asked,
        other => panic!("asked: {other:?}"),
    };
    let held: Vec<&TransactionId> = asked.iter().filter_map(|a| if let Which::Held(t) = &a.0 { Some(t) } else { None }).collect();
    assert_eq!(held.len(), 1, "{asked:?}");
    let offered = asked.iter().find(|a| a.0 == Which::Line(2)).expect("the pending row is offered");
    assert_eq!(offered.1, [held[0].clone()]);
    let pairs = [(Which::Line(2), Pair::With(held[0].clone()))];
    assert!(try_file(&mut w, 2, &early, same, true, &pairs).expect("files"));
    assert_eq!(charges(&w).iter().map(|c| c.1).collect::<Vec<_>>(), [700, 4_000, 800]);
    w.settle();
}

#[test]
fn a_list_on_the_wrong_one_of_two_cards_moves_alone() {
    let right = statement_of_june();
    let wrong = card("2222", Some((2025, 5, 21)), (2025, 6, 20), &[on(5_500, (2025, 6, 5)), on(6_600, (2025, 6, 15))]);
    let list = card_list(&[((6, 2), 1_250), ((6, 9), 700), ((6, 12), 3_015)]);
    let mut w = World::new();
    filed(&mut w, 1, &right);
    try_file(&mut w, 2, &wrong, Account::New, false, &[]).expect("files");
    let other = accounts(&w, 2);
    // On the wrong card the list disagrees with its statement; he calls each row its own.
    let asked = match try_file(&mut w, 3, &list, Account::Existing(other.clone()), true, &[]) {
        Err(BuildError::ReportDisagrees(asked)) => asked,
        done => panic!("{done:?}"),
    };
    let own: Vec<(Which, Pair)> = asked.into_iter().map(|a| (a.0, Pair::Own)).collect();
    assert!(try_file(&mut w, 3, &list, Account::Existing(other.clone()), true, &own).expect("files"));
    let found = twins(&w);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].from.clone(), found[0].to.clone(), found[0].moves.clone()), (other.clone(), accounts(&w, 1), vec![doc(3)]));
    move_them(&mut w, &found[0], &[(3, &list)]);
    assert_eq!((accounts(&w, 2), accounts(&w, 3)), (other, accounts(&w, 1)));
    assert_eq!(charges(&w).len(), 5);
    assert!(w.model.not_answered().is_empty() && alikes(&w).is_empty());
    w.settle();
}

// ---- what only one of two joined papers shows ----

/// The statement and the list of one card, the list with `first` on 3 June where the statement
/// has 12.50; "Yes" carried out. Returns what the move found, and its click.
fn joined_with(w: &mut World, first: i64) -> (Vec<Lone>, ClickId) {
    let statement = june(&[on(1_250, (2025, 6, 3)), on(700, (2025, 6, 9)), on(3_015, (2025, 6, 12)), on(400, (2025, 6, 14))]);
    let list = card_list(&[((6, 3), first), ((6, 9), 700), ((6, 12), 3_015), ((6, 14), 400)]);
    filed(w, 1, &statement);
    apart(w, 2, &list);
    let twin = twins(w).pop().expect("asked");
    let files = [Intake { file: file(2, "file-2"), reading: &list, account: Account::ByRule, pairs: &[], accepted: None, click: None }];
    let built = move_change(&w.model, &files, &twin.to, &mut Context { now: NOW, mint: &mut w.mint }).expect("moves");
    let (lone, click) = (built.lone().to_vec(), built.click().cloned().expect("a click"));
    w.commit(built);
    (lone, click)
}

fn only_here(w: &World, n: u8) -> Vec<(i64, DocumentId)> {
    w.model.only_here(&doc(n)).expect("reads").into_iter().map(|l| (l.amount.cents(), l.other)).collect()
}

#[test]
fn a_payment_at_another_amount_is_named_on_both_sides_and_undo_takes_that_away() {
    let mut w = World::new();
    let (lone, click) = joined_with(&mut w, 1_300);
    // The others count once.
    assert_eq!(charges(&w).len(), 5);
    let named: Vec<_> = lone.iter().map(|l| (l.date, l.amount.cents(), l.file.clone(), l.other.clone())).collect();
    assert_eq!(format!("{:?}", lone[0]), "Lone", "no amount and no name in a log");
    let third = date((2025, 6, 3));
    assert_eq!(named, [(third, 1_250, doc(1), doc(2)), (third, 1_300, doc(2), doc(1))]);
    assert_eq!((only_here(&w, 1), only_here(&w, 2)), (vec![(1_250, doc(2))], vec![(1_300, doc(1))]));
    w.settle();
    take_back(&mut w, &click);
    assert_eq!((only_here(&w, 1), only_here(&w, 2)), (vec![], vec![]));
}

#[test]
fn nothing_is_named_when_no_payment_differs() {
    let mut w = World::new();
    let (lone, _) = joined_with(&mut w, 1_250);
    assert!(lone.is_empty(), "{lone:?}");
    assert_eq!((only_here(&w, 1), only_here(&w, 2)), (vec![], vec![]));
}

// ---- a scan is made of small units ----

#[test]
fn a_scan_that_is_given_no_time_still_ends_one_unit_at_a_time() {
    let mut w = World::new();
    filed(&mut w, 1, &statement_of_june());
    apart(&mut w, 2, &list_of_june());
    let mut scan = w.model.scan().expect("begins");
    let mut steps = 1;
    while !w.model.scan_on(&mut scan, std::time::Duration::ZERO).expect("reads") {
        steps += 1;
        assert!(steps < 1_000, "it never ends");
    }
    // Two papers and seven lines at the least: no call did more than one of them.
    assert!(steps >= 9, "{steps}");
    assert!(scan.twins() == twins(&w));
}

// ---- his filing follows a charge that joins another ----

/// The charge of 12.50 on the account of file `n`.
fn twelve_fifty(w: &World, n: u8) -> harvest_core::model::Row {
    let account = accounts(w, n);
    w.rows(2025).into_iter().find(|r| r.amount.cents() == 1_250 && r.account == account).expect("there")
}

fn two_accounts(w: &mut World) -> (Reading, Twin) {
    let list = list_of_june();
    filed(w, 1, &statement_of_june());
    apart(w, 2, &list);
    let twin = twins(w).pop().expect("one");
    (list, twin)
}

#[test]
fn his_filing_on_a_charge_that_joins_another_moves_with_it() {
    let mut w = World::new();
    let (list, twin) = two_accounts(&mut w);
    let old = twelve_fifty(&w, 2).id;
    w.answer(Decision::File(old, Filing::Whole(Use::Personal)));
    let click = move_them(&mut w, &twin, &[(2, &list)]);
    assert_eq!(twelve_fifty(&w, 1).filing, Some(Filing::Whole(Use::Personal)));
    w.settle();
    take_back(&mut w, &click);
    assert_eq!((twelve_fifty(&w, 1).filing, twelve_fifty(&w, 2).filing), (None, Some(Filing::Whole(Use::Personal))));
}

#[test]
fn two_filings_that_differ_ask_him_and_undo_returns_both() {
    let mut w = World::new();
    let (list, twin) = two_accounts(&mut w);
    let (stays, old) = (twelve_fifty(&w, 1).id, twelve_fifty(&w, 2).id);
    w.answer(Decision::File(stays, Filing::Whole(Use::Transfer)));
    w.answer(Decision::File(old, Filing::Whole(Use::Personal)));
    assert!(!w.export().contains("\"review\""));
    let click = move_them(&mut w, &twin, &[(2, &list)]);
    // Not filed, and by an answer that says so: not because both filings are gone.
    assert_eq!(twelve_fifty(&w, 1).filing, None);
    assert!(w.export().contains("\"review\""));
    assert_eq!(charges(&w).len(), 4);
    w.settle();
    take_back(&mut w, &click);
    assert_eq!(
        (twelve_fifty(&w, 1).filing, twelve_fifty(&w, 2).filing),
        (Some(Filing::Whole(Use::Transfer)), Some(Filing::Whole(Use::Personal)))
    );
}

#[test]
fn a_filing_on_a_charge_that_two_moved_files_share_moves_once() {
    let mut w = World::new();
    let list = list_of_june();
    let longer = card_list(&[((6, 2), 1_250), ((6, 9), 700), ((6, 12), 3_015)]);
    filed(&mut w, 1, &statement_of_june());
    apart(&mut w, 2, &list);
    let other = accounts(&w, 2);
    try_file(&mut w, 3, &longer, Account::Existing(other), true, &[]).expect("files beside it");
    let old = twelve_fifty(&w, 2).id;
    w.answer(Decision::File(old, Filing::Whole(Use::Personal)));
    let twin = twins(&w).pop().expect("asked");
    move_them(&mut w, &twin, &[(2, &list), (3, &longer)]);
    assert_eq!(twelve_fifty(&w, 1).filing, Some(Filing::Whole(Use::Personal)));
    assert_eq!(charges(&w).len(), 4);
    w.settle();
}

// ---- his corrections follow too ----

fn counted(w: &World, cents: i64) -> usize {
    w.rows(2025).iter().filter(|r| r.amount.cents() == cents).count()
}

#[test]
fn his_corrected_amount_and_date_follow_a_charge_that_joins_another() {
    let mut w = World::new();
    let (list, twin) = two_accounts(&mut w);
    let old = twelve_fifty(&w, 2).id;
    w.answer(Decision::Amount(old.clone(), money(1_300)));
    w.answer(Decision::Date(old, date((2025, 6, 4))));
    let click = move_them(&mut w, &twin, &[(2, &list)]);
    let row = w.rows(2025).into_iter().find(|r| r.amount.cents() == 1_300).expect("his figure stands");
    assert_eq!((row.date, row.account), (date((2025, 6, 4)), accounts(&w, 1)));
    assert_eq!((counted(&w, 1_300), counted(&w, 1_250)), (1, 0));
    w.settle();
    take_back(&mut w, &click);
    assert_eq!((counted(&w, 1_300), counted(&w, 1_250)), (1, 1));
}

#[test]
fn two_corrections_that_differ_ask_him() {
    let mut w = World::new();
    let (list, twin) = two_accounts(&mut w);
    let (stays, old) = (twelve_fifty(&w, 1).id, twelve_fifty(&w, 2).id);
    w.answer(Decision::File(stays.clone(), Filing::Whole(Use::Personal)));
    w.answer(Decision::Amount(stays, money(1_400)));
    w.answer(Decision::Amount(old, money(1_300)));
    move_them(&mut w, &twin, &[(2, &list)]);
    let row = w.rows(2025).into_iter().find(|r| r.amount.cents() == 1_400).expect("the one that stays");
    assert_eq!(row.filing, None);
    assert!(w.export().contains("\"review\""));
    w.settle();
}

// ---- what was asked is what "Yes" does ----

/// A paper without a printed ending, filed as an account of its own.
fn unnamed(lines: &[Ln]) -> Reading {
    card_as(CARD, None, Some((2025, 5, 21)), (2025, 6, 20), lines)
}

#[test]
fn yes_joins_exactly_the_rows_the_question_counted_whatever_days_are_printed() {
    let shapes: [fn(i64, u8) -> Ln; 4] = [
        |c, d| made(c, (2025, 6, d)),
        |c, d| posted(c, (2025, 6, d)),
        |c, d| on(c, (2025, 6, d)),
        |c, d| Ln { made: Some((2025, 6, d - 1)), ..on(c, (2025, 6, d)) },
    ];
    for (a, one) in shapes.iter().enumerate() {
        for (b, other) in shapes.iter().enumerate() {
            let rows = |shape: fn(i64, u8) -> Ln| [shape(1_250, 3), shape(700, 9), shape(3_015, 12)];
            let statement = june(&rows(*one));
            let list = unnamed(&rows(*other));
            let mut w = World::new();
            filed(&mut w, 1, &statement);
            try_file(&mut w, 2, &list, Account::New, true, &[]).expect("files apart");
            let before = charges(&w).len();
            let twin = twins(&w).pop().expect("asked");
            let readings = [(1, &statement), (2, &list)];
            let chosen: Vec<&(u8, &Reading)> = readings.iter().filter(|(n, _)| twin.moves.contains(&doc(*n))).collect();
            let names: Vec<String> = chosen.iter().map(|(n, _)| format!("file-{n}")).collect();
            let files: Vec<Intake> = chosen
                .iter()
                .zip(&names)
                .map(|((n, r), name)| Intake { file: file(*n, name), reading: r, account: Account::ByRule, pairs: &[], accepted: None, click: None })
                .collect();
            let built = move_change(&w.model, &files, &twin.to, &mut Context { now: NOW, mint: &mut w.mint });
            let built = built.unwrap_or_else(|e| panic!("shapes {a} and {b}: asked, but yes cannot be carried out: {e:?}"));
            let click = built.click().cloned().expect("a click");
            w.commit(built);
            let same: u32 = twin.files.iter().map(|f| f.same).sum();
            assert_eq!(before - charges(&w).len(), same as usize, "shapes {a} and {b}");
            w.settle();
            take_back(&mut w, &click);
            assert_eq!(charges(&w).len(), before);
        }
    }
}

/// He said "its own" of the list's 5.00 while it stood on the wrong account.
fn say_its_own(w: &mut World, n: u8) {
    let account = accounts(w, n);
    let row = w.rows(2025).into_iter().find(|r| r.amount.cents() == 500 && r.account == account).expect("there");
    let line = w.model.lines(&row.id).expect("lines")[0].0.clone();
    w.answer(Decision::Pair(line, Pair::Own));
}

#[test]
fn two_equal_charges_of_one_day_stay_two_also_after_its_own() {
    for on_statement in [1, 2] {
        let mut lines = vec![on(500, (2025, 6, 3)), on(700, (2025, 6, 9)), on(3_015, (2025, 6, 12)), on(900, (2025, 6, 14))];
        if on_statement == 2 {
            lines.push(on(500, (2025, 6, 3)));
        }
        let statement = june(&lines);
        let list = card_list(&[((6, 3), 500), ((6, 3), 500), ((6, 9), 700), ((6, 12), 3_015), ((6, 14), 900)]);
        let mut w = World::new();
        filed(&mut w, 1, &statement);
        apart(&mut w, 2, &list);
        say_its_own(&mut w, 2);
        let twin = twins(&w).pop().expect("asked");
        let click = move_them(&mut w, &twin, &[(2, &list)]);
        assert_eq!(charges(&w).iter().filter(|c| c.1 == 500).count(), 2, "{on_statement} on the statement");
        assert_eq!(charges(&w).len(), 5);
        w.settle();
        take_back(&mut w, &click);
        assert_eq!(charges(&w).len(), lines.len() + 5);
        w.settle();
    }
}

// ---- over all the files of one move, a charge there is taken once ----

/// June's statement with one 5.00, and two lists of one other account that each show a 5.00 on
/// that day. `own`: he has said that those are two payments. Gives the lists.
fn two_lists_and_a_statement(w: &mut World, own: bool) -> (Reading, Reading) {
    let statement = june(&[on(500, (2025, 6, 3)), on(700, (2025, 6, 9)), on(3_015, (2025, 6, 12)), on(900, (2025, 6, 14))]);
    let first = card_list(&[((6, 3), 500), ((6, 9), 700), ((6, 12), 3_015)]);
    // Alike row for row, so that filing the second beside the first asks nothing.
    let second = card_list(&[((6, 3), 500), ((6, 9), 700), ((6, 12), 3_015)]);
    filed(w, 1, &statement);
    apart(w, 2, &first);
    let other = accounts(w, 2);
    try_file(w, 3, &second, Account::Existing(other.clone()), true, &[]).expect("files beside it");
    if own {
        let row = w.rows(2025).into_iter().find(|r| r.amount.cents() == 500 && r.account == other).expect("there");
        let line = w.model.lines(&row.id).expect("lines").into_iter().find(|l| l.1 == doc(3)).expect("of the second").0;
        w.answer(Decision::Pair(line, Pair::Own));
    }
    (first, second)
}

#[test]
fn what_were_two_stay_two_and_what_was_one_stays_one_over_the_files_of_a_move() {
    for (own, fives) in [(true, 2), (false, 1)] {
        let mut seen = vec![];
        for swapped in [false, true] {
            let mut w = World::new();
            let (first, second) = two_lists_and_a_statement(&mut w, own);
            let twin = twins(&w).pop().expect("asked");
            assert_eq!(twin.moves.len(), 2);
            let mut files = vec![(2, &first), (3, &second)];
            if swapped {
                files.reverse();
            }
            // `move_them` keeps the order it is given.
            move_them(&mut w, &twin, &files);
            assert_eq!(charges(&w).iter().filter(|c| c.1 == 500).count(), fives, "own: {own}, swapped: {swapped}");
            assert_eq!(charges(&w).len(), 3 + fives);
            w.settle();
            seen.push(charges(&w));
        }
        assert_eq!(seen[0], seen[1]);
    }
}

#[test]
fn what_he_said_between_two_files_that_move_together_is_not_named_again() {
    let mut w = World::new();
    let (first, second) = two_lists_and_a_statement(&mut w, true);
    let twin = twins(&w).pop().expect("asked");
    move_them(&mut w, &twin, &[(2, &first), (3, &second)]);
    let named = only_here(&w, 3);
    assert!(!named.contains(&(500, doc(2))), "{named:?}");
}

#[test]
fn ask_me_is_no_filing_that_goes_along_or_stands_against_one() {
    for leaving in [true, false] {
        let mut w = World::new();
        let (list, twin) = two_accounts(&mut w);
        let (stays, old) = (twelve_fifty(&w, 1).id, twelve_fifty(&w, 2).id);
        let (ask, real) = if leaving { (old, stays) } else { (stays, old) };
        w.answer(Decision::File(ask, Filing::Review));
        w.answer(Decision::File(real, Filing::Whole(Use::Personal)));
        move_them(&mut w, &twin, &[(2, &list)]);
        assert_eq!(twelve_fifty(&w, 1).filing, Some(Filing::Whole(Use::Personal)), "leaving: {leaving}");
        w.settle();
    }
}

// ---- a split, a category and a reason follow too ----

fn filing_of_the_one_left(w: &World) -> Option<Filing> {
    twelve_fifty(w, 1).filing
}

#[test]
fn a_split_and_a_category_follow_a_charge_that_joins_another() {
    for split in [true, false] {
        let mut w = World::new();
        let (list, twin) = two_accounts(&mut w);
        let fuel = w.category("Fuel", CategoryKind::Expense);
        let old = twelve_fifty(&w, 2).id;
        let filing = if split {
            Filing::Split(vec![(Use::Business(fuel.clone()), money(1_000)), (Use::Personal, money(250))])
        } else {
            Filing::Whole(Use::Business(fuel.clone()))
        };
        w.answer(Decision::File(old, filing));
        let click = move_them(&mut w, &twin, &[(2, &list)]);
        match filing_of_the_one_left(&w) {
            Some(Filing::Split(parts)) if split => {
                assert_eq!(parts.len(), 2);
                assert!(parts.contains(&(Use::Business(fuel.clone()), money(1_000))) && parts.contains(&(Use::Personal, money(250))));
            }
            Some(Filing::Whole(Use::Business(c))) if !split => assert_eq!(c, fuel),
            other => panic!("split {split}: {other:?}"),
        }
        assert!(!w.export().contains("\"review\""));
        w.settle();
        take_back(&mut w, &click);
        assert_eq!(filing_of_the_one_left(&w), None);
    }
}

/// How many reasons of his the records hold.
fn reasons(w: &World) -> usize {
    w.export().matches(&format!("<{}>", vocab::REASON)).count()
}

#[test]
fn the_same_filing_on_both_is_no_question_and_a_reason_only_one_gives_follows() {
    // A split always says why; a whole filing need not.
    for (split, stays_says_why) in [(true, true), (false, true), (false, false)] {
        let mut w = World::new();
        let (list, twin) = two_accounts(&mut w);
        let fuel = w.category("Fuel", CategoryKind::Expense);
        let (stays, old) = (twelve_fifty(&w, 1).id, twelve_fifty(&w, 2).id);
        let parts = vec![(Use::Business(fuel.clone()), money(1_000)), (Use::Personal, money(250))];
        // The same parts, named the other way round.
        let turned: Vec<_> = parts.iter().rev().cloned().collect();
        let (there, here) = if split {
            (Filing::Split(turned), Filing::Split(parts))
        } else {
            (Filing::Whole(Use::Business(fuel.clone())), Filing::Whole(Use::Business(fuel)))
        };
        let why = stays_says_why.then(|| "because".into());
        w.answers(&[Answer { decision: Decision::File(stays, there), reason: why }]);
        w.answer(Decision::File(old, here));
        let before = reasons(&w);
        move_them(&mut w, &twin, &[(2, &list)]);
        assert!(!w.export().contains("\"review\""), "the two say the same");
        match filing_of_the_one_left(&w) {
            Some(Filing::Split(p)) => assert!(split && p.len() == 2),
            Some(Filing::Whole(Use::Business(_))) => assert!(!split),
            _ => panic!("it is filed as both were"),
        }
        assert_eq!(reasons(&w) - before, usize::from(!stays_says_why), "stays says why: {stays_says_why}");
        w.settle();
    }
}

#[test]
fn dates_and_amounts_on_both_ask_only_where_they_differ() {
    for differ in [true, false] {
        let mut w = World::new();
        let (list, twin) = two_accounts(&mut w);
        let (stays, old) = (twelve_fifty(&w, 1).id, twelve_fifty(&w, 2).id);
        w.answer(Decision::Date(stays, date((2025, 6, if differ { 5 } else { 4 }))));
        w.answer(Decision::Date(old, date((2025, 6, 4))));
        move_them(&mut w, &twin, &[(2, &list)]);
        let row = twelve_fifty(&w, 1);
        assert_eq!(row.date, date((2025, 6, if differ { 5 } else { 4 })), "the one that stays keeps its date");
        assert_eq!(w.export().contains("\"review\""), differ);
        assert_eq!(charges(&w).len(), 4);
        w.settle();
    }
}

// ---- a comparison of two accounts only, and one that records change under ----

#[test]
fn a_comparison_of_two_accounts_reads_no_other_and_starts_again_when_the_records_change() {
    let (statement, list) = (statement_of_june(), list_of_june());
    let mut w = World::new();
    filed(&mut w, 1, &statement);
    apart(&mut w, 2, &list);
    apart(&mut w, 3, &list);
    let (first, second, third) = (accounts(&w, 1), accounts(&w, 2), accounts(&w, 3));
    // A file that is stored and not read is compared with nothing.
    let stored = store_change(&w.model, &file(9, "file-9"), &mut Context { now: NOW, mint: &mut w.mint }).expect("stores").expect("new");
    w.commit(stored);
    assert!(twins(&w).iter().any(|t| t.from == third || t.to == third), "all three are alike");
    let pair = [second.clone(), first.clone()];
    let run = |w: &World, scan: &mut Scan| while !w.model.scan_on(scan, std::time::Duration::ZERO).expect("reads") {};
    let mut scan = w.model.scan_of(&pair).expect("begins");
    run(&w, &mut scan);
    let found = scan.twins();
    assert_eq!(found.len(), 1);
    assert_eq!((&found[0].from, &found[0].to, found[0].moves.clone()), (&second, &first, vec![doc(2)]));
    // Begun, and then he says the second is not from the first account.
    let mut scan = w.model.scan_of(&pair).expect("begins");
    assert!(!w.model.scan_on(&mut scan, std::time::Duration::ZERO).expect("reads"));
    w.answers(&[Answer { decision: Decision::NotAccount(doc(2), first.clone()), reason: None }]);
    run(&w, &mut scan);
    assert!(scan.twins().is_empty(), "his no counts, and the third account is still not read");
}

#[test]
fn a_file_with_nothing_final_on_the_shared_days_is_not_asked_about() {
    let mut w = World::new();
    filed(&mut w, 1, &june(&[on(1_250, (2025, 6, 2)), on(700, (2025, 6, 9))]));
    apart(&mut w, 2, &running(&[paid((3, 1), 100, "A1"), paid((6, 2), 1_250, "A2").pending(), paid((6, 9), 700, "A3").pending()]));
    assert!(alikes(&w).is_empty() && twins(&w).is_empty());
    w.settle();
}

#[test]
fn a_file_that_speaks_for_its_account_does_not_move_with_the_one_asked_about() {
    let statement = statement_of_june();
    let alike = card_list(&[((6, 2), 1_250), ((6, 9), 700), ((6, 12), 3_015)]);
    let unlike = card_list(&[((6, 4), 111), ((6, 5), 222), ((6, 6), 333)]);
    let mut w = World::new();
    filed(&mut w, 1, &statement);
    apart(&mut w, 2, &alike);
    let other = accounts(&w, 2);
    let asked = match try_file(&mut w, 3, &unlike, Account::Existing(other.clone()), true, &[]) {
        Err(BuildError::ReportDisagrees(asked)) => asked,
        done => panic!("{done:?}"),
    };
    let own: Vec<(Which, Pair)> = asked.into_iter().map(|a| (a.0, Pair::Own)).collect();
    assert!(try_file(&mut w, 3, &unlike, Account::Existing(other.clone()), true, &own).expect("files"));
    let twin = twins(&w).pop().expect("asked");
    assert_eq!((&twin.from, twin.moves.clone()), (&other, vec![doc(2)]));
    move_them(&mut w, &twin, &[(2, &alike)]);
    assert_eq!((accounts(&w, 2), accounts(&w, 3)), (accounts(&w, 1), other));
    w.settle();
}

// ---- E20 ----

/// An app that paid 2 to 6 rows from one card and received as much again and more, and the card's
/// list of what it paid: nothing on the app says who paid.
fn fed_without_through(seed: u64) -> (Reading, Reading) {
    let n = 2 + (seed % 5) as usize;
    let day = |i: usize| (1 + (seed % 9) as u8, 1 + ((seed as usize / 9 + 3 * i) % 27) as u8);
    let cents = |i: usize| 500 + ((seed as i64 * 37 + 911 * i as i64) % 9_000);
    let ids: Vec<String> = (0..2 * n + 1).map(|i| format!("F{seed}x{i}")).collect();
    let mut rows = vec![];
    for (i, id) in ids.iter().enumerate() {
        let spent = if i < n { cents(i) } else { -cents(i % n) };
        rows.push(Row { day: day(i % n), name: "Invented Shop", kind: "General Payment", status: "Completed", cents: spent, id: Box::leak(id.clone().into_boxed_str()) });
    }
    rows.sort_by_key(|r| r.day);
    let card: Vec<((u8, u8), i64)> = (0..n).map(|i| (day(i), cents(i))).collect();
    (running(&rows), card_list(&card))
}

#[test]
fn a_fed_app_and_what_feeds_it_are_left_alone() {
    let read = |made: &harvest_synth::table::TableMade| read_table(&made.csv).expect("the generated file reads");
    for seed in 0..300u64 {
        let mut w = World::new();
        if seed % 3 == 0 {
            // Without `through`.
            let (app, card) = fed_without_through(seed);
            apart(&mut w, 1, &app);
            apart(&mut w, 2, &card);
        } else {
            // With it: the app names who paid, so those rows are left out.
            let shape = if seed % 3 == 1 { TableShape::AppMonth(22) } else { TableShape::AppList };
            let fed = fed_app(shape, seed, 6 + (seed % 7) as usize);
            apart(&mut w, 1, &read(&fed.app));
            for (n, made) in [(2, &fed.card), (3, &fed.bank)] {
                if !made.truth.lines.is_empty() {
                    apart(&mut w, n, &read(made));
                }
            }
        }
        let found = alikes(&w);
        assert!(found.is_empty(), "seed {seed}: {} asked", found.len());
    }
}

#[test]
fn a_pay_list_beside_its_bank_with_other_rows_is_left_alone() {
    let paid = [((6, 2), 1_250), ((6, 9), 700), ((6, 12), 3_015), ((6, 20), 400)];
    let mut text = "Date,Type,Description,Amount\n".to_owned();
    for ((_, d), cents) in paid {
        text += &format!("\"Jun {d:02}, 2025\",Payment,INVENTED PERSON,-{}0000\n", plain(cents));
    }
    let pay = read_table(text.as_bytes()).expect("reads");
    let mut bank = paid.to_vec();
    bank.extend([((6, 3), 11_000), ((6, 4), 2_200), ((6, 5), 3_300), ((6, 10), 4_400), ((6, 18), 5_500)]);
    let mut w = World::new();
    apart(&mut w, 1, &pay);
    apart(&mut w, 2, &bank_list(&bank));
    assert!(alikes(&w).is_empty());
}

// ---- what a round of deliberate faults went unnoticed ----

#[test]
fn a_payment_he_joins_to_a_transfer_is_a_payment() {
    // Fault M3 (lines that ask no longer come first): the joined charge would read as a transfer and he would not be asked what the money was for.
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, ""), paid((3, 5), 4_000, "").transfer()]));
    filed(&mut w, 2, &running(&[paid((3, 5), 4_000, ""), paid((3, 9), 800, "")]));
    let of = |w: &World, kind| w.rows(2025).into_iter().find(|r| r.amount.cents() == 4_000 && r.kind == kind).expect("that charge").id;
    let (transfer, payment) = (of(&w, Kind::Transfer), of(&w, Kind::Paid));
    let line = w.model.lines(&payment).expect("its lines")[0].0.clone();
    w.answer(Decision::Pair(line, Pair::With(transfer)));
    let forty: Vec<Kind> = charges(&w).iter().filter(|c| c.1 == 4_000).map(|c| c.2).collect();
    assert_eq!(forty, [Kind::Paid]);
    w.settle();
}

/// A list he has given his word about, read again by a newer reader that finds `other`: he is
/// asked, and until he answers nothing changes.
#[track_caller]
fn asked_again(other: &[((u8, u8), i64)]) {
    let mut w = World::new();
    filed(&mut w, 1, &bank_list(&[((3, 9), 4_050), ((3, 2), -900), ((3, 1), 100)]));
    let (counted, before) = (charges(&w), w.export());
    w.model.pretend_reader_version(harvest_core::read::VERSION + 1);
    let done = try_file(&mut w, 1, &bank_list(other), Account::ByRule, false, &[]);
    assert!(matches!(done, Err(BuildError::NotProven(_))), "{done:?}");
    assert_eq!((charges(&w), w.export()), (counted, before));
}

#[test]
fn his_word_is_not_for_other_money_that_came_in() {
    // Fault M5 (money in not compared): 9.01 would take the place of the 9.00 he agreed to, unasked.
    asked_again(&[((3, 9), 4_050), ((3, 2), -901), ((3, 1), 100)]);
}

#[test]
fn his_word_is_not_for_another_number_of_rows() {
    // Fault M8 (rows not compared): a fourth charge would appear, the totals unchanged, unasked.
    asked_again(&[((3, 9), 4_000), ((3, 9), 50), ((3, 2), -900), ((3, 1), 100)]);
}

#[test]
fn one_hold_explains_one_payment_only() {
    // Fault M7 (a hold is not used up): a second payment of 40.00 that the first export lacks would be counted without asking him.
    let mut w = World::new();
    filed(&mut w, 1, &running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "H1").hold(), paid((3, 25), 800, "A3")]));
    let two = running(&[paid((3, 1), 700, "A1"), paid((3, 5), 4_000, "C1"), paid((3, 5), 4_000, "C2"), paid((3, 25), 800, "A3")]);
    let account = Account::Existing(accounts(&w, 1));
    let done = try_file(&mut w, 2, &two, account, true, &[]);
    let Err(BuildError::ReportDisagrees(asked)) = done else { panic!("asked: {done:?}") };
    assert_eq!(asked.len(), 1, "{asked:?}");
}

#[test]
fn an_export_that_ends_before_the_posting_day_counts_the_purchase_once() {
    // Fault M12 (posting day asked of exports too): the purchase of 3 June, posted on the 5th, would not be found again, and he would be asked or see it twice.
    let day = |d| (2025, 6, d);
    let purchase = Ln { made: Some(day(3)), ..posted(1_250, day(5)) };
    let mut w = World::new();
    filed(&mut w, 1, &june(&[made(700, day(1)), purchase]));
    let account = Account::Existing(accounts(&w, 1));
    let done = try_file(&mut w, 2, &running(&[paid((6, 1), 700, "A1"), paid((6, 3), 1_250, "A2")]), account, true, &[]);
    assert!(matches!(done, Ok(true)), "{done:?}");
    assert_eq!(charges(&w), [((6, 1), 700, Kind::Purchase), ((6, 3), 1_250, Kind::Purchase)]);
    w.settle();
}
