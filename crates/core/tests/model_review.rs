//! What the independent review and a run with real papers found. Every value is invented.
mod common;
use common::*;
use harvest_core::{
    model::{ids::TransactionId, *},
    read::{Kind, VERSION},
};

fn june(lines: &[Ln]) -> harvest_core::read::Reading {
    card("1111", Some((2025, 5, 21)), (2025, 6, 20), lines)
}
fn two() -> Vec<Ln> {
    vec![on(1_250, (2025, 6, 2)), on(700, (2025, 6, 3))]
}
fn held(w: &World) -> Vec<(i64, Option<Held>)> {
    let mut out: Vec<_> = w.rows(2025).iter().map(|r| (r.amount.cents(), r.held)).collect();
    out.sort_by_key(|h| h.0);
    out
}
fn only_account(w: &World) -> Account {
    Account::Existing(w.rows(2025)[0].account.clone())
}

// ---- A: an account is never opened in silence beside papers that could be its own ----

/// Three yearly reports without a card number and twelve statements of one card; four of the
/// statements in each year, every charge on both.
fn papers_of_one_card() -> Vec<harvest_core::read::Reading> {
    let mut out = vec![];
    for year in 2023..=2025 {
        let mut of_year = vec![];
        for month in [2u8, 4, 7, 10] {
            let cents = i64::from(year) * 100 + i64::from(month);
            let lines = [on(cents, (year, month, 3)), on(999, (year, month, 9))];
            of_year.extend(lines.iter().cloned());
            out.push(card("1111", Some((year, month - 1, 20)), (year, month, 20), &lines));
        }
        out.push(report_unnumbered(year, &of_year));
    }
    out
}

/// Files the papers in this order, answering every account question with the one account there is.
fn filed_in(order: &[usize]) -> (Vec<(usize, i64)>, usize) {
    let papers = papers_of_one_card();
    let mut w = World::new();
    let mut questions = 0;
    let mut known = None;
    for &i in order {
        let n = i as u8 + 1;
        match w.build(n, &papers[i], Account::ByRule, &[]) {
            Ok(built) => {
                w.commit(built.expect("new"));
            }
            Err(BuildError::WhichAccount(candidates)) => {
                questions += 1;
                assert_eq!(candidates, known.clone().into_iter().collect::<Vec<_>>(), "order {order:?}, paper {i}");
                w.add_as(n, &papers[i], Account::Existing(candidates[0].clone()), &[]);
            }
            Err(other) => panic!("order {order:?}, paper {i}: {other:?}"),
        }
        known = known.or_else(|| (2023..=2025).flat_map(|y| w.rows(y)).map(|r| r.account).next());
    }
    w.settle();
    ((2023..=2025).map(|y| w.total(y)).collect(), questions)
}

#[test]
fn a_report_without_a_card_number_never_doubles_the_card() {
    // Papers 0..5 are 2023 (the report is the fifth), and so on.
    let reports_first: Vec<usize> = [4, 9, 14].into_iter().chain((0..15).filter(|i| i % 5 != 4)).collect();
    let statements_first: Vec<usize> = (0..15).filter(|i| i % 5 != 4).chain([4, 9, 14]).collect();
    let mixed: Vec<usize> = (0..15).map(|i| (i * 7 + 4) % 15).collect();
    let in_turn: Vec<usize> = (0..15).collect();
    let right = vec![(8, 813_219), (8, 813_619), (8, 814_019)];
    for order in [reports_first, statements_first, mixed, in_turn] {
        let (totals, questions) = filed_in(&order);
        assert_eq!(totals, right, "order {order:?}");
        assert!(questions >= 1, "order {order:?}");
    }
}

#[test]
fn which_account_names_every_account_that_could_be_it() {
    let mut w = World::new();
    w.add(1, &june(&two()));
    let first = only_account(&w);
    let Account::Existing(first) = first else { unreachable!() };
    // Another ending on another layout is surely another card.
    let other = card_as("one-date-card", Some("2222"), Some((2025, 5, 21)), (2025, 6, 20), &[on(300, (2025, 6, 4))]);
    w.add(2, &other);
    let second = w.rows(2025).into_iter().find(|r| r.amount.cents() == 300).unwrap().account;
    // Without an ending, any account could be it.
    let mut both = vec![first.clone(), second.clone()];
    both.sort();
    assert_eq!(w.refusal(3, &report_unnumbered(2025, &two()), Account::ByRule, &[]), BuildError::WhichAccount(both));
    // A card with no statement left in force could be this one.
    w.remove(2);
    let third = card_as("third-card", Some("3333"), Some((2025, 5, 21)), (2025, 6, 20), &[on(400, (2025, 6, 5))]);
    assert_eq!(w.refusal(4, &third, Account::ByRule, &[]), BuildError::WhichAccount(vec![second]));
    w.settle();
}

