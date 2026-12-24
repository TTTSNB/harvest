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

/// What a rule's charge shows.
fn on_charge(w: &World, charge: &TransactionId) -> OnCharge {
    w.model.on_charge(charge).expect("reads").expect("a paper showed it")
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

/// A new rule that takes these back in the same click.
fn replace(w: &mut World, on: &TransactionId, new: &Always, old: &Built0) -> Built0 {
    let built = always_change(&w.model, on, new, &old.answers, &mut Context { now: NOW, mint: &mut w.mint }).expect("replaces");
    let click = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
    w.commit(built);
    click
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
    let mut roles: Vec<Role> = found.parties.iter().map(|e| e.role).collect();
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
    assert_eq!(said(&t.w).parties.len(), 2);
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
    let (other, built) = party_change(&t.w.model, "Invented Co", &mut Context { now: NOW, mint: &mut t.w.mint }).expect("named");
    t.w.commit(built);
    let taken = party_change(&t.w.model, " invented co ", &mut Context { now: NOW, mint: &mut t.w.mint }).err();
    assert_eq!(taken, Some(BuildError::LabelTaken));
    let blank = party_change(&t.w.model, " ", &mut Context { now: NOW, mint: &mut t.w.mint }).err();
    assert_eq!(blank, Some(BuildError::Empty));
    t.w.answer(Decision::Owner(t.b.clone(), own(Whose::Other(other.clone()))));
    assert!(said(&t.w).owner(&t.b, None, date((2025, 6, 4))).is_some_and(|o| o.owner.whose == Whose::Other(other.clone())));
    assert_eq!(said(&t.w).own_tax_return, None);
    let no = t.w.answer(Decision::OwnTaxReturn(false));
    let yes = t.w.answer(Decision::OwnTaxReturn(true));
    assert_eq!(said(&t.w).own_tax_return, Some(true));
    t.w.undo(&yes);
    assert_eq!(said(&t.w).own_tax_return, Some(false));
    t.w.undo(&no);
    assert_eq!(said(&t.w).own_tax_return, None);
    // The business is no other company.
    let business = said(&t.w).parties.into_iter().find(|e| e.role == Role::Business).expect("made").id;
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
    let review = Always { used: AlwaysUse::Review, since };
    assert_eq!(refused(&mut t.w, Decision::Always(shop.clone(), review.clone())), BuildError::RuleThere);
    let asks = replace(&mut t.w, &shop, &review, &first);
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].always.used == AlwaysUse::Review);
    let undone = t.w.undo(&asks);
    assert!(graph_of(&t.w, &undone) == ["shared"]);
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].always == business);
    assert_eq!(on_charge(&t.w, &rules[0].on).texts, ["RIVER HARDWARE #0412 DOVER NH"]);
    assert_eq!(on_charge(&t.w, &rules[0].on).printed, money(1_250));
    // The paper of the charge it points to taken out: the rule still holds.
    t.w.remove(1);
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].on == shop);
    assert_eq!(on_charge(&t.w, &rules[0].on).texts, ["RIVER HARDWARE #0412 DOVER NH"]);
    t.w.settle();
}

/// A charge whose line he put on another charge is gone for good; his rule on it is not.
#[test]
fn a_rule_outlives_a_charge_that_was_put_on_another() {
    let mut t = two();
    let (a, june) = (t.a.clone(), t.shop.clone());
    // The yearly report shows it at another amount. He first says they are two payments, makes a
    // rule on the report's, and then says that they are one after all.
    let year = report("1111", 2025, &[shop(1_300, (2025, 6, 2), "RIVER HARDWARE SALEM"), shop(4_000, (2025, 6, 3), "CHECK 1088")]);
    t.w.add_as(3, &year, Account::Existing(a), &[(Which::Line(1), Pair::Own), (Which::Held(june.clone()), Pair::Own)]);
    let theirs = t.w.id(2025, 1_300);
    t.w.answer(Decision::Always(theirs.clone(), Always { used: AlwaysUse::Personal(None), since: date((2025, 1, 1)) }));
    let line = t.w.model.lines(&theirs).expect("its lines")[0].0.clone();
    t.w.answer(Decision::Pair(line, Pair::With(june)));
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].on == theirs);
    assert_eq!(on_charge(&t.w, &rules[0].on).texts, ["RIVER HARDWARE SALEM"]);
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
    assert_eq!(refused(&mut t.w, rule(AlwaysUse::Personal(Some(money(0))))), BuildError::NotPositive);
    assert_eq!(refused(&mut t.w, Decision::Certainty(80)), BuildError::NotAChoice);
    for no_suggestion in [Filing::Review, Filing::Split(vec![(Use::Personal, money(250)), (Use::SetAside, money(1_000))])] {
        assert_eq!(refused(&mut t.w, Decision::Offered(shop.clone(), no_suggestion, Offer::Usual)), BuildError::NotOffered);
    }
}

