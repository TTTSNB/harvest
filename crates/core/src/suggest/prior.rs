//! What to expect at a merchant before he has answered there, learned from all merchants (empirical Bayes).

/// Added to a merchant's business answers (`a`) and personal answers (`b`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Prior { pub a: f64, pub b: f64 }

/// The smallest and the largest value of `a` and of `b`.
const LEAST: f64 = 0.001;
const MOST: f64 = 2.0;
/// Values of each on the first grid, evenly spaced in the logarithm.
const GRID: u32 = 25;

impl Prior {
    /// The prior that explains the answers at these merchants best: (business answers, all answers), one entry
    /// each, so that a merchant he visits daily weighs no more than another. Business answers are at most all
    /// answers; where they are not, the merchant counts as having no personal answer. When no merchant has a
    /// second answer, only the ratio of `a` to `b` is learned, and the smallest numbers with that ratio are taken.
    pub fn fit(shops: &[(u32, u32)]) -> Prior {
        let counts = Counts::of(shops);
        // Single answers on both sides: every `a` and `b` with their ratio explain them equally well, and rounding
        // must not choose. With answers on one side only, the search has one best point, at the limits.
        if let ([business], [personal], [_]) = (&counts.business[..], &counts.personal[..], &counts.all[..]) {
            let (business, personal) = (f64::from(*business), f64::from(*personal));
            let fewer = business.min(personal);
            return Prior { a: (LEAST * (business / fewer)).min(MOST), b: (LEAST * (personal / fewer)).min(MOST) };
        }
        let (low, high) = (LEAST.ln(), MOST.ln());
        let mut step = (high - low) / f64::from(GRID - 1);
        // `at` holds the logarithms of `a` and `b`.
        let prior = |at: (f64, f64)| Prior { a: at.0.exp().clamp(LEAST, MOST), b: at.1.exp().clamp(LEAST, MOST) };
        let score_at = |at| { let Prior { a, b } = prior(at); counts.score(a, b) };

        let mut at = (low, low);
        let mut best = score_at(at);
        for i in 0..GRID {
            for j in 0..GRID {
                let point = (low + step * f64::from(i), low + step * f64::from(j));
                let found = score_at(point);
                if found > best { (at, best) = (point, found); }
            }
        }
        while step >= 1e-6 {
            let from = at;
            for (i, j) in [(-1.0, -1.0), (-1.0, 0.0), (-1.0, 1.0), (0.0, -1.0), (0.0, 1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0)] {
                let point = ((from.0 + step * i).clamp(low, high), (from.1 + step * j).clamp(low, high));
                let found = score_at(point);
                if found > best { (at, best) = (point, found); }
            }
            if at == from { step /= 2.0; }
        }
        prior(at)
    }
    /// The chance that the next charge at a merchant with these answers is business.
    pub fn chance(&self, business: u32, total: u32) -> f64 {
        (f64::from(business) + self.a) / (f64::from(total) + self.a + self.b)
    }
}

/// At place i, how many merchants have more than i answers: business, personal, all. The logarithms of
/// the score are the same for every merchant, so with these each is taken once.
struct Counts { business: Vec<u32>, personal: Vec<u32>, all: Vec<u32> }

impl Counts {
    fn of(shops: &[(u32, u32)]) -> Counts {
        let mut counts = Counts { business: Vec::new(), personal: Vec::new(), all: Vec::new() };
        for &(y, n) in shops {
            for (list, answers) in [(&mut counts.business, y), (&mut counts.personal, n.saturating_sub(y)), (&mut counts.all, n)] {
                let answers = answers as usize;
                if list.len() < answers { list.resize(answers, 0); }
                for count in &mut list[..answers] { *count += 1; }
            }
        }
        counts
    }
    fn score(&self, a: f64, b: f64) -> f64 {
        let rising = |from: f64, list: &[u32]| (0u32..).zip(list).map(|(i, &count)| f64::from(count) * (from + f64::from(i)).ln()).sum::<f64>();
        rising(a, &self.business) + rising(b, &self.personal) - rising(a + b, &self.all)
    }
}

/// How well `a` and `b` explain the answers: the sum of ln B(y + a, n - y + b) - ln B(a, b) over the
/// merchants, y business answers of n each. The counts are whole, so logarithms are enough.
#[cfg(test)]
fn score(shops: &[(u32, u32)], a: f64, b: f64) -> f64 { Counts::of(shops).score(a, b) }

#[cfg(test)]
mod tests {
    use super::*;

    const SHOPS: [(u32, u32); 8] = [(6, 6), (0, 9), (2, 5), (1, 1), (0, 1), (0, 1), (0, 3), (4, 4)];

    fn close(got: f64, want: f64, within: f64) { assert!((got - want).abs() <= within, "{got} is not {want}"); }