// ---- B: undoing "one charge" counts nothing in silence ----

/// The statement says 12.50 where the report says 13.00; he says they are one charge, gives the
/// amount and files it.
fn one_charge_said() -> (World, TransactionId, Built0) {
    let mut w = World::new();
    w.add(1, &june(&two()));
    let account = only_account(&w);
    let year = report("1111", 2025, &[on(1_300, (2025, 6, 2)), on(700, (2025, 6, 3))]);
    let tx = w.id(2025, 1_250);
    let filed = w.add_as(2, &year, account, &[(Which::Line(1), Pair::With(tx.clone()))]);
    w.answer(Decision::Amount(tx.clone(), money(1_300)));
    (w, tx, filed)
}

#[test]
fn undoing_one_charge_holds_the_line_until_he_answers() {
    let (mut w, tx, filed) = one_charge_said();
    assert_eq!(w.total(2025), (2, 2_000));
    let pairing = filed.answers[filed.answers.len() - 1..].to_vec();
    let built = w.try_undo(Undo::Answers(&pairing)).expect("undoes");
    let undo = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
    w.commit(built);
    assert_eq!(held(&w), [(700, None), (1_300, None), (1_300, Some(Held::NotAnswered))]);
    assert_eq!(w.total(2025), (2, 2_000), "nothing counts twice");
    w.settle();
    // Redone: one charge again.
    let redo = w.undo(&undo);
    assert_eq!(held(&w), [(700, None), (1_300, None)]);
    w.undo(&redo);
    // Answered "two", then that answer taken back: held as before it.
    let asked = w.rows(2025).into_iter().find(|r| r.held.is_some()).unwrap().id;
    let line = w.model.lines(&asked).unwrap()[0].0.clone();
    let said = w.answer(Decision::Pair(line.clone(), Pair::Own));
    assert_eq!(w.total(2025), (3, 3_300));
    w.undo(&said);
    assert_eq!(held(&w)[2], (1_300, Some(Held::NotAnswered)));
    // Answered "one" again.
    w.answer(Decision::Pair(line, Pair::With(tx)));
    assert_eq!(held(&w), [(700, None), (1_300, None)]);
    w.settle();
}

#[test]
fn undoing_one_charge_of_a_may_repeat_holds_it_and_of_two_changes_nothing() {
    for one in [true, false] {
        let mut w = World::new();
        w.add(1, &june(&[made(800, (2025, 6, 3))]));
        let account = only_account(&w);
        let year = report("1111", 2025, &[posted(800, (2025, 6, 5))]);
        let there = w.id(2025, 800);
        let said = if one { vec![(Which::Line(1), Pair::With(there))] } else { vec![(Which::Line(1), Pair::Own), (Which::Held(there), Pair::Own)] };
        let filed = w.add_as(2, &year, account, &said);
        let before = w.total(2025);
        let pairing = filed.answers[filed.answers.len() - said.len()..].to_vec();
        let built = w.try_undo(Undo::Answers(&pairing)).expect("undoes");
        w.commit(built);
        assert_eq!(w.total(2025), before, "one: {one}");
        let waiting = w.rows(2025).iter().filter(|r| r.held == Some(Held::NotAnswered)).count();
        assert_eq!(waiting, usize::from(one));
        w.settle();
    }
}

// ---- C: a paper moved to another account ----

