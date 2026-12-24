//! Opening a workbook (`docs/specs/W2-workbooks.md` section 3). The only file that names the
//! spreadsheet library.
//!
//! The file may be broken or hostile. The library reads all shared texts, styles and the list of
//! sheets as soon as it opens a file, with no limit of its own, so the container is walked and they
//! are counted before it is given the file. Every later limit is checked before the memory is taken.
use super::{BookError, Cell, Grid, Value, Work};
use crate::{money::Money, read::layout_of, read::Date, rows::Region};
use calamine::{expand_shared_formula, DataRef, ExcelDateTime, Reader, SheetType, Xlsx, XlsxFormulaMetadata};
use std::{
    collections::{HashMap, HashSet},
    io::{Cursor, Read},
};
use zip::ZipArchive;

/// How an old Office file begins, and one with a password.
const COMPOUND: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
/// A file longer than this would unpack to more than the parts may.
const MAX_FILE: usize = 51_000_000;
const MAX_PARTS: usize = 1_000;
const MAX_UNPACKED: u64 = 50_000_000;
const BUFFER: usize = 65_536;
/// What `zip` says of a part that unpacks to more than it claims; it stops there by itself, so the
/// claim is all that is ever unpacked of it. K3 fails if these words change.
const MORE_THAN_SAID: &str = "larger than its declared uncompressed size";
const MAX_VISITED: usize = 2_000_000;
const MAX_CONTENT: usize = 300_000;
const MAX_ROWS: u32 = 1_048_576;
const MAX_COLUMNS: u32 = 16_384;
const MAX_CELL_CHARS: usize = 32_767;
const MAX_FORMULA_CHARS: usize = 8_192;
/// The texts of all cells together: one long shared text may stand on any number of cells.
const MAX_TEXT_CHARS: usize = 50_000_000;
const MAX_SHARED_CHARS: usize = 50_000_000;

/// The tags the library keeps something for: how many one part may hold, and how long one may be
/// where the library copies it again and again (0: any length). A format code and a font's name are
/// copied for every style, a sheet's name and target for every sheet.
const TAGS: [(&[u8], usize, usize); 9] = [
    (b"si", 300_000, 0),
    (b"xf", 65_490, 0),
    (b"font", 65_536, 0),
    (b"fill", 65_536, 0),
    (b"border", 65_536, 0),
    (b"name", 65_536, 1_024),
    (b"numFmt", 4_096, 1_024),
    (b"sheet", 60, 4_096),
    (b"Relationship", 65_536, 8_192),
];

fn damaged<E>(_: E) -> BookError {
    // What the library says of a file may hold its text, so none of it goes on.
    BookError::Damaged
}

fn within(holds: bool) -> Result<(), BookError> {
    holds.then_some(()).ok_or(BookError::TooLarge)
}

/// The worksheets of the file, in its order. `work` says how far it got, also when it is refused.
///
/// # Errors
/// Why there is no book.
pub fn open(bytes: &[u8], work: &mut Work) -> Result<Vec<Grid>, BookError> {
    walk(bytes, work)?;
    work.handed_over = true;
    let mut book = Xlsx::new(Cursor::new(bytes)).map_err(damaged)?;
    let listed = book.sheets_metadata().to_vec();
    let mut names = HashSet::new();
    // The library finds a sheet by its name; a spreadsheet program allows each once.
    if listed.is_empty() || !listed.iter().all(|s| names.insert(s.name.to_lowercase())) {
        return Err(BookError::Damaged);
    }
    let mut grids = Vec::new();
    for (number, sheet) in (1..).zip(listed) {
        if sheet.typ == SheetType::WorkSheet {
            let cells = cells_of(&mut book, &sheet.name, work)?;
            let hidden = sheet.visible != calamine::SheetVisible::Visible;
            grids.push(Grid { number, name: sheet.name, hidden, cells });
        }
    }
    if grids.first().is_some_and(is_export) {
        return Err(BookError::Resaved);
    }
    Ok(grids)
}

/// The text of one cell, for the page view; `at` as [`Cell::region`] gives it.
///
/// # Errors
/// Why there is no book.
pub fn cell(bytes: &[u8], at: &Region) -> Result<Option<String>, BookError> {
    let grids = open(bytes, &mut Work::default())?;
    let found = grids.into_iter().filter(|g| g.number == at.page).flat_map(|g| g.cells);
    let mut found = found.filter(|c| c.region(at.page) == *at);
    Ok(found.next().map(|c| c.text).filter(|t| !t.is_empty()))
}

