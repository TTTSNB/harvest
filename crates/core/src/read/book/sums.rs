//! The sums and products of a sheet (`docs/specs/W2-workbooks.md` section 4). Nothing is evaluated:
//! a formula is only read for the cells it names. No step recurses, whatever the formula holds.
use super::BookError;
use std::collections::BTreeMap;

const MAX_COLUMNS: u32 = 16_384;
const MAX_ROWS: u32 = 1_048_576;
/// Cells added for all the sum checks of one workbook together.
const MAX_ADDED: usize = 5_000_000;
/// Cells or ranges one sum may name: what a spreadsheet program takes.
const MOST_AREAS: usize = 255;

/// The cells from `left`, `top` to `right`, `bottom`, both included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Area {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Factor {
    Cell(u32, u32),
    Number(f64),
}

#[derive(Debug, PartialEq)]
pub(super) enum Formula {
    Sum(Vec<Area>),
    Product([Factor; 2]),
    /// Another function of two cells: a product only if its stored result is theirs.
    OfTwo([Factor; 2]),
    Other { elsewhere: bool },
}

/// A formula with `!` is read for nothing else: written out for a cell that shares it, a sheet's
/// name that looks like a cell has been shifted.
pub(super) fn parse(text: &str) -> Formula {
    if text.contains('!') {
        return Formula::Other { elsewhere: points_elsewhere(text) };
    }
    let text = text.trim();
    let text = text.strip_prefix('=').unwrap_or(text).trim_start();
    let text = text.strip_prefix('+').unwrap_or(text);
    let read = match text.strip_suffix(')').and_then(|t| t.split_once('(')) {
        Some((name, inside)) => function(name.trim(), inside),
        None => joined(text),
    };
    read.unwrap_or(Formula::Other { elsewhere: false })
}

/// An exclamation outside a text in double quotes. A sheet's name in single quotes may hold one.
fn points_elsewhere(text: &str) -> bool {
    let mut quote = None;
    text.chars().any(|c| {
        match quote {
            None if c == '"' || c == '\'' => quote = Some(c),
            Some(open) if c == open => quote = None,
            None => return c == '!',
            _ => {}
        }
        false
    })
}

/// `name(..)`. What is inside is split at its commas once: anything nested is no cell.
fn function(name: &str, inside: &str) -> Option<Formula> {
    let letters = name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.');
    if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') || !letters {
        return None;
    }
    if name.eq_ignore_ascii_case("SUM") {
        // A spreadsheet program takes no more arguments: a longer list is a file made to be heavy.
        return inside.split(',').take(MOST_AREAS + 1).map(area).collect::<Option<Vec<_>>>().filter(|a| a.len() <= MOST_AREAS).map(Formula::Sum);
    }
    let (first, second) = inside.split_once(',')?;
    let two = [cell(first)?, cell(second)?].map(|(column, row)| Factor::Cell(column, row));
    Some(if name.eq_ignore_ascii_case("PRODUCT") { Formula::Product(two) } else { Formula::OfTwo(two) })
}

/// `a+b+..` or `a*b`.
fn joined(text: &str) -> Option<Formula> {
    if text.contains('+') {
        let each = text.split('+').take(MOST_AREAS + 1).map(|t| cell(t).map(|(c, r)| Area { left: c, top: r, right: c, bottom: r }));
        return each.collect::<Option<Vec<_>>>().filter(|a| a.len() <= MOST_AREAS).map(Formula::Sum);
    }
    let (first, second) = text.split_once('*')?;
    Some(Formula::Product([factor(first)?, factor(second)?]))
}

fn factor(text: &str) -> Option<Factor> {
    if let Some((column, row)) = cell(text) {
        return Some(Factor::Cell(column, row));
    }
    let text = text.trim();
    let plain = text.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    plain.then(|| text.parse().ok())?.map(Factor::Number)
}

/// `C3` or `C3:D9`, in any order of its corners.
fn area(text: &str) -> Option<Area> {
    let (first, second) = text.split_once(':').unwrap_or((text, text));
    let ((a, b), (c, d)) = (cell(first)?, cell(second)?);
    Some(Area { left: a.min(c), top: b.min(d), right: a.max(c), bottom: b.max(d) })
}

/// `C3`, with or without `$`, on the sheet: its column and row.
fn cell(text: &str) -> Option<(u32, u32)> {
    let text = text.trim();
    let text = text.strip_prefix('$').unwrap_or(text);
    let letters = text.bytes().take_while(u8::is_ascii_alphabetic).count();
    let (column, row) = text.split_at(letters);
    let row = row.strip_prefix('$').unwrap_or(row);
    let digits = !row.is_empty() && row.len() <= 7 && row.bytes().all(|b| b.is_ascii_digit());
    if !(1..=3).contains(&letters) || !digits {
        return None;
    }
    let column = column.bytes().fold(0, |all, b| all * 26 + u32::from(b.to_ascii_uppercase() - b'A') + 1);
    let row = row.parse().ok()?;
    ((1..=MAX_COLUMNS).contains(&column) && (1..=MAX_ROWS).contains(&row)).then_some((column, row))
}