/// A statement and a second paper showing its charges; the statement is then said to belong to a
/// new account.
fn moved(second: &harvest_core::read::Reading) {
    let mut w = World::new();
    let statement = june(&two());
    w.add(1, &statement);
    let account = only_account(&w);
    w.add_as(2, second, account, &[]);
    let fuel = w.category("Fuel", CategoryKind::Expense);
    w.answer(Decision::File(w.id(2025, 1_250), Filing::Whole(Use::Business(fuel.clone()))));
    let before = w.rows(2025);
    let totals = w.model.year_totals(2025).unwrap();
    let choice = w.add_as(1, &statement, Account::New, &[]);
    assert_eq!(w.total(2025), (2, 1_950), "each charge still counts once");
    assert_eq!(held(&w).iter().filter(|h| h.1 == Some(Held::NotAnswered)).count(), 2);
    w.settle();
    let undone = w.undo(&choice);
    assert_eq!((w.rows(2025), w.model.year_totals(2025).unwrap()), (before, totals));
    w.settle();
    w.undo(&undone);
    assert_eq!(w.total(2025), (2, 1_950));
    // A newer reader reads the moved paper: still not answered.
    w.model.pretend_reader_version(VERSION + 1);
    w.add(1, &statement);
    assert_eq!(w.total(2025), (2, 1_950));
    w.settle();
}

#[test]
fn moving_a_statement_away_from_its_report_counts_nothing_twice() {
    moved(&report("1111", 2025, &two()));
}

#[test]
fn moving_one_of_two_copies_counts_nothing_twice() {
    moved(&june(&two()));
}

#[test]
fn replacing_into_another_account_counts_nothing_twice() {
    let mut w = World::new();
    w.add(1, &june(&two()));
    let account = only_account(&w);
    w.add_as(2, &report("1111", 2025, &two()), account, &[]);
    let reading = june(&two());
    let intake = Intake { file: file(3, "c.pdf"), reading: &reading, account: Account::New, pairs: &[] };
    let built = replace_change(&w.model, &doc(1), &intake, None, &mut Context { now: NOW, mint: &mut w.mint }).unwrap();
    w.commit(built);
    assert_eq!(w.total(2025), (2, 1_950));
    w.settle();
}

// ---- D: an older reader never files over a newer reading ----

#[test]
fn an_older_reader_leaves_a_newer_reading_alone() {
    let mut w = World::new();
    w.model.pretend_reader_version(VERSION + 1);
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let refused = w.build(9, &june(&[on(1, (2025, 6, 2))]), Account::ByRule, &[]);
    assert!(refused.is_err());
    let mut mint = Counted(9_000);
    let built = refused_change(&w.model, &file(9, "x.pdf"), Refused::MayRepeat, &mut Context { now: NOW, mint: &mut mint });
    w.commit(built.unwrap().unwrap());
    w.model.pretend_reader_version(VERSION);
    assert!(w.build(1, &june(&[on(1_300, (2025, 6, 2))]), Account::ByRule, &[]).unwrap().is_none());
    let again = refused_change(&w.model, &file(9, "x.pdf"), Refused::MayRepeat, &mut Context { now: NOW, mint: &mut mint });
    assert!(again.unwrap().is_none());
}

// ---- F: a correction replaces every copy ----

#[test]
fn a_replacement_takes_out_every_copy() {
    let mut w = World::new();
    let reading = june(&two());
    w.add(1, &reading);
    w.add(2, &reading);
    w.add(3, &reading);
    let fixed = june(&[on(1_300, (2025, 6, 2)), on(700, (2025, 6, 3))]);
    let done = w.replace(2, 4, &fixed);
    assert_eq!((w.total(2025), done.answers.len()), ((2, 2_000), 3));
    for n in 1..=3 {
        assert!(matches!(w.model.document(&doc(n)), Ok(State::Out(_))), "document {n}");
    }
    w.settle();
    w.undo(&done);
    assert_eq!(w.total(2025), (2, 1_950));
    assert!(matches!(w.model.document(&doc(4)), Ok(State::Out(_))));
    w.settle();
}

// ---- G: a question names a line of this reading ----

#[test]
fn a_question_names_the_line_of_the_newer_reading() {
    let mut w = World::new();
    let low = |cents, row| on(cents, (2025, 6, 2)).row(row);
    w.add(1, &june(&[low(500, 1), low(700, 2)]));
    let account = only_account(&w);
    let year = |lines: &[Ln]| report("1111", 2025, lines);
    let third = on(900, (2025, 6, 9)).row(3);
    // Filed with 900 as a charge of its own, then that is taken back.
    let filed = w.add_as(2, &year(&[low(500, 1), low(700, 2), third.clone()]), account, &[(Which::Line(3), Pair::Own)]);
    let built = w.try_undo(Undo::Answers(&filed.answers[filed.answers.len() - 1..])).unwrap();
    w.commit(built);
    // The newer reader finds one line more at the top.
    w.model.pretend_reader_version(VERSION + 1);
    let newer = year(&[on(300, (2025, 6, 9)).row(0), low(500, 1), low(700, 2), third]);
    let BuildError::ReportDisagrees(asked) = w.refusal(2, &newer, Account::ByRule, &[]) else { panic!("asked") };
    let numbers: Vec<_> = asked.iter().map(|a| a.0.clone()).collect();
    assert_eq!(numbers, [Which::Line(1), Which::Line(4)]);
    let pairs = [(Which::Line(1), Pair::Own), (Which::Line(4), Pair::Own)];
    w.add_as(2, &newer, Account::ByRule, &pairs);
    assert_eq!(w.total(2025), (4, 2_400));
    w.settle();
}

