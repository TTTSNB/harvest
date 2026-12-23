//! Facts in force, worked out from what is stored. Pure: the same records give the same facts.
use crate::{money::Money, read::{Date, Proof}};

/// A current line of a charge, as far as the facts need it.
#[derive(Clone)]
pub(crate) struct Shown {
    pub id: String,
    pub asks: bool,
    /// A pending row or a hold: what was expected, not what moved.
    pub provisional: bool,
    pub proof: Proof,
    /// The journal row of the reading that wrote the line, and its place on the page.
    pub number: i64,
    pub place: (u32, i32, i32),
    pub unanswered: bool,
    pub made: Option<Date>,
    pub posted: Option<Date>,
    pub amount: Money,
    /// The last day of its statement.
    pub end: Date,
    pub account: String,
}

/// The filing that won, before it is known whether it fits the amount.
pub(crate) struct Chosen {
    pub id: String,
    pub review: bool,
    /// The sum of its parts, when it is a split.
    pub split: Option<Money>,
}

#[derive(Default)]
pub(crate) struct Facts {
    pub lines: Vec<String>,
    pub date: Option<Date>,
    pub amount: Option<Money>,
    pub account: Option<String>,
    pub filing: Option<String>,
    pub held: Option<&'static str>,
}

/// Those whose kind asks first, so that a charge stops being pending as soon as one paper says
/// so, and a pending row or a hold after any line that says money moved; then by what their paper
/// proves, then by number of the reading.
pub(crate) fn order(lines: &mut [Shown]) {
    let key = |l: &Shown| (!l.asks, l.provisional, l.proof, l.number, l.place);
    lines.sort_by(|a, b| (key(a), &a.id).cmp(&(key(b), &b.id)));
}

/// The date in force. The only place that decides it: his correction, else the first day made, else
/// the first posting day, else the end of the statement period.
pub(crate) fn date(correction: Option<Date>, lines: &[Shown]) -> Option<Date> {
    correction
        .or_else(|| lines.iter().find_map(|l| l.made))
        .or_else(|| lines.iter().find_map(|l| l.posted))
        .or_else(|| lines.first().map(|l| l.end))
}

pub(crate) fn transaction(mut lines: Vec<Shown>, amount: Option<Money>, day: Option<Date>, filing: Option<Chosen>) -> Facts {
    order(&mut lines);
    let Some(first) = lines.first() else {
        return Facts { held: Some("no-source"), ..Facts::default() };
    };
    // A pending row or a hold may show another amount than what moved in the end: beside a line that
    // says money moved, it does not disagree.
    let differ = lines.iter().any(|l| l.amount != first.amount && (first.provisional || !l.provisional));
    let in_force = amount.unwrap_or(first.amount);
    let mut facts = Facts {
        date: date(day, &lines),
        amount: Some(in_force),
        account: Some(first.account.clone()),
        held: if lines.iter().any(|l| l.unanswered) {
            Some("not-answered")
        } else {
            (differ && amount.is_none()).then_some("sources-disagree")
        },
        ..Facts::default()
    };
    if let Some(chosen) = filing {
        if chosen.split.is_some_and(|sum| sum != in_force) {
            facts.held = facts.held.or(Some("split-differs"));
        } else if !chosen.review {
            facts.filing = Some(chosen.id);
        }
    }
    facts.lines = lines.into_iter().map(|l| l.id).collect();
    facts
}

/// The proven reading with the highest number whose answers are all live, unless the document is
/// kept out. Each item is (number, reading, holds).
pub(crate) fn current_reading<T>(out: bool, readings: impl IntoIterator<Item = (i64, T, bool)>) -> Option<T> {
    if out {
        return None;
    }
    readings.into_iter().filter(|r| r.2).max_by_key(|r| r.0).map(|r| r.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u8) -> Date {
        Date { year: 2025, month: 6, day: d }
    }
    fn shown(number: i64, balanced: bool, cents: i64) -> Shown {
        let amount = Money::from_cents(cents);
        let proof = if balanced { Proof::Balanced } else { Proof::TotalOnly };
        Shown { id: format!("{number}"), asks: true, provisional: false, proof, number, place: (1, 1, 1), unanswered: false, made: None, posted: Some(day(3)), amount, end: day(20), account: "a".into() }
    }

    #[test]
    fn the_first_that_applies_decides() {
        let chosen = |split: Option<i64>| Some(Chosen { id: "f".into(), review: false, split: split.map(Money::from_cents) });
        let none = transaction(vec![], None, None, chosen(None));
        assert_eq!((none.held, none.amount, none.filing), (Some("no-source"), None, None));
        let differ = transaction(vec![shown(2, true, 5), shown(1, false, 6)], None, None, chosen(Some(7)));
        assert_eq!((differ.held, differ.amount, differ.lines), (Some("sources-disagree"), Some(Money::from_cents(5)), vec!["2".into(), "1".into()]));
        // A pending row of another amount beside a line that moved money, and two of them alone.
        let expected = |number, cents| Shown { asks: false, provisional: true, ..shown(number, true, cents) };
        let moved = transaction(vec![expected(1, 5), shown(2, false, 6)], None, None, None);
        assert_eq!((moved.held, moved.amount, moved.lines), (None, Some(Money::from_cents(6)), vec!["2".into(), "1".into()]));
        let transfer = Shown { asks: false, ..shown(2, false, 6) };
        assert_eq!(transaction(vec![expected(1, 5), transfer], None, None, None).amount, Some(Money::from_cents(6)));
        let neither = transaction(vec![expected(1, 5), expected(2, 6)], None, None, None);
        assert_eq!(neither.held, Some("sources-disagree"));
        let split = transaction(vec![shown(1, true, 5)], None, None, chosen(Some(7)));
        assert_eq!((split.held, split.filing), (Some("split-differs"), None));
        let fits = transaction(vec![shown(1, true, 5)], Some(Money::from_cents(7)), Some(day(9)), chosen(Some(7)));
        assert_eq!((fits.held, fits.date, fits.filing), (None, Some(day(9)), Some("f".into())));
        let mut undated = shown(1, true, 5);
        undated.posted = None;
        assert_eq!(date(None, &[undated]), Some(day(20)));
        assert_eq!(current_reading(false, [(1, "a", true), (3, "c", false), (2, "b", true)]), Some("b"));
        assert_eq!(current_reading(true, [(1, "a", true)]), None::<&str>);
    }
}
