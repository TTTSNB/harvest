//! What he says about accounts, shops, payments and missing papers (W2 section 3, F7 and F8).
//! Every value is invented and every seed is fixed.
mod common;
use common::*;
use harvest_core::{
    file::{days::NoPaper, links},
    model::{ids::*, *},
    read::{prove, read_table, Draft, Label, Proof, Reading, Rules},
};

const JUNE: (Day, Day) = ((2025, 5, 21), (2025, 6, 20));
const MAY: (Day, Day) = ((2025, 4, 21), (2025, 5, 20));

fn shop(cents: i64, day: Day, text: &str) -> Ln {
    Ln { description: vec![text.into()], ..on(cents, day) }
}

/// A card statement whose lines also print a card ending above them.
fn with_card(ending: &str, card_of_lines: &str, input: &[Ln]) -> Reading {
    let mut printed = lines(input);
    for line in &mut printed {
        line.card = Some(harvest_core::rows::Traced { value: card_of_lines.into(), text: card_of_lines.into(), region: line.region_of_amount() });
    }
    let total: i64 = input.iter().map(|l| l.cents).sum();
    let amount = |cents: i64| harvest_core::rows::Traced { value: money(cents), text: money(cents).to_string(), region: printed[0].amount.region };
    let day = |d: Day| harvest_core::rows::Traced { value: date(d), text: format!("{:02}/{:02}", d.1, d.2), region: printed[0].amount.region };
    let draft = Draft {
        totals: vec![(harvest_core::read::Kind::Purchase, amount(total))],
        previous: Some(amount(10_000)),
        new: Some(amount(10_000 + total)),
        opening: Some(day(JUNE.0)),
        closing: Some(day(JUNE.1)),
        account: Some(harvest_core::rows::Traced { value: ending.into(), text: ending.into(), region: printed[0].amount.region }),
        lines: printed,
        ..Draft::default()
    };
    prove(CARD, &Rules { proof: Proof::Balanced, required: &[Label::Closing], signed_totals: true }, draft).expect("adds up")
}

trait Region0 {
    fn region_of_amount(&self) -> harvest_core::rows::Region;
}
impl Region0 for harvest_core::read::Line {
    fn region_of_amount(&self) -> harvest_core::rows::Region {
        self.amount.region
    }
}

/// Payments through a service: every row was paid from somewhere else.
fn pay_list(rows: &[(u8, i64)]) -> Reading {
    let mut text = "Date,Type,Description,Amount\n".to_owned();
    for (day, cents) in rows {
        text += &format!("\"Jun {day:02}, 2025\",Payment,Invented Plumber,-{}.{:02}0000\n", cents / 100, cents % 100);
    }
    read_table(text.as_bytes()).expect("the invented list reads")
}

/// A card with a shop, a check and a transfer out; a second card with one row.
/// A list without a total, with his word that it is complete.
fn add_list(w: &mut World, n: u8, reading: &Reading) {
    let sum = |sign: i64| money(reading.lines().iter().map(|l| l.amount.value.cents() * sign).filter(|c| *c > 0).sum());
    let rows = reading.lines().len() as u32;
    let accepted = Some(Listing { rows, out: sum(1), into: sum(-1), ends: [1, rows] });
    let intake = Intake { file: file(n, "list.csv"), reading, account: Account::New, pairs: &[], accepted, click: None };
    let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
    w.commit(built);
}

struct Two {
    w: World,
    a: AccountId,
    b: AccountId,
    shop: TransactionId,
    check: TransactionId,
    other: TransactionId,
}

fn two() -> Two {
    let mut w = World::new();
    w.add(1, &card("1111", Some(JUNE.0), JUNE.1, &[shop(1_250, (2025, 6, 2), "RIVER HARDWARE #0412 DOVER NH"), shop(4_000, (2025, 6, 3), "CHECK 1088")]));
    w.add_as(2, &card("2222", Some(JUNE.0), JUNE.1, &[shop(-1_250, (2025, 6, 4), "PAYMENT THANK YOU")]), Account::New, &[]);
    let (a, b) = (account_of(&w, 1), account_of(&w, 2));
    let (s, c, o) = (w.id(2025, 1_250), w.id(2025, 4_000), w.id(2025, -1_250));
    Two { w, a, b, shop: s, check: c, other: o }
}

