//! What his filings suggest, and how right the learned rule was, on invented charges (F16).
use harvest_core::{
    file::history::{fits, suggested, wrong_allowed, Filed, Past, Record, Seen, Side, Suggestion, Way},
    model::{ids::CategoryId, Filing, Offer, Use},
    money::Money,
    read::Date,
};

fn category(n: usize) -> CategoryId {
    CategoryId::parse(&format!("https://github.com/TTTSNB/harvest/id/c/{n:032x}")).expect("a category id")
}

fn supplies() -> Filing {
    Filing::Whole(Use::Business(category(1)))
}

fn repairs() -> Filing {
    Filing::Whole(Use::Business(category(2)))
}

fn personal() -> Filing {
    Filing::Whole(Use::Personal)
}

fn date(year: i32, month: u8, day: u8) -> Date {
    Date { year, month, day }
}

fn filed(day: Date, cents: i64, filing: Filing) -> Filed {
    Filed { day, amount: Money::from_cents(cents), card: None, filing, offered: None }
}

fn seen(day: Date, cents: i64) -> Seen {
    Seen { day, amount: Money::from_cents(cents), card: None }
}

/// Three charges of 20.00 to 40.00 under Supplies, in March 2025.
fn three() -> Vec<Filed> {
    [(1, 2_000), (2, 3_000), (3, 4_000)].map(|(d, c)| filed(date(2025, 3, d), c, supplies())).to_vec()
}

const LATER: Date = Date { year: 2025, month: 4, day: 1 };

// ---- suggestions

/// A charge of 10.00 that goes out, after every filing here.
fn out() -> Seen {
    seen(LATER, 1_000)
}

#[test]
fn a_suggestion_goes_the_way_his_filings_went() {
    let usual = Suggestion::Usual { side: Side::Business(category(1)), times: 3 };
    let none = Suggestion::NoSuggestion(vec![(Way::Business(category(1)), 3)]);
    let at = |day, cents| suggested(&seen(day, cents), &three(), &[]);
    // A deposit from a shop where he has only filed costs: the refund it cannot be.
    assert_eq!(at(date(2025, 2, 1), -1_000), none, "before every charge");
    assert_eq!(at(LATER, -4_000), usual, "a refund within a charge");
    assert_eq!(at(LATER, -4_001), none, "larger than any charge");
    assert_eq!(at(date(2025, 3, 2), -4_000), none, "the charge as large came later");
    assert_eq!(at(LATER, 90_000), usual, "money that goes out, of any size");
    let once = [filed(date(2025, 3, 1), 2_000, supplies())];
    assert_eq!(suggested(&seen(LATER, -2_001), &once, &[]).offer(), None, "no Once either");
    // Income, the other way round.
    let rent: Vec<Filed> = (1..=3).map(|m| filed(date(2025, m, 1), -90_000, supplies())).collect();
    assert_eq!(suggested(&seen(LATER, -90_000), &rent, &[]), usual);
    assert_eq!(suggested(&seen(LATER, 90_000), &rent, &[]), none);
    // Money that only moved says nothing about the way either.
    let mut moved = three();
    moved.push(filed(date(2025, 3, 4), -1_000, Filing::Whole(Use::Transfer)));
    assert_eq!(suggested(&seen(LATER, -9_000), &moved, &[]), none);
    // Past rows bring no amount: they suggest for money that goes out only.
    let past = [Past { year: 2023, text: "RIVER HARDWARE".to_owned(), side: Side::Personal }];
    assert_eq!(suggested(&seen(LATER, -1_000), &[], &past).offer(), None);
}

