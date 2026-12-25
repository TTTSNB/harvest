//! The likely tax category of a business charge, from his past answers at the same merchant.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::{FilingRule, Given, Label, Labels, Source, Tally, percent};

/// The category of one business charge answered before. A charge split between two categories is left out.
#[derive(Clone)]
pub struct PastCategory<C> {
    /// Of the charge.
    pub id: String,
    /// As in [`Past::merchant`](super::Past::merchant).
    pub merchant: Option<String>,
    pub category: C,
    pub source: Source,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CategorySuggestion<C> {
    pub category: C,
    /// The chance of this category if the charge is business.
    pub chance: f64,
    /// The merchant's answers with this category, and all of them.
    pub answers: u32,
    pub total: u32,
    /// How many of all of them are his own ([`Source::Own`]).
    pub own_answers: u32,
    /// What is added to the answers with this category, and to all of them.
    added: f64,
    weight: f64,
}

impl<C> CategorySuggestion<C> {
    /// The chance: "83%". Never 100%. The caller knows what the category is called.
    pub fn label(&self) -> String { percent(self.chance) }
    /// Whether the merchant's record is enough to file by: the test for the business side, on this category.
    /// Never with two different categories among its answers.
    pub fn enough(&self, rule: &FilingRule) -> bool {
        // With only one category to choose from nothing is left for the others, and the tail needs more than 0.
        let others = (self.weight - self.added).max(1e-9);
        self.answers == self.total && rule.passes(rule.business, self.chance, self.total, self.own_answers, (self.added, others))
    }
}

/// The least number of business charges with a category that [`Categories::learn`] needs. With fewer it gives
/// nothing, so no category is suggested.
pub const LEAST_CATEGORY_HISTORY: u32 = 20;
/// The least chance at which a category is suggested.
const LEAST_CHANCE: f64 = 0.5;

/// Answers at one merchant, by category; `own`: of [`Source::Own`].
struct Shop<C> { by_category: BTreeMap<C, u32>, total: u32, own: u32 }

impl<C> Default for Shop<C> {
    fn default() -> Shop<C> { Shop { by_category: BTreeMap::new(), total: 0, own: 0 } }
}

impl<C: Ord> Shop<C> {
    fn answers(&self, category: &C) -> u32 { self.by_category.get(category).copied().unwrap_or(0) }
}

impl<C: Ord + Clone> Tally<C> for Shop<C> {
    fn count(&mut self, category: &C, source: Source) {
        *self.by_category.entry(category.clone()).or_default() += 1;
        self.total += 1;
        self.own += u32::from(source == Source::Own);
    }
    fn uncount(&mut self, category: &C, source: Source) {
        if let Some(answers) = self.by_category.get_mut(category) { *answers -= 1; }
        self.total -= 1;
        self.own -= u32::from(source == Source::Own);
    }
}

/// What his answers say about the category of the next business charge, on any account of the business.
pub struct Categories<C> {
    /// The category of each charge.
    labels: Labels<C>,
    /// By merchant. A charge without one is in none of them.
    shops: HashMap<String, Shop<C>>,
    /// Each category's share over the merchants; together 1.
    shares: BTreeMap<C, f64>,
    /// How many answers the shares weigh as much as.
    weight: f64,
}

impl<C: Ord + Clone> Categories<C> {
    /// `list`: all his categories, also unused ones. One that is only in `past` is treated as if it were in the
    /// list too, even when only a workbook label has it that his answer replaced. Later rows are later
    /// answers. For one charge his latest answer in the app counts, else the latest workbook label. `None`: too few
    /// answers.
    pub fn learn(list: &[C], past: impl IntoIterator<Item = PastCategory<C>>) -> Option<Categories<C>> {
        let mut all: BTreeSet<C> = list.iter().cloned().collect();
        let mut labels = Labels::new();
        for PastCategory { id, merchant, category, source } in past {
            all.insert(category.clone());
            labels.add(id, Label { merchant, value: category, source });
        }

        let mut shops: HashMap<String, Shop<C>> = HashMap::new();
        let mut alone = Vec::new();
        for label in labels.all_counting() {
            match &label.merchant {
                Some(merchant) => shops.entry(merchant.clone()).or_default().count(&label.value, label.source),
                // A shop of its own, with this one answer.
                None => {
                    let mut shop = Shop::default();
                    shop.count(&label.value, label.source);
                    alone.push(shop);
                }
            }
        }
        let every: Vec<&Shop<C>> = shops.values().chain(&alone).collect();
        if every.iter().map(|shop| shop.total).sum::<u32>() < LEAST_CATEGORY_HISTORY { return None; }
        let shares = shares(all, &every);
        let weight = fit(&shares, &every);
        Some(Categories { labels, shops, shares, weight })
    }
    /// Every category with its chance at this merchant, likeliest first, ties in order of `C`. Together 1.
    pub fn chances(&self, merchant: Option<&str>) -> Vec<(C, f64)> {
        match merchant.and_then(|merchant| self.shops.get(merchant)) {
            Some(shop) => self.chances_at(shop),
            None => self.chances_at(&Shop::default()),
        }
    }
    fn chances_at(&self, shop: &Shop<C>) -> Vec<(C, f64)> {
        let new = shop.by_category.iter().filter(|&(category, &answers)| answers > 0 && !self.shares.contains_key(category));
        let mut chances: Vec<(C, f64)> = self.shares.keys().chain(new.map(|(category, _)| category))
            .map(|category| {
                let chance = (f64::from(shop.answers(category)) + self.added(category)) / (f64::from(shop.total) + self.weight);
                (category.clone(), chance)
            })
            .collect();
        chances.sort_by(|one, other| other.1.total_cmp(&one.1).then_with(|| one.0.cmp(&other.0)));
        chances
    }
    /// What is added to a merchant's answers with this category.
    fn added(&self, category: &C) -> f64 { self.weight * self.shares.get(category).copied().unwrap_or(0.0) }