fn account_of(w: &World, n: u8) -> AccountId {
    w.model.documents().into_iter().find(|d| d.id == doc(n)).and_then(|d| d.account).expect("an account")
}

fn said(w: &World) -> Answers {
    w.model.answers().expect("reads")
}

/// The graphs the node of an answer is in.
fn graphs(w: &World, node: &str) -> Vec<String> {
    let export = w.export();
    let mut out: Vec<String> = export
        .lines()
        .filter(|l| l.starts_with(&format!("<{node}>")))
        .filter_map(|l| l.rsplit_once('<').map(|g| g.1.trim_end_matches("> .").to_owned()))
        .collect();
    out.sort();
    out.dedup();
    out.iter().map(|g| g.rsplit('/').next().unwrap_or_default().to_owned()).collect()
}

fn graph_of(w: &World, built: &Built0) -> Vec<String> {
    graphs(w, built.answers[0].as_str())
}

fn row(w: &World, year: i32, t: &TransactionId) -> Row {
    w.rows(year).into_iter().find(|r| r.id == *t).expect("the row")
}

fn refused(w: &mut World, decision: Decision) -> BuildError {
    let before = w.export();
    let error = w.try_answers(&[Answer { decision, reason: None }]).err().expect("refused");
    assert_eq!(w.export(), before, "nothing is written");
    error
}

fn own(whose: Whose) -> Owner {
    Owner { whose, card: None, since: None }
}

// ---- whose books ----

#[test]
fn the_set_up_is_one_click() {
    let mut t = two();
    let (a, b) = (t.a.clone(), t.b.clone());
    let click = t.w.answers(&[
        Answer { decision: Decision::Owner(a.clone(), own(Whose::Business(UsedFor::Business))), reason: None },
        Answer { decision: Decision::Owner(b.clone(), own(Whose::Own(UsedFor::Personal))), reason: None },
    ]);
    let found = said(&t.w);
    let mut roles: Vec<Role> = found.entities.iter().map(|e| e.role).collect();
    roles.sort_by_key(|r| *r as u8);
    assert_eq!(roles, [Role::Business, Role::Own], "one of each, made with the first answer");
    let day = date((2025, 6, 2));
    assert!(found.owner(&a, None, day).is_some_and(|o| o.owner.whose == Whose::Business(UsedFor::Business)));
    assert!(found.owner(&b, None, day).is_some_and(|o| o.owner.whose == Whose::Own(UsedFor::Personal)));
    assert!(graph_of(&t.w, &click) == ["shared"]);
    t.w.undo(&click);
    assert!(said(&t.w).owned.is_empty());
    // Said again: no second pair of books.
    t.w.answer(Decision::Owner(a, own(Whose::Own(UsedFor::Both))));
    assert_eq!(said(&t.w).entities.len(), 2);
    t.w.settle();
}

#[test]
fn a_later_word_holds_from_its_day_and_for_its_card() {
    let mut t = two();
    let a = t.a.clone();
    t.w.answer(Decision::Owner(a.clone(), own(Whose::Own(UsedFor::Both))));
    let later = Owner { since: Some(date((2026, 1, 1))), ..own(Whose::Own(UsedFor::Personal)) };
    let change = t.w.answer(Decision::Owner(a.clone(), later));
    let card = Owner { card: Some("8820".into()), ..own(Whose::Business(UsedFor::Business)) };
    t.w.answer(Decision::Owner(a.clone(), card));
    let found = said(&t.w);
    let whose = |found: &Answers, card: Option<&str>, day: Day| found.owner(&a, card, date(day)).map(|o| o.owner.whose.clone());
    assert!(whose(&found, None, (2025, 12, 31)) == Some(Whose::Own(UsedFor::Both)));
    assert!(whose(&found, None, (2026, 1, 1)) == Some(Whose::Own(UsedFor::Personal)));
    assert!(whose(&found, Some("8820"), (2025, 6, 1)) == Some(Whose::Business(UsedFor::Business)));
    assert!(whose(&found, Some("1002"), (2025, 6, 1)).is_none());
    t.w.undo(&change);
    assert!(whose(&said(&t.w), None, (2026, 1, 1)) == Some(Whose::Own(UsedFor::Both)));
    t.w.settle();
}

