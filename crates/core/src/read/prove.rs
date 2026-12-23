//! The checks a draft must pass. The only maker of a [`Reading`].
//!
//! No absolute values, no tolerance, no rounding, and no second try with looser rules.
use super::{Date, Draft, Kind, Label, Line, Method, Proof, Reading, Refusal, Rules, Step};
use crate::{money::Money, rows::Traced};
use std::collections::HashMap;

/// How long before the period a purchase may have been made.
const MADE_BEFORE: i64 = 60;
/// The length of a period whose opening date is not printed.
const PERIOD: i64 = 45;

/// # Errors
/// The first check that fails, in the order of section 4 of the reader's specification.
pub fn prove(layout: &'static str, rules: &Rules, draft: Draft) -> Result<Reading, Refusal> {
    let mut required = rules.required.to_vec();
    required.sort_unstable();
    if let Some(label) = required.into_iter().find(|label| !present(&draft, *label)) {
        return Err(Refusal::MissingLabel(label));
    }
    let period = match rules.proof {
        Proof::Balanced => card_period(&draft)?,
        Proof::TotalOnly => report_period(&draft)?,
        // Proofs of tables, which `export` checks.
        Proof::Running | Proof::Listed => return Err(Refusal::UnknownLayout),
    };
    match rules.proof {
        Proof::Balanced => balances(rules, &draft)?,
        Proof::TotalOnly => {
            let total = draft.report_total.as_ref().ok_or(Refusal::MissingLabel(Label::ReportTotal))?;
            if sum(draft.lines.iter().map(|l| l.amount.value))? != total.value {
                return Err(Refusal::Total);
            }
        }
        Proof::Running | Proof::Listed => return Err(Refusal::UnknownLayout),
    }
    Ok(Reading { layout, proof: rules.proof, period, method: Method::Text, first: None, draft })
}

fn present(draft: &Draft, label: Label) -> bool {
    match label {
        Label::PreviousBalance => draft.previous.is_some(),
        Label::NewBalance => draft.new.is_some(),
        Label::Opening => draft.opening.is_some(),
        Label::Closing => draft.closing.is_some(),
        Label::Account => draft.account.is_some(),
        Label::Total(kind) => draft.totals.iter().any(|t| t.0 == kind),
        Label::ReportTotal => draft.report_total.is_some(),
    }
}

/// The checks of a table. There is one formula for each proof, no tolerance and no second try. The
/// period of an export is the first and last day on its lines.
pub(super) fn table(layout: &'static str, proof: Proof, mut draft: Draft) -> Result<Reading, Refusal> {
    if draft.lines.is_empty() {
        return Err(Refusal::NoRows);
    }
    let mut first = None;
    match proof {
        Proof::Balanced => {
            let previous = draft.previous.as_ref().ok_or(Refusal::MissingLabel(Label::PreviousBalance))?.value;
            let new = draft.new.as_ref().ok_or(Refusal::MissingLabel(Label::NewBalance))?.value;
            let moved = draft.lines.iter().filter(|l| l.through.is_none()).map(|l| l.amount.value);
            if sum([previous].into_iter().chain(moved))? != new {
                return Err(Refusal::Balance);
            }
        }
        Proof::Running => {
            chains(&draft.steps)?;
            let dollars = || draft.steps.iter().filter(|s| s.currency == "USD");
            // The lines are what the balance moved by, turned.
            let lines = sum(draft.lines.iter().map(|l| l.amount.value))?;
            if sum([lines].into_iter().chain(dollars().map(|s| s.net)))? != Money::ZERO {
                return Err(Refusal::Balance);
            }
            let turned = |s: &Step| Traced { value: -s.balance.value, ..s.balance.clone() };
            // Rows that are set aside may stand above the first line; they moved nothing.
            let top = draft.lines.iter().map(|l| l.amount.region.top).min();
            first = dollars().find(|s| Some(s.balance.region.top) == top).map(turned);
            draft.new = dollars().next_back().map(turned);
        }
        Proof::Listed => {}
        // Only statements print one total for everything.
        Proof::TotalOnly => return Err(Refusal::UnknownLayout),
    }
    let days = || draft.lines.iter().filter_map(|l| l.made.as_ref().map(|d| d.value));
    let period = [days().min().ok_or(Refusal::NoRows)?, days().max().ok_or(Refusal::NoRows)?];
    Ok(Reading { layout, proof, period, method: Method::Table, first, draft })
}

