//! Suggests business or personal for a charge, from his own past answers at the same merchant.

mod prior;
mod tail;
mod text;
pub use text::merchant_key;

use std::collections::HashMap;

use prior::Prior;

/// One charge answered before, on one account. A split charge is left out.
#[derive(Clone)]
pub struct Past {
    /// Of the charge.
    pub id: String,
    pub text: String,
    pub business: bool,
    /// Answered in the app, not read from a workbook.
    pub own: bool,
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
    /// How many of the merchant's answers he gave in the app.
    pub own_answers: u32,
    prior: Prior,
}

/// When a charge is filed without asking him.
#[derive(Debug, Clone, PartialEq)]
pub struct FilingRule {
    /// The least chance at which that side is filed; `None` switches it off.
    pub business: Option<f64>,
    pub personal: Option<f64>,
    /// Answers for this merchant: in all, and his own in the app.
    pub min_answers: u32,
    pub min_own: u32,
    /// The chance that the true rate is under `floor` must be less than `max_below`.
    pub floor: f64,
    pub max_below: f64,
}

impl Default for FilingRule {
    fn default() -> FilingRule {
        FilingRule { business: Some(0.95), personal: Some(0.95), min_answers: 3, min_own: 2, floor: 0.90, max_below: 0.20 }
    }
}

impl Suggestion {
    /// The likelier side and its chance: "56% likely Business". Never 100%, as no record is proof.
    pub fn label(&self) -> String {
        let (chance, side) = if self.business >= 0.5 { (self.business, "Business") } else { (1.0 - self.business, "Personal") };
        format!("{}% likely {side}", (chance * 100.0).round().min(99.0))
    }
    /// What the chance rests on: "Business 4 of 7 times".
    pub fn reason_text(&self) -> String {
        let Reason::Before { business, total } = self.reason else { return "New merchant".to_owned() };
        let personal = total - business;
        let (side, answers) = if business >= personal { ("Business", business) } else { ("Personal", personal) };
        format!("{side} {answers} of {total} times")
    }
    pub fn answered_both_ways(&self) -> bool {
        matches!(self.reason, Reason::Before { business, total } if 0 < business && business < total)
    }
    /// The side to file the charge on; `None`: not enough data, so the learned rule is asked.
    pub fn file_as(&self, rule: &FilingRule) -> Option<Side> {
        let Reason::Before { business, total } = self.reason else { return None };
        // Without an answer of his own nothing is filed, whatever the settings.
        if self.answered_both_ways() || total < rule.min_answers || self.own_answers < rule.min_own.max(1) {
            return None;
        }
        let (a, b, answers) = (self.prior.a, self.prior.b, f64::from(total));
        // All his answers are on one side, so only that side can be filed.
        let (side, cutoff, chance, low_rate) = if business == total {
            (Side::Business, rule.business, self.business, tail::below(rule.floor, answers + a, b))
        } else {
            (Side::Personal, rule.personal, 1.0 - self.business, tail::below(rule.floor, answers + b, a))
        };
        (chance >= cutoff? && low_rate < rule.max_below).then_some(side)
    }
}

/// The least number of business charges, and of personal charges, that [`Suggester::learn`] needs on an account.
/// With fewer on either side it gives nothing, so no percentage is shown.
pub const LEAST_HISTORY: usize = 20;

/// One answer, with the text of the charge when it was given.
struct Label { text: String, business: bool }

/// The labels each charge has had, by its id.
#[derive(Default)]
struct Labels(HashMap<String, Charge>);

/// The latest label from a workbook, and all his own answers, the latest last.
#[derive(Default)]
struct Charge { workbook: Option<Label>, own: Vec<Label> }

impl Charge {
    /// The label that counts, and whether it is his own: his latest answer, else the workbook's label.
    fn counting(&self) -> Option<(&Label, bool)> {
        self.own.last().map(|label| (label, true)).or(self.workbook.as_ref().map(|label| (label, false)))
    }
}

impl Labels {
    fn add(&mut self, id: String, label: Label, own: bool) {
        let charge = self.0.entry(id).or_default();
        if own { charge.own.push(label); } else { charge.workbook = Some(label); }
    }
    /// Takes back his latest answer on this charge.
    fn undo(&mut self, id: &str) {
        if let Some(charge) = self.0.get_mut(id) { charge.own.pop(); }
    }
    fn counting(&self, id: &str) -> Option<(&Label, bool)> { self.0.get(id)?.counting() }
    fn all_counting(&self) -> impl Iterator<Item = (&Label, bool)> { self.0.values().filter_map(Charge::counting) }
}

/// Answers at one merchant; `own`: given in the app.
#[derive(Default)]
struct Shop { business: u32, total: u32, own: u32 }