#[test]
fn another_company_and_the_owners_question() {
    let mut t = two();
    let (other, built) = entity_change(&t.w.model, "Invented Co", &mut Context { now: NOW, mint: &mut t.w.mint }).expect("named");
    t.w.commit(built);
    let taken = entity_change(&t.w.model, " invented co ", &mut Context { now: NOW, mint: &mut t.w.mint }).err();
    assert_eq!(taken, Some(BuildError::LabelTaken));
    let blank = entity_change(&t.w.model, " ", &mut Context { now: NOW, mint: &mut t.w.mint }).err();
    assert_eq!(blank, Some(BuildError::Empty));
    t.w.answer(Decision::Owner(t.b.clone(), own(Whose::Other(other.clone()))));
    assert!(said(&t.w).owner(&t.b, None, date((2025, 6, 4))).is_some_and(|o| o.owner.whose == Whose::Other(other.clone())));
    assert_eq!(said(&t.w).own_return, None);
    let no = t.w.answer(Decision::OwnReturn(false));
    let yes = t.w.answer(Decision::OwnReturn(true));
    assert_eq!(said(&t.w).own_return, Some(true));
    t.w.undo(&yes);
    assert_eq!(said(&t.w).own_return, Some(false));
    t.w.undo(&no);
    assert_eq!(said(&t.w).own_return, None);
    // The business is no other company.
    let business = said(&t.w).entities.into_iter().find(|e| e.role == Role::Business).expect("made").id;
    let a = t.a.clone();
    assert_eq!(refused(&mut t.w, Decision::Owner(a, own(Whose::Other(business)))), BuildError::Unknown);
    t.w.settle();
}

#[test]
fn an_account_without_papers_and_a_list_of_categories() {
    let mut t = two();
    let (loan, built) = account_change(&t.w.model, "Loan", &mut Context { now: NOW, mint: &mut t.w.mint }).expect("named");
    t.w.commit(built);
    let again = account_change(&t.w.model, "loan", &mut Context { now: NOW, mint: &mut t.w.mint }).err();
    assert_eq!(again, Some(BuildError::LabelTaken));
    t.w.answer(Decision::Owner(loan.clone(), own(Whose::Business(UsedFor::Business))));
    let list = vec![("Supplies".to_owned(), CategoryKind::Expense), ("Rent".to_owned(), CategoryKind::Income)];
    let built = categories_change(&t.w.model, &list, &mut Context { now: NOW, mint: &mut t.w.mint }).expect("both");
    t.w.commit(built);
    let before = t.w.export();
    let twice = vec![("Water".to_owned(), CategoryKind::Expense), ("water ".to_owned(), CategoryKind::Expense)];
    assert_eq!(categories_change(&t.w.model, &twice, &mut Context { now: NOW, mint: &mut t.w.mint }).err(), Some(BuildError::LabelTaken));
    assert_eq!(categories_change(&t.w.model, &[], &mut Context { now: NOW, mint: &mut t.w.mint }).err(), Some(BuildError::Empty));
    assert_eq!(t.w.export(), before);
    t.w.settle();
}

// ---- which account paid ----

#[test]
fn which_account_paid() {
    let mut t = two();
    let (a, b, shop) = (t.a.clone(), t.b.clone(), t.shop.clone());
    let about = |about, to: &[&AccountId], not: &[&AccountId]| PaidFrom {
        about,
        through: Some("card 5678".into()),
        to: to.iter().map(|x| (*x).clone()).collect(),
        not_from: not.iter().map(|x| (*x).clone()).collect(),
    };
    assert_eq!(refused(&mut t.w, Decision::PaidFrom(about(Ok(a.clone()), &[], &[]))), BuildError::Empty);
    assert_eq!(refused(&mut t.w, Decision::PaidFrom(about(Ok(a.clone()), &[&b], &[&b]))), BuildError::SameAccount);
    let account = t.w.answer(Decision::PaidFrom(about(Ok(a.clone()), &[&b], &[])));
    assert!(graph_of(&t.w, &account) == ["shared"]);
    let charge = t.w.answer(Decision::PaidFrom(about(Err(shop.clone()), &[], &[&b])));
    assert!(graph_of(&t.w, &charge) == ["2025"], "with its charge");
    let found = said(&t.w).paid_from;
    assert_eq!(found.len(), 2);
    assert!(found[0].number < found[1].number);
    assert!(found[0].about == Ok(a.clone()) && found[0].to == [b.clone()]);
    assert!(found[1].about == Err(shop.clone()) && found[1].not_from == [b.clone()]);
    // The charge moves to another year, and takes the answer about it along.
    t.w.answer(Decision::Date(shop.clone(), date((2024, 6, 2))));
    assert!(graph_of(&t.w, &charge) == ["2024"]);
    assert!(graph_of(&t.w, &account) == ["shared"]);
    let undone = t.w.undo(&charge);
    assert_eq!(said(&t.w).paid_from.len(), 1);
    assert!(graph_of(&t.w, &undone) == ["2024"]);
    t.w.undo(&undone);
    // An answer about a charge that is gone is none, until the paper is back.
    let gone = t.w.remove(1);
    assert_eq!(said(&t.w).paid_from.len(), 1);
    t.w.undo(&gone);
    assert_eq!(said(&t.w).paid_from.len(), 2);
    t.w.settle();
}