// ---- H: a reading that was never in force is not followed ----

#[test]
fn a_reading_under_an_undone_answer_is_not_followed() {
    let mut w = World::new();
    let statement = june(&two());
    w.add(1, &statement);
    let account = only_account(&w);
    w.add_as(2, &report("1111", 2025, &two()), account, &[]);
    let fuel = w.category("Fuel", CategoryKind::Expense);
    w.answer(Decision::File(w.id(2025, 1_250), Filing::Whole(Use::Business(fuel))));
    let totals = w.model.year_totals(2025).unwrap();
    let choice = w.add_as(1, &statement, Account::New, &[]);
    w.undo(&choice);
    w.model.pretend_reader_version(VERSION + 1);
    w.add(1, &statement);
    assert_eq!(w.model.year_totals(2025).unwrap(), totals);
    w.settle();
}

// ---- E: finding candidates by day changes nothing ----

struct Random(u64);
impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

/// Few amounts and few days, so that the same charge could often be several.
fn random_line(r: &mut Random, month: u8) -> Ln {
    let cents = [500, 999, 1_250, 1_599][r.below(4) as usize];
    let day = (2025, month, 1 + r.below(4) as u8);
    let line = match r.below(10) {
        0 => made(cents, day),
        1 => posted(cents, day),
        2 => fee(cents),
        3 => fee(cents).kind(Kind::Interest),
        4 => Ln { posted: Some((2025, month, 1 + r.below(4) as u8)), ..on(cents, day) },
        _ => on(cents, day),
    };
    match r.below(4) {
        0 => line.reference(&format!("R{}", r.below(5))),
        _ => line,
    }
}

fn random_paper(r: &mut Random) -> harvest_core::read::Reading {
    let month = 3 + r.below(3) as u8;
    let lines: Vec<Ln> = (0..1 + r.below(5)).map(|_| random_line(r, month)).collect();
    match r.below(3) {
        // A report prints a day on every line.
        0 => {
            let dated: Vec<Ln> = lines.into_iter().map(|l| if l.made.or(l.posted).is_none() { Ln { posted: Some((2025, month, 2)), ..l } } else { l }).collect();
            report("1111", 2025, &dated)
        }
        _ => card("1111", Some((2025, month - 1, 20)), (2025, month, 20), &lines),
    }
}

/// Files the paper, answering what is asked with "a charge of its own" or the one account.
fn settle_paper(w: &mut World, n: u8, reading: &harvest_core::read::Reading) -> Vec<String> {
    let mut account = Account::ByRule;
    let mut pairs: Vec<(Which, Pair)> = vec![];
    let mut said = vec![];
    for _ in 0..4 {
        match w.build(n, reading, account.clone(), &pairs) {
            Ok(built) => {
                if let Some(built) = built {
                    w.commit(built);
                }
                said.push("filed".to_string());
                return said;
            }
            Err(error) => {
                said.push(format!("{error:?}"));
                match error {
                    BuildError::WhichAccount(found) => account = Account::Existing(found[0].clone()),
                    BuildError::MayRepeat(asked) => pairs.extend(asked.iter().map(|a| (Which::Line(a.0), Pair::Own))),
                    BuildError::ReportDisagrees(asked) => pairs.extend(asked.iter().map(|a| (a.0.clone(), Pair::Own))),
                    _ => return said,
                }
                pairs.dedup_by(|a, b| a.0 == b.0);
            }
        }
    }
    said
}