    #[test]
    fn chance_by_hand() {
        let prior = Prior { a: 0.5, b: 0.5 };
        for (business, total, want) in [(0, 0, 0.5), (1, 1, 0.75), (4, 7, 0.5625), (0, 9, 0.05)] {
            close(prior.chance(business, total), want, 1e-12);
        }
    }
    #[test]
    fn score_by_hand() {
        close(score(&[(1, 1)], 0.5, 0.5), 0.5f64.ln(), 1e-12);
        close(score(&[(1, 2)], 0.5, 0.5), 0.125f64.ln(), 1e-12);
    }
    #[test]
    fn more_business_than_all_is_finite() { assert!(score(&[(1, 0)], 0.5, 0.5).is_finite()); }
    #[test]
    fn fit_is_the_best_found() {
        let fit = Prior::fit(&SHOPS);
        let best = score(&SHOPS, fit.a, fit.b);
        // Worked out here again, so that a wrong grid in `fit` cannot hide.
        let grid: Vec<f64> = (0..25).map(|i| (0.001f64.ln() + 2000f64.ln() * f64::from(i) / 24.0).exp()).collect();
        for &a in &grid {
            for &b in &grid { assert!(best >= score(&SHOPS, a, b), "{a} and {b} are better than {fit:?}"); }
        }
    }
    #[test]
    fn fit_is_finer_than_the_grid() {
        let fit = Prior::fit(&SHOPS);
        let best = score(&SHOPS, fit.a, fit.b);
        for (a, b) in [(1.001, 1.0), (0.999, 1.0), (1.0, 1.001), (1.0, 0.999)] {
            assert!(best >= score(&SHOPS, fit.a * a, fit.b * b), "{fit:?} times {a} and {b} is better");
        }
    }
    #[test]
    fn fit_treats_sides_alike() {
        let fit = Prior::fit(&SHOPS);
        let swapped = Prior::fit(&SHOPS.map(|(business, total)| (total - business, total)));
        close(swapped.a, fit.b, 1e-4);
        close(swapped.b, fit.a, 1e-4);
    }
    #[test]
    fn one_sided_shops_trust_answers_sooner() {
        let one_sided = Prior::fit(&SHOPS);
        let mixed = Prior::fit(&[(5, 10); 8]);
        assert!(one_sided.a + one_sided.b < mixed.a + mixed.b, "{one_sided:?}, {mixed:?}");
    }
    #[test]
    fn one_kind_only() {
        let shops = [(0, 5), (0, 9)];
        let fit = Prior::fit(&shops);
        assert!((0.001..=2.0).contains(&fit.a) && (0.001..=2.0).contains(&fit.b), "{fit:?}");
        for (business, total) in shops.into_iter().chain([(0, 0), (1, 1)]) {
            assert!(fit.chance(business, total).is_finite());
        }
    }
    /// So many merchants with one business answer, and so many with one personal answer.
    fn single(business: usize, personal: usize) -> Vec<(u32, u32)> { [vec![(1, 1); business], vec![(0, 1); personal]].concat() }

    #[test]
    fn single_answers_give_their_ratio_from_the_least_on() {
        for (business, personal, a, b) in [
            (20, 20, 0.001, 0.001), (40, 20, 0.002, 0.001), (20, 40, 0.001, 0.002), (1, 1, 0.001, 0.001),
            (1500, 1, 1.5, 0.001), (3000, 1, 2.0, 0.001), (1, 3000, 0.001, 2.0),
        ] {
            let fit = Prior::fit(&single(business, personal));
            close(fit.a, a, 1e-15);
            close(fit.b, b, 1e-15);
        }
    }
    #[test]
    fn single_answers_on_one_side_give_the_limits() {
        for (business, personal, a, b) in [(0, 0, 0.001, 0.001), (1, 0, 2.0, 0.001), (40, 0, 2.0, 0.001), (0, 1, 0.001, 2.0), (0, 40, 0.001, 2.0)] {
            let fit = Prior::fit(&single(business, personal));
            close(fit.a, a, 1e-15);
            close(fit.b, b, 1e-15);
        }
    }
    #[test]
    fn one_second_answer_is_enough_to_search() {
        // By hand, with a = b = s / 2: only the merchant with two answers says anything about s. With one of each
        // the sum has s / (s + 1) in it, so s is as large as it can be; with two alike, (s + 2) / (s + 1), so as small.
        let both_ways = Prior::fit(&[single(20, 20), vec![(1, 2)]].concat());
        close(both_ways.a, 2.0, 1e-12);
        close(both_ways.b, 2.0, 1e-12);
        let shops = [single(40, 20), vec![(2, 2)]].concat();
        let alike = Prior::fit(&shops);
        for (a, b) in [(0.002, 0.001), (0.02, 0.01), (0.2, 0.1)] {
            assert!(score(&shops, alike.a, alike.b) > score(&shops, a, b), "{a} and {b} are as good as {alike:?}");
        }
    }
}