// ---- rules and pairs ----

#[test]
fn a_rule_stays_with_the_merchant_and_not_with_the_year() {
    let mut t = two();
    let shop = t.shop.clone();
    let supplies = t.w.category("Supplies", CategoryKind::Expense);
    let since = date((2025, 1, 1));
    let business = Always { used: AlwaysUse::Business(supplies.clone(), Some(money(2_500))), since };
    let first = t.w.answer(Decision::Always(shop.clone(), business.clone()));
    assert!(graph_of(&t.w, &first) == ["shared"]);
    t.w.answer(Decision::Date(shop.clone(), date((2024, 6, 2))));
    assert!(graph_of(&t.w, &first) == ["shared"], "the rule does not move with its charge");
    let asks = t.w.answer(Decision::Always(shop.clone(), Always { used: AlwaysUse::Review, since }));
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].always.used == AlwaysUse::Review, "one charge: the later holds");
    let undone = t.w.undo(&asks);
    assert!(graph_of(&t.w, &undone) == ["shared"]);
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].always == business);
    assert_eq!(rules[0].on.texts, ["RIVER HARDWARE #0412 DOVER NH"]);
    assert_eq!(rules[0].on.printed, money(1_250));
    // The paper of the charge it points to taken out: the rule still holds.
    t.w.remove(1);
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].on.id == shop);
    assert_eq!(rules[0].on.texts, ["RIVER HARDWARE #0412 DOVER NH"]);
    t.w.settle();
}

/// A charge whose line he put on another charge is gone for good; his rule on it is not.
#[test]
fn a_rule_outlives_a_charge_that_was_put_on_another() {
    let mut t = two();
    let (a, june) = (t.a.clone(), t.shop.clone());
    // The yearly report shows the June rows again and one more, which gets a charge of its own.
    let year = report("1111", 2025, &[
        shop(1_250, (2025, 5, 2), "RIVER HARDWARE SALEM"),
        shop(1_250, (2025, 6, 2), "RIVER HARDWARE #0412 DOVER NH"),
        shop(4_000, (2025, 6, 3), "CHECK 1088"),
    ]);
    t.w.add_as(3, &year, Account::Existing(a), &[]);
    let may = t.w.rows(2025).into_iter().find(|r| r.date == date((2025, 5, 2))).expect("the May charge").id;
    t.w.answer(Decision::Always(may.clone(), Always { used: AlwaysUse::Personal(None), since: date((2025, 1, 1)) }));
    let line = t.w.model.lines(&may).expect("its lines")[0].0.clone();
    t.w.answer(Decision::Pair(line, Pair::With(june)));
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].on.id == may);
    assert_eq!(rules[0].on.texts, ["RIVER HARDWARE SALEM"]);
    t.w.settle();
}

#[test]
fn what_a_rule_may_not_say() {
    let mut t = two();
    let (a, shop) = (t.a.clone(), t.shop.clone());
    let since = date((2025, 1, 1));
    let rule = |used| Decision::Always(shop.clone(), Always { used, since });
    assert_eq!(refused(&mut t.w, rule(AlwaysUse::Transfer(vec![]))), BuildError::Empty);
    assert_eq!(refused(&mut t.w, rule(AlwaysUse::Transfer(vec![a]))), BuildError::SameAccount);
    assert_eq!(refused(&mut t.w, rule(AlwaysUse::Personal(Some(money(-1))))), BuildError::TooLarge);
    assert_eq!(refused(&mut t.w, Decision::Limit(80)), BuildError::TooLarge);
}