/// For each currency, each balance is the one before plus the net, in file order.
fn chains(steps: &[Step]) -> Result<(), Refusal> {
    let mut held: HashMap<&str, Money> = HashMap::new();
    for step in steps {
        if let Some(before) = held.insert(&step.currency, step.balance.value) {
            if before.checked_add(step.net).ok_or(Refusal::Overflow)? != step.balance.value {
                return Err(Refusal::BrokenChain(step.balance.region));
            }
        }
    }
    Ok(())
}

/// Every date of every line lies where it may.
fn check_dates(lines: &[Line], made: (i64, i64), posted: (i64, i64)) -> Result<(), Refusal> {
    for line in lines {
        for (date, (first, last)) in [(&line.made, made), (&line.posted, posted)] {
            if let Some(date) = date {
                if !(first..=last).contains(&date.value.number()) {
                    return Err(Refusal::DateOutsidePeriod(date.region));
                }
            }
        }
    }
    Ok(())
}

fn card_period(draft: &Draft) -> Result<[Date; 2], Refusal> {
    let closing = draft.closing.as_ref().ok_or(Refusal::MissingLabel(Label::Closing))?.value;
    let opening = match &draft.opening {
        Some(opening) => opening.value,
        None => Date::from_number(closing.number() - PERIOD),
    };
    let (first, last) = (opening.number(), closing.number());
    check_dates(&draft.lines, (first - MADE_BEFORE, last), (first, last))?;
    Ok([opening, closing])
}

/// The printed range, or the calendar year of the first line.
fn report_period(draft: &Draft) -> Result<[Date; 2], Refusal> {
    let range = match (&draft.opening, &draft.closing) {
        (Some(opening), Some(closing)) => [opening.value, closing.value],
        _ => {
            let first = draft.lines.first().and_then(|l| l.made.as_ref().or(l.posted.as_ref()));
            let year = first.ok_or(Refusal::MissingLabel(Label::Closing))?.value.year;
            [Date { year, month: 1, day: 1 }, Date { year, month: 12, day: 31 }]
        }
    };
    // A charge made in one year and posted in the next is in the report of either year.
    let (first, last) = (range[0].number(), range[1].number());
    check_dates(&draft.lines, (first - MADE_BEFORE, last), (first, last + MADE_BEFORE))?;
    let inside = |d: &Option<Traced<Date>>| d.as_ref().is_some_and(|d| (first..=last).contains(&d.value.number()));
    if let Some(line) = draft.lines.iter().find(|l| !inside(&l.made) && !inside(&l.posted)) {
        return Err(Refusal::DateOutsidePeriod(line.amount.region));
    }
    Ok(range)
}

fn sum(amounts: impl IntoIterator<Item = Money>) -> Result<Money, Refusal> {
    amounts.into_iter().try_fold(Money::ZERO, Money::checked_add).ok_or(Refusal::Overflow)
}