#[test]
fn the_suggestion_table() {
    let at = date(2025, 1, 5);
    let side = Side::Business(category(1));
    let once = vec![filed(at, 1_000, supplies())];
    assert_eq!(suggested(&out(), &once, &[]), Suggestion::Once { side: side.clone() });
    assert_eq!(suggested(&out(), &once, &[]).offer(), Some(Offer::Once));
    let usual = suggested(&out(), &three(), &[]);
    assert_eq!(usual, Suggestion::Usual { side: side.clone(), times: 3 });
    assert_eq!(usual.offer(), Some(Offer::Usual));
    assert_eq!(suggested(&out(), &[], &[]), Suggestion::New);
    assert_eq!(suggested(&out(), &[], &[]).offer(), None);

    let mut both = three();
    both.extend((0..5).map(|_| filed(at, 1_000, personal())));
    let ways = vec![(Way::Personal, 5), (Way::Business(category(1)), 3)];
    assert_eq!(suggested(&out(), &both, &[]), Suggestion::NoSuggestion(ways));
    let mut categories = three();
    categories.push(filed(at, 1_000, repairs()));
    assert_eq!(suggested(&out(), &categories, &[]).offer(), None, "another category is another way");

    let split = Filing::Split(vec![(Use::Business(category(1)), Money::from_cents(500)), (Use::Personal, Money::from_cents(500))]);
    let mut splits = three();
    splits.push(filed(at, 1_000, split.clone()));
    assert_eq!(suggested(&out(), &splits, &[]).offer(), None, "a split is a way of its own");
    let only = [filed(at, 1_000, split.clone()), filed(at, 2_000, split)];
    assert_eq!(suggested(&out(), &only, &[]), Suggestion::NoSuggestion(vec![(Way::Split, 2)]), "a split is never accepted");
    let aside = [filed(at, 1_000, Filing::Whole(Use::SetAside))];
    assert_eq!(suggested(&out(), &aside, &[]), Suggestion::NoSuggestion(vec![(Way::SetAside, 1)]));
}

#[test]
fn moved_money_and_a_charge_sent_back_say_nothing() {
    let at = date(2025, 1, 5);
    let quiet = [filed(at, 1_000, Filing::Whole(Use::Transfer)), filed(at, 1_000, Filing::Review)];
    assert_eq!(suggested(&out(), &quiet, &[]), Suggestion::New);
    let mut some = three();
    some.extend(quiet);
    assert_eq!(suggested(&out(), &some, &[]), Suggestion::Usual { side: Side::Business(category(1)), times: 3 });
}

#[test]
fn past_workbook_rows_suggest_and_nothing_else() {
    let past = |side: Side| Past { year: 2023, text: "RIVER HARDWARE".to_owned(), side };
    assert_eq!(suggested(&out(), &[], &[past(Side::Personal)]), Suggestion::Once { side: Side::Personal });
    let one = [filed(date(2025, 1, 5), 1_000, personal())];
    assert_eq!(suggested(&out(), &one, &[past(Side::Personal)]), Suggestion::Usual { side: Side::Personal, times: 2 });
    assert_eq!(suggested(&out(), &one, &[past(Side::Business(category(1)))]).offer(), None);
}

// ---- the learned rule: one case for each condition

#[test]
fn three_alike_fit_and_two_do_not() {
    assert_eq!(fits(&seen(LATER, 2_500), &three()), Some(Side::Business(category(1))));
    assert_eq!(fits(&seen(LATER, 2_500), &three()[..2]), None);
    let mut accepted = three();
    accepted[0].offered = Some(Offer::Usual);
    assert!(fits(&seen(LATER, 2_500), &accepted).is_some(), "accepted suggestions count here");
}

#[test]
fn one_charge_filed_otherwise_ends_it() {
    let split = Filing::Split(vec![(Use::Personal, Money::from_cents(3_000))]);
    let others = [personal(), repairs(), split, Filing::Whole(Use::SetAside), Filing::Whole(Use::Transfer), Filing::Review];
    for other in others {
        let mut filed_so = three();
        filed_so.push(filed(date(2019, 6, 1), 3_000, other.clone()));
        assert_eq!(fits(&seen(LATER, 2_500), &filed_so), None, "{other:?}");
    }
}

#[test]
fn the_amount_lies_between_half_the_smallest_and_twice_the_largest() {
    for (cents, fit) in [(999, false), (1_000, true), (8_000, true), (8_001, false), (0, false)] {
        assert_eq!(fits(&seen(LATER, cents), &three()).is_some(), fit, "{cents}");
    }
}

#[test]
fn direction_and_refunds() {
    // A cost rule takes a refund up to an earlier or same-day charge, within the amounts.
    assert!(fits(&seen(LATER, -4_000), &three()).is_some());
    assert!(fits(&seen(LATER, -4_001), &three()).is_none(), "no charge as large");
    assert!(fits(&seen(date(2025, 3, 2), -3_000), &three()).is_some(), "the same day");
    assert!(fits(&seen(date(2025, 3, 2), -4_000), &three()).is_none(), "the charge as large came later");
    assert!(fits(&seen(date(2025, 2, 28), -2_000), &three()).is_none(), "before every charge");
    // A rule for money that comes in takes no money that goes out.
    let rent: Vec<Filed> = (1..=3).map(|m| filed(date(2025, m, 1), -90_000, supplies())).collect();
    assert!(fits(&seen(LATER, -90_000), &rent).is_some());
    assert!(fits(&seen(LATER, 90_000), &rent).is_none());
}