#[test]
fn a_new_rule_takes_the_old_ones_back_in_the_same_click() {
    let mut t = two();
    let (shop, other) = (t.shop.clone(), t.other.clone());
    let since = date((2025, 1, 1));
    let first = t.w.answer(Decision::Always(shop, Always { used: AlwaysUse::Personal(None), since }));
    let new = Always { used: AlwaysUse::SetAside(None), since };
    let click = replace(&mut t.w, &other, &new, &first);
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].on == other);
    // What is no longer live cannot be replaced, and nothing is written.
    let dead = always_change(&t.w.model, &other, &new, &first.answers, &mut Context { now: NOW, mint: &mut t.w.mint }).err();
    assert_eq!(dead, Some(BuildError::NothingToUndo));
    // A rule from an earlier day stays.
    let later = Always { used: AlwaysUse::Review, since: date((2026, 1, 1)) };
    let now = [said(&t.w).rules[0].id.clone()];
    let kept = always_change(&t.w.model, &other, &later, &now, &mut Context { now: NOW, mint: &mut t.w.mint }).err();
    assert_eq!(kept, Some(BuildError::RuleStays));
    t.w.undo(&click);
    let rules = said(&t.w).rules;
    assert!(rules.len() == 1 && rules[0].id == first.answers[0], "one undo brings the old one back");
    t.w.settle();
}

/// Years before a rule's first day never change.
#[test]
fn a_later_rule_holds_from_its_day_and_the_earlier_one_before_it() {
    let mut t = two();
    let (a, b, shop, other) = (t.a.clone(), t.b.clone(), t.shop.clone(), t.other.clone());
    let merchant = |_: &TransactionId| Some(0);
    let (old, new) = (date((2025, 1, 1)), date((2026, 1, 1)));
    t.w.answer(Decision::Always(shop, Always { used: AlwaysUse::Transfer(vec![b.clone()]), since: old }));
    let later = t.w.answer(Decision::Always(other, Always { used: AlwaysUse::Transfer(vec![a.clone()]), since: new }));
    let found = said(&t.w);
    assert_eq!(found.rules.len(), 2);
    assert!(found.links(&[], &merchant).routes.get(&0) == Some(&vec![(old, vec![b.clone()]), (new, vec![a])]));
    t.w.undo(&later);
    assert!(said(&t.w).links(&[], &merchant).routes.get(&0) == Some(&vec![(old, vec![b])]), "the older holds again");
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
    assert!(joins.len() == 1 && joins[0][0] == shop && joins[0][1] == check);
    let route = |to: &AccountId| AlwaysUse::Transfer(vec![to.clone()]);
    t.w.answer(Decision::Always(shop.clone(), Always { used: route(&b), since }));
    let found = said(&t.w);
    let merchant = |id: &TransactionId| Some(u32::from(*id != shop && *id != check));
    let endings = t.w.model.endings().expect("reads");
    let links: links::Said = found.links(&endings, &merchant);
    assert!(links.routes.get(&0) == Some(&vec![(since, vec![b.clone()])]));
    assert!(links.endings.contains(&("1111".to_owned(), a.clone())));
    assert!(links.endings.contains(&("2222".to_owned(), b.clone())));
    // Two rules that meet through a join and differ give no route.
    let (loan, built) = account_change(&t.w.model, "Loan", &mut Context { now: NOW, mint: &mut t.w.mint }).expect("named");
    t.w.commit(built);
    t.w.answer(Decision::Always(check.clone(), Always { used: route(&loan), since }));
    assert!(said(&t.w).links(&[], &merchant).routes.is_empty());
    t.w.settle();
}

