//! The writer of the workbook, cell by cell (`docs/specs/W3-export.md` section 3). The only file
//! that names the spreadsheet library.
//!
//! Every text goes in as a text, through `write_string`, never through a call that guesses; every
//! formula carries the result the core worked out, so no program has to add again; nothing is written
//! that a program could warn about (no macro, link, picture, comment, hidden part or protection).
use super::{Area, At, Cell, ExportError, Look, Plan, PlanSheet};
use crate::{model::lit::MAX_CENTS, money::Money, read::Date};
use rust_xlsxwriter::{Color, DocProperties, ExcelDateTime, Format, FormatAlign, FormatBorder, Formula, Workbook, Worksheet};
use std::collections::{BTreeMap, HashMap, HashSet};

/// What `read::book::open` takes for the whole file.
pub(super) const MAX_SHEETS: usize = 60;
pub(super) const MAX_CONTENT: usize = 300_000;
const MAX_ROW: u32 = 1_048_576;
const MAX_COLUMN: u32 = 16_384;
/// A cell holds at most this many characters; more is cut, with a mark.
const MAX_TEXT: usize = 1_000;
const MAX_NAME: usize = 31;
/// Excel's serial of 1970-01-01. From March 1900 on, the 1900 calendar's false leap day is behind.
const UNIX_SERIAL: i64 = 25_569;
const FIRST_DAY: i64 = 61 - UNIX_SERIAL;
/// 9999-12-31, the last day Excel knows.
const LAST_SERIAL: i64 = 2_958_465;
const NAMES_ITSELF: &str = "a formula that names itself";

/// The first characters of `text` that fit in `units` UTF-16 units: what Excel and the library count
/// in a name, so a letter of four bytes is two.
fn within_units(text: &str, units: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= units
        })
        .collect()
}