fn oracle(seeds: std::ops::Range<u64>) {
    for seed in seeds {
        let mut r = Random(seed + 1);
        let (mut fast, mut slow) = (World::new(), World::new());
        slow.model.pretend_slow_lookups();
        for n in 1..=10u8 {
            let reading = random_paper(&mut r);
            assert_eq!(settle_paper(&mut fast, n, &reading), settle_paper(&mut slow, n, &reading), "seed {seed}, paper {n}");
            if r.below(5) == 0 {
                let which = 1 + r.below(u64::from(n)) as u8;
                for w in [&mut fast, &mut slow] {
                    if matches!(w.model.document(&doc(which)), Ok(State::In(_))) {
                        w.remove(which);
                    }
                }
            }
            assert_eq!(fast.export(), slow.export(), "seed {seed}, paper {n}");
        }
        fast.settle();
    }
}

#[test]
fn looking_up_by_day_pairs_as_looking_up_by_amount_1() {
    oracle(0..10);
}
#[test]
fn looking_up_by_day_pairs_as_looking_up_by_amount_2() {
    oracle(10..20);
}
#[test]
fn looking_up_by_day_pairs_as_looking_up_by_amount_3() {
    oracle(20..30);
}
#[test]
fn looking_up_by_day_pairs_as_looking_up_by_amount_4() {
    oracle(30..40);
}

// ---- round 2: "one charge" said from either side settles the pair ----

/// Every charge held as not answered has its question.
fn waiting(w: &World) -> Vec<Row> {
    let found: Vec<Row> = w.rows(2025).into_iter().filter(|r| r.held == Some(Held::NotAnswered)).collect();
    for row in &found {
        assert!(!w.model.may_be_one_with(&row.id).unwrap().is_empty(), "a held charge with no question");
    }
    found
}

/// The statement is read again after "one charge" was taken back, and asks from its own side.
#[test]
fn one_charge_said_from_the_other_paper_settles_it() {
    let (mut w, tx, filed) = one_charge_said();
    let pairing = filed.answers[filed.answers.len() - 1..].to_vec();
    let built = w.try_undo(Undo::Answers(&pairing)).expect("undoes");
    w.commit(built);
    let held_one = waiting(&w).remove(0).id;
    assert_eq!(w.model.may_be_one_with(&held_one).unwrap(), std::slice::from_ref(&tx));
    w.model.pretend_reader_version(VERSION + 1);
    let statement = june(&two());
    let BuildError::ReportDisagrees(asked) = w.refusal(1, &statement, Account::ByRule, &[]) else { panic!("asked") };
    // The report's line is asked about too; one answer says both.
    assert_eq!(asked[0], (Which::Line(1), vec![held_one.clone()]));
    w.add_as(1, &statement, Account::ByRule, &[(Which::Line(1), Pair::With(held_one))]);
    assert_eq!(held(&w), [(700, None), (1_300, None)]);
    assert_eq!(w.total(2025), (2, 2_000), "counted once, with his amount");
    w.settle();
}

/// Statement and report share two charges, one of them filed; the statement is moved.
fn statement_moved() -> (World, Account) {
    let mut w = World::new();
    let statement = june(&two());
    w.add(1, &statement);
    let account = only_account(&w);
    w.add_as(2, &report("1111", 2025, &two()), account, &[]);
    let fuel = w.category("Fuel", CategoryKind::Expense);
    w.answer(Decision::File(w.id(2025, 1_250), Filing::Whole(Use::Business(fuel))));
    w.add_as(1, &statement, Account::New, &[]);
    let new = w.rows(2025).into_iter().find(|r| r.held.is_some()).map(|r| Account::Existing(r.account)).expect("held");
    (w, new)
}

#[test]
fn the_report_follows_the_statement_and_one_charge_counts_once() {
    let (mut w, new) = statement_moved();
    let year = report("1111", 2025, &two());
    let BuildError::ReportDisagrees(asked) = w.refusal(2, &year, new.clone(), &[]) else { panic!("asked") };
    let pairs: Vec<_> = asked.iter().filter_map(|(which, same)| same.first().map(|t| (which.clone(), Pair::With(t.clone())))).collect();
    w.add_as(2, &year, new, &pairs);
    assert_eq!(held(&w), [(700, None), (1_250, None)]);
    assert_eq!(w.total(2025), (2, 1_950));
    assert!(w.rows(2025).iter().any(|r| r.amount.cents() == 1_250 && r.filing.is_some()), "his filing holds");
    w.settle();
}