/// Unpacks every part, one buffer at a time, and counts what really comes out: a size written in the
/// file never lets more through.
fn walk(bytes: &[u8], work: &mut Work) -> Result<(), BookError> {
    if bytes.starts_with(&COMPOUND) {
        return Err(BookError::Old);
    }
    within(bytes.len() <= MAX_FILE)?;
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(damaged)?;
    work.parts = zip.len();
    // The library takes names that differ in case or slashes for one.
    let mut names = HashSet::new();
    let mut twice = zip.has_duplicate_names();
    for name in zip.file_names_raw() {
        let name: Vec<u8> = name.iter().map(|&b| if b == b'\\' { b'/' } else { b.to_ascii_lowercase() }).collect();
        twice |= !names.insert(name);
    }
    if twice {
        return Err(BookError::Damaged);
    }
    within(zip.len() <= MAX_PARTS)?;
    // Parts that share their packed bytes would be unpacked over and over.
    let mut packed = 0u64;
    for i in 0..zip.len() {
        packed = packed.saturating_add(zip.by_index_raw(i).map_err(damaged)?.compressed_size());
    }
    if packed > bytes.len() as u64 {
        return Err(BookError::Damaged);
    }
    let mut chunk = vec![0; BUFFER];
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(damaged)?;
        let mut part = Vec::new();
        loop {
            let read = file.read(&mut chunk).map_err(|why| {
                let more = why.to_string().contains(MORE_THAN_SAID);
                if more { BookError::TooLarge } else { BookError::Damaged }
            })?;
            if read == 0 {
                break;
            }
            work.unpacked += read as u64;
            within(work.unpacked <= MAX_UNPACKED)?;
            part.extend_from_slice(&chunk[..read]);
        }
        count_tags(&part)?;
    }
    Ok(())
}

/// Counts the [`TAGS`] of a part, whatever its name: the parts the library reads are named by other
/// parts. Every `<` is taken for the start of a tag, in comments too, so nothing is counted short.
fn count_tags(part: &[u8]) -> Result<(), BookError> {
    // Another encoding would hide tags from this count, and not from the library.
    if matches!(part, [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..] | [0, b'<', ..] | [b'<', 0, ..]) {
        return Err(BookError::Damaged);
    }
    let mut counts = [0usize; TAGS.len()];
    for (at, _) in part.iter().enumerate().filter(|(_, &b)| b == b'<') {
        let rest = &part[at + 1..];
        let ends = |b: &u8| matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'/' | b'>' | b'<');
        let name = &rest[..rest.iter().position(ends).unwrap_or(rest.len())];
        if name == b"?xml" {
            if !says_utf8(rest) {
                return Err(BookError::Damaged);
            }
            continue;
        }
        // Without its prefix, as the library compares it.
        let local = name.iter().position(|&b| b == b':').map_or(name, |colon| &name[colon + 1..]);
        if let Some(i) = TAGS.iter().position(|t| t.0 == local) {
            let (_, count, length) = TAGS[i];
            counts[i] += 1;
            within(counts[i] <= count && (length == 0 || closes_within(&part[at..], length)))?;
        }
    }
    Ok(())
}

/// Whether the tag at the start of `tag` ends within `limit` bytes. One that the part cuts off is
/// for the library to refuse.
fn closes_within(tag: &[u8], limit: usize) -> bool {
    let mut quote = None;
    for (i, &b) in tag.iter().enumerate() {
        if i >= limit {
            return false;
        }
        match quote {
            None if b == b'>' => return true,
            None if b == b'"' || b == b'\'' => quote = Some(b),
            Some(open) if b == open => quote = None,
            _ => {}
        }
    }
    true
}

/// Whether the declaration at the start of `declaration` names no other encoding than UTF-8.
fn says_utf8(declaration: &[u8]) -> bool {
    let head = &declaration[..declaration.len().min(200)];
    let Some(end) = head.windows(2).position(|w| w == b"?>") else { return false };
    let text = head[..end].to_ascii_lowercase();
    let mut named = text.windows(8).enumerate().filter(|(_, w)| *w == b"encoding");
    named.all(|(at, _)| {
        let value = text[at + 8..].trim_ascii_start().strip_prefix(b"=").map(<[u8]>::trim_ascii_start);
        value.is_some_and(|v| v.starts_with(b"\"utf-8\"") || v.starts_with(b"'utf-8'"))
    })
}

