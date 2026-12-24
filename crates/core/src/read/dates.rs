//! Calendar dates as statements print them.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

impl Date {
    /// `None` for a date that does not exist.
    pub(crate) fn new(year: i32, month: u8, day: u8) -> Option<Date> {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let last = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => 28 + u8::from(leap),
            _ => return None,
        };
        ((1900..=2999).contains(&year) && (1..=last).contains(&day)).then_some(Date { year, month, day })
    }

    /// Days since 1970-01-01.
    pub(crate) fn number(self) -> i64 {
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let era = year.div_euclid(400);
        let of_era = year - era * 400;
        let month = (i64::from(self.month) + 9) % 12;
        let of_year = (153 * month + 2) / 5 + i64::from(self.day) - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }

    /// The day, in UTC, of a time in seconds since 1970. A clock outside 1970 to 2999 is clamped.
    pub fn of_unix(seconds: i64) -> Date {
        Date::from_number(seconds.clamp(0, 32_503_679_999) / 86_400)
    }

    /// The day `number` days after 1970-01-01.
    pub(crate) fn from_number(number: i64) -> Date {
        let z = number + 719_468;
        let era = z.div_euclid(146_097);
        let of_era = z - era * 146_097;
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let day = (of_year - (153 * month + 2) / 5 + 1) as u8;
        let month = if month < 10 { month + 3 } else { month - 9 } as u8;
        Date { year: (year + era * 400 + i64::from(month <= 2)) as i32, month, day }
    }
}

fn two(text: &str) -> Option<u8> {
    (text.len() == 2 && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok())?
}

/// `MM/DD`, whether or not that day exists.
pub(crate) fn month_day(text: &str) -> Option<(u8, u8)> {
    let (month, day) = text.split_once('/')?;
    Some((two(month)?, two(day)?))
}

/// `MM/DD/YY` or `MM/DD/YYYY`.
pub(crate) fn slashed(text: &str) -> Option<Date> {
    let mut parts = text.split('/');
    let (month, day, year) = (two(parts.next()?)?, two(parts.next()?)?, parts.next()?);
    let year = match year.len() {
        2 => 2000 + i32::from(two(year)?),
        4 if year.bytes().all(|b| b.is_ascii_digit()) => year.parse().ok()?,
        _ => return None,
    };
    parts.next().is_none().then(|| Date::new(year, month, day))?
}

/// Whether a word is a month as written in a date such as `Jan 05, 2024`.
pub(crate) fn month_name(text: &str) -> Option<u8> {
    MONTHS.iter().position(|m| *m == text).and_then(|i| u8::try_from(i + 1).ok())
}

/// The three words of `Jan 05, 2024`: the parts, whether or not that day exists.
pub(crate) fn written(month: &str, day: &str, year: &str) -> Option<(i32, u8, u8)> {
    let month = month_name(month)?;
    let day = two(day.strip_suffix(',')?)?;
    let digits = year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit());
    Some((digits.then(|| year.parse().ok())??, month, day))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_days_exist() {
        assert!(Date::new(2024, 2, 29).is_some() && Date::new(2000, 2, 29).is_some());
        for (y, m, d) in [(2025, 2, 29), (1900, 2, 29), (2025, 4, 31), (2025, 13, 1), (2025, 1, 0), (99, 1, 1)] {
            assert_eq!(Date::new(y, m, d), None);
        }
        assert_eq!(Date::new(1970, 1, 1).map(Date::number), Some(0));
        let gap = Date::new(2025, 3, 1).unwrap().number() - Date::new(2025, 2, 1).unwrap().number();
        assert_eq!(gap, 28);
        for date in [(2024, 2, 29), (2025, 1, 1), (2025, 12, 31)].map(|(y, m, d)| Date::new(y, m, d).unwrap()) {
            assert_eq!(Date::from_number(date.number()), date);
        }
    }

    #[test]
    fn reads_only_the_printed_forms() {
        assert_eq!(month_day("02/30"), Some((2, 30)));
        for text in ["2/30", "02-30", "02/3O", "02/30/25", "+2/30"] {
            assert_eq!(month_day(text), None, "{text}");
        }
        assert_eq!(slashed("01/20/25"), Date::new(2025, 1, 20));
        assert_eq!(slashed("01/20/2025"), Date::new(2025, 1, 20));
        for text in ["01/20", "01/20/5", "02/30/25", "01/20/25/1", "01/20/20X5"] {
            assert_eq!(slashed(text), None, "{text}");
        }
        assert_eq!(written("Jan", "05,", "2024"), Some((2024, 1, 5)));
        for (m, d, y) in [("January", "05,", "2024"), ("Jan", "05", "2024"), ("Jan", "05,", "24")] {
            assert_eq!(written(m, d, y), None);
        }
    }
}