#[test]
fn a_parted_line_takes_one_charge_and_two() {
    for one in [true, false] {
        let (mut w, _) = statement_moved();
        for row in waiting(&w) {
            let there = w.model.may_be_one_with(&row.id).unwrap()[0].clone();
            let line = w.model.lines(&row.id).unwrap()[0].0.clone();
            let said = if one { Pair::With(there) } else { Pair::Own };
            w.answer(Decision::Pair(line, said));
        }
        assert!(waiting(&w).is_empty());
        assert_eq!(w.total(2025), if one { (2, 1_950) } else { (4, 3_900) }, "one: {one}");
        w.settle();
        // A newer reader changes nothing about it.
        w.model.pretend_reader_version(VERSION + 1);
        w.add(1, &june(&two()));
        assert_eq!(w.total(2025), if one { (2, 1_950) } else { (4, 3_900) });
        w.settle();
    }
}

/// Nothing left to be one with: nothing to ask, and the charge counts.
#[test]
fn taking_the_other_paper_out_ends_the_question() {
    let (mut w, _) = statement_moved();
    let out = w.remove(2);
    assert!(waiting(&w).is_empty());
    assert_eq!(w.total(2025), (2, 1_950));
    w.settle();
    w.undo(&out);
    assert_eq!((waiting(&w).len(), w.total(2025)), (2, (2, 1_950)));
    w.settle();
}

#[test]
fn an_older_reader_does_not_file_over_a_newer_reading_under_another_account() {
    let mut w = World::new();
    w.model.pretend_reader_version(VERSION + 1);
    w.add(1, &june(&two()));
    w.model.pretend_reader_version(VERSION);
    assert!(w.build(1, &june(&[on(1, (2025, 6, 2))]), Account::New, &[]).unwrap().is_none());
}

// ---- every held charge has a question, and each answer ends the hold ----

/// Answers the first line of a held charge and says what the total became.
fn try_both(w: &mut World, row: &Row, seed: u64) {
    let there = w.model.may_be_one_with(&row.id).unwrap();
    let line = w.model.lines(&row.id).unwrap()[0].0.clone();
    for said in [Pair::Own, Pair::With(there[0].clone())] {
        let before = w.total(2025);
        let other = w.rows(2025).into_iter().find(|r| r.id == there[0]).expect("the other charge");
        let answer = w.answers(&[Answer { decision: Decision::Pair(line.clone(), said.clone()), reason: None }]);
        let rows = w.rows(2025);
        let not_answered = |id: &TransactionId| rows.iter().any(|r| r.id == *id && r.held == Some(Held::NotAnswered));
        let after = w.total(2025);
        match &said {
            Pair::Own => {
                assert!(!not_answered(&row.id), "seed {seed}: \"two\" ends the hold");
                assert_eq!(after, (before.0 + 1, before.1 + row.amount.cents()), "seed {seed}: two");
            }
            Pair::With(t) => {
                assert!(!not_answered(t) && !not_answered(&row.id), "seed {seed}: \"one\" ends the hold");
                // One charge of two amounts is asked for its amount before it counts.
                let differ = rows.iter().any(|r| r.held == Some(Held::SourcesDisagree) && (r.id == *t || r.id == row.id));
                let expected = if differ && other.held.is_none() { (before.0 - 1, before.1 - other.amount.cents()) } else { before };
                assert_eq!(after, expected, "seed {seed}: one");
            }
        }
        w.settle();
        w.undo(&answer);
    }
}