#[test]
fn a_new_rule_takes_the_old_ones_back_in_the_same_click() {
    let mut t = two();
    let (shop, other) = (t.shop.clone(), t.other.clone());
    let since = date((2025, 1, 1));
    let first = t.w.answer(Decision::Always(shop, Always { used: AlwaysUse::Personal(None), since }));
    let new = Always { used: AlwaysUse::SetAside(None), since };
    let built = always_change(&t.w.model, &other, &new, &first.answers, &mut Context { now: NOW, mint: &mut t.w.mint }).expect("replaces");
    let click = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
    t.w.commit(built);
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].on.id == other);
    t.w.undo(&click);
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].id == first.answers[0], "one undo brings the old one back");
    t.w.settle();
}

#[test]
fn routes_and_merchants() {
    let mut t = two();
    let (a, b, shop, check) = (t.a.clone(), t.b.clone(), t.shop.clone(), t.check.clone());
    let since = date((2025, 1, 1));
    let join = t.w.answer(Decision::Join(shop.clone(), check.clone()));
    assert!(graph_of(&t.w, &join) == ["shared"]);
    let joins = said(&t.w).joins;
    assert!(joins.len() == 1 && joins[0][0].id == shop && joins[0][1].id == check);
    let route = |to: &AccountId| AlwaysUse::Transfer(vec![to.clone()]);
    t.w.answer(Decision::Always(shop.clone(), Always { used: route(&b), since }));
    let found = said(&t.w);
    let merchant = |id: &TransactionId| Some(u32::from(*id != shop && *id != check));
    let links: links::Said = found.links(&merchant);
    assert!(links.routes.get(&0) == Some(&vec![b.clone()]));
    assert!(links.endings.contains(&("1111".to_owned(), a.clone())));
    assert!(links.endings.contains(&("2222".to_owned(), b.clone())));
    // Two rules that meet through a join and differ give no route.
    let (loan, built) = account_change(&t.w.model, "Loan", &mut Context { now: NOW, mint: &mut t.w.mint }).expect("named");
    t.w.commit(built);
    t.w.answer(Decision::Always(check.clone(), Always { used: route(&loan), since }));
    assert!(said(&t.w).links(&merchant).routes.is_empty());
    t.w.settle();
}

#[test]
fn endings_of_cards_on_charges() {
    let mut w = World::new();
    w.add(1, &with_card("1111", "8820", &[shop(1_250, (2025, 6, 2), "RIVER HARDWARE")]));
    let a = account_of(&w, 1);
    assert!(said(&w).endings.contains(&("8820".to_owned(), a)));
    assert_eq!(w.rows(2025)[0].card.as_deref(), Some("8820"));
}

#[test]
fn the_same_money_and_not_the_same() {
    let mut t = two();
    let (shop, check, other) = (t.shop.clone(), t.check.clone(), t.other.clone());
    assert_eq!(refused(&mut t.w, Decision::SameMoney(shop.clone(), shop.clone())), BuildError::SameAccount);
    assert_eq!(refused(&mut t.w, Decision::SameMoney(shop.clone(), check.clone())), BuildError::SameAccount);
    assert_eq!(refused(&mut t.w, Decision::NotSame(shop.clone(), shop.clone())), BuildError::SameAccount);
    assert_eq!(refused(&mut t.w, Decision::SameMoney(check.clone(), other.clone())), BuildError::NotEqual);
    let same = t.w.answer(Decision::SameMoney(shop.clone(), other.clone()));
    assert!(graph_of(&t.w, &same) == ["2025"]);
    assert!(said(&t.w).same == [[shop.clone(), other.clone()]]);
    // Said the other way round: still one thing, and the later holds.
    let not = t.w.answer(Decision::NotSame(other.clone(), shop.clone()));
    let found = said(&t.w);
    assert!(found.same.is_empty() && found.not_same == [[other.clone(), shop.clone()]]);
    t.w.undo(&not);
    assert!(said(&t.w).same.len() == 1 && said(&t.w).not_same.is_empty());
    // A charge that is gone.
    t.w.remove(2);
    assert!(said(&t.w).same.is_empty());
    t.w.settle();
}