#[test]
fn not_one_merchant_is_remembered() {
    let mut t = two();
    let (shop, check) = (t.shop.clone(), t.check.clone());
    assert_eq!(refused(&mut t.w, Decision::NotJoined(shop.clone(), shop.clone())), BuildError::SameFactTwice);
    t.w.answer(Decision::Join(shop.clone(), check.clone()));
    // Said the other way round: one thing, and the later holds.
    let not = t.w.answer(Decision::NotJoined(check.clone(), shop.clone()));
    assert!(graph_of(&t.w, &not) == ["shared"]);
    let found = said(&t.w);
    assert!(found.joins.is_empty() && found.not_joined.len() == 1 && found.not_joined[0][0] == check);
    t.w.undo(&not);
    let found = said(&t.w);
    assert!(found.joins.len() == 1 && found.not_joined.is_empty());
    t.w.settle();
}

#[test]
fn a_rule_is_switched_off_while_its_paper_is_out() {
    let mut t = two();
    let shop = t.shop.clone();
    let rule = t.w.answer(Decision::Always(shop, Always { used: AlwaysUse::Personal(None), since: date((2025, 1, 1)) }));
    let gone = t.w.remove(1);
    assert_eq!(said(&t.w).rules.len(), 1, "the rule outlives its paper");
    t.w.undo(&rule);
    assert!(said(&t.w).rules.is_empty(), "switched off");
    t.w.undo(&gone);
    assert!(said(&t.w).rules.is_empty(), "and it stays off when the paper is back");
    t.w.settle();
}

#[test]
fn the_same_money_taken_back_while_a_paper_is_out() {
    let mut t = two();
    let (shop, other) = (t.shop.clone(), t.other.clone());
    let same = t.w.answer(Decision::SameMoney(shop.clone(), other.clone()));
    let gone = t.w.remove(2);
    assert!(said(&t.w).same.is_empty());
    let undone = t.w.undo(&same);
    t.w.undo(&gone);
    assert!(said(&t.w).same.is_empty(), "in force after its undo");
    t.w.undo(&undone);
    assert!(said(&t.w).same == [[shop, other]]);
    t.w.settle();
}

#[test]
fn the_same_money_moves_with_the_year_of_its_charge() {
    let mut t = two();
    let (shop, other) = (t.shop.clone(), t.other.clone());
    let same = t.w.answer(Decision::SameMoney(shop.clone(), other.clone()));
    t.w.answer(Decision::Date(shop, date((2024, 6, 2))));
    assert!(graph_of(&t.w, &same) == ["2024"]);
    // The other charge moves: the answer stays with the one it is about.
    t.w.answer(Decision::Date(other, date((2024, 6, 4))));
    assert!(graph_of(&t.w, &same) == ["2024"]);
    let undone = t.w.undo(&same);
    assert!(graph_of(&t.w, &undone) == ["2024"]);
    t.w.settle();
}

#[test]
fn a_later_word_about_the_same_days_replaces_the_earlier() {
    let mut t = two();
    let a = t.a.clone();
    let none = |to: Option<Day>| Decision::NoStatement(NoPaper { account: a.clone(), from: date((2025, 7, 1)), to: to.map(date) });
    t.w.answer(none(None));
    let later = t.w.answer(none(Some((2025, 7, 31))));
    let found = said(&t.w).no_paper;
    assert!(found.len() == 1 && found[0].to == Some(date((2025, 7, 31))), "the account is still closed");
    t.w.undo(&later);
    let found = said(&t.w).no_paper;
    assert!(found.len() == 1 && found[0].to.is_none(), "the undo brings the earlier word back");
    t.w.settle();
}

#[test]
fn an_accepted_suggestion_keeps_its_mark() {
    let mut t = two();
    let shop = t.shop.clone();
    t.w.answer(Decision::Offered(shop.clone(), Filing::Whole(Use::Personal), Offer::Usual));
    t.w.answer(Decision::Amount(shop.clone(), money(1_300)));
    assert_eq!(row(&t.w, 2025, &shop).offered, Some(Offer::Usual));
    let gone = t.w.remove(1);
    t.w.undo(&gone);
    let r = row(&t.w, 2025, &shop);
    assert!(r.offered == Some(Offer::Usual) && r.filing == Some(Filing::Whole(Use::Personal)));
    // His own filing afterwards is his own: the mark is gone, and back with the undo.
    let own = t.w.answer(Decision::File(shop.clone(), Filing::Whole(Use::Personal)));
    assert!(row(&t.w, 2025, &shop).offered.is_none());
    t.w.undo(&own);
    assert_eq!(row(&t.w, 2025, &shop).offered, Some(Offer::Usual));
    t.w.settle();
}

