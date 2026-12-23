//! Exact money. Whole cents only; floating point never touches an amount.
use std::{fmt, iter::Sum, ops::{Add, Neg, Sub}, str::FromStr};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Money(i64);

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("not an amount of money")]
pub struct NotMoney;

impl Money {
    pub const ZERO: Money = Money(0);
    pub const fn from_cents(cents: i64) -> Self { Money(cents) }
    pub const fn cents(self) -> i64 { self.0 }
    pub fn checked_add(self, other: Money) -> Option<Money> { self.0.checked_add(other.0).map(Money) }
}

impl FromStr for Money {
    type Err = NotMoney;
    /// Reads the forms statements print: `1,234.56`, `$12.00`, `-3.10`, `3.10-`, `(3.10)`, `.99`.
    /// Two decimals are required, and commas must group by three, so a misread is refused, not rounded.
    fn from_str(text: &str) -> Result<Self, NotMoney> {
        let mut s = text.trim();
        let mut minus = 0;
        if let Some(inner) = s.strip_prefix('(').and_then(|x| x.strip_suffix(')')) { s = inner; minus += 1; }
        if let Some(x) = s.strip_suffix('-') { s = x; minus += 1; }
        if let Some(x) = s.strip_prefix('-') { s = x; minus += 1; } else if let Some(x) = s.strip_prefix('+') { s = x; }
        if let Some(x) = s.strip_prefix('$') { s = x; }
        if let Some(x) = s.strip_prefix('-') { s = x; minus += 1; }
        if minus > 1 { return Err(NotMoney); }
        let (whole, part) = s.split_once('.').ok_or(NotMoney)?;
        let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
        if part.len() != 2 || !digits(part) { return Err(NotMoney); }
        let mut groups = whole.split(',');
        let first = groups.next().unwrap_or("");
        let grouped = whole.contains(',');
        if (grouped && (first.is_empty() || first.len() > 3)) || !(first.is_empty() || digits(first)) { return Err(NotMoney); }
        let mut all = first.to_owned();
        for g in groups { if g.len() != 3 || !digits(g) { return Err(NotMoney); } all.push_str(g); }
        all.push_str(part);
        let cents: i64 = all.parse().map_err(|_| NotMoney)?;
        Ok(Money(if minus == 1 { -cents } else { cents }))
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let c = self.0.unsigned_abs();
        write!(f, "{}{}.{:02}", if self.0 < 0 { "-" } else { "" }, c / 100, c % 100)
    }
}

// Overflow stops the program rather than wrapping: a wrong total must never be shown.
impl Add for Money { type Output = Money; fn add(self, o: Money) -> Money { self.checked_add(o).expect("money overflow") } }
impl Neg for Money { type Output = Money; fn neg(self) -> Money { Money(self.0.checked_neg().expect("money overflow")) } }
impl Sub for Money { type Output = Money; fn sub(self, o: Money) -> Money { Money(self.0.checked_sub(o.0).expect("money overflow")) } }
impl Sum for Money { fn sum<I: Iterator<Item = Money>>(i: I) -> Money { i.fold(Money::ZERO, Add::add) } }

#[cfg(test)]
mod tests {
    use super::*;
    fn m(s: &str) -> Result<i64, NotMoney> { s.parse::<Money>().map(Money::cents) }

    #[test]
    fn reads_every_form_a_statement_prints() {
        for (s, c) in [("1,234.56", 123456), ("$12.00", 1200), ("-3.10", -310), ("3.10-", -310), ("(3.10)", -310), (".99", 99), ("-$5.00", -500), ("$-5.00", -500), ("+7.25", 725), (" 1234.56 ", 123456), ("1,234,567.89", 123456789)] {
            assert_eq!(m(s), Ok(c), "{s}");
        }
    }
    #[test]
    fn refuses_anything_it_would_have_to_guess() {
        for s in ["", "12", "12.3", "12.345", "1,23.45", "1234,567.00", ",123.00", "12.O0", "--1.00", "(1.00-", "(-1.00)", "1.00.00", "$", "NaN", "99999999999999999999.00"] {
            assert_eq!(m(s), Err(NotMoney), "{s}");
        }
    }
    #[test]
    fn adds_exactly_where_floating_point_would_drift() {
        let total: Money = std::iter::repeat_n(Money::from_cents(10), 1_000_001).sum();
        assert_eq!(total.to_string(), "100000.10");
        assert_eq!((Money::from_cents(5) - Money::from_cents(12)).to_string(), "-0.07");
        assert_eq!((-Money::from_cents(-250)).to_string(), "2.50");
    }
    #[test]
    #[should_panic(expected = "money overflow")]
    fn stops_instead_of_wrapping() { let _ = Money::from_cents(i64::MAX) + Money::from_cents(1); }
}