#[test]
fn a_part_of_a_payment_from_the_bank() {
    let mut w = World::new();
    w.add(1, &card("1111", Some(JUNE.0), JUNE.1, &[shop(3_000, (2025, 6, 3), "INVENTED PAY")]));
    add_list(&mut w, 2, &pay_list(&[(2, 5_000)]));
    let (bank, app) = (w.id(2025, 3_000), w.id(2025, 5_000));
    w.answer(Decision::SameMoney(app.clone(), bank.clone()));
    assert!(said(&w).same == [[app, bank]]);
    w.settle();
}

#[test]
fn nothing_more_for_these_days() {
    let mut t = two();
    let a = t.a.clone();
    let none = |from: Day, to: Option<Day>| Decision::NoStatement(NoPaper { account: a.clone(), from: date(from), to: to.map(date) });
    assert_eq!(refused(&mut t.w, none((2025, 7, 2), Some((2025, 7, 1)))), BuildError::DatesReversed);
    let july = t.w.answer(none((2025, 7, 1), Some((2025, 7, 31))));
    t.w.answer(none((2025, 9, 1), None));
    let found = said(&t.w).no_paper;
    assert!(found.len() == 2 && found[0].to == Some(date((2025, 7, 31))) && found[1].to.is_none());
    assert!(graph_of(&t.w, &july) == ["shared"]);
    t.w.undo(&july);
    assert_eq!(said(&t.w).no_paper.len(), 1);
    t.w.settle();
}

#[test]
fn how_sure_and_what_harvest_started() {
    let mut w = World::new();
    assert_eq!(said(&w).limit, 90);
    let never = w.answer(Decision::Limit(100));
    w.answer(Decision::Limit(95));
    assert_eq!(said(&w).limit, 95);
    w.undo(&never);
    assert_eq!(said(&w).limit, 95);
    let built = learned_change(&w.model, false, date((2025, 1, 1)), &mut Context { now: NOW, mint: &mut w.mint }).expect("starts");
    let started = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
    w.commit(built);
    let found = said(&w).learned;
    assert!(found.len() == 1 && !found[0].business && found[0].since == date((2025, 1, 1)));
    assert!(w.export().contains("#by> \"history\""));
    let built = learned_stop(&w.model, &started.answers, &mut Context { now: NOW, mint: &mut w.mint }).expect("stops");
    let stopped = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
    w.commit(built);
    assert!(said(&w).learned.is_empty());
    // He switches it on again by taking the stop back.
    w.undo(&stopped);
    assert_eq!(said(&w).learned.len(), 1);
    let other = w.answer(Decision::Limit(99));
    let wrong = learned_stop(&w.model, &other.answers, &mut Context { now: NOW, mint: &mut w.mint }).err();
    assert_eq!(wrong, Some(BuildError::Unknown));
    w.settle();
}

// ---- filing ----

#[test]
fn a_check_needs_its_payee() {
    let mut t = two();
    let (check, shop) = (t.check.clone(), t.shop.clone());
    let supplies = t.w.category("Supplies", CategoryKind::Expense);
    let business = Filing::Whole(Use::Business(supplies.clone()));
    assert_eq!(refused(&mut t.w, Decision::File(check.clone(), business.clone())), BuildError::PayeeNeeded);
    assert_eq!(refused(&mut t.w, Decision::Check(check.clone(), business.clone(), " ".into())), BuildError::PayeeNeeded);
    t.w.answer(Decision::Check(check.clone(), business.clone(), "A. Plumber".into()));
    let r = row(&t.w, 2025, &check);
    assert!(r.filing == Some(business.clone()) && r.payee.as_deref() == Some("A. Plumber") && !r.offered);
    // Personal needs no payee, and another shop none at all.
    t.w.answer(Decision::File(check, Filing::Whole(Use::Personal)));
    t.w.answer(Decision::File(shop, business));
    t.w.settle();
}

#[test]
fn an_accepted_suggestion_wins_over_an_older_send_back() {
    let mut t = two();
    let shop = t.shop.clone();
    t.w.answer(Decision::File(shop.clone(), Filing::Review));
    let r = row(&t.w, 2025, &shop);
    assert!(r.sent_back && r.filing.is_none());
    let offered = t.w.answer(Decision::Offered(shop.clone(), Filing::Whole(Use::Personal)));
    let r = row(&t.w, 2025, &shop);
    assert!(!r.sent_back && r.offered && r.filing == Some(Filing::Whole(Use::Personal)));
    t.w.undo(&offered);
    let r = row(&t.w, 2025, &shop);
    assert!(r.sent_back && !r.offered);
    t.w.settle();
}