/// The cells with content of one sheet, read as a stream: a range would take memory for all between
/// two cells at opposite corners.
fn cells_of(book: &mut Xlsx<Cursor<&[u8]>>, name: &str, work: &mut Work) -> Result<Vec<Cell>, BookError> {
    let mut reader = book.worksheet_cells_reader(name).map_err(damaged)?;
    let mut cells = Vec::new();
    // The first cell of each shared formula, and its text.
    let mut shared: HashMap<usize, (String, (u32, u32))> = HashMap::new();
    while let Some(record) = reader.next_cell_with_formula_metadata().map_err(damaged)? {
        let (row, column) = record.pos;
        work.cells += 1;
        within(work.cells <= MAX_VISITED && row < MAX_ROWS && column < MAX_COLUMNS)?;
        let formula = match record.formula {
            None => None,
            Some(XlsxFormulaMetadata::Normal { formula }) => Some(formula),
            Some(XlsxFormulaMetadata::Shared { shared_index, formula, .. }) => {
                shared.insert(shared_index, (formula.clone(), record.pos));
                Some(formula)
            }
            // A number without a first cell before it is no formula.
            Some(derived) => match derived.shared_index().and_then(|i| shared.get(&i)) {
                None => None,
                Some((text, first)) => Some(written_out(text, *first, record.pos, work)?),
            },
        };
        let formula = formula.filter(|f| !f.is_empty());
        // A character is at least a byte: only a long text is counted.
        within(formula.as_ref().is_none_or(|f| f.len() <= MAX_FORMULA_CHARS || f.chars().count() <= MAX_FORMULA_CHARS))?;
        let (value, text) = value_of(&record.value, work)?;
        if value != Value::Nothing || formula.is_some() {
            work.content += 1;
            within(work.content <= MAX_CONTENT)?;
            cells.push(Cell { column: column + 1, row: row + 1, value, text, formula });
        }
    }
    Ok(cells)
}

/// The text of a cell that shares the formula of `first`. Counted before it is made, and again for
/// what it grew by.
fn written_out(text: &str, first: (u32, u32), this: (u32, u32), work: &mut Work) -> Result<String, BookError> {
    let before = text.chars().count();
    work.shared_chars += before;
    within(work.shared_chars <= MAX_SHARED_CHARS)?;
    let out = expand_shared_formula(text, first, this).map_err(damaged)?;
    work.shared_chars += out.chars().count().saturating_sub(before);
    within(work.shared_chars <= MAX_SHARED_CHARS)?;
    Ok(out)
}

/// A copy of a cell's text, counted before it is made.
fn kept(text: &str, work: &mut Work) -> Result<String, BookError> {
    within(text.len() <= 4 * MAX_CELL_CHARS)?;
    let chars = text.chars().count();
    work.text_chars += chars;
    within(chars <= MAX_CELL_CHARS && work.text_chars <= MAX_TEXT_CHARS)?;
    Ok(text.to_owned())
}

fn value_of(data: &DataRef<'_>, work: &mut Work) -> Result<(Value, String), BookError> {
    let nothing = (Value::Nothing, String::new());
    Ok(match data {
        DataRef::Float(n) => number(*n),
        DataRef::Bool(b) => (Value::Words, if *b { "TRUE" } else { "FALSE" }.to_owned()),
        DataRef::DateTime(at) => dated(at),
        DataRef::String(s) if s.trim().is_empty() => nothing,
        DataRef::SharedString(s) if s.trim().is_empty() => nothing,
        DataRef::String(s) => in_words(s, work)?,
        DataRef::SharedString(s) => in_words(s, work)?,
        DataRef::DateTimeIso(s) => {
            let text = kept(s, work)?;
            let day = iso(text.split('T').next().unwrap_or_default());
            (day.map_or(Value::Words, Value::Day), text)
        }
        // An empty cell and an error value. The library's other kinds are of other file forms.
        _ => nothing,
    })
}