#[test]
fn a_second_card_needs_three_filings_of_its_own() {
    let second = |cents| Seen { card: Some("2121".to_owned()), ..seen(LATER, cents) };
    let mut history = three();
    history[0].card = Some("2121".to_owned());
    history[1].card = Some("2121".to_owned());
    assert!(fits(&second(2_500), &history).is_none());
    history[2].card = Some("2121".to_owned());
    assert!(fits(&second(2_500), &history).is_some());
    assert!(fits(&seen(LATER, 2_500), &history).is_some(), "the first card");
    let other = Seen { card: Some("9999".to_owned()), ..seen(LATER, 2_500) };
    assert!(fits(&other, &history).is_none());
}

// ---- the record

fn year_of(year: i32, n: u8, filing: &Filing) -> Vec<Filed> {
    (1..=n).map(|d| filed(date(year, 2, d), 2_000, filing.clone())).collect()
}

fn record(merchants: &[Vec<Filed>], business: bool) -> Record {
    let mut out = Record::default();
    for m in merchants {
        out.add(m, business);
    }
    out
}

#[test]
fn no_row_uses_its_own_year() {
    // Five in one year and nothing else: nothing to try them on.
    assert_eq!(record(&[year_of(2025, 5, &personal())], false), Record::default());
    // Two in 2024 are too few for the rows of 2025; three of 2025 are enough for those of 2024.
    let mut shop = year_of(2024, 2, &personal());
    shop.extend(year_of(2025, 3, &personal()));
    assert_eq!(record(&[shop.clone()], false), Record { rows: 2, wrong: 0, shops: 1, shops_wrong: 0 });
    assert_eq!(record(&[shop], true), Record::default(), "nothing on the business side");
}

#[test]
fn a_row_the_rule_would_file_otherwise_is_wrong() {
    let mut shop = year_of(2024, 3, &personal());
    shop.push(filed(date(2025, 2, 1), 2_000, supplies()));
    // 2025 is tried against 2024: the rule says personal, he said Supplies. 2024 has one other
    // filing only, which is too few.
    assert_eq!(record(&[shop], false), Record { rows: 1, wrong: 1, shops: 1, shops_wrong: 1 });
}

#[test]
fn a_row_he_split_moved_or_sent_back_is_wrong_where_the_rule_would_file_it() {
    for other in [Filing::Split(vec![(Use::Personal, Money::from_cents(1_000)), (Use::Transfer, Money::from_cents(1_000))]), Filing::Whole(Use::Transfer), Filing::Whole(Use::SetAside), Filing::Review] {
        let mut shop = year_of(2024, 3, &personal());
        shop.push(filed(date(2025, 2, 1), 2_000, personal()));
        shop.push(filed(date(2025, 2, 2), 2_000, other));
        assert_eq!(record(&[shop], false), Record { rows: 2, wrong: 1, shops: 1, shops_wrong: 1 });
    }
}

#[test]
fn accepted_suggestions_are_never_checked_rows() {
    // 150 rows over two years of which 100 were accepted from the list: 50 checked rows.
    let merchants: Vec<Vec<Filed>> = (0..25)
        .map(|_| {
            let mut shop = year_of(2024, 3, &personal());
            shop.extend(year_of(2025, 3, &personal()));
            for f in shop.iter_mut().skip(1).step_by(3) {
                f.offered = Some(Offer::Usual);
            }
            for f in shop.iter_mut().skip(2).step_by(3) {
                f.offered = Some(Offer::Once);
            }
            shop
        })
        .collect();
    assert_eq!(merchants.iter().map(Vec::len).sum::<usize>(), 150);
    assert_eq!(record(&merchants, false).rows, 50);
}

#[test]
fn a_side_needs_rows_shops_and_the_bound() {
    let passing = Record { rows: 150, wrong: 8, shops: 40, shops_wrong: 8 };
    assert!(passing.passes(90));
    assert!(!Record { shops: 39, ..passing }.passes(90));
    assert!(!Record { rows: 149, wrong: 0, ..passing }.passes(90));
    assert!(!Record { wrong: 9, ..passing }.passes(90));
    assert!(!passing.passes(95), "8 of 150 is too many to be sure to 95");
    assert!(Record { wrong: 2, ..passing }.passes(95));
    assert!(!Record { wrong: 0, ..passing }.passes(99), "150 rows cannot show 99");
    assert!(Record { rows: 300, wrong: 0, ..passing }.passes(99));
    assert!(!Record { rows: 9_000, wrong: 0, ..passing }.passes(100), "never");
}