    /// The likeliest category; `None`: none reaches 50%, or he has never answered for this merchant.
    pub fn suggest(&self, merchant: Option<&str>) -> Option<CategorySuggestion<C>> {
        let shop = self.shops.get(merchant?).filter(|shop| shop.total > 0)?;
        let (category, chance) = self.chances_at(shop).into_iter().next()?;
        if chance < LEAST_CHANCE { return None; }
        let (answers, added) = (shop.answers(&category), self.added(&category));
        Some(CategorySuggestion { category, chance, answers, total: shop.total, own_answers: shop.own, added, weight: self.weight })
    }
    /// His answer on a charge. It replaces what the charge counted as; the shares and their weight stay as
    /// they were learned. A category they do not have yet has a share of 0 until the next [`Categories::learn`]:
    /// it is among the chances only at a merchant with an answer for it.
    pub fn answer(&mut self, id: &str, merchant: Option<&str>, category: C, given: Given) {
        self.labels.answer(&mut self.shops, id, merchant, category, given);
    }
    /// Takes back his latest answer on a charge; what it replaced counts again. Without one, nothing changes.
    pub fn undo(&mut self, id: &str) { self.labels.undo(&mut self.shops, id); }
}

/// Each category's share over the merchants, each counted once, with 1 added for every category.
fn shares<C: Ord>(all: BTreeSet<C>, shops: &[&Shop<C>]) -> BTreeMap<C, f64> {
    let with_one = |category: &C| {
        // By the merchant's number of answers, in whole numbers: the order of the merchants never matters, and
        // shares made of the same fractions are equal.
        let mut answers: BTreeMap<u32, u32> = BTreeMap::new();
        for shop in shops { *answers.entry(shop.total).or_default() += shop.answers(category); }
        1.0 + answers.iter().map(|(&total, &answers)| f64::from(answers) / f64::from(total)).sum::<f64>()
    };
    let mut shares: BTreeMap<C, f64> = all.into_iter().map(|category| { let share = with_one(&category); (category, share) }).collect();
    let sum: f64 = shares.values().sum();
    for share in shares.values_mut() { *share /= sum; }
    shares
}

/// The smallest and the largest weight.
const LEAST: f64 = 0.02;
const MOST: f64 = 50.0;
/// Weights tried first, evenly spaced in the logarithm.
const GRID: u32 = 61;

/// The weight of the shares that explains the merchants' answers best.
fn fit<C: Ord>(shares: &BTreeMap<C, f64>, shops: &[&Shop<C>]) -> f64 {
    let counts = Counts::of(shares, shops);
    let (low, high) = (LEAST.ln(), MOST.ln());
    let mut step = (high - low) / f64::from(GRID - 1);
    // `at` holds the logarithm of the weight.
    let weight = |at: f64| at.exp().clamp(LEAST, MOST);

    let mut at = low;
    let mut best = counts.score(weight(at));
    for i in 1..GRID {
        let point = low + step * f64::from(i);
        let found = counts.score(weight(point));
        if found > best { (at, best) = (point, found); }
    }
    while step >= 1e-6 {
        let from = at;
        for point in [(from - step).max(low), (from + step).min(high)] {
            let found = counts.score(weight(point));
            if found > best { (at, best) = (point, found); }
        }
        if at == from { step /= 2.0; }
    }
    weight(at)
}

/// The sum that `fit` makes largest, counted once: over the merchants, ln(K g + i) for every i below a
/// category's answers, less ln(K + i) for every i below all answers. K is the weight, g a category's share.
struct Counts {
    /// The terms with i = 0. All of ln(K g) but ln K is the same for every K, so it is `fixed`, and what is left
    /// is ln K once for every category a merchant has beyond its first. Merchants with one answer thus cancel
    /// out exactly, and rounding cannot choose K for them.
    fixed: f64,
    beyond_first: u32,
    /// By category: its share, and at place i how many merchants have more than i + 1 answers with it.
    categories: Vec<(f64, Vec<u32>)>,
    /// The same for all answers.
    all: Vec<u32>,
}

impl Counts {
    fn of<C: Ord>(shares: &BTreeMap<C, f64>, shops: &[&Shop<C>]) -> Counts {
        let mut counts = Counts { fixed: 0.0, beyond_first: 0, categories: Vec::new(), all: Vec::new() };
        for (category, &share) in shares {
            let mut list = Vec::new();
            let having = shops.iter().map(|shop| u32::from(add_second_on(&mut list, shop.answers(category)))).sum::<u32>();
            counts.fixed += f64::from(having) * share.ln();
            counts.beyond_first += having;
            counts.categories.push((share, list));
        }
        counts.beyond_first -= shops.iter().map(|shop| u32::from(add_second_on(&mut counts.all, shop.total))).sum::<u32>();
        counts
    }
    fn score(&self, weight: f64) -> f64 {
        let rising = |from: f64, list: &[u32]| (1u32..).zip(list).map(|(i, &count)| f64::from(count) * (from + f64::from(i)).ln()).sum::<f64>();
        let categories: f64 = self.categories.iter().map(|(share, list)| rising(weight * share, list)).sum();
        self.fixed + f64::from(self.beyond_first) * weight.ln() + categories - rising(weight, &self.all)
    }
}

/// Counts a merchant's second and later answers in `list`, and says whether it has a first one.
fn add_second_on(list: &mut Vec<u32>, answers: u32) -> bool {
    let later = answers.saturating_sub(1) as usize;
    if list.len() < later { list.resize(later, 0); }
    for count in &mut list[..later] { *count += 1; }
    answers > 0
}

#[cfg(test)]
mod tests {
    use super::super::prior::Prior;
    use super::*;