/// Each section reproduces its printed total, and the balance equation holds both ways.
fn balances(rules: &Rules, draft: &Draft) -> Result<(), Refusal> {
    let mut kinds: Vec<Kind> = draft.lines.iter().map(|l| l.kind).chain(draft.totals.iter().map(|t| t.0)).collect();
    kinds.sort_unstable();
    kinds.dedup();
    let mut totals = Vec::new();
    for kind in kinds {
        let lines = sum(draft.lines.iter().filter(|l| l.kind == kind).map(|l| l.amount.value))?;
        // A kind without a total has lines, or it would not be in the list.
        let (_, printed) =
            draft.totals.iter().find(|t| t.0 == kind).ok_or(Refusal::MissingLabel(Label::Total(kind)))?;
        let payments = matches!(kind, Kind::Payment | Kind::Credit | Kind::PaymentOrCredit);
        let total = if payments && !rules.signed_totals {
            Money::from_cents(printed.value.cents().checked_neg().ok_or(Refusal::Overflow)?)
        } else {
            printed.value
        };
        if lines != total {
            return Err(Refusal::SectionTotal(kind));
        }
        totals.push(total);
    }
    let previous = draft.previous.as_ref().ok_or(Refusal::MissingLabel(Label::PreviousBalance))?.value;
    let new = draft.new.as_ref().ok_or(Refusal::MissingLabel(Label::NewBalance))?.value;
    let lines = draft.lines.iter().map(|l| l.amount.value);
    if sum([previous].into_iter().chain(totals))? != new || sum([previous].into_iter().chain(lines))? != new {
        return Err(Refusal::Balance);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        money::Money,
        read::{Date, Kind, Label, Line, Proof},
        rows::Region,
    };

    fn traced<T>(value: T) -> Traced<T> {
        Traced { value, text: String::new(), region: Region::default() }
    }

    fn money(cents: i64) -> Traced<Money> {
        traced(Money::from_cents(cents))
    }

    fn date(month: u8, day: u8) -> Traced<Date> {
        traced(Date { year: 2025, month, day })
    }

    fn line(kind: Kind, cents: i64) -> Line {
        Line {
            kind,
            made: Some(date(6, 1)),
            posted: Some(date(6, 2)),
            description: vec![],
            amount: money(cents),
            reference: None,
            merchant_code: None,
            card: None,
            through: None,
            fee: None,
        }
    }

    const REQUIRED: &[Label] = &[
        Label::PreviousBalance,
        Label::NewBalance,
        Label::Closing,
        Label::Account,
        Label::Total(Kind::Purchase),
        Label::Total(Kind::Payment),
    ];

    fn rules(signed_totals: bool) -> Rules {
        Rules { proof: Proof::Balanced, required: REQUIRED, signed_totals }
    }

    /// Previous 100.00, one purchase of 30.00 and one payment of 20.00.
    fn draft(signed: bool) -> Draft {
        Draft {
            lines: vec![line(Kind::Purchase, 3_000), line(Kind::Payment, -2_000)],
            totals: vec![
                (Kind::Purchase, money(3_000)),
                (Kind::Payment, money(if signed { -2_000 } else { 2_000 })),
            ],
            previous: Some(money(10_000)),
            new: Some(money(11_000)),
            closing: Some(date(6, 20)),
            account: Some(traced("1234".to_owned())),
            ..Draft::default()
        }
    }

    fn refusal(rules: &Rules, draft: Draft) -> Option<Refusal> {
        prove("invented", rules, draft).err()
    }

    #[test]
    fn a_draft_that_adds_up_is_a_reading() {
        for signed in [true, false] {
            let reading = prove("invented", &rules(signed), draft(signed)).expect("it adds up");
            assert_eq!((reading.layout(), reading.proof(), reading.lines().len()), ("invented", Proof::Balanced, 2));
            assert_eq!(reading.period(), [Date { year: 2025, month: 5, day: 6 }, date(6, 20).value]);
        }
    }

    #[test]
    fn lost_minus_is_refused() {
        for signed in [true, false] {
            let mut lost = draft(signed);
            lost.lines[1].amount = money(2_000);
            assert_eq!(refusal(&rules(signed), lost), Some(Refusal::SectionTotal(Kind::Payment)));
        }
        // Lost on the line and on its total alike: only the balance can tell.
        let mut both = draft(true);
        both.lines[1].amount = money(2_000);
        both.totals[1].1 = money(2_000);
        assert_eq!(refusal(&rules(true), both), Some(Refusal::Balance));
        // The totals agree with the balance but the lines do not.
        let mut lines = draft(true);
        lines.totals[0].1 = money(2_999);
        lines.lines[0].amount = money(2_999);
        assert_eq!(refusal(&rules(true), lines), Some(Refusal::Balance));
    }

    #[test]
    fn swapped_kinds_are_refused() {
        let required: &[Label] = &[Label::Total(Kind::Payment), Label::Total(Kind::Credit)];
        for signed in [true, false] {
            let sign = if signed { 1 } else { -1 };
            let mut swapped = draft(signed);
            swapped.lines = vec![line(Kind::Credit, -2_000), line(Kind::Credit, -500)];
            swapped.totals = vec![(Kind::Payment, money(-2_000 * sign)), (Kind::Credit, money(-500 * sign))];
            swapped.new = Some(money(7_500));
            let rules = Rules { proof: Proof::Balanced, required, signed_totals: signed };
            assert_eq!(refusal(&rules, swapped), Some(Refusal::SectionTotal(Kind::Payment)));
        }
    }

    #[test]
    fn unsigned_totals_are_flipped() {
        // Printed without a sign, but the layout says totals carry one: refused, never made absolute.
        assert_eq!(refusal(&rules(true), draft(false)), Some(Refusal::SectionTotal(Kind::Payment)));
        assert_eq!(refusal(&rules(false), draft(true)), Some(Refusal::SectionTotal(Kind::Payment)));
    }

    #[test]
    fn combined_total_is_one_kind() {
        for signed in [true, false] {
            let mut combined = draft(signed);
            combined.lines =
                vec![line(Kind::Purchase, 3_000), line(Kind::PaymentOrCredit, -1_500), line(Kind::PaymentOrCredit, -500)];
            combined.totals[1] = (Kind::PaymentOrCredit, money(if signed { -2_000 } else { 2_000 }));
            let required: &[Label] = &[Label::Total(Kind::PaymentOrCredit)];
            let rules = Rules { proof: Proof::Balanced, required, signed_totals: signed };
            assert_eq!(refusal(&rules, combined), None);
        }
    }

    #[test]
    fn required_total_is_missed_without_lines() {
        let mut empty = draft(true);
        empty.lines.clear();
        empty.totals.clear();
        empty.new = empty.previous.clone();
        assert_eq!(refusal(&rules(true), empty), Some(Refusal::MissingLabel(Label::Total(Kind::Purchase))));
        // A kind with lines but no total, where none is required.
        let mut untotalled = draft(true);
        untotalled.lines.push(line(Kind::Fee, 100));
        assert_eq!(refusal(&rules(true), untotalled), Some(Refusal::MissingLabel(Label::Total(Kind::Fee))));
        // Labels are asked for in the order they are declared.
        assert_eq!(refusal(&rules(true), Draft::default()), Some(Refusal::MissingLabel(Label::PreviousBalance)));
        type Removal = (fn(&mut Draft), Label);
        let removals: [Removal; 3] = [
            (|d| d.new = None, Label::NewBalance),
            (|d| d.closing = None, Label::Closing),
            (|d| d.account = None, Label::Account),
        ];
        for (remove, label) in removals {
            let mut short = draft(true);
            remove(&mut short);
            assert_eq!(refusal(&rules(true), short), Some(Refusal::MissingLabel(label)));
        }
        let asked: &[Label] = &[Label::ReportTotal, Label::Opening];
        let rules = Rules { proof: Proof::Balanced, required: asked, signed_totals: true };
        assert_eq!(refusal(&rules, draft(true)), Some(Refusal::MissingLabel(Label::Opening)));
    }

    #[test]
    fn sums_that_overflow_are_refused() {
        let mut huge = draft(true);
        huge.lines = vec![line(Kind::Purchase, i64::MAX), line(Kind::Purchase, 1), line(Kind::Payment, -2_000)];
        assert_eq!(refusal(&rules(true), huge), Some(Refusal::Overflow));
        let mut balance = draft(true);
        balance.previous = Some(money(i64::MAX));
        assert_eq!(refusal(&rules(true), balance), Some(Refusal::Overflow));
        let mut flipped = draft(false);
        flipped.totals[1].1 = money(i64::MIN);
        assert_eq!(refusal(&rules(false), flipped), Some(Refusal::Overflow));
    }

    #[test]
    fn dates_are_checked_against_the_period() {
        let mut posted = draft(true);
        posted.lines[0].posted = Some(date(6, 21));
        assert!(matches!(refusal(&rules(true), posted), Some(Refusal::DateOutsidePeriod(_))));
        let mut made = draft(true);
        made.lines[0].made = Some(date(3, 6));
        assert!(matches!(refusal(&rules(true), made), Some(Refusal::DateOutsidePeriod(_))));
        // 60 days before the period starts is the earliest a purchase may have been made.
        let mut early = draft(true);
        early.lines[0].made = Some(date(3, 7));
        assert_eq!(refusal(&rules(true), early), None);
    }

    #[test]
    fn a_report_adds_up_to_its_one_total() {
        let rules = Rules { proof: Proof::TotalOnly, required: &[Label::ReportTotal], signed_totals: true };
        let report = |total: i64| Draft {
            lines: vec![line(Kind::Purchase, 3_000), line(Kind::PaymentOrCredit, -1_000)],
            report_total: Some(money(total)),
            ..Draft::default()
        };
        let reading = prove("invented", &rules, report(2_000)).expect("it adds up");
        assert_eq!(reading.period(), [Date { year: 2025, month: 1, day: 1 }, date(12, 31).value]);
        assert_eq!(refusal(&rules, report(2_001)), Some(Refusal::Total));
        assert_eq!(refusal(&rules, Draft::default()), Some(Refusal::MissingLabel(Label::ReportTotal)));
        let nothing = Draft { report_total: Some(money(0)), ..Draft::default() };
        assert_eq!(refusal(&rules, nothing), Some(Refusal::MissingLabel(Label::Closing)));
        // The second line's dates, the first giving the year. `None` is a reading.
        let dated = |made: (i32, u8, u8), posted: (i32, u8, u8)| {
            let at = |(year, month, day)| Some(traced(Date { year, month, day }));
            let mut wide = report(2_000);
            (wide.lines[1].made, wide.lines[1].posted) = (at(made), at(posted));
            refusal(&rules, wide)
        };
        let outside = |got| matches!(got, Some(Refusal::DateOutsidePeriod(_)));
        // Posted up to 60 days after the year, or made up to 60 days before it.
        assert_eq!(dated((2025, 12, 31), (2026, 3, 1)), None);
        assert!(outside(dated((2025, 12, 31), (2026, 3, 2))));
        assert_eq!(dated((2024, 11, 2), (2025, 1, 1)), None);
        assert!(outside(dated((2024, 11, 1), (2025, 1, 1))));
        // One of the two must lie in the year, and a date made never after it.
        assert!(outside(dated((2024, 12, 20), (2026, 1, 10))));
        assert!(outside(dated((2026, 1, 1), (2025, 12, 31))));
        assert!(outside(dated((2024, 12, 20), (2024, 12, 31))));
        let mut ranged = report(2_000);
        // A range given by the draft: posted inside it is enough, neither date inside it is not.
        (ranged.opening, ranged.closing) = (Some(date(6, 2)), Some(date(6, 30)));
        assert_eq!(refusal(&rules, ranged.clone()), None);
        ranged.opening = Some(date(6, 3));
        assert!(matches!(refusal(&rules, ranged), Some(Refusal::DateOutsidePeriod(_))));
        let mut huge = report(2_000);
        huge.lines = vec![line(Kind::Purchase, i64::MAX), line(Kind::Purchase, 1)];
        assert_eq!(refusal(&rules, huge), Some(Refusal::Overflow));
    }

    /// Money held: 10.00, then 4.00 paid, in a running export.
    fn running(balances: &[(&str, i64, i64)]) -> Draft {
        let step = |(currency, net, balance): &(&str, i64, i64)| Step {
            currency: (*currency).to_owned(),
            net: Money::from_cents(*net),
            balance: money(*balance),
        };
        Draft { lines: vec![line(Kind::Paid, 400)], steps: balances.iter().map(step).collect(), ..Draft::default() }
    }

    #[test]
    fn the_proofs_of_tables() {
        let good = running(&[("USD", -400, 600), ("EUR", -100, 900), ("EUR", 100, 1_000)]);
        let reading = table("invented", Proof::Running, good).expect("it continues");
        assert_eq!(reading.first_balance().map(|b| b.value.cents()), Some(-600));
        assert_eq!(reading.new_balance().map(|b| b.value.cents()), Some(-600));
        assert_eq!(format!("{:?}", running(&[("USD", -400, 600)]).steps[0]).find("600"), None);
        let broken = running(&[("USD", -400, 600), ("USD", -1, 600)]);
        assert!(matches!(table("invented", Proof::Running, broken).err(), Some(Refusal::BrokenChain(_))));
        // Lines that are not what the balance moved by.
        let lost = running(&[("USD", -400, 600), ("USD", -100, 500)]);
        assert_eq!(table("invented", Proof::Running, lost).err(), Some(Refusal::Balance));
        let huge = running(&[("USD", -400, i64::MAX), ("USD", 1, 0)]);
        assert_eq!(table("invented", Proof::Running, huge).err(), Some(Refusal::Overflow));
        let empty = Draft::default;
        for proof in [Proof::Balanced, Proof::Running, Proof::Listed] {
            assert_eq!(table("invented", proof, empty()).err(), Some(Refusal::NoRows));
        }
        let one = || Draft { lines: vec![line(Kind::Paid, 400)], ..Draft::default() };
        assert_eq!(table("invented", Proof::TotalOnly, one()).err(), Some(Refusal::UnknownLayout));
        assert_eq!(table("invented", Proof::Balanced, one()).err(), Some(Refusal::MissingLabel(Label::PreviousBalance)));
        let half = Draft { previous: Some(money(-1_000)), ..one() };
        assert_eq!(table("invented", Proof::Balanced, half).err(), Some(Refusal::MissingLabel(Label::NewBalance)));
        for proof in [Proof::Running, Proof::Listed] {
            let rules = Rules { proof, required: &[], signed_totals: true };
            assert_eq!(refusal(&rules, draft(true)), Some(Refusal::UnknownLayout), "a statement has no such proof");
        }
    }
}