/// The account's own ending printed on a charge is no second card: the caller asks with none.
#[test]
fn the_accounts_own_ending_is_not_a_second_card() {
    let mut w = World::new();
    w.add(1, &with_card("1111", "1111", &[shop(1_250, (2025, 6, 2), "RIVER HARDWARE")]));
    let a = account_of(&w, 1);
    w.answer(Decision::Owner(a.clone(), own(Whose::Own(UsedFor::Personal))));
    let found = said(&w);
    let card = w.rows(2025)[0].card.clone();
    assert_eq!(card.as_deref(), Some("1111"));
    let endings = w.model.endings().expect("reads");
    assert!(endings.iter().any(|(e, account)| *account == a && Some(e.as_str()) == card.as_deref()));
    assert!(found.owner(&a, card.as_deref(), date((2025, 6, 2))).is_none(), "asked as a card: no answer");
    assert!(found.owner(&a, None, date((2025, 6, 2))).is_some());
}

/// A card is kept as printed, without the blanks around it.
#[test]
fn a_cards_ending_is_trimmed() {
    let mut t = two();
    let a = t.a.clone();
    let owner = Owner { whose: Whose::Own(UsedFor::Personal), card: Some(" 8820 ".into()), since: None };
    t.w.answer(Decision::Owner(a.clone(), owner));
    assert!(said(&t.w).owner(&a, Some("8820"), date((2025, 6, 2))).is_some());
}