// ---- the table

#[test]
fn the_table_of_section_7() {
    let table = [(149, None), (150, Some(8)), (200, Some(12)), (300, Some(21)), (400, Some(29)), (600, Some(47))];
    for (rows, wanted) in table {
        assert_eq!(wrong_allowed(rows, 90), wanted, "{rows}");
    }
}

/// A whole number of any length, lowest part first.
#[derive(Clone)]
struct Big(Vec<u64>);

impl Big {
    fn times(&mut self, by: u64) {
        let mut carry = 0;
        for part in &mut self.0 {
            let all = *part * by + carry;
            (*part, carry) = (all & 0xffff_ffff, all >> 32);
        }
        while carry > 0 {
            self.0.push(carry & 0xffff_ffff);
            carry >>= 32;
        }
    }

    /// Only where nothing remains.
    fn over(&mut self, by: u64) {
        let mut rest = 0;
        for part in self.0.iter_mut().rev() {
            let all = (rest << 32) | *part;
            (*part, rest) = (all / by, all % by);
        }
        assert_eq!(rest, 0);
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn add(&mut self, other: &Big) {
        self.0.resize(self.0.len().max(other.0.len()) + 1, 0);
        let mut carry = 0;
        for (i, part) in self.0.iter_mut().enumerate() {
            let all = *part + other.0.get(i).copied().unwrap_or(0) + carry;
            (*part, carry) = (all & 0xffff_ffff, all >> 32);
        }
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn take(&mut self, other: &Big) {
        let mut borrow = 0;
        for (i, part) in self.0.iter_mut().enumerate() {
            let less = other.0.get(i).copied().unwrap_or(0) + borrow;
            borrow = u64::from(*part < less);
            *part = (*part + (borrow << 32)) - less;
        }
        assert_eq!(borrow, 0);
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn at_most(&self, other: &Big) -> bool {
        (self.0.len(), self.0.iter().rev().collect::<Vec<_>>()) <= (other.0.len(), other.0.iter().rev().collect())
    }
}

/// The bound holds while the chance of `w` wrong or fewer, at a true share of wrong of `100 - limit`
/// in 100, is one in twenty at most. Everything is scaled by `100^n`: `sum` is that chance and
/// `last` its largest term, `C(n,w) (100-limit)^w limit^(n-w)`; both move from `n - 1` to `n`.
#[test]
fn the_table_is_made_again_by_exact_sums() {
    for limit in [90u8, 95, 99] {
        let (right, wrong) = (u64::from(limit), 100 - u64::from(limit));
        let (mut all, mut none) = (Big(vec![1]), Big(vec![1]));
        let (mut w, mut sum, mut last): (Option<u64>, Big, Big) = (None, Big(vec![]), Big(vec![]));
        for n in 1..=2_000u64 {
            all.times(100);
            none.times(right);
            let twenty_fits = |sum: &Big| {
                let mut twenty = sum.clone();
                twenty.times(20);
                twenty.at_most(&all)
            };
            match w {
                None if twenty_fits(&none) => (w, sum, last) = (Some(0), none.clone(), none.clone()),
                None => {}
                Some(k) => {
                    let mut gone = last.clone();
                    gone.times(wrong);
                    sum.times(100);
                    sum.take(&gone);
                    last.times(right);
                    last.times(n);
                    last.over(n - k);
                    let mut next = last.clone();
                    next.times(n - k);
                    next.times(wrong);
                    next.over(k + 1);
                    next.over(right);
                    let mut more = sum.clone();
                    more.add(&next);
                    if !next.0.is_empty() && twenty_fits(&more) {
                        (w, sum, last) = (Some(k + 1), more, next);
                    }
                }
            }
            let rows = u32::try_from(n).unwrap();
            let wanted = if rows < 150 { None } else { w.map(|k| u32::try_from(k).unwrap()) };
            assert_eq!(wrong_allowed(rows, limit), wanted, "{rows} rows at {limit}");
        }
    }
}

#[test]
fn past_the_table_it_allows_fewer_never_more() {
    // By exact sums, worked out apart: 368 of 4,000 and 1,929 of 20,000 at 90.
    for (rows, exact) in [(4_000, 368), (20_000, 1_929)] {
        let allowed = wrong_allowed(rows, 90).unwrap();
        assert!(allowed <= exact && allowed > exact * 8 / 10, "{rows}: {allowed}");
    }
    assert!(wrong_allowed(2_001, 90) >= wrong_allowed(2_000, 90));
}
