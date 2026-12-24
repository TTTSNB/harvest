//! The chance that a merchant's true rate is under a limit.

/// The chance that a rate with the distribution Beta(`alpha`, `beta`) is under `x`: the regularized
/// incomplete beta function I_x(alpha, beta). `x` is from 0 to 1; `alpha` and `beta` are above 0.
pub(super) fn below(x: f64, alpha: f64, beta: f64) -> f64 {
    // The fraction converges fast only up to here; past it, count from the other side.
    if x > (alpha + 1.0) / (alpha + beta + 2.0) { 1.0 - lower(1.0 - x, beta, alpha) } else { lower(x, alpha, beta) }
}

fn lower(x: f64, alpha: f64, beta: f64) -> f64 {
    let ln_beta = ln_gamma(alpha) + ln_gamma(beta) - ln_gamma(alpha + beta);
    (alpha * x.ln() + beta * (1.0 - x).ln() - ln_beta).exp() * fraction(x, alpha, beta) / alpha
}

/// The continued fraction of the incomplete beta function, by Lentz's method.
fn fraction(x: f64, alpha: f64, beta: f64) -> f64 {
    // Keeps a division by zero out of the method.
    let nonzero = |v: f64| if v.abs() < 1e-300 { 1e-300 } else { v };
    let mut c = 1.0;
    let mut d = 1.0 / nonzero(1.0 - (alpha + beta) * x / (alpha + 1.0));
    let mut value = d;
    for m in (1..=500).map(f64::from) {
        let even = m * (beta - m) * x / ((alpha + 2.0 * m - 1.0) * (alpha + 2.0 * m));
        let odd = -(alpha + m) * (alpha + beta + m) * x / ((alpha + 2.0 * m) * (alpha + 2.0 * m + 1.0));
        let mut change = 1.0;
        for term in [even, odd] {
            d = 1.0 / nonzero(1.0 + term * d);
            c = nonzero(1.0 + term / c);
            change = c * d;
            value *= change;
        }
        if (change - 1.0).abs() < 1e-14 { break; }
    }
    value
}

/// The logarithm of the gamma function, for `z` above 0: Stirling's series, which needs a `z` of 10 or more.
fn ln_gamma(mut z: f64) -> f64 {
    let mut raised = 0.0;
    while z < 10.0 {
        raised += z.ln();
        z += 1.0;
    }
    let series = 1.0 / (12.0 * z) - 1.0 / (360.0 * z.powi(3)) + 1.0 / (1260.0 * z.powi(5)) - 1.0 / (1680.0 * z.powi(7));
    (z - 0.5) * z.ln() - z + 0.5 * std::f64::consts::TAU.ln() + series - raised
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_by_hand() {
        for (alpha, beta, want) in [(1.0, 1.0, 0.9), (3.0, 1.0, 0.729), (1.0, 2.0, 0.99), (2.0, 2.0, 0.972)] {
            let got = below(0.9, alpha, beta);
            assert!((got - want).abs() <= 1e-9, "{alpha}, {beta}: {got} is not {want}");
        }
    }
    #[test]
    fn below_where_filing_uses_it() {
        // By hand: x^25, x^25 (1 + 25 (1 - x)), and 1 - (1 - x)^q (1 + q x + q (q + 1) x^2 / 2) for p = 3 and q = 0.14.
        // The others, with the small numbers a prior has, were worked out with mpmath and SciPy.
        for (p, q, want) in [
            (25.0, 1.0, 0.0717897987691853), (25.0, 2.0, 0.251264295692148), (3.0, 0.14, 0.137459017368234),
            (3.002, 0.001, 0.000996929783087883), (3.15, 0.05, 0.0476115000629017), (3.4, 0.6, 0.482956671189407),
            (12.05, 0.3, 0.0605130047987306), (25.1, 0.14, 0.0038667243216006), (60.3, 0.02, 5.36118588899032e-6),
        ] {
            let got = below(0.9, p, q);
            // Exact to a share of the side that is worked out, which here can be the other one.
            let side = if 0.9 > (p + 1.0) / (p + q + 2.0) { 1.0 - want } else { want };
            assert!((got - want).abs() <= 1e-11 * side, "{p}, {q}: {got} is not {want}");
        }
    }
    #[test]
    fn below_is_symmetric() {
        const NUMBERS: [f64; 5] = [0.001, 0.5, 2.0, 30.0, 500.0];
        for x in [0.1, 0.5, 0.9] {
            for p in NUMBERS {
                for q in NUMBERS {
                    let sum = below(x, p, q) + below(1.0 - x, q, p);
                    assert!((sum - 1.0).abs() <= 1e-9, "{x}, {p}, {q}: {sum}");
                }
            }
        }
    }
    #[test]
    fn below_goes_down() {
        let chances: Vec<f64> = (0..=50).map(|n| below(0.9, f64::from(n) + 0.5, 0.5)).collect();
        assert!(chances.windows(2).all(|pair| pair[1] < pair[0]), "{chances:?}");
    }
}