#[test]
fn endings_of_cards_on_charges() {
    let mut w = World::new();
    w.add(1, &with_card("1111", "8820", &[shop(1_250, (2025, 6, 2), "RIVER HARDWARE")]));
    let a = account_of(&w, 1);
    assert!(w.model.endings().expect("reads").contains(&("8820".to_owned(), a)));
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
    assert_eq!(said(&w).certainty, 90);
    let never = w.answer(Decision::Certainty(100));
    w.answer(Decision::Certainty(95));
    assert_eq!(said(&w).certainty, 95);
    w.undo(&never);
    assert_eq!(said(&w).certainty, 95);
    let built = history_change(&w.model, false, date((2025, 1, 1)), &mut Context { now: NOW, mint: &mut w.mint }).expect("starts");
    let started = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
    w.commit(built);
    let found = said(&w).files_from_history;
    assert!(found.len() == 1 && !found[0].business && found[0].since == date((2025, 1, 1)));
    assert!(w.export().contains("#by> \"history\""));
    let built = history_stop(&w.model, &started.answers, &mut Context { now: NOW, mint: &mut w.mint }).expect("stops");
    let stopped = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
    w.commit(built);
    assert!(said(&w).files_from_history.is_empty());
    // He switches it on again by taking the stop back.
    w.undo(&stopped);
    assert_eq!(said(&w).files_from_history.len(), 1);
    let other = w.answer(Decision::Certainty(99));
    let wrong = history_stop(&w.model, &other.answers, &mut Context { now: NOW, mint: &mut w.mint }).err();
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
    assert!(r.filing == Some(business.clone()) && r.payee.as_deref() == Some("A. Plumber") && r.offered.is_none());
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
    let offered = t.w.answer(Decision::Offered(shop.clone(), Filing::Whole(Use::Personal), Offer::Usual));
    let r = row(&t.w, 2025, &shop);
    assert!(!r.sent_back && r.offered == Some(Offer::Usual) && r.filing == Some(Filing::Whole(Use::Personal)));
    t.w.undo(&offered);
    let r = row(&t.w, 2025, &shop);
    assert!(r.sent_back && r.offered.is_none());
    t.w.answer(Decision::Offered(shop.clone(), Filing::Whole(Use::Personal), Offer::Once));
    assert_eq!(row(&t.w, 2025, &shop).offered, Some(Offer::Once));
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

/// Everything he can see: the rows of both years and his answers. The books and the company are
/// made before the chains.
fn seen(w: &World) -> (Vec<Row>, Vec<Row>, Answers) {
    (w.rows(2024), w.rows(2025), said(w))
}

/// Every sort of answer the chains give, in turn.
const SORTS: [&str; 27] = [
    "owner", "owner of a card", "own tax return", "paid from account", "paid from charge",
    "rule business", "rule personal", "rule set aside", "rule transfer", "rule review",
    "join", "not joined", "same money", "not same", "no statement", "no statement to a day",
    "certainty", "check", "offered usual", "offered once", "moved", "sent back", "date",
    "split", "owner of another company", "paid through", "personal",
];

/// The arguments are chosen so that the answer is mostly allowed.
fn decision(sort: &str, r: &mut Rng, rows: &[Row], accounts: &[AccountId], company: &PartyId, category: &CategoryId) -> Option<Decision> {
    let row = r.of(rows).clone();
    let t = row.id.clone();
    let u = r.of(rows).id.clone();
    let a = r.of(accounts).clone();
    // An account that is not the charge's, and two that differ.
    let elsewhere = accounts.iter().find(|x| **x != row.account)?.clone();
    let b = accounts.iter().find(|x| **x != a)?.clone();
    let day = date((2025, 1 + r.below(12) as u8, 1 + r.below(28) as u8));
    let business = Filing::Whole(Use::Business(category.clone()));
    let used_for = *r.of(&[UsedFor::Both, UsedFor::Personal, UsedFor::Business]);
    let since = (r.below(2) == 0).then_some(day);
    let rule = |used| Some(Decision::Always(t.clone(), Always { used, since: day }));
    let limit = (r.below(2) == 0).then_some(money(2_500));
    let pay = |about, through: Option<&str>, to: Vec<AccountId>, not_from: Vec<AccountId>| {
        Some(Decision::PaidFrom(PaidFrom { about, through: through.map(str::to_owned), to, not_from }))
    };
    // The payment and the row that receives it.
    let paid = rows.iter().find(|x| x.amount.cents() == 1_250);
    let received = rows.iter().find(|x| x.amount.cents() == -1_250);
    match sort {
        "owner" => Some(Decision::Owner(a, Owner { whose: Whose::Own(used_for), card: None, since })),
        "owner of a card" => Some(Decision::Owner(a, Owner { whose: Whose::Business(used_for), card: Some("8820".into()), since })),
        "owner of another company" => Some(Decision::Owner(a, Owner { whose: Whose::Other(company.clone()), card: None, since })),
        "own tax return" => Some(Decision::OwnTaxReturn(r.below(2) == 0)),
        "paid from account" => pay(Ok(a), None, vec![b], vec![]),
        "paid from charge" => pay(Err(t), None, vec![], vec![a]),
        "paid through" => pay(Ok(a), Some("card 5678"), vec![b], vec![]),
        "rule business" => rule(AlwaysUse::Business(category.clone(), limit)),
        "rule personal" => rule(AlwaysUse::Personal(limit)),
        "rule set aside" => rule(AlwaysUse::SetAside(limit)),
        "rule transfer" => rule(AlwaysUse::Transfer(vec![elsewhere])),
        "rule review" => rule(AlwaysUse::Review),
        "join" => (t != u).then_some(Decision::Join(t, u)),
        "not joined" => (t != u).then_some(Decision::NotJoined(t, u)),
        "same money" => Some(Decision::SameMoney(paid?.id.clone(), received?.id.clone())),
        "not same" => Some(Decision::NotSame(paid?.id.clone(), received?.id.clone())),
        "no statement" => Some(Decision::NoStatement(NoPaper { account: a, from: day, to: None })),
        "no statement to a day" => Some(Decision::NoStatement(NoPaper { account: a, from: day, to: Some(date((2025, 12, 31))) })),
        "certainty" => Some(Decision::Certainty(*r.of(&[90, 95, 99, 100]))),
        "check" => Some(Decision::Check(t, business, "A. Plumber".into())),
        "offered usual" => Some(Decision::Offered(t, Filing::Whole(Use::Personal), Offer::Usual)),
        "offered once" => Some(Decision::Offered(t, Filing::Whole(Use::Personal), Offer::Once)),
        "moved" => Some(Decision::Moved(t, elsewhere)),
        "sent back" => Some(Decision::File(t, Filing::Review)),
        "personal" => Some(Decision::File(t, Filing::Whole(Use::Personal))),
        "date" => Some(Decision::Date(t, date((2024, 1 + r.below(12) as u8, 1 + r.below(28) as u8)))),
        "split" => {
            let cents = row.amount.cents();
            Some(Decision::SplitTo(t, vec![(Use::Personal, money(cents / 2), None), (Use::Transfer, money(cents - cents / 2), Some(elsewhere))]))
        }
        _ => panic!("no sort {sort}"),
    }
}

#[test]
fn undo_restores_exactly_with_his_answers_in_the_chains() {
    let papers = [
        card("1111", Some(JUNE.0), JUNE.1, &[shop(1_250, (2025, 6, 2), "RIVER HARDWARE"), shop(4_000, (2025, 6, 3), "CHECK 1088")]),
        card("2222", Some(JUNE.0), JUNE.1, &[shop(-1_250, (2025, 6, 4), "PAYMENT THANK YOU"), shop(900, (2025, 6, 5), "PRAIRIE GAS")]),
        card("1111", Some(MAY.0), MAY.1, &[shop(1_250, (2025, 5, 2), "RIVER HARDWARE")]),
    ];
    let (mut turn, mut refused, mut kinds) = (0, 0, std::collections::BTreeSet::new());
    for seed in 0..12u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut w = World::new();
        w.add(1, &papers[0]);
        w.add_as(2, &papers[1], Account::New, &[]);
        let accounts = [account_of(&w, 1), account_of(&w, 2)];
        w.add_as(3, &papers[2], Account::Existing(accounts[0].clone()), &[]);
        let category = w.category("Supplies", CategoryKind::Expense);
        // The books and another company are made once, before the chains.
        for whose in [Whose::Own(UsedFor::Both), Whose::Business(UsedFor::Both)] {
            let first = w.answer(Decision::Owner(accounts[0].clone(), own(whose)));
            w.undo(&first);
        }
        let (company, built) = party_change(&w.model, "Invented Co", &mut Context { now: NOW, mint: &mut w.mint }).expect("named");
        w.commit(built);
        let mut version = harvest_core::read::VERSION;
        let mut out: Vec<Option<Built0>> = vec![None, None, None];
        let mut clicks: Vec<Built0> = vec![];
        for _ in 0..40 {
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
                    match w.try_undo(Undo::Click(&click.click.clone().expect("a click"))) {
                        Ok(built) => {
                            let undo = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
                            w.commit(built);
                            w.undo(&undo);
                            assert!(seen(&w) == before, "seed {seed}: an undo undone");
                            w.undo(&click);
                        }
                        // Only these two keep an undo from being done.
                        Err(BuildError::WouldConflict(_) | BuildError::NothingToUndo) => refused += 1,
                        Err(e) => panic!("seed {seed}: an undo is refused: {e:?}"),
                    }
                }
                _ => {
                    let rows: Vec<Row> = w.rows(2024).into_iter().chain(w.rows(2025)).collect();
                    if rows.is_empty() {
                        continue;
                    }
                    let sort = SORTS[turn % SORTS.len()];
                    turn += 1;
                    let Some(decision) = decision(sort, &mut r, &rows, &accounts, &company, &category) else { continue };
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
                    kinds.insert(sort);
                }
            }
        }
        w.settle();
    }
    assert_eq!(kinds, SORTS.into_iter().collect(), "{refused} undos refused");
}