    const REPAIRS: &str = "Repairs";
    const SUPPLIES: &str = "Supplies";
    const TRAVEL: &str = "Travel";

    fn close(got: f64, want: f64, within: f64) { assert!((got - want).abs() <= within, "{got} is not {want}"); }

    fn shop(answers: &[(&'static str, u32)]) -> Shop<&'static str> {
        Shop { by_category: answers.iter().copied().collect(), total: answers.iter().map(|a| a.1).sum(), own: 0 }
    }
    /// The shares and the weight that these merchants give.
    fn learned(shops: &[Shop<&'static str>]) -> (BTreeMap<&'static str, f64>, f64) {
        let shops: Vec<_> = shops.iter().collect();
        let shares = shares([REPAIRS, SUPPLIES].into(), &shops);
        let weight = fit(&shares, &shops);
        (shares, weight)
    }
    fn score(shares: &BTreeMap<&'static str, f64>, shops: &[Shop<&'static str>], weight: f64) -> f64 {
        Counts::of(shares, &shops.iter().collect::<Vec<_>>()).score(weight)
    }
    /// Merchants that disagree enough for a weight inside the limits.
    fn mixed() -> Vec<Shop<&'static str>> {
        vec![
            shop(&[(REPAIRS, 6)]), shop(&[(SUPPLIES, 9)]), shop(&[(REPAIRS, 2), (SUPPLIES, 3)]), shop(&[(TRAVEL, 1)]),
            shop(&[(REPAIRS, 1), (TRAVEL, 4)]), shop(&[(SUPPLIES, 1)]), shop(&[(REPAIRS, 3), (SUPPLIES, 1)]),
        ]
    }
    fn mixed_shares() -> BTreeMap<&'static str, f64> { shares([REPAIRS, SUPPLIES, TRAVEL].into(), &mixed().iter().collect::<Vec<_>>()) }

    fn past(id: impl ToString, merchant: Option<&str>, category: &'static str) -> PastCategory<&'static str> {
        PastCategory { id: id.to_string(), merchant: merchant.map(str::to_owned), category, source: Source::Workbook }
    }
    /// A merchant with 3 answers, two of them his own, all in this category; 2 and 1 are added.
    fn suggestion(chance: f64) -> CategorySuggestion<&'static str> {
        CategorySuggestion { category: REPAIRS, chance, answers: 3, total: 3, own_answers: 2, added: 2.0, weight: 3.0 }
    }
    /// Lets everything through that may be filed at all.
    fn any() -> FilingRule {
        FilingRule { business: Some(0.0), personal: None, min_answers: 0, min_own: 0, floor: 0.0, max_below: 1.0 }
    }

    #[test]
    fn two_categories_are_the_beta_count() {
        let categories = Categories {
            labels: Labels::new(),
            shops: [("MARLOW HARDWARE".to_owned(), shop(&[(REPAIRS, 4), (SUPPLIES, 3)]))].into(),
            shares: [(REPAIRS, 0.5), (SUPPLIES, 0.5)].into(),
            weight: 1.0,
        };
        let chances = categories.chances(Some("MARLOW HARDWARE"));
        assert_eq!((chances[0].0, chances[1].0), (REPAIRS, SUPPLIES));
        close(chances[0].1, 0.5625, 1e-12);
        close(chances[0].1, Prior { a: 0.5, b: 0.5 }.chance(4, 7), 1e-12);
        close(chances[1].1, 0.4375, 1e-12);
    }
    #[test]
    fn shares_by_hand() {
        let shops = [shop(&[(REPAIRS, 3), (SUPPLIES, 1)]), shop(&[(SUPPLIES, 2)])];
        let shares = shares([REPAIRS, SUPPLIES, TRAVEL].into(), &shops.iter().collect::<Vec<_>>());
        assert_eq!(shares.len(), 3);
        for (category, want) in [(REPAIRS, 1.75 / 5.0), (SUPPLIES, 2.25 / 5.0), (TRAVEL, 1.0 / 5.0)] { close(shares[category], want, 1e-12); }
    }
    #[test]
    fn a_charge_without_a_name_is_a_merchant_of_its_own() {
        // One merchant with 17 Repairs, one with 1 Repairs and 1 Supplies, and two without a name.
        let mut rows: Vec<_> = (0..17).map(|id| past(id, Some("MARLOW HARDWARE"), REPAIRS)).collect();
        rows.extend([past(17, Some("PIXEL PARCEL CO"), REPAIRS), past(18, Some("PIXEL PARCEL CO"), SUPPLIES), past(19, None, SUPPLIES), past(20, None, SUPPLIES)]);
        let categories = Categories::learn(&[REPAIRS, SUPPLIES], rows).unwrap();
        close(categories.shares[REPAIRS], 2.5 / 6.0, 1e-12);
        close(categories.shares[SUPPLIES], 3.5 / 6.0, 1e-12);
        let (_, weight) = learned(&[shop(&[(REPAIRS, 17)]), shop(&[(REPAIRS, 1), (SUPPLIES, 1)]), shop(&[(SUPPLIES, 1)]), shop(&[(SUPPLIES, 1)])]);
        close(categories.weight, weight, 1e-12);
    }
    #[test]
    fn score_by_hand() {
        let half = [(REPAIRS, 0.5), (SUPPLIES, 0.5)].into();
        // One of each: 1/2 * 1/2 over 1 * 2.
        close(score(&half, &[shop(&[(REPAIRS, 1), (SUPPLIES, 1)])], 1.0), 0.125f64.ln(), 1e-12);
        // Two alike: 1/2 * 3/2 over 1 * 2.
        close(score(&half, &[shop(&[(REPAIRS, 2)])], 1.0), 0.375f64.ln(), 1e-12);
    }
    #[test]
    fn score_is_the_sum_over_merchants() {
        let (shops, shares) = (mixed(), mixed_shares());
        let rising = |from: f64, count: u32| (0..count).map(|i| (from + f64::from(i)).ln()).sum::<f64>();
        for weight in [0.02, 0.7, 50.0] {
            let want: f64 = shops.iter().map(|shop| {
                shop.by_category.iter().map(|(c, &count)| rising(weight * shares[c], count)).sum::<f64>() - rising(weight, shop.total)
            }).sum();
            close(score(&shares, &shops, weight), want, 1e-9);
        }
    }
    #[test]
    fn k_is_the_best_found() {
        let (shops, shares) = (mixed(), mixed_shares());
        let best = score(&shares, &shops, fit(&shares, &shops.iter().collect::<Vec<_>>()));
        // Worked out here again, so that a wrong first search in `fit` cannot hide.
        for i in 0..61 {
            let weight = (0.02f64.ln() + 2500f64.ln() * f64::from(i) / 60.0).exp();
            assert!(best >= score(&shares, &shops, weight), "{weight} is better");
        }
    }
    #[test]
    fn k_is_the_higher_of_two_peaks() {
        // (merchants, Repairs at each, Supplies at each). The sum over the merchants has one peak between 1 and 2 and
        // one at 50; climbing from a poor start ends on the lower. The peaks were worked out with SciPy.
        for (kinds, want) in [
            (vec![(35, 5, 0), (5, 85, 15), (3, 0, 1)], 1.8455764),
            (vec![(5, 0, 3), (2, 20, 80), (30, 0, 2), (5, 1, 0)], 50.0),
        ] {
            let shops: Vec<_> = kinds.iter()
                .flat_map(|&(shops, repairs, supplies)| (0..shops).map(move |_| shop(&[(REPAIRS, repairs), (SUPPLIES, supplies)])))
                .collect();
            let (_, weight) = learned(&shops);
            assert!((weight / want - 1.0).abs() <= 1e-5, "{weight} is not {want}");
        }
    }
    #[test]
    fn k_by_hand() {
        // Merchants with two answers each: the sum is largest at K = 2 p / (q - p) for p with one of each
        // category and q with two alike, half of them in each category. Outside the limits, the limit.
        let shops = |split: usize, alike: usize| {
            let mut shops: Vec<_> = (0..split).map(|_| shop(&[(REPAIRS, 1), (SUPPLIES, 1)])).collect();
            shops.extend((0..alike).map(|i| shop(&[(if i % 2 == 0 { REPAIRS } else { SUPPLIES }, 2)])));
            shops
        };
        for (split, alike, want) in [(2, 6, 1.0), (2, 4, 2.0), (8, 10, 8.0), (5, 0, 50.0), (0, 10, 0.02)] {
            let (_, weight) = learned(&shops(split, alike));
            assert!((weight / want - 1.0).abs() <= 1e-5, "{split}, {alike}: {weight} is not {want}");
        }
    }
    #[test]
    fn k_is_the_least_when_no_merchant_has_a_second_answer() {
        // Every weight explains single answers equally well. Rounding must not choose one of them.
        for (repairs, supplies) in [(20, 0), (13, 7), (3, 38)] {
            let shops: Vec<_> = (0..repairs).map(|_| shop(&[(REPAIRS, 1)])).chain((0..supplies).map(|_| shop(&[(SUPPLIES, 1)]))).collect();
            close(learned(&shops).1, 0.02, 1e-12);
        }
    }
    #[test]
    fn label_rounds_and_never_says_100() {
        for (chance, label) in [(0.834, "83%"), (0.836, "84%"), (0.5, "50%"), (0.99, "99%"), (0.9949, "99%"), (0.995, "99%"), (1.0, "99%")] {
            assert_eq!(suggestion(chance).label(), label, "{chance}");
        }
    }
    #[test]
    fn enough_from_the_business_cutoff_on() {
        let rule = FilingRule { business: Some(0.75), personal: Some(0.0), ..any() };
        assert!(suggestion(0.75).enough(&rule));
        assert!(!suggestion(0.7499).enough(&rule));
        assert!(suggestion(0.75).enough(&FilingRule { personal: Some(0.99), ..rule.clone() }));
        assert!(!suggestion(1.0).enough(&FilingRule { business: None, ..rule }));
    }
    #[test]
    fn enough_only_with_enough_answers() {
        let enough = |min_answers, min_own| suggestion(1.0).enough(&FilingRule { min_answers, min_own, ..any() });
        assert!(enough(3, 2));
        assert!(!enough(4, 2));
        assert!(!enough(3, 3));
        assert!(!CategorySuggestion { own_answers: 0, ..suggestion(1.0) }.enough(&any()));
    }
    #[test]
    fn enough_only_while_a_low_rate_is_unlikely() {
        // By hand, for a floor of 1/2: I(5, 1) = x^5.
        let enough = |max_below| suggestion(1.0).enough(&FilingRule { floor: 0.5, max_below, ..any() });
        assert!(enough(0.03125 + 1e-9));
        assert!(!enough(0.03125 - 1e-9));
    }
    #[test]
    fn enough_gets_the_numbers_of_the_merchant_from_suggest() {
        // The chance of a rate under 1/2. By hand: 3 + 4 * 0.75 and 4 * 0.25 give I(6, 1) = x^6. With SciPy:
        // I(3.01, 0.01), where little is left for the other category.
        for (repairs, weight, low_rate) in [(0.75, 4.0, 0.015625), (0.5, 0.02, 0.0006815586942600789)] {
            let categories = Categories {
                labels: Labels::new(),
                shops: [("MARLOW HARDWARE".to_owned(), Shop { own: 2, ..shop(&[(REPAIRS, 3)]) })].into(),
                shares: [(REPAIRS, repairs), (SUPPLIES, 1.0 - repairs)].into(),
                weight,
            };
            let suggestion = categories.suggest(Some("MARLOW HARDWARE")).unwrap();
            let enough = |max_below| suggestion.enough(&FilingRule { floor: 0.5, max_below, ..any() });
            assert!(enough(low_rate + 1e-9), "{suggestion:?}");
            assert!(!enough(low_rate - 1e-9), "{suggestion:?}");
        }
    }
    #[test]
    fn enough_never_with_two_categories() {
        for answers in [0, 1, 29] {
            assert!(!CategorySuggestion { answers, total: 30, ..suggestion(1.0) }.enough(&any()), "{answers}");
        }
    }
    #[test]
    fn enough_with_a_single_category_to_choose_from() {
        for total in [3, 30] {
            let only = CategorySuggestion { answers: total, total, added: 0.02, weight: 0.02, ..suggestion(1.0) };
            assert!(only.enough(&FilingRule::proposed()), "{total}");
            assert!(!only.enough(&FilingRule { floor: f64::NAN, ..any() }), "{total}");
        }
    }
}
