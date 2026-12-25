//! Suggests business or personal for a charge, and the tax category of a business charge, from his own past
//! answers at the same merchant.
//!
//! The caller says which merchant a charge belongs to; nothing here reads it out of the text. One that knows no
//! better can use [`merchant_key`]. A label keeps the name it was given with, so once he has said that two shops
//! are the same, or when the caller names its shops anew, it learns again.

mod category;
mod prior;
mod tail;
mod text;
pub use category::{Categories, CategorySuggestion, PastCategory, LEAST_CATEGORY_HISTORY};
pub use text::merchant_key;

use std::collections::HashMap;

use prior::Prior;

/// Where a label came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Read from a workbook.
    Workbook,
    /// He answered by himself in the app.
    Own,
    /// He accepted a suggestion in the app. It counts like his own answer, but nothing is filed on the strength of
    /// accepted ones alone.
    Accepted,
}

/// How he gave an answer in the app: what a [`Source`] can be there, as a workbook's label comes in by learning only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Given { Own, Accepted }

impl From<Given> for Source {
    fn from(given: Given) -> Source {
        match given {
            Given::Own => Source::Own,
            Given::Accepted => Source::Accepted,
        }
    }
}

/// One charge answered before, on one account. A split charge is left out.
#[derive(Clone)]
pub struct Past {
    /// Of the charge.
    pub id: String,
    /// The shop, as the caller names it: charges with the same name share their answers. `None`: a charge without
    /// one, such as a check, or a line without a readable name. It is a shop of its own.
    pub merchant: Option<String>,
    pub business: bool,
    pub source: Source,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason { New, Before { business: u32, total: u32 } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side { Business, Personal }

#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    /// The chance that the charge is business.
    pub business: f64,
    pub reason: Reason,
    /// How many of the merchant's answers are his own: neither from a workbook nor an accepted suggestion.
    pub own_answers: u32,
    prior: Prior,
}

/// When a charge is filed without asking him.
#[derive(Debug, Clone, PartialEq)]
pub struct FilingRule {
    /// The least chance at which that side is filed; `None` switches it off.
    pub business: Option<f64>,
    pub personal: Option<f64>,
    /// Answers for this merchant: in all, and his own ([`Source::Own`]).
    pub min_answers: u32,
    pub min_own: u32,
    /// The chance that the true rate is under `floor` must be less than `max_below`.
    pub floor: f64,
    pub max_below: f64,
}

/// Files nothing: both sides are off until he switches them on.
impl Default for FilingRule {
    fn default() -> FilingRule { FilingRule { business: None, personal: None, ..FilingRule::proposed() } }
}

impl FilingRule {
    /// What to file by once he has switched both sides on.
    pub fn proposed() -> FilingRule {
        FilingRule { business: Some(0.95), personal: Some(0.95), min_answers: 3, min_own: 2, floor: 0.90, max_below: 0.20 }
    }
    /// Whether a merchant's record is enough to file by, with all its answers alike. `prior`: what is added to
    /// those answers, and to the ones that differ from them.
    fn passes(&self, cutoff: Option<f64>, chance: f64, answers: u32, own: u32, prior: (f64, f64)) -> bool {
        let Some(cutoff) = cutoff else { return false };
        // Without an answer of his own nothing is filed, whatever the settings.
        answers >= self.min_answers && own >= self.min_own.max(1) && chance >= cutoff
            && tail::below(self.floor, f64::from(answers) + prior.0, prior.1) < self.max_below
    }
}

/// A chance as it is shown: "56%". Never 100%, as no record is proof.
fn percent(chance: f64) -> String { format!("{}%", (chance * 100.0).round().min(99.0)) }

impl Suggestion {
    /// The likelier side and its chance: "56% likely Business".
    pub fn label(&self) -> String {
        let (chance, side) = match self.likelier() {
            Side::Business => (self.business, "Business"),
            Side::Personal => (1.0 - self.business, "Personal"),
        };
        format!("{} likely {side}", percent(chance))
    }
    /// The side that the label and the reason name; business at exactly one half.
    fn likelier(&self) -> Side { if self.business >= 0.5 { Side::Business } else { Side::Personal } }
    /// What the chance rests on, for the side that the label names: "Business 4 of 7 times". It may be the side with
    /// fewer answers, when most merchants of the account are on it.
    pub fn reason_text(&self) -> String {
        let Reason::Before { business, total } = self.reason else { return "New merchant".to_owned() };
        let (side, answers) = match self.likelier() {
            Side::Business => ("Business", business),
            Side::Personal => ("Personal", total - business),
        };
        format!("{side} {answers} of {total} times")
    }
    pub fn answered_both_ways(&self) -> bool {
        matches!(self.reason, Reason::Before { business, total } if 0 < business && business < total)
    }
    /// The side to file the charge on; `None`: not enough data, so the learned rule is asked.
    pub fn file_as(&self, rule: &FilingRule) -> Option<Side> {
        let Reason::Before { business, total } = self.reason else { return None };
        if self.answered_both_ways() { return None; }
        let Prior { a, b } = self.prior;
        // All his answers are on one side, so only that side can be filed.
        let (side, cutoff, chance, prior) = if business == total {
            (Side::Business, rule.business, self.business, (a, b))
        } else {
            (Side::Personal, rule.personal, 1.0 - self.business, (b, a))
        };
        rule.passes(cutoff, chance, total, self.own_answers, prior).then_some(side)
    }
}

/// The least number of business charges, and of personal charges, that [`Suggester::learn`] needs on an account.
/// With fewer on either side it gives nothing, so no percentage is shown.
pub const LEAST_HISTORY: usize = 20;

/// One answer, with the merchant of the charge when it was given.
struct Label<T> { merchant: Option<String>, value: T, source: Source }

/// The labels each charge has had, by its id. `T`: what a label says.
struct Labels<T>(HashMap<String, Charge<T>>);

/// The latest label from a workbook, and all answers in the app, the latest last.
struct Charge<T> { workbook: Option<Label<T>>, answers: Vec<Label<T>> }

/// The answers at one merchant, counted.
trait Tally<T>: Default {
    fn count(&mut self, value: &T, source: Source);
    fn uncount(&mut self, value: &T, source: Source);
}

impl<T> Charge<T> {
    /// The label that counts: his latest answer in the app, else the workbook's label.
    fn counting(&self) -> Option<&Label<T>> { self.answers.last().or(self.workbook.as_ref()) }
}

impl<T> Labels<T> {
    fn new() -> Labels<T> { Labels(HashMap::new()) }
    fn add(&mut self, id: String, label: Label<T>) {
        let charge = self.0.entry(id).or_insert_with(|| Charge { workbook: None, answers: Vec::new() });
        match label.source {
            Source::Workbook => charge.workbook = Some(label),
            Source::Own | Source::Accepted => charge.answers.push(label),
        }
    }
    fn all_counting(&self) -> impl Iterator<Item = &Label<T>> { self.0.values().filter_map(Charge::counting) }