// ---- his answers about a workbook (W2-workbooks section 7, K14) ----

/// Every figure and place of a year, as the records show it.
fn figures(w: &World, year: i32) -> (Vec<String>, (usize, i64)) {
    (w.rows(year).iter().map(|r| format!("{:?} {:?}", r.id, r)).collect(), w.total(year))
}

fn books_in_use(w: &World) -> Vec<(i32, DocumentId)> {
    said(w).books_in_use().into_iter().map(|b| (b.year.expect("a year"), b.document.clone())).collect()
}

#[test]
fn an_answer_about_a_workbook_changes_no_figure_and_stays_shared() {
    let mut t = two();
    let pottery = t.w.category("Pottery", CategoryKind::Expense);
    let before = figures(&t.w, 2025);
    let book = t.w.answer(Decision::PastBook(doc(1), Some(2021)));
    let heading = t.w.answer(Decision::Heading("pottery".into(), Some(pottery.clone())));
    let again = t.w.answer(Decision::AskAgain(t.shop.clone(), Some(pottery.clone())));
    assert_eq!(figures(&t.w, 2025), before, "no place and no total moves");
    for click in [&book, &heading, &again] {
        assert_eq!(graph_of(&t.w, click), ["shared"], "even the one about a charge of 2025");
    }
    let found = said(&t.w);
    assert_eq!((found.past_books.len(), found.headings.len(), found.ask_again.len()), (1, 1, 1));
    assert_eq!((found.past_books[0].document.clone(), found.past_books[0].year), (doc(1), Some(2021)));
    assert_eq!((found.headings[0].text.as_str(), found.headings[0].category.clone()), ("pottery", Some(pottery.clone())));
    let ask = &found.ask_again[0];
    assert_eq!((ask.charge.clone(), ask.category.clone(), ask.by_workbook), (t.shop.clone(), Some(pottery), false));
    t.w.undo(&again);
    assert!(said(&t.w).ask_again.is_empty());
    assert_eq!(figures(&t.w, 2025), before);
    // The records of before this version have none of the three, and the version is still 1.
    assert!(t.w.export().contains("#modelVersion> \"1\""), "{}", t.w.export().lines().filter(|l| l.contains("modelVersion")).collect::<String>());
    t.w.settle();
}

