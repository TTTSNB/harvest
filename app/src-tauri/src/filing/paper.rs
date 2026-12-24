//! Text of a paper or a file's name as it leaves the core.
use serde::{Serialize, Serializer};

/// A text of a paper, one or several or none.
pub trait Paper {
    type Cut: Serialize;
    fn cut(&self) -> Self::Cut;
}

impl Paper for String {
    type Cut = String;
    fn cut(&self) -> String {
        hidden(self)
    }
}

impl<T: Paper> Paper for Option<T> {
    type Cut = Option<T::Cut>;
    fn cut(&self) -> Self::Cut {
        self.as_ref().map(Paper::cut)
    }
}

impl<T: Paper> Paper for Vec<T> {
    type Cut = Vec<T::Cut>;
    fn cut(&self) -> Self::Cut {
        self.iter().map(Paper::cut).collect()
    }
}

/// For `serialize_with` on every field the page is sent that holds text of a paper or a file's
/// name: whole inside the core, which compares it, and cut as it is written out. So two answers
/// that show one payment read alike.
pub fn cut_paper<T: Paper, S: Serializer>(value: &T, out: S) -> Result<S::Ok, S::Error> {
    value.cut().serialize(out)
}

/// What may stand between the groups of one printed number, up to three of them in a row.
fn is_mark(c: char) -> bool {
    c.is_whitespace() || matches!(c, '-' | '.' | '/' | '_' | '*' | '\u{2010}'..='\u{2015}')
}

/// The runs of digits that only marks keep apart, the first beginning at `at`: where each begins
/// and ends.
fn runs(chars: &[char], mut at: usize) -> Vec<(usize, usize)> {
    let digit = |i: usize| chars.get(i).is_some_and(|c| c.is_numeric());
    let mut out = Vec::new();
    while digit(at) {
        let start = at;
        while digit(at) {
            at += 1;
        }
        out.push((start, at));
        at += (0..3).take_while(|n| chars.get(at + n).is_some_and(|&c| is_mark(c))).count();
    }
    out
}

/// A text of a paper or a name of a file as the page may have it. A run of seven digits or more is
/// cut to "…" and the last four; so is a card or account number written in groups, which is three
/// or more groups of four to six digits, twelve digits or more. A date, a time, an amount and
/// short numbers beside each other stay.
fn hidden(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut from = 0;
    while let Some(start) = (from..chars.len()).find(|&i| chars[i].is_numeric()) {
        out.extend(&chars[from..start]);
        let found = runs(&chars, start);
        let group = |r: &&(usize, usize)| (4..=6).contains(&(r.1 - r.0));
        let grouped: Vec<_> = found.iter().take_while(group).collect();
        let digits: usize = grouped.iter().map(|r| r.1 - r.0).sum();
        let end = match grouped.last() {
            Some(last) if grouped.len() >= 3 && digits >= 12 => Some(last.1),
            _ => Some(found[0].1).filter(|end| end - start >= 7),
        };
        from = match end {
            Some(end) => {
                out.push('\u{2026}');
                let last: Vec<char> = chars[start..end].iter().rev().filter(|c| c.is_numeric()).take(4).copied().collect();
                out.extend(last.iter().rev());
                end
            }
            None => {
                out.extend(&chars[start..found[0].1]);
                found[0].1
            }
        };
    }
    out.extend(&chars[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(text: &str) -> String {
        #[derive(Serialize)]
        struct Sent(#[serde(serialize_with = "cut_paper")] Option<Vec<String>>);
        let out = serde_json::to_value(Sent(Some(vec![text.to_owned()]))).expect("writes");
        out[0].as_str().expect("a string").to_owned()
    }

    /// Would fail if a date, a time, an amount or short numbers apart from each other were cut.
    #[test]
    fn names_and_descriptions_keep_their_dates_and_amounts() {
        for kept in [
            "Statement_2025-06-20_1234.pdf", "2025-01-01_2025-12-31.pdf", "CHECK 1234 06/02 21.37", "1,234,567.89",
            "ref 123456 of 03/20/2025 14:05:59", "XXXX-XXXX-XXXX-1234", "1234 5678",
        ] {
            assert_eq!(written(kept), kept);
        }
        let long = "word ".repeat(300);
        assert_eq!(written(&long), long, "nothing is left off");
    }

    /// Would fail if a long run, or a card or account number written in groups, left whole.
    #[test]
    fn long_runs_and_numbers_in_groups_are_cut() {
        for (text, out) in [
            ("statement-1234567.pdf", "statement-\u{2026}4567.pdf"),
            ("ACCT000123456789 X", "ACCT\u{2026}6789 X"),
            ("card 9111 1111 1111 1111 paid", "card \u{2026}1111 paid"),
            ("9111-1111-1111-1111", "\u{2026}1111"),
            ("3782 822463 10005.", "\u{2026}0005."),
            ("0001 2345 6789", "\u{2026}6789"),
            ("06/02 4111 \u{2013} 1111 \u{2013} 1111 \u{2013} 2222 03", "06/02 \u{2026}2222 03"),
            ("two 1234567 and 7654321", "two \u{2026}4567 and \u{2026}4321"),
        ] {
            assert_eq!(written(text), out, "{text}");
        }
    }
}
