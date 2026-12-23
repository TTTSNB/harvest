//! Every literal is made here, in the form the store gives back, because removals are matched by line.
//! Money never goes through a float, and reading back accepts no more than it can hold exactly.
use crate::{money::Money, read::Date, rows::Region};
use oxigraph::model::{vocab::xsd, Literal, NamedNodeRef, Term};

/// The largest amount the records hold: 9,999,999,999.99.
pub const MAX_CENTS: i64 = 999_999_999_999;
/// The last second of the year 2999, the last a date can name.
const MAX_SECONDS: i64 = 32_503_679_999;
const DAY: i64 = 86_400;

/// Whole seconds since 1970, UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Time(pub i64);

/// `None` outside the range. The form is not `Money`'s `Display`, which prints `12.50`.
pub fn money(amount: Money) -> Option<Literal> {
    let cents = amount.cents();
    if !(-MAX_CENTS..=MAX_CENTS).contains(&cents) {
        return None;
    }
    let (sign, size) = (if cents < 0 { "-" } else { "" }, cents.unsigned_abs());
    let (whole, part) = (size / 100, size % 100);
    let text = match part {
        0 => format!("{sign}{whole}"),
        p if p % 10 == 0 => format!("{sign}{whole}.{}", p / 10),
        p => format!("{sign}{whole}.{p:02}"),
    };
    Some(Literal::new_typed_literal(text, xsd::DECIMAL))
}

pub fn date(d: Date) -> Literal {
    Literal::new_typed_literal(format!("{:04}-{:02}-{:02}", d.year, d.month, d.day), xsd::DATE)
}

/// A clock set outside 1970 to 2999 is clamped: the time of an answer is shown, never counted.
pub fn time(t: Time) -> Literal {
    let t = t.0.clamp(0, MAX_SECONDS);
    let (d, s) = (Date::from_number(t / DAY), t % DAY);
    let text = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", d.year, d.month, d.day, s / 3600, s / 60 % 60, s % 60);
    Literal::new_typed_literal(text, xsd::DATE_TIME)
}

pub fn int(n: i64) -> Literal {
    Literal::new_typed_literal(n.to_string(), xsd::INTEGER)
}

pub fn region(r: &Region) -> Literal {
    Literal::new_simple_literal(format!("{} {} {} {} {}", r.page, r.left, r.top, r.right, r.bottom))
}

/// Unchanged: not trimmed and not normalized.
pub fn text(s: &str) -> Literal {
    Literal::new_simple_literal(s)
}

fn typed<'a>(term: &'a Term, datatype: NamedNodeRef<'_>) -> Option<&'a str> {
    match term {
        Term::Literal(l) if l.datatype() == datatype => Some(l.value()),
        _ => None,
    }
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

pub fn read_money(term: &Term) -> Option<Money> {
    let value = typed(term, xsd::DECIMAL)?;
    let (negative, value) = value.strip_prefix('-').map_or((false, value), |v| (true, v));
    let (whole, part) = value.split_once('.').unwrap_or((value, "0"));
    if !digits(whole) || whole.len() > 10 || !digits(part) || part.len() > 2 {
        return None;
    }
    let part = part.parse::<i64>().ok()? * if part.len() == 1 { 10 } else { 1 };
    let cents = whole.parse::<i64>().ok()?.checked_mul(100)?.checked_add(part)?;
    (cents <= MAX_CENTS).then(|| Money::from_cents(if negative { -cents } else { cents }))
}

fn day(value: &str) -> Option<Date> {
    let mut parts = value.split('-');
    let mut next = |length| parts.next().filter(|p: &&str| p.len() == length && digits(p));
    let (year, month, day) = (next(4)?, next(2)?, next(2)?);
    let date = Date::new(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?)?;
    parts.next().is_none().then_some(date)
}

pub fn read_date(term: &Term) -> Option<Date> {
    day(typed(term, xsd::DATE)?)
}

pub fn read_time(term: &Term) -> Option<Time> {
    let (date, clock) = typed(term, xsd::DATE_TIME)?.strip_suffix('Z')?.split_once('T')?;
    let mut parts = clock.split(':').map(|p| (p.len() == 2 && digits(p)).then(|| p.parse::<i64>().ok())?);
    let (h, m, s) = (parts.next()??, parts.next()??, parts.next()??);
    (parts.next().is_none() && h < 24 && m < 60 && s < 60).then_some(())?;
    Some(Time(day(date)?.number() * DAY + h * 3600 + m * 60 + s))
}

pub fn read_int(term: &Term) -> Option<i64> {
    typed(term, xsd::INTEGER)?.parse().ok()
}

pub fn read_text(term: &Term) -> Option<&str> {
    typed(term, xsd::STRING)
}

pub fn read_region(term: &Term) -> Option<Region> {
    let mut parts = read_text(term)?.split(' ');
    let page = parts.next()?.parse().ok()?;
    let mut next = || parts.next()?.parse::<i32>().ok();
    let region = Region { page, left: next()?, top: next()?, right: next()?, bottom: next()? };
    parts.next().is_none().then_some(region)
}