    /// His answer on a charge. It replaces what the charge counted as in `shops`, which are by merchant.
    fn answer(&mut self, shops: &mut HashMap<String, impl Tally<T>>, id: &str, merchant: Option<&str>, value: T, given: Given) {
        let label = Label { merchant: merchant.map(str::to_owned), value, source: given.into() };
        self.change(shops, id, |labels| labels.add(id.to_owned(), label));
    }
    /// Takes back his latest answer on a charge; what it replaced counts again. Without one, nothing changes.
    fn undo(&mut self, shops: &mut HashMap<String, impl Tally<T>>, id: &str) {
        self.change(shops, id, |labels| if let Some(charge) = labels.0.get_mut(id) { charge.answers.pop(); });
    }
    /// Moves the counts from the label that counted before `change` to the one that counts after it.
    fn change<S: Tally<T>>(&mut self, shops: &mut HashMap<String, S>, id: &str, change: impl FnOnce(&mut Self)) {
        self.recount(shops, id, S::uncount);
        change(self);
        self.recount(shops, id, S::count);
    }
    fn recount<S: Tally<T>>(&self, shops: &mut HashMap<String, S>, id: &str, how: fn(&mut S, &T, Source)) {
        let Some(label) = self.0.get(id).and_then(Charge::counting) else { return };
        if let Some(merchant) = &label.merchant { how(shops.entry(merchant.clone()).or_default(), &label.value, label.source); }
    }
}

/// Answers at one merchant; `own`: of [`Source::Own`].
#[derive(Default)]
struct Shop { business: u32, total: u32, own: u32 }

impl Tally<bool> for Shop {
    fn count(&mut self, &business: &bool, source: Source) {
        self.business += u32::from(business);
        self.total += 1;
        self.own += u32::from(source == Source::Own);
    }
    fn uncount(&mut self, &business: &bool, source: Source) {
        self.business -= u32::from(business);
        self.total -= 1;
        self.own -= u32::from(source == Source::Own);
    }
}

/// What his answers on one account say about the next charge there.
pub struct Suggester {
    /// Whether each charge is business.
    labels: Labels<bool>,
    /// By merchant. A charge without one is in none of them.
    shops: HashMap<String, Shop>,
    prior: Prior,
}

impl Suggester {
    /// Later rows are later answers. For one charge his latest answer in the app counts, else the latest workbook
    /// label. `None`: too little history on one side for a percentage.
    pub fn learn(past: impl IntoIterator<Item = Past>) -> Option<Suggester> {
        let mut labels = Labels::new();
        for Past { id, merchant, business, source } in past { labels.add(id, Label { merchant, value: business, source }); }

        let mut shops: HashMap<String, Shop> = HashMap::new();
        let mut answers = Vec::new();
        let (mut business, mut personal) = (0, 0);
        for label in labels.all_counting() {
            if label.value { business += 1; } else { personal += 1; }
            match &label.merchant {
                Some(merchant) => shops.entry(merchant.clone()).or_default().count(&label.value, label.source),
                // A shop of its own, with this one answer.
                None => answers.push((u32::from(label.value), 1)),
            }
        }
        if business < LEAST_HISTORY || personal < LEAST_HISTORY { return None; }
        answers.extend(shops.values().map(|shop| (shop.business, shop.total)));
        let prior = Prior::fit(&answers);
        Some(Suggester { labels, shops, prior })
    }
    pub fn suggest(&self, merchant: Option<&str>) -> Suggestion {
        let shop = merchant.and_then(|merchant| self.shops.get(merchant));
        let &Shop { business, total, own } = shop.unwrap_or(&Shop { business: 0, total: 0, own: 0 });
        let reason = if total == 0 { Reason::New } else { Reason::Before { business, total } };
        Suggestion { business: self.prior.chance(business, total), reason, own_answers: own, prior: self.prior }
    }
    /// His answer on a charge. It replaces what the charge counted as; the prior stays as it was fitted.
    pub fn answer(&mut self, id: &str, merchant: Option<&str>, business: bool, given: Given) {
        self.labels.answer(&mut self.shops, id, merchant, business, given);
    }
    /// Takes back his latest answer on a charge; what it replaced counts again. Without one, nothing changes.
    pub fn undo(&mut self, id: &str) { self.labels.undo(&mut self.shops, id); }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A suggestion with this chance, for a merchant with these answers, two of them his own.
    fn suggestion(chance: f64, business: u32, total: u32) -> Suggestion {
        Suggestion { business: chance, reason: Reason::Before { business, total }, own_answers: 2, prior: Prior { a: 2.0, b: 1.0 } }
    }
    /// Lets everything through that may be filed at all.
    fn any() -> FilingRule {
        FilingRule { business: Some(0.0), personal: Some(0.0), min_answers: 0, min_own: 0, floor: 0.0, max_below: 1.0 }
    }