/// A cell that a sum can count: an amount, or a formula.
#[derive(Clone, Copy)]
pub(super) struct Number {
    pub row: u32,
    pub cents: Option<i64>,
    pub rough: bool,
}

/// The numbers of one sheet, by column and then by row.
#[derive(Default)]
pub(super) struct Numbers(pub BTreeMap<u32, Vec<Number>>);

/// The total of the cells a sum names, and how many of them are rough.
#[derive(Clone, Copy, Default)]
pub(super) struct Added {
    pub cents: i128,
    pub rough: u64,
}

impl Numbers {
    /// Adds up the cells of `areas`, giving each to `each` with its column and its place there.
    /// The cells are counted in `added` before they are added, over the whole workbook.
    pub fn add(
        &self,
        areas: &[Area],
        added: &mut usize,
        mut each: impl FnMut(u32, usize, &Number),
    ) -> Result<Added, BookError> {
        let mut all = Added::default();
        for area in areas {
            for (&column, numbers) in self.0.range(area.left..=area.right) {
                let from = numbers.partition_point(|n| n.row < area.top);
                let to = numbers.partition_point(|n| n.row <= area.bottom);
                // A column with nothing in these rows was looked at all the same.
                let count = (to - from).max(1);
                if count > MAX_ADDED - *added {
                    return Err(BookError::TooLarge);
                }
                *added += count;
                for (at, number) in (from..).zip(&numbers[from..to]) {
                    all.cents += i128::from(number.cents.unwrap_or(0));
                    all.rough += u64::from(number.rough);
                    each(column, at, number);
                }
            }
        }
        Ok(all)
    }
}

/// Whether a stored total is that of its cells, to the cent, plus half a cent for each rough one.
pub(super) fn fits(says: i64, adds: Added) -> bool {
    (i128::from(says) - adds.cents).unsigned_abs() * 2 <= u128::from(adds.rough)
}

#[cfg(test)]
mod tests {
    use super::{Factor::*, Formula::*, *};

    fn area(left: u32, top: u32, right: u32, bottom: u32) -> Area {
        Area { left, top, right, bottom }
    }

    fn one(column: u32, row: u32) -> Area {
        area(column, row, column, row)
    }

    #[test]
    fn formulas_by_hand() {
        let sum = |areas: &[Area]| Sum(areas.to_vec());
        let other = || Other { elsewhere: false };
        let b3c3 = [Cell(2, 3), Cell(3, 3)];
        for (text, is) in [
            ("SUM(C3:C9)", sum(&[area(3, 3, 3, 9)])),
            ("sum(C1,C4)", sum(&[one(3, 1), one(3, 4)])),
            ("=SUM( C9 : C3 , $D$2 )", sum(&[area(3, 3, 3, 9), one(4, 2)])),
            ("C1+C4", sum(&[one(3, 1), one(3, 4)])),
            ("+C1+C4+AA10", sum(&[one(3, 1), one(3, 4), one(27, 10)])),
            ("SUM($C$1)", sum(&[one(3, 1)])),
            ("SUM(XFD1048576)", sum(&[one(16_384, 1_048_576)])),
            ("=B3*C3", Product(b3c3)),
            ("PRODUCT(B3,C3)", Product(b3c3)),
            ("B3*0.5", Product([Cell(2, 3), Number(0.5)])),
            ("86.4*0.25", Product([Number(86.4), Number(0.25)])),
            ("_xlfn.TIMES(B3,C3)", OfTwo(b3c3)),
        ] {
            assert_eq!(parse(text), is, "{text}");
        }
        for text in [
            "", "C1", "SUM()", "SUM(C1*2)", "SUM(C1,2)", "SUM(SUM(C1:C2))", "IF(A1>0,B1,C1)", "B3*C3*D3", "B3-C3",
            "B3*C3+D3", "C1+2", "SUM(C1:C2:C3)", "SUM(C:C)", "SUM(XFE1)", "SUM(A1048577)", "SUM(A0)", "PRODUCT(B3)",
            "ROUND(B3*C3,2)", "SUM(C1:C2)+D1", "nan*B1", "1e3*B1", "SUM(Ä1)",
        ] {
            assert_eq!(parse(text), other(), "{text}");
        }
        // Another sheet, whatever it reads; an exclamation in a text points nowhere.
        for text in ["SUM(X!A1)", "'Q 1'!B2", "Q1!B2*C2", "'a\"b'!A1+A2"] {
            assert_eq!(parse(text), Other { elsewhere: true }, "{text}");
        }
        assert_eq!(parse("IF(A1,\"Paid!\",B1)"), other());
        let deep = format!("{}A1{}", "SUM(".repeat(5_000), ")".repeat(5_000));
        assert_eq!(parse(&deep), other());
        assert_eq!(parse(&"(".repeat(5_000)), other());
    }
}
