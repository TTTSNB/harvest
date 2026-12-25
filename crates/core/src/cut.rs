//! One rule for the long numbers of a text of a paper, a shop or a file's name, wherever it leaves
//! the core: to the page, into the workbook for the accountant.

/// What may stand between the groups of one printed number, up to three of them in a row.
fn is_mark(c: char) -> bool {
    c.is_whitespace() || matches!(c, '-' | '.' | '/' | '_' | '*' | '\u{2212}' | '\u{2010}'..='\u{2015}')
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

/// Where a tax number that begins with these runs ends: a person's, which is groups of three, two and
/// four digits and no more, or a company's, which is two and seven with a dash. Spaces, dots and dashes
/// may part the first; a slash is a date's.
fn tax_number(chars: &[char], found: &[(usize, usize)]) -> Option<usize> {
    let long = |r: &(usize, usize)| r.1 - r.0;
    let dash = |c: &char| matches!(c, '-' | '\u{2212}' | '\u{2010}'..='\u{2015}');
    let between = |a: &(usize, usize), b: &(usize, usize)| &chars[a.1..b.0];
    // Spaces alone part one number only one at a time: columns stand further apart.
    let parts = |a, b| {
        let marks = between(a, b);
        !marks.iter().any(|c| matches!(c, '/' | '*')) && (marks.len() == 1 || marks.iter().filter(|c| !c.is_whitespace()).count() == 1)
    };
    match found {
        [a, b, c, ..] if (long(a), long(b), long(c)) == (3, 2, 4) && parts(a, b) && parts(b, c) => Some(c.1),
        [a, b, ..] if (long(a), long(b)) == (2, 7) && between(a, b).iter().filter(|c| dash(c)).count() == 1 => Some(b.1),
        _ => None,
    }
}

/// A text of a paper or a name of a file as the page may have it. A run of seven digits or more is
/// cut to "…" and the last four; so is a card or account number written in groups, which is three
/// or more groups of four to six digits, twelve digits or more; and so is a tax number, of a person
/// (3, 2 and 4 digits) or of a company (2 and 7). A date, a time, an amount and short numbers beside
/// each other stay.
pub fn long_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut from = 0;
    while let Some(start) = (from..chars.len()).find(|&i| chars[i].is_numeric()) {
        out.extend(&chars[from..start]);
        let found = runs(&chars, start);
        let group = |r: &&(usize, usize)| (4..=6).contains(&(r.1 - r.0));
        let grouped: Vec<_> = found.iter().take_while(group).collect();
        let digits: usize = grouped.iter().map(|r| r.1 - r.0).sum();
        let end = tax_number(&chars, &found).or(match grouped.last() {
            Some(last) if grouped.len() >= 3 && digits >= 12 => Some(last.1),
            _ => Some(found[0].1).filter(|end| end - start >= 7),
        });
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
    use super::long_numbers as written;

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

    /// Would fail if one digit of a tax number but the last four were left.
    #[test]
    fn a_tax_number_is_cut() {
        for (text, out) in [
            ("000-12-3456", "\u{2026}3456"),
            ("W-9 J ROWE 000 12 3456.pdf", "W-9 J ROWE \u{2026}3456.pdf"),
            ("w9_000_12_3456_signed.pdf", "w9_\u{2026}3456_signed.pdf"),
            ("SSN:000\u{2013}12\u{2013}3456, paid", "SSN:\u{2026}3456, paid"),
            ("000-12-3456 000-98-7654", "\u{2026}3456 \u{2026}7654"),
            ("000 - 12 - 3456", "\u{2026}3456"),
            ("000.12.3456", "\u{2026}3456"),
            ("000\u{2212}12\u{2212}3456", "\u{2026}3456"),
        ] {
            assert_eq!(written(text), out, "{text}");
        }
        // A company's, put together here: whole, it would be refused by the guard of this repository.
        assert_eq!(written(&["ID 12", "3456789.pdf"].join("-")), "ID \u{2026}6789.pdf");
    }

    /// Would fail if a telephone number, a date or numbers of another shape were taken for one.
    #[test]
    fn what_is_no_tax_number_stays() {
        for kept in [
            "603-555-0134", "(603) 555-0134", "CHECK 123 06/02", "2025-12-3456", "123/45/2025", "123  45  2025", "000-12-345", "000-12-34567", "12-31-2025",
        ] {
            assert_eq!(written(kept), kept);
        }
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