    #[test]
    fn label_never_says_0_or_100() {
        for (business, label) in [
            (1.0, "99% likely Business"), (0.0, "99% likely Personal"), (0.5, "50% likely Business"),
            (0.567, "57% likely Business"), (0.03, "97% likely Personal"),
        ] { assert_eq!(suggestion(business, 0, 0).label(), label, "{business}"); }
    }
    #[test]
    fn label_rounds_to_the_nearest() {
        for (business, label) in [(0.564, "56% likely Business"), (0.436, "56% likely Personal"), (0.497, "50% likely Personal")] {
            assert_eq!(suggestion(business, 0, 0).label(), label, "{business}");
        }
    }
    #[test]
    fn label_and_reason_name_the_same_side() {
        let shown = |prior: Prior, business, total| {
            let suggestion = Suggestion { prior, ..suggestion(prior.chance(business, total), business, total) };
            (suggestion.label(), suggestion.reason_text())
        };
        // By hand: (1 + 1) / (2 + 3) = 0.4, and the same the other way round.
        assert_eq!(shown(Prior { a: 1.0, b: 2.0 }, 1, 2), ("60% likely Personal".to_owned(), "Personal 1 of 2 times".to_owned()));
        assert_eq!(shown(Prior { a: 2.0, b: 1.0 }, 1, 2), ("60% likely Business".to_owned(), "Business 1 of 2 times".to_owned()));
        for (a, b) in [(1.0, 2.0), (2.0, 1.0), (0.5, 0.5), (0.001, 2.0), (2.0, 0.001), (0.3, 1.7), (0.001, 0.004)] {
            for (business, total) in (1..=20).flat_map(|total| (0..=total).map(move |business| (business, total))) {
                let (label, reason) = shown(Prior { a, b }, business, total);
                let side = label.split_once("% likely ").unwrap().1;
                let answers = if side == "Business" { business } else { total - business };
                assert_eq!(reason, format!("{side} {answers} of {total} times"), "{a}, {b}: {label}");
            }
        }
    }
    #[test]
    fn filing_starts_with_the_settled_numbers() {
        let settled = FilingRule { business: Some(0.95), personal: Some(0.95), min_answers: 3, min_own: 2, floor: 0.90, max_below: 0.20 };
        assert_eq!(FilingRule::proposed(), settled);
    }
    #[test]
    fn files_from_the_cutoff_on_unrounded() {
        let business = FilingRule { business: Some(0.75), ..any() };
        assert_eq!(suggestion(0.75, 3, 3).file_as(&business), Some(Side::Business));
        assert_eq!(suggestion(0.7499, 3, 3).file_as(&business), None);
        let personal = FilingRule { personal: Some(0.75), ..any() };
        assert_eq!(suggestion(0.25, 0, 3).file_as(&personal), Some(Side::Personal));
        assert_eq!(suggestion(0.2501, 0, 3).file_as(&personal), None);
    }
    #[test]
    fn files_only_with_enough_answers() {
        let filed = |min_answers, min_own| suggestion(1.0, 3, 3).file_as(&FilingRule { min_answers, min_own, ..any() });
        assert_eq!(filed(3, 2), Some(Side::Business));
        assert_eq!(filed(4, 2), None);
        assert_eq!(filed(3, 3), None);
    }
    #[test]
    fn files_only_while_a_low_rate_is_unlikely() {
        // By hand, for a = 2, b = 1 and a floor of 1/2: I(5, 1) = x^5, and I(4, 2) = 5x^4 - 4x^5.
        for (chance, business, side, low_rate) in [(1.0, 3, Side::Business, 0.03125), (0.0, 0, Side::Personal, 0.1875)] {
            let filed = |max_below| suggestion(chance, business, 3).file_as(&FilingRule { floor: 0.5, max_below, ..any() });
            assert_eq!(filed(low_rate + 1e-9), Some(side));
            assert_eq!(filed(low_rate - 1e-9), None);
        }
        // No rate is under 0, and a chance of 0 is not less than 0.
        assert_eq!(suggestion(1.0, 3, 3).file_as(&FilingRule { max_below: 0.0, ..any() }), None);
    }
    #[test]
    fn a_setting_that_is_no_number_files_nothing() {
        const NAN: f64 = f64::NAN;
        for (chance, business, side) in [(1.0, 3, Side::Business), (0.0, 0, Side::Personal)] {
            let filed = |rule: &FilingRule| suggestion(chance, business, 3).file_as(rule);
            assert_eq!(filed(&any()), Some(side));
            let cutoff = match side {
                Side::Business => FilingRule { business: Some(NAN), ..any() },
                Side::Personal => FilingRule { personal: Some(NAN), ..any() },
            };
            for rule in [cutoff, FilingRule { floor: NAN, ..any() }, FilingRule { max_below: NAN, ..any() }] {
                assert_eq!(filed(&rule), None, "{side:?}, {rule:?}");
            }
        }
    }
    #[test]
    fn one_answer_the_other_way_stops_both_sides() {
        for business in [1, 30] {
            for chance in [0.0, 1.0] { assert_eq!(suggestion(chance, business, 31).file_as(&any()), None, "{business}, {chance}"); }
        }
    }
    #[test]
    fn the_prior_counts_each_shop_once() {
        let charges = [("MARLOW HARDWARE", true, 30), ("CORNER BEAN CAFE", false, 21), ("PIXEL PARCEL CO", true, 1), ("PIXEL PARCEL CO", false, 1), ("", true, 2), ("", false, 1)];
        let past = charges.iter().flat_map(|&(name, business, count)| (0..count).map(move |i| Past {
            id: format!("{name} {business} {i}"), merchant: (!name.is_empty()).then(|| name.to_owned()), business, source: Source::Workbook,
        }));
        let got = Suggester::learn(past).unwrap().prior;
        let want = Prior::fit(&[(30, 30), (0, 21), (1, 2), (1, 1), (1, 1), (0, 1)]);
        assert!((got.a - want.a).abs() <= 1e-12 && (got.b - want.b).abs() <= 1e-12, "{got:?} is not {want:?}");
    }
    #[test]
    fn a_new_merchant_gets_the_share_of_the_prior() {
        // 2 business shops with 10 charges each, 20 personal shops with one; a shop's name is its number.
        let past = (0..40).map(|i| Past {
            id: i.to_string(), merchant: Some((88_000 + if i < 20 { i % 2 } else { i }).to_string()), business: i < 20, source: Source::Workbook,
        });
        let suggester = Suggester::learn(past).unwrap();
        let new = suggester.suggest(Some("NOODLE LANTERN"));
        assert_eq!(new.reason, Reason::New);
        let Prior { a, b } = suggester.prior;
        assert!((new.business - a / (a + b)).abs() <= 1e-12, "{new:?}");
        assert!((new.business - 0.5).abs() > 0.1, "{new:?}");
    }
}