#[test]
fn moved_money_says_where() {
    let mut t = two();
    let (a, b, shop) = (t.a.clone(), t.b.clone(), t.shop.clone());
    assert_eq!(refused(&mut t.w, Decision::Moved(shop.clone(), a.clone())), BuildError::SameAccount);
    t.w.answer(Decision::Moved(shop.clone(), b.clone()));
    let r = row(&t.w, 2025, &shop);
    assert!(r.filing == Some(Filing::Whole(Use::Transfer)) && r.to == [(money(1_250), b.clone())]);
    let supplies = t.w.category("Interest", CategoryKind::Expense);
    let parts = |to: Option<AccountId>| vec![(Use::Business(supplies.clone()), money(250), None), (Use::Transfer, money(1_000), to)];
    let split = |to| Answer { decision: Decision::SplitTo(shop.clone(), parts(to)), reason: Some("loan".into()) };
    assert_eq!(t.w.try_answers(&[split(Some(a))]).err(), Some(BuildError::SameAccount));
    let wrong = vec![(Use::Personal, money(250), Some(b.clone())), (Use::Transfer, money(1_000), None)];
    assert_eq!(t.w.try_answers(&[Answer { decision: Decision::SplitTo(shop.clone(), wrong), reason: Some("x".into()) }]).err(), Some(BuildError::Unknown));
    t.w.answers(&[split(Some(b.clone()))]);
    let r = row(&t.w, 2025, &shop);
    assert!(r.to == [(money(1_000), b)]);
    t.w.settle();
}

#[test]
fn a_row_has_what_the_ledger_needs() {
    let mut w = World::new();
    w.add(1, &card("1111", Some(MAY.0), MAY.1, &[shop(1_250, (2025, 5, 2), "RIVER HARDWARE").reference("R-77")]));
    let t = w.id(2025, 1_250);
    w.answer(Decision::Amount(t.clone(), money(1_300)));
    let r = row(&w, 2025, &t);
    assert!(r.printed == money(1_250) && r.amount == money(1_300));
    assert_eq!((r.texts, r.reference.as_deref(), r.layout.as_str()), (vec!["RIVER HARDWARE".to_owned()], Some("R-77"), CARD));
    assert!(r.made == Some(date((2025, 5, 2))) && r.posted == r.made);
    assert!(r.card.is_none() && r.through.is_none() && r.fee.is_none());
}

// ---- F8: undo restores exactly ----

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    fn of<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[self.below(list.len() as u64) as usize]
    }
}

/// Everything he can see: the rows of both years and his answers. Books made with a first answer
/// stay, so they are left out.
fn seen(w: &World) -> (Vec<Row>, Vec<Row>, Answers) {
    (w.rows(2024), w.rows(2025), Answers { entities: vec![], ..said(w) })
}

fn random_decision(r: &mut Rng, rows: &[Row], accounts: &[AccountId], category: &CategoryId) -> Decision {
    let t = r.of(rows).id.clone();
    let u = r.of(rows).id.clone();
    let a = r.of(accounts).clone();
    let b = r.of(accounts).clone();
    let day = date((2025, 1 + r.below(12) as u8, 1 + r.below(28) as u8));
    let business = Filing::Whole(Use::Business(category.clone()));
    match r.below(17) {
        0 => Decision::Owner(a, Owner { whose: Whose::Own(*r.of(&[UsedFor::Both, UsedFor::Personal])), card: None, since: (r.below(2) == 0).then_some(day) }),
        1 => Decision::OwnReturn(r.below(2) == 0),
        2 => Decision::PaidFrom(PaidFrom { about: Ok(a), through: None, to: vec![b], not_from: vec![] }),
        3 => Decision::PaidFrom(PaidFrom { about: Err(t), through: None, to: vec![], not_from: vec![a] }),
        4 => Decision::Always(t, Always { used: AlwaysUse::Business(category.clone(), None), since: day }),
        5 => Decision::Always(t, Always { used: AlwaysUse::Transfer(vec![a]), since: day }),
        6 => Decision::Join(t, u),
        7 => Decision::SameMoney(t, u),
        8 => Decision::NotSame(t, u),
        9 => Decision::NoStatement(NoPaper { account: a, from: day, to: None }),
        10 => Decision::Limit(*r.of(&[90, 95, 99, 100])),
        11 => Decision::Check(t, business, "A. Plumber".into()),
        12 => Decision::Offered(t, Filing::Whole(Use::Personal)),
        13 => Decision::Moved(t, a),
        14 => Decision::File(t, Filing::Review),
        15 => Decision::Date(t, date((2024, 1 + r.below(12) as u8, 1 + r.below(28) as u8))),
        _ => {
            let whole = r.of(rows);
            let (id, cents) = (whole.id.clone(), whole.amount.cents());
            Decision::SplitTo(id, vec![(Use::Personal, money(cents / 2), None), (Use::Transfer, money(cents - cents / 2), Some(a))])
        }
    }
}