/// A name for a sheet that every program accepts (section 2.1): at most 31 UTF-16 units, none of
/// `[ ] : \ / ? *` (each becomes a space), none of the characters a text may not hold, no apostrophe
/// at an end, not "History", and different from each of `taken` without regard to capitals, else
/// "(2)", "(3)" is added. A name that is already right stays as it is.
pub fn sheet_name(wanted: &str, taken: &[String]) -> String {
    let spaced: String = wanted.chars().filter(|&c| !forbidden(c)).map(|c| if "[]:\\/?*".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let words = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let base = within_units(words.trim_matches('\''), MAX_NAME);
    let base = base.trim_matches('\'').trim().to_owned();
    let base = if base.is_empty() { "Sheet".to_owned() } else { base };
    let used = |name: &str| name.eq_ignore_ascii_case("history") || taken.iter().any(|t| t.to_lowercase() == name.to_lowercase());
    if !used(&base) {
        return base;
    }
    (2..)
        .map(|n| {
            let tail = format!(" ({n})");
            // The end of a cut name may be a space or an apostrophe again.
            let head = within_units(&base, MAX_NAME - tail.len());
            format!("{}{tail}", head.trim_end_matches(['\'', ' ']))
        })
        .find(|name| !used(name))
        .expect("a number is free")
}

fn forbidden(c: char) -> bool {
    // What XML 1.0 cannot hold, and the marks that turn the direction of writing.
    (c < ' ' && !matches!(c, '\t' | '\n' | '\r'))
        || matches!(c, '\u{fffe}' | '\u{ffff}' | '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// A text as a cell holds it: forbidden characters taken out, and over 1,000 characters cut, the last
/// being "…".
pub fn clean(text: &str) -> String {
    // A line end of two characters reads as one in one program and as two in another: it is one.
    let kept: String = text.chars().filter(|&c| !forbidden(c)).collect::<String>().replace("\r\n", "\n").replace('\r', "\n");
    if kept.chars().count() <= MAX_TEXT {
        return kept;
    }
    let mut cut: String = kept.chars().take(MAX_TEXT - 1).collect();
    cut.push('\u{2026}');
    cut
}

/// The shortest text that reads back to the amount, which is exact: `1250.5`, `-0.05`, `0`.
fn shortest(amount: Money) -> String {
    let cents = amount.cents().unsigned_abs();
    let sign = if amount.cents() < 0 { "-" } else { "" };
    match (cents / 100, cents % 100) {
        (whole, 0) => format!("{sign}{whole}"),
        (whole, part) if part % 10 == 0 => format!("{sign}{whole}.{}", part / 10),
        (whole, part) => format!("{sign}{whole}.{part:02}"),
    }
}

fn fault<T>(why: &'static str) -> Result<T, ExportError> {
    Err(ExportError::Fault(why))
}

fn on_sheet(at: At) -> bool {
    (1..=MAX_ROW).contains(&at.row) && (1..=MAX_COLUMN).contains(&at.column)
}

/// `A1`, `AB12`.
fn name_of(at: At) -> String {
    let mut letters = Vec::new();
    let mut n = at.column;
    while n > 0 {
        letters.push(char::from(b'A' + u8::try_from((n - 1) % 26).expect("under 26")));
        n = (n - 1) / 26;
    }
    letters.reverse();
    format!("{}{}", letters.into_iter().collect::<String>(), at.row)
}

fn area_name(area: Area) -> String {
    format!("{}:{}", name_of(area.from), name_of(area.to))
}

fn quoted(sheet: &str) -> String {
    format!("'{}'", sheet.replace('\'', "''"))
}

/// (A carriage return begins no cleaned text: `clean` has made it a line feed.)
fn first_character_is_a_trap(text: &str) -> bool {
    text.starts_with(['=', '+', '-', '@', '\t'])
}

/// What a cell holds, as far as its format goes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Text,
    Money,
    Count,
    Day,
}

/// What a format is made of: the look of the row, whether the text wraps (and is set in from its
/// neighbour), whether it stands to the right, whether it keeps a quote prefix, and what the cell holds.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Style {
    look: Option<Look>,
    wrap: bool,
    /// Set in from the figure to its left: a wrapped text that is not in the first column.
    indent: bool,
    right: bool,
    prefixed: bool,
    kind: Kind,
}

impl Style {
    fn of(look: Option<Look>, kind: Kind) -> Style {
        Style { look, wrap: false, indent: false, right: false, prefixed: false, kind }
    }
}

/// A format is made when a cell first needs it, and kept: every cell of one look shares one. The look
/// is one accent on the font and thin lines, never a fill, so that it prints the same in black and white.
#[derive(Default)]
struct Formats {
    made: HashMap<Style, Format>,
}

impl Formats {
    fn get(&mut self, style: Style) -> &Format {
        self.made.entry(style).or_insert_with(|| {
            let accent = Color::RGB(0x001F_5F3F);
            // Every cell is aligned to the top, so that a line that wraps does not push its neighbours down.
            let mut format = Format::new().set_align(FormatAlign::Top);
            format = match style.look {
                None => format,
                Some(Look::Title) => format.set_bold().set_font_size(14).set_font_color(accent),
                Some(Look::Status) => format.set_bold(),
                Some(Look::Section) => format.set_bold().set_font_color(accent).set_border_bottom(FormatBorder::Thin),
                Some(Look::Head) => format.set_bold().set_border_bottom(FormatBorder::Thin),
                Some(Look::Total) => format.set_bold().set_border_top(FormatBorder::Thin),
            };
            if style.wrap {
                format = format.set_text_wrap();
            }
            if style.indent {
                format = format.set_align(FormatAlign::Left).set_indent(1);
            }
            if style.right {
                format = format.set_align(FormatAlign::Right);
            }
            if style.prefixed {
                format = format.set_quote_prefix();
            }
            match style.kind {
                Kind::Text => format,
                // A negative amount has a minus.
                Kind::Money => format.set_num_format("$#,##0.00"),
                Kind::Count => format.set_num_format("#,##0"),
                Kind::Day => format.set_num_format("mm/dd/yyyy"),
            }
        })
    }
}

fn library<T>(_: T) -> ExportError {
    // What the library says may hold the text it was given, so none of it goes on.
    ExportError::Fault("the file")
}

/// Checks the plan before anything is written: what the reader would refuse, and what no program
/// could show.
fn check(plan: &Plan) -> Result<(), ExportError> {
    if plan.sheets.is_empty() {
        return fault("no sheet");
    }
    let content: usize = plan.sheets.iter().map(|s| s.cells.len()).sum();
    if plan.sheets.len() > MAX_SHEETS || content > MAX_CONTENT {
        return Err(ExportError::TooLarge);
    }
    let mut names: Vec<String> = Vec::new();
    for sheet in &plan.sheets {
        if sheet_name(&sheet.name, &names) != sheet.name {
            return fault("a sheet name");
        }
        names.push(sheet.name.clone());
        let mut places = HashSet::new();
        for cell in &sheet.cells {
            if !on_sheet(cell.at) {
                return fault("a cell off the sheet");
            }
            if !places.insert(cell.at) {
                return fault("two cells in one place");
            }
            check_cell(cell.at, &cell.cell, plan.sheets.len())?;
        }
    }
    no_ring(plan)
}

fn check_cell(here: At, cell: &Cell, sheets: usize) -> Result<(), ExportError> {
    let amount = |m: &Money| (-MAX_CENTS..=MAX_CENTS).contains(&m.cents()).then_some(()).ok_or(ExportError::Fault("an amount the records cannot hold"));
    match cell {
        Cell::Text(_) | Cell::Count(_) => Ok(()),
        Cell::Money(m) => amount(m),
        Cell::Day(d) => {
            // A day that is none would be written as another: Feb 29 of 2025 as Mar 1.
            let number = d.number();
            if Date::from_number(number) != *d {
                return fault("a day that does not exist");
            }
            if number < FIRST_DAY {
                return fault("a day before March 1900");
            }
            if number + UNIX_SERIAL > LAST_SERIAL {
                return fault("a day Excel cannot hold");
            }
            Ok(())
        }
        Cell::Product { price, times, is } => {
            amount(is)?;
            if !(on_sheet(*price) && on_sheet(*times)) {
                return fault("a cell off the sheet");
            }
            // `price x times`, two cells of its own row.
            if price.row != here.row || times.row != here.row {
                return fault("a product outside its row");
            }
            if *price == here || *times == here {
                return fault(NAMES_ITSELF);
            }
            Ok(())
        }
        Cell::Sum { areas, is } => {
            amount(is)?;
            if areas.is_empty() {
                return fault("a sum of nothing");
            }
            if !areas.iter().all(|a| on_sheet(a.from) && on_sheet(a.to)) {
                return fault("a cell off the sheet");
            }
            if areas.iter().any(|a| a.from.row > a.to.row || a.from.column > a.to.column) {
                return fault("an area runs backward");
            }
            if areas.iter().any(|a| holds(*a, here)) {
                return fault(NAMES_ITSELF);
            }
            Ok(())
        }
        Cell::Link { sheet, at, is } => {
            amount(is)?;
            if *sheet >= sheets {
                return fault("a link to no sheet");
            }
            if on_sheet(*at) { Ok(()) } else { fault("a cell off the sheet") }
        }
    }
}

fn holds(area: Area, at: At) -> bool {
    (area.from.row..=area.to.row).contains(&at.row) && (area.from.column..=area.to.column).contains(&at.column)
}

/// Excel adds everything again when it opens the file, so a formula that comes back to itself would
/// show 0 where the plan says 1,250.00. No formula may name itself, directly or through others.
fn no_ring(plan: &Plan) -> Result<(), ExportError> {
    type Node = (usize, At);
    let formulas: Vec<BTreeMap<At, &Cell>> = plan
        .sheets
        .iter()
        .map(|s| s.cells.iter().filter(|c| matches!(c.cell, Cell::Product { .. } | Cell::Sum { .. } | Cell::Link { .. })).map(|c| (c.at, &c.cell)).collect())
        .collect();
    // The formulas a formula names: only those matter, a number leads nowhere.
    let leads_to = |(sheet, at): Node| -> Vec<Node> {
        match formulas[sheet][&at] {
            Cell::Product { price, times, .. } => [*price, *times].into_iter().filter(|a| formulas[sheet].contains_key(a)).map(|a| (sheet, a)).collect(),
            Cell::Sum { areas, .. } => areas
                .iter()
                .flat_map(|area| {
                    let from = At { row: area.from.row, column: 0 };
                    let to = At { row: area.to.row, column: u32::MAX };
                    formulas[sheet].range(from..=to).map(|(a, _)| *a).filter(move |a| holds(*area, *a)).map(move |a| (sheet, a))
                })
                .collect(),
            Cell::Link { sheet: other, at, .. } => formulas[*other].contains_key(at).then_some((*other, *at)).into_iter().collect(),
            _ => Vec::new(),
        }
    };
    // Depth first, without recursion: a long chain must not fill the stack.
    let mut done: HashSet<Node> = HashSet::new();
    for (sheet, cells) in formulas.iter().enumerate() {
        for &start in cells.keys() {
            if done.contains(&(sheet, start)) {
                continue;
            }
            let mut on_path: HashSet<Node> = HashSet::from([(sheet, start)]);
            let mut stack: Vec<(Node, std::vec::IntoIter<Node>)> = vec![((sheet, start), leads_to((sheet, start)).into_iter())];
            while let Some((node, next)) = stack.last_mut() {
                let node = *node;
                match next.next() {
                    Some(n) if on_path.contains(&n) => return fault(NAMES_ITSELF),
                    Some(n) if done.contains(&n) => {}
                    Some(n) => {
                        on_path.insert(n);
                        stack.push((n, leads_to(n).into_iter()));
                    }
                    None => {
                        on_path.remove(&node);
                        done.insert(node);
                        stack.pop();
                    }
                }
            }
        }
    }
    Ok(())
}

/// The workbook, as the bytes of the file. The same plan gives the same bytes.
///
/// # Errors
/// [`ExportError::TooLarge`] over the limits of the reader; [`ExportError::Fault`] if the plan
/// holds what no workbook can.
pub fn write(plan: &Plan) -> Result<Vec<u8>, ExportError> {
    check(plan)?;
    let mut formats = Formats::default();
    let mut book = Workbook::new();
    for sheet in &plan.sheets {
        let worksheet = book.add_worksheet();
        write_sheet(worksheet, sheet, plan, &mut formats)?;
    }
    let (y, m, d, hh, mm, ss) = civil(plan.made.0);
    let created = ExcelDateTime::from_ymd(y, m, d).and_then(|day| day.and_hms(hh, mm, ss)).map_err(library)?;
    // The mark stays with the file, as a property too (section 6.3). The creation time is the time
    // of the click, not of the machine.
    let properties = DocProperties::new()
        .set_author("HARVEST")
        .set_creation_datetime(&created)
        .set_custom_property("HARVEST export", plan.mark.text());
    book.set_properties(&properties);
    book.save_to_buffer().map_err(library)
}

/// Year, month, day, hour, minute, second of a time in seconds since 1970, UTC.
fn civil(seconds: i64) -> (u16, u8, u8, u16, u8, u8) {
    let clamped = seconds.clamp(0, 32_503_679_999);
    let day = Date::from_number(clamped / 86_400);
    let of_day = clamped % 86_400;
    (
        u16::try_from(day.year).expect("a year from 1970 to 2999"),
        day.month,
        day.day,
        u16::try_from(of_day / 3_600).expect("under 24"),
        u8::try_from(of_day / 60 % 60).expect("under 60"),
        u8::try_from(of_day % 60).expect("under 60"),
    )
}

fn write_sheet(sheet: &mut Worksheet, planned: &PlanSheet, plan: &Plan, formats: &mut Formats) -> Result<(), ExportError> {
    sheet.set_name(&planned.name).map_err(library)?;
    let mut cells: Vec<_> = planned.cells.iter().collect();
    // The order in the plan does not make the file.
    cells.sort_by_key(|c| c.at);
    let look_of = |row: u32| match planned.looks.iter().find(|l| l.0 == row) {
        Some(l) => Some(l.1),
        // A sheet that says nothing of its looks has its heading rows bold.
        None if planned.looks.is_empty() && row <= planned.headings => Some(Look::Status),
        None => None,
    };
    for planned_cell in &cells {
        let (row, column) = (planned_cell.at.row - 1, u16::try_from(planned_cell.at.column - 1).expect("checked"));
        let look = look_of(planned_cell.at.row);
        match &planned_cell.cell {
            Cell::Text(text) => {
                let text = clean(text);
                // A text wraps in the last row of the headings, where there are two or more, and below
                // them in the columns the sheet names. No height is set: the program sizes the row.
                // The mark stands outside the print area and is never wrapped: its column is narrow.
                let (row_no, col_no) = (planned_cell.at.row, planned_cell.at.column);
                let in_print = planned.print_columns == 0 || col_no <= planned.print_columns;
                let last_heading = planned.headings >= 2 && row_no == planned.headings && in_print;
                let wrap = last_heading || (row_no > planned.headings && planned.wrap.contains(&col_no));
                let right = look == Some(Look::Head) && planned.numbers.contains(&col_no);
                let style = Style { look, wrap, indent: wrap && col_no > 1 && planned.wrap.contains(&col_no), right, prefixed: first_character_is_a_trap(&text), kind: Kind::Text };
                let format = formats.get(style);
                sheet.write_string_with_format(row, column, text, format).map_err(library)?;
            }
            Cell::Money(m) => {
                sheet.write_number_with_format(row, column, as_number(*m), formats.get(Style::of(look, Kind::Money))).map_err(library)?;
            }
            Cell::Count(n) => {
                sheet.write_number_with_format(row, column, f64::from(*n), formats.get(Style::of(look, Kind::Count))).map_err(library)?;
            }
            Cell::Day(d) => {
                let serial = d.number() + UNIX_SERIAL;
                sheet.write_number_with_format(row, column, serial as f64, formats.get(Style::of(look, Kind::Day))).map_err(library)?;
            }
            Cell::Product { price, times, is } => {
                let formula = format!("{}*{}", name_of(*price), name_of(*times));
                formula_cell(sheet, row, column, &formula, *is, formats.get(Style::of(look, Kind::Money)))?;
            }
            Cell::Sum { areas, is } => {
                let formula = format!("SUM({})", areas.iter().map(|a| area_name(*a)).collect::<Vec<_>>().join(","));
                formula_cell(sheet, row, column, &formula, *is, formats.get(Style::of(look, Kind::Money)))?;
            }
            Cell::Link { sheet: other, at, is } => {
                let formula = format!("{}!{}", quoted(&plan.sheets[*other].name), name_of(*at));
                formula_cell(sheet, row, column, &formula, *is, formats.get(Style::of(look, Kind::Money)))?;
            }
        }
    }
    for (column, width) in (0u16..).zip(&planned.widths) {
        sheet.set_column_width(column, f64::from(*width)).map_err(library)?;
    }
    if planned.headings > 0 || planned.frozen_columns > 0 {
        let columns = u16::try_from(planned.frozen_columns).map_err(|_| ExportError::Fault("too many columns"))?;
        sheet.set_freeze_panes(planned.headings, columns).map_err(library)?;
    }
    if planned.headings > 0 {
        sheet.set_repeat_rows(0, planned.headings - 1).map_err(library)?;
    }
    // Letter, across the page where the sheet is wide, on the width of one page; the print stops before
    // the mark, which stands in the footer too.
    sheet.set_paper_size(1);
    if planned.landscape {
        sheet.set_landscape();
    }
    sheet.set_print_fit_to_pages(1, 0);
    if planned.print_columns > 0 {
        let last_row = cells.iter().map(|c| c.at.row).max().unwrap_or(1) - 1;
        let last_column = u16::try_from(planned.print_columns - 1).map_err(|_| ExportError::Fault("too many columns"))?;
        sheet.set_print_area(0, 0, last_row, last_column).map_err(library)?;
    }
    // "&" begins a code in a footer: one in a name is doubled.
    let (mark, name) = (plan.mark.text().replace('&', "&&"), planned.name.replace('&', "&&"));
    sheet.set_footer(format!("&L{mark}&CPage &P of &N&R{name}"));
    Ok(())
}

/// The amount as the number of the cell. Cents over 100 divide to the nearest number, and so does
/// the text of the amount: both are the same number, which prints as that text.
fn as_number(amount: Money) -> f64 {
    amount.cents() as f64 / 100.0
}

fn formula_cell(sheet: &mut Worksheet, row: u32, column: u16, formula: &str, result: Money, format: &Format) -> Result<(), ExportError> {
    let formula = Formula::new(formula).set_result(shortest(result));
    sheet.write_formula_with_format(row, column, formula, format).map_err(library)?;
    Ok(())
}