impl Shop {
    fn count(&mut self, business: bool, own: bool) {
        self.business += u32::from(business);
        self.total += 1;
        self.own += u32::from(own);
    }
    fn uncount(&mut self, business: bool, own: bool) {
        self.business -= u32::from(business);
        self.total -= 1;
        self.own -= u32::from(own);
    }
}

/// What his answers on one account say about the next charge there.
pub struct Suggester {
    labels: Labels,
    /// By merchant key. A charge without a readable name is in none of them.
    shops: HashMap<String, Shop>,
    prior: Prior,
}

impl Suggester {
    /// Later rows are later answers. For one charge his latest own answer counts, else the latest workbook
    /// label. `None`: too little history on one side for a percentage.
    pub fn learn(past: impl IntoIterator<Item = Past>) -> Option<Suggester> {
        let mut labels = Labels::default();
        for Past { id, text, business, own } in past { labels.add(id, Label { text, business }, own); }

        let mut shops: HashMap<String, Shop> = HashMap::new();
        let mut answers = Vec::new();
        let (mut business, mut personal) = (0, 0);
        for (label, own) in labels.all_counting() {
            if label.business { business += 1; } else { personal += 1; }
            match merchant_key(&label.text) {
                Some(key) => shops.entry(key).or_default().count(label.business, own),
                // A shop of its own, with this one answer.
                None => answers.push((u32::from(label.business), 1)),
            }
        }
        if business < LEAST_HISTORY || personal < LEAST_HISTORY { return None; }
        answers.extend(shops.values().map(|shop| (shop.business, shop.total)));
        let prior = Prior::fit(&answers);
        Some(Suggester { labels, shops, prior })
    }
    pub fn suggest(&self, text: &str) -> Suggestion {
        let shop = merchant_key(text).and_then(|key| self.shops.get(&key));
        let &Shop { business, total, own } = shop.unwrap_or(&Shop { business: 0, total: 0, own: 0 });
        let reason = if total == 0 { Reason::New } else { Reason::Before { business, total } };
        Suggestion { business: self.prior.chance(business, total), reason, own_answers: own, prior: self.prior }
    }
    /// His own answer on a charge. It replaces what the charge counted as; the prior stays as it was fitted.
    pub fn answer(&mut self, id: &str, text: &str, business: bool) {
        self.change(id, |labels| labels.add(id.to_owned(), Label { text: text.to_owned(), business }, true));
    }
    /// Takes back his latest answer on a charge; what it replaced counts again. Without one, nothing changes.
    pub fn undo(&mut self, id: &str) { self.change(id, |labels| labels.undo(id)); }

    /// Moves the counts from the label that counted before `change` to the one that counts after it.
    fn change(&mut self, id: &str, change: impl FnOnce(&mut Labels)) {
        self.recount(id, Shop::uncount);
        change(&mut self.labels);
        self.recount(id, Shop::count);
    }
    fn recount(&mut self, id: &str, how: fn(&mut Shop, bool, bool)) {
        let Some((label, own)) = self.labels.counting(id) else { return };
        if let Some(key) = merchant_key(&label.text) { how(self.shops.entry(key).or_default(), label.business, own); }
    }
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
    fn filing_starts_with_the_settled_numbers() {
        let settled = FilingRule { business: Some(0.95), personal: Some(0.95), min_answers: 3, min_own: 2, floor: 0.90, max_below: 0.20 };
        assert_eq!(FilingRule::default(), settled);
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
        let past = charges.iter().flat_map(|&(text, business, count)| (0..count).map(move |i| Past {
            id: format!("{text} {business} {i}"), text: text.to_owned(), business, own: false,
        }));
        let got = Suggester::learn(past).unwrap().prior;
        let want = Prior::fit(&[(30, 30), (0, 21), (1, 2), (1, 1), (1, 1), (0, 1)]);
        assert!((got.a - want.a).abs() <= 1e-12 && (got.b - want.b).abs() <= 1e-12, "{got:?} is not {want:?}");
    }
    #[test]
    fn a_new_merchant_gets_the_share_of_the_prior() {
        // 2 business shops with 10 charges each, 20 personal shops with one; a shop's name is its number.
        let past = (0..40).map(|i| Past {
            id: i.to_string(), text: (88_000 + if i < 20 { i % 2 } else { i }).to_string(), business: i < 20, own: false,
        });
        let suggester = Suggester::learn(past).unwrap();
        let new = suggester.suggest("NOODLE LANTERN");
        assert_eq!(new.reason, Reason::New);
        let Prior { a, b } = suggester.prior;
        assert!((new.business - a / (a + b)).abs() <= 1e-12, "{new:?}");
        assert!((new.business - 0.5).abs() > 0.1, "{new:?}");
    }
}