fn in_words(text: &str, work: &mut Work) -> Result<(Value, String), BookError> {
    let text = kept(text, work)?;
    Ok((written_day(text.trim()).map_or(Value::Words, Value::Day), text))
}

/// Whole cents, half away from zero, and whether the number was more than a millionth away from
/// them. `None` for a number too large to be an amount.
fn cents(number: f64) -> Option<(Money, bool)> {
    if !number.is_finite() || number.abs() >= 1e13 {
        return None;
    }
    // The shortest decimal that gives this fraction back is what was typed: 7.345 is held as a
    // little less, and is still half a cent over 7.34.
    let decimal = number.abs().to_string();
    let (whole, part) = decimal.split_once('.').unwrap_or((&decimal, ""));
    let mut digits = part.bytes().map(|d| i64::from(d - b'0')).chain(std::iter::repeat(0));
    let mut next = || digits.next().unwrap_or(0);
    let mut cents = whole.parse::<i64>().ok()? * 100 + 10 * next();
    cents += next();
    cents += i64::from(next() >= 5);
    let cents = if number < 0.0 { -cents } else { cents };
    let rough = (number - cents as f64 / 100.0).abs() > 0.000_001;
    Some((Money::from_cents(cents), rough))
}

fn number(number: f64) -> (Value, String) {
    match cents(number) {
        None => (Value::Words, number.to_string()),
        Some((cents, rough)) => {
            let text = if rough { number.to_string() } else { cents.to_string() };
            let text = text.strip_suffix(".00").map_or_else(|| text.clone(), str::to_owned);
            (Value::Money { cents, rough, number }, text)
        }
    }
}

/// A number shown as a date, by either calendar. A time of day and a length of time are no day.
fn dated(at: &ExcelDateTime) -> (Value, String) {
    let serial = at.as_f64();
    let day = (at.is_datetime() && (1.0..2_958_466.0).contains(&serial))
        .then(|| at.to_ymd_hms_milli())
        .and_then(|(year, month, day, ..)| Date::new(i32::from(year), month, day));
    match day {
        Some(d) => (Value::Day(d), format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)),
        None => (Value::Words, number(serial).1),
    }
}

fn digits(text: &str, least: usize, most: usize) -> Option<u32> {
    let right = (least..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    right.then(|| text.parse().ok())?
}

fn day_of(year: u32, month: u32, day: u32) -> Option<Date> {
    Date::new(i32::try_from(year).ok()?, u8::try_from(month).ok()?, u8::try_from(day).ok()?)
}

/// `2025-03-04`.
fn iso(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let (year, month, day) = (digits(parts.next()?, 4, 4)?, digits(parts.next()?, 2, 2)?, digits(parts.next()?, 2, 2)?);
    parts.next().is_none().then(|| day_of(year, month, day))?
}

/// The three ways a day is taken from words, month first: `2025-03-04`, `3/4/25`, `03/04/2025`.
/// Anything else stays words.
fn written_day(text: &str) -> Option<Date> {
    let parts: Vec<&str> = text.splitn(4, '/').collect();
    let [month, day, year] = parts[..] else { return iso(text) };
    match year.len() {
        2 => day_of(2000 + digits(year, 2, 2)?, digits(month, 1, 2)?, digits(day, 1, 2)?),
        _ => day_of(digits(year, 4, 4)?, digits(month, 2, 2)?, digits(day, 2, 2)?),
    }
}

/// Whether the sheet has the headings of an export in its first five rows: it is then put to the
/// same question as a table of text.
fn is_export(grid: &Grid) -> bool {
    let mut cells: Vec<&Cell> = grid.cells.iter().filter(|c| c.row <= 5).collect();
    cells.sort_by_key(|c| (c.row, c.column));
    let mut table = String::new();
    let (mut row, mut column) = (1, 1);
    for cell in cells {
        // The question is asked of the first bytes only.
        if table.len() >= BUFFER {
            break;
        }
        while row < cell.row {
            table.push('\n');
            (row, column) = (row + 1, 1);
        }
        table.extend(std::iter::repeat_n(',', (cell.column - column) as usize));
        column = cell.column;
        table.push('"');
        table.push_str(&cell.text.replace('"', "\"\""));
        table.push('"');
    }
    layout_of(table.as_bytes()).is_some()
}