#[test]
fn what_a_workbook_answer_may_not_say() {
    let mut t = two();
    let pottery = t.w.category("Pottery", CategoryKind::Expense);
    for year in [1989, 3000, -5] {
        assert_eq!(refused(&mut t.w, Decision::PastBook(doc(1), Some(year))), BuildError::YearOutOfRange, "{year}");
    }
    for year in [1990, 2999] {
        t.w.answer(Decision::PastBook(doc(1), Some(year)));
    }
    assert_eq!(refused(&mut t.w, Decision::PastBook(doc(9), Some(2021))), BuildError::Unknown, "no such file");
    assert_eq!(refused(&mut t.w, Decision::Heading("  ".into(), None)), BuildError::Empty);
    let foreign = CategoryId::parse(&format!("{}c/{}", harvest_core::model::vocab::ID, "0".repeat(32))).expect("a name");
    assert_eq!(refused(&mut t.w, Decision::Heading("pottery".into(), Some(foreign.clone()))), BuildError::Unknown);
    assert_eq!(refused(&mut t.w, Decision::AskAgain(t.shop.clone(), Some(foreign))), BuildError::Unknown);
    let nowhere = TransactionId::parse(&format!("{}t/{}", harvest_core::model::vocab::ID, "0".repeat(32))).expect("a name");
    assert_eq!(refused(&mut t.w, Decision::AskAgain(nowhere, Some(pottery.clone()))), BuildError::Unknown);
    let twice = [
        Answer { decision: Decision::Heading("pottery".into(), Some(pottery.clone())), reason: None },
        Answer { decision: Decision::Heading("pottery".into(), None), reason: None },
    ];
    assert_eq!(t.w.try_answers(&twice).err(), Some(BuildError::SameFactTwice));
    t.w.settle();
}

/// K14: two documents given one year, the later answer counts, and an undo goes back to the other.
#[test]
fn the_later_workbook_of_a_year_counts_and_undo_goes_back() {
    let mut t = two();
    let first = t.w.answer(Decision::PastBook(doc(1), Some(2021)));
    assert_eq!(books_in_use(&t.w), [(2021, doc(1))]);
    let second = t.w.answer(Decision::PastBook(doc(2), Some(2021)));
    assert_eq!(books_in_use(&t.w), [(2021, doc(2))], "the later answer");
    assert_eq!(said(&t.w).past_books.len(), 2, "both are his workbooks");
    let undone = t.w.undo(&second);
    assert_eq!(books_in_use(&t.w), [(2021, doc(1))], "back to the other");
    t.w.undo(&undone);
    assert_eq!(books_in_use(&t.w), [(2021, doc(2))], "and forth");
    // A later word about the first file takes it out of the year, or moves it to another.
    t.w.answer(Decision::PastBook(doc(2), Some(2020)));
    assert_eq!(books_in_use(&t.w), [(2020, doc(2)), (2021, doc(1))]);
    t.w.answer(Decision::PastBook(doc(1), None));
    assert_eq!(books_in_use(&t.w), [(2020, doc(2))], "no year: not his workbook");
    t.w.undo(&first);
    assert_eq!(said(&t.w).past_books.iter().filter(|b| b.document == doc(1)).count(), 1);
    t.w.settle();
}