#[test]
fn undo_restores_exactly_with_his_answers_in_the_chains() {
    let papers = [
        card("1111", Some(JUNE.0), JUNE.1, &[shop(1_250, (2025, 6, 2), "RIVER HARDWARE"), shop(4_000, (2025, 6, 3), "CHECK 1088")]),
        card("2222", Some(JUNE.0), JUNE.1, &[shop(-1_250, (2025, 6, 4), "PAYMENT THANK YOU"), shop(900, (2025, 6, 5), "PRAIRIE GAS")]),
        card("1111", Some(MAY.0), MAY.1, &[shop(1_250, (2025, 5, 2), "RIVER HARDWARE")]),
    ];
    let (mut done, mut kinds) = (0, std::collections::HashSet::new());
    for seed in 0..12u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut w = World::new();
        w.add(1, &papers[0]);
        w.add_as(2, &papers[1], Account::New, &[]);
        let accounts = [account_of(&w, 1), account_of(&w, 2)];
        w.add_as(3, &papers[2], Account::Existing(accounts[0].clone()), &[]);
        let category = w.category("Supplies", CategoryKind::Expense);
        // The books are made once, before the chains.
        let first = w.answer(Decision::Owner(accounts[0].clone(), own(Whose::Own(UsedFor::Both))));
        w.undo(&first);
        let mut version = harvest_core::read::VERSION;
        let mut out: Vec<Option<Built0>> = vec![None, None, None];
        let mut clicks: Vec<Built0> = vec![];
        for _ in 0..20 {
            match r.below(10) {
                0 => {
                    let i = r.below(3) as usize;
                    match out[i].take() {
                        Some(removal) => {
                            w.undo(&removal);
                        }
                        None => out[i] = Some(w.remove(i as u8 + 1)),
                    }
                }
                1 => {
                    let i = r.below(3) as usize;
                    if out[i].is_none() {
                        version += 1;
                        w.model.pretend_reader_version(version);
                        w.add_as(i as u8 + 1, &papers[i], Account::Existing(accounts[i % 2].clone()), &[]);
                    }
                }
                2 if !clicks.is_empty() => {
                    let click = clicks.swap_remove(r.below(clicks.len() as u64) as usize);
                    let before = seen(&w);
                    if let Ok(built) = w.try_undo(Undo::Click(&click.click.clone().expect("a click"))) {
                        let undo = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
                        w.commit(built);
                        w.undo(&undo);
                        assert!(seen(&w) == before, "seed {seed}: an undo undone");
                        w.undo(&click);
                    }
                }
                _ => {
                    let rows: Vec<Row> = w.rows(2024).into_iter().chain(w.rows(2025)).collect();
                    if rows.is_empty() {
                        continue;
                    }
                    let decision = random_decision(&mut r, &rows, &accounts, &category);
                    let kind = std::mem::discriminant(&decision);
                    let before = seen(&w);
                    let Ok(built) = w.try_answers(&[Answer { decision, reason: Some("because".into()) }]) else { continue };
                    let click = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
                    w.commit(built);
                    let after = seen(&w);
                    let undo = w.undo(&click);
                    assert!(seen(&w) == before, "seed {seed}: the undo of an answer");
                    w.undo(&undo);
                    assert!(seen(&w) == after, "seed {seed}: the answer again");
                    clicks.push(click);
                    kinds.insert(kind);
                    done += 1;
                }
            }
        }
        w.settle();
    }
    assert!(done > 60, "only {done} answers");
    assert!(kinds.len() >= 13, "only {} sorts of answer", kinds.len());
}