/// Moves, readings by a newer reader, removals, undos and answers in a random order.
fn questions(seeds: std::ops::Range<u64>) -> usize {
    let mut seen = 0;
    for seed in seeds {
        let mut r = Random(seed + 3);
        let mut w = World::new();
        // A statement, a report of the same charges with one that differs, a second copy, and
        // any other paper.
        let lines: Vec<Ln> = (0..1 + r.below(3)).map(|_| random_line(&mut r, 4)).map(|l| Ln { made: Some(l.made.unwrap_or((2025, 4, 2))), posted: Some(l.posted.unwrap_or((2025, 4, 2))), ..l }).collect();
        let mut yearly = lines.clone();
        if r.below(2) == 0 {
            yearly[0].cents += 100;
        }
        let statement = card("1111", Some((2025, 3, 20)), (2025, 4, 20), &lines);
        let copy = card("1111", Some((2025, 3, 20)), (2025, 4, 20), &lines);
        let papers = [statement, report("1111", 2025, &yearly), copy, random_paper(&mut r)];
        let mut done = vec![];
        for (n, paper) in papers.iter().enumerate().take(2 + r.below(3) as usize) {
            settle_paper(&mut w, n as u8 + 1, paper);
        }
        let mut version = VERSION;
        for step in 0..14u64 {
            let n = r.below(4) as usize;
            match r.below(6) {
                0 => {
                    let account = if r.below(2) == 0 { Account::New } else { Account::ByRule };
                    if let Ok(Some(built)) = w.build(n as u8 + 1, &papers[n], account, &[]) {
                        done.push(built.click().cloned());
                        w.commit(built);
                    }
                }
                1 => {
                    version += 1;
                    w.model.pretend_reader_version(version);
                    settle_paper(&mut w, n as u8 + 1, &papers[n]);
                }
                2 if !done.is_empty() => {
                    let at = r.below(done.len() as u64) as usize;
                    if let Some(click) = done.swap_remove(at) {
                        if let Ok(built) = w.try_undo(Undo::Click(&click)) {
                            done.push(built.click().cloned());
                            w.commit(built);
                        }
                    }
                }
                3 if matches!(w.model.document(&doc(n as u8 + 1)), Ok(State::In(_))) => {
                    done.push(w.remove(n as u8 + 1).click);
                }
                _ => {
                    // Files it, saying "one charge" wherever that can be said.
                    let n8 = n as u8 + 1;
                    let pairs: Vec<(Which, Pair)> = match w.build(n8, &papers[n], Account::ByRule, &[]) {
                        Err(BuildError::ReportDisagrees(a)) => a.iter().map(|a| (a.0.clone(), a.1.first().map_or(Pair::Own, |t| Pair::With(t.clone())))).collect(),
                        Err(BuildError::MayRepeat(a)) => a.iter().map(|a| (Which::Line(a.0), Pair::With(a.1.clone()))).collect(),
                        _ => vec![],
                    };
                    match w.build(n8, &papers[n], Account::ByRule, &pairs) {
                        Ok(Some(built)) => {
                            done.push(built.click().cloned());
                            w.commit(built);
                        }
                        _ => {
                            settle_paper(&mut w, n8, &papers[n]);
                        }
                    }
                }
            }
            assert_eq!(harvest_core::model::check::all(&w.model).unwrap(), vec![], "seed {seed}, step {step}");
            for row in waiting(&w) {
                seen += 1;
                try_both(&mut w, &row, seed);
            }
        }
    }
    seen
}

#[test]
fn every_held_charge_has_a_question_1() {
    assert!(questions(0..5) > 0);
}
#[test]
fn every_held_charge_has_a_question_2() {
    assert!(questions(5..10) > 0);
}
#[test]
fn every_held_charge_has_a_question_3() {
    assert!(questions(10..15) > 0);
}
#[test]
fn every_held_charge_has_a_question_4() {
    assert!(questions(15..20) > 0);
}
#[test]
fn every_held_charge_has_a_question_5() {
    assert!(questions(20..25) > 0);
}
#[test]
fn every_held_charge_has_a_question_6() {
    assert!(questions(25..30) > 0);
}
#[test]
fn every_held_charge_has_a_question_7() {
    assert!(questions(30..35) > 0);
}
#[test]
fn every_held_charge_has_a_question_8() {
    assert!(questions(35..40) > 0);
}
#[test]
fn every_held_charge_has_a_question_9() {
    assert!(questions(40..45) > 0);
}

/// Until the records have words for what an export proves, none is filed as if it were a statement.
#[test]
fn a_table_is_not_filed_yet() {
    let mut w = World::new();
    let lists = [
        "Transaction Date,Transaction Description,Amount\n2025-03-04,An invented shop,- $40.5\n",
        "Date,Time,TimeZone,Name,Type,Status,Currency,Amount,Balance\n03/04/2025,09:00:00,PST,A shop,General Payment,Completed,USD,-4.00,6.00\n",
    ];
    for (n, text) in (1..).zip(lists) {
        let reading = harvest_core::read::read_table(text.as_bytes()).expect("it reads");
        assert!(matches!(w.refusal(n, &reading, Account::ByRule, &[]), BuildError::TableNotYet));
        assert!(matches!(w.refusal(n, &reading, Account::New, &[]), BuildError::TableNotYet));
    }
}