#[test]
fn an_answer_about_what_is_gone_is_none_until_it_is_back() {
    let mut t = two();
    let pottery = t.w.category("Pottery", CategoryKind::Expense);
    t.w.answer(Decision::PastBook(doc(2), Some(2021)));
    t.w.answer(Decision::AskAgain(t.other.clone(), Some(pottery)));
    assert_eq!((said(&t.w).past_books.len(), said(&t.w).ask_again.len()), (1, 1));
    let out = t.w.remove(2);
    let found = said(&t.w);
    assert_eq!((found.past_books.len(), found.ask_again.len()), (0, 0), "a file taken out, and a charge with no paper");
    t.w.undo(&out);
    let found = said(&t.w);
    assert_eq!((found.past_books.len(), found.ask_again.len()), (1, 1), "they are back with the paper");
    t.w.settle();
}

#[test]
fn the_latest_word_about_a_heading_and_a_charge_holds() {
    let mut t = two();
    let (pottery, candles) = (t.w.category("Pottery", CategoryKind::Expense), t.w.category("Candles", CategoryKind::Expense));
    t.w.answer(Decision::Heading("pottery".into(), Some(pottery.clone())));
    t.w.answer(Decision::Heading("other".into(), None));
    let later = t.w.answer(Decision::Heading("pottery".into(), Some(candles.clone())));
    let heading = |w: &World, text: &str| said(w).headings.into_iter().find(|h| h.text == text).map(|h| h.category);
    assert_eq!(heading(&t.w, "pottery"), Some(Some(candles)));
    assert_eq!(heading(&t.w, "other"), Some(None), "no cost of the business");
    t.w.undo(&later);
    assert_eq!(heading(&t.w, "pottery"), Some(Some(pottery.clone())));
    t.w.answer(Decision::AskAgain(t.shop.clone(), Some(pottery)));
    t.w.answer(Decision::AskAgain(t.shop.clone(), None));
    let found = said(&t.w).ask_again;
    assert_eq!((found.len(), found[0].category.clone()), (1, None), "he said it is personal");
    t.w.settle();
}

#[test]
fn the_workbooks_ask_again_in_one_click_that_one_undo_takes_back() {
    let mut t = two();
    let pottery = t.w.category("Pottery", CategoryKind::Expense);
    let before = figures(&t.w, 2025);
    let list = [(t.shop.clone(), pottery.clone()), (t.check.clone(), pottery.clone())];
    assert_eq!(past_due_change(&t.w.model, &[], &mut Context { now: NOW, mint: &mut t.w.mint }).err(), Some(BuildError::Empty));
    let built = past_due_change(&t.w.model, &list, &mut Context { now: NOW, mint: &mut t.w.mint }).expect("builds");
    let click = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
    t.w.commit(built);
    let found = said(&t.w).ask_again;
    assert!(found.len() == 2 && found.iter().all(|a| a.by_workbook && a.category == Some(pottery.clone())));
    assert_eq!(graph_of(&t.w, &click), ["shared"]);
    assert_eq!(figures(&t.w, 2025), before);
    t.w.undo(&click);
    assert!(said(&t.w).ask_again.is_empty());
    let nowhere = TransactionId::parse(&format!("{}t/{}", harvest_core::model::vocab::ID, "0".repeat(32))).expect("a name");
    let bad = [(nowhere, pottery)];
    assert_eq!(past_due_change(&t.w.model, &bad, &mut Context { now: NOW, mint: &mut t.w.mint }).err(), Some(BuildError::Unknown));
    t.w.settle();
}
