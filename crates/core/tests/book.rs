//! Shapes and rows of a past workbook, held against the truth of the generator. Every file here is
//! invented.
use harvest_core::{
    money::Money,
    read::book::{cell, read, read_counted, Book, BookError, Outcome, PastRow, Shape, Sheet, Sort, Total, Work},
    rows::Region,
};
use harvest_synth::workbook::{
    self as synth, committed_books, make, years, At, BookFlaw, BookPlan, BookTrait, DayPlan, InColumn, MadeBook,
    Names, Place, RowPlan, SheetKind, SheetPlan, SummaryKind, Times,
};
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn place(at: At) -> Region {
    let (left, top) = (at.left as i32, at.top as i32);
    Region { page: at.page, left, top, right: left + 1, bottom: top + 1 }
}

fn money(cents: i64) -> Money {
    Money::from_cents(cents)
}

fn expected_shape(shape: synth::Shape) -> Shape {
    match shape {
        synth::Shape::Columns => Shape::Columns,
        synth::Shape::Lines => Shape::Lines,
        synth::Shape::NoTotals => Shape::NoTotals,
        synth::Shape::Summary => Shape::Summary,
        synth::Shape::NoAmounts => Shape::NoAmounts,
        synth::Shape::Hidden => Shape::Hidden,
    }
}

fn wanted_row(row: &synth::TruthRow) -> Shown<'_> {
    let sort = match row.sort {
        synth::Sort::Payment => Sort::Payment,
        synth::Sort::Several => Sort::Several,
        synth::Sort::Empty => Sort::Empty,
        synth::Sort::Sum => Sort::Sum,
        synth::Sort::Shared => Sort::Shared,
        synth::Sort::Estimate => Sort::Estimate,
        synth::Sort::Refund => Sort::Refund,
    };
    let (name, day_text) = (row.name.as_deref(), row.day_text.as_deref());
    (place(row.at), name, row.day, day_text, &row.paid_with, &row.heading, row.cents, row.times, sort)
}

/// The whole reading equals the truth. A row is shown by its parts, since its `Debug` hides them.
#[track_caller]
fn equals_the_truth(made: &MadeBook, context: &str) -> Book {
    let book = read(&made.bytes).unwrap_or_else(|why| panic!("{context}: {why}"));
    let outcome = match made.outcome {
        synth::Outcome::Past => Outcome::Past,
        synth::Outcome::Blank => Outcome::Blank,
        _ => Outcome::Other,
    };
    assert_eq!(book.outcome, outcome, "{context}");
    let shapes: Vec<_> = book.sheets.iter().map(|s| (s.number, s.name.clone(), s.shape)).collect();
    let wanted: Vec<_> =
        made.sheets.iter().map(|s| (s.number, s.name.clone(), expected_shape(s.shape))).collect();
    assert_eq!(shapes, wanted, "{context}");
    for (sheet, truth) in book.sheets.iter().zip(&made.sheets) {
        let at = format!("{context}, sheet {} {:?}", sheet.number, sheet.shape);
        assert_eq!(sheet.rows.len(), truth.rows.len(), "{at}: rows");
        for (row, truth) in sheet.rows.iter().zip(&truth.rows) {
            assert_eq!(shown(row), wanted_row(truth), "{at}");
        }
        let totals: Vec<_> = sheet.totals.iter().map(|t| (t.at, t.heading.clone(), t.says, t.adds)).collect();
        let wanted: Vec<_> =
            truth.totals.iter().map(|t| (place(t.at), t.heading.clone(), money(t.says), money(t.adds))).collect();
        assert_eq!(totals, wanted, "{at}: totals");
        assert_eq!(sheet.outside, truth.outside.iter().map(|&a| place(a)).collect::<Vec<_>>(), "{at}: outside");
    }
    book
}

type Day = Option<(i32, u8, u8)>;
type Shown<'a> = (Region, Option<&'a str>, Day, Option<&'a str>, &'a [String], &'a str, i64, u32, Sort);

fn shown(row: &PastRow) -> Shown<'_> {
    (
        row.at,
        row.name.as_deref(),
        row.day.map(|d| (d.year, d.month, d.day)),
        row.day_text.as_deref(),
        &row.paid_with,
        &row.heading,
        row.amount.cents(),
        row.times,
        row.sort,
    )
}

fn seeded(seed: u64, traits: &[BookTrait], flaws: &[BookFlaw]) -> BookPlan {
    BookPlan { traits: traits.to_vec(), flaws: flaws.to_vec(), ..BookPlan::seeded(seed, 2024) }
}

const ALL_TRAITS: [BookTrait; 6] = [
    BookTrait::SignsTurned,
    BookTrait::Dates1904,
    BookTrait::SharedFormulas,
    BookTrait::GrandTotal,
    BookTrait::MergedTitles,
    BookTrait::StyledEmptyRows,
];

fn columns(rows: Vec<RowPlan<InColumn>>, total: Place, names: Names) -> SheetKind {
    let headings = ["Clay", "Glaze", "Kiln", "Crates", "Fares"].map(str::to_owned).to_vec();
    SheetKind::Columns { total, names, headings, rows, outside: Some((4, 999)) }
}

fn line(name: &str, column: usize, cents: i64) -> RowPlan<InColumn> {
    let name = (!name.is_empty()).then(|| name.to_owned());
    RowPlan { name, day: DayPlan::Real((2024, 3, 4)), paid_with: None, amount: InColumn::One { column, cents } }
}

fn pots() -> Vec<RowPlan<InColumn>> {
    ["Ox", "Ewe", "Ram", "Kid", "Hen"].iter().enumerate().map(|(i, n)| line(n, i, 1_000 + 7 * i as i64)).collect()
}

fn sheet(name: &str, kind: SheetKind) -> SheetPlan {
    SheetPlan { name: name.into(), hidden: false, kind }
}

fn plan(sheets: Vec<SheetPlan>) -> BookPlan {
    BookPlan { seed: 1, year: 2024, name_year: synth::NameYear::Right, sheets, traits: vec![], flaws: vec![] }
}

#[test]
fn each_shape_reads_whole() {
    for seed in 0..40 {
        let made = make(&BookPlan::seeded(seed, 2024));
        equals_the_truth(&made, &format!("seed {seed}"));
    }
    for seed in 0..3 {
        for traits in ALL_TRAITS.map(|t| vec![t]).into_iter().chain([ALL_TRAITS.to_vec()]) {
            equals_the_truth(&make(&seeded(seed, &traits, &[])), &format!("seed {seed} {traits:?}"));
        }
        for flaw in [BookFlaw::TotalWrong, BookFlaw::NoResults, BookFlaw::ErrorCells] {
            equals_the_truth(&make(&seeded(seed, &[], &[flaw])), &format!("seed {seed} {flaw:?}"));
            equals_the_truth(&make(&seeded(seed, &ALL_TRAITS, &[flaw])), &format!("seed {seed} all {flaw:?}"));
        }
    }
    for (name, plan) in committed_books() {
        equals_the_truth(&make(&plan), name);
    }
    for seed in 0..6 {
        for (year, made) in years(seed, 2025).books {
            equals_the_truth(&made, &format!("family {seed} {year}"));
        }
    }
    for total in [Place::Above, Place::Below] {
        for names in [Names::Left, Names::Right] {
            equals_the_truth(&make(&plan(vec![sheet("Pots", columns(pots(), total, names))])), "names");
        }
    }
    // The text at each place.
    let made = make(&seeded(5, &ALL_TRAITS, &[]));
    let book = equals_the_truth(&made, "places");
    let places = book.sheets.iter().flat_map(|s| s.rows.iter().map(|r| r.at).chain(s.totals.iter().map(|t| t.at)));
    for at in places {
        let planned = made.cells.iter().find(|c| place(c.0) == at).map(|c| c.1.clone());
        assert_eq!(cell(&made.bytes, &at), Ok(planned), "{at:?}");
    }
}

#[test]
fn the_cases_of_the_shapes() {
    let once = |name: &str| sheet(name, columns(vec![line("", 0, 500)], Place::Below, Names::Left));
    let full = sheet("Full", columns(pots(), Place::Below, Names::Left));
    let shapes = |p: &BookPlan| read(&make(p).bytes).unwrap().sheets.iter().map(|s| s.shape).collect::<Vec<_>>();
    assert_eq!(shapes(&plan(vec![once("One")])), [Shape::NoTotals]);
    assert_eq!(shapes(&plan(vec![once("One"), full.clone()])), [Shape::Columns, Shape::Columns]);
    let copy = sheet("All", SheetKind::Summary(SummaryKind::TypedCopy));
    assert_eq!(shapes(&plan(vec![full.clone(), copy])), [Shape::Columns, Shape::Summary]);
    let mut grand = plan(vec![full]);
    grand.traits = vec![BookTrait::GrandTotal];
    assert_eq!(shapes(&grand), [Shape::Columns]);

    // A block of 8 without names carries the name down, and not past the next.
    let block = (0..12)
        .map(|i| {
            let name = [(0, "Ox"), (8, "Ewe"), (10, "Ram")].iter().find(|n| n.0 == i).map(|n| n.1.to_owned());
            RowPlan { name, day: DayPlan::None, paid_with: None, amount: Times { price: 6_100 + i, times: 200 } }
        })
        .collect();
    let lines = SheetKind::Lines { total: Place::Below, title: Some("Kilns".into()), rows: block };
    let made = make(&plan(vec![sheet("One", lines)]));
    let book = equals_the_truth(&made, "block");
    let names: Vec<_> = book.sheets[0].rows.iter().map(|r| r.name.as_deref().unwrap_or("")).collect();
    assert_eq!(names, ["Ox", "Ox", "Ox", "Ox", "Ox", "Ox", "Ox", "Ox", "Ewe", "Ewe", "Ram", "Ram"]);
    assert_eq!(book.outcome, Outcome::Other, "one sheet of lines is no workbook of a year");
}

#[test]
fn each_flaw_has_its_error() {
    use BookFlaw as F;
    let small = |flaw| {
        let p = plan(vec![sheet("Pots", columns(pots(), Place::Below, Names::Left))]);
        make(&BookPlan { flaws: vec![flaw], ..p }).bytes
    };
    for flaw in [F::OldForm, F::Password] {
        assert_eq!(read(&small(flaw)), Err(BookError::Old), "{flaw:?}");
    }
    for flaw in [F::CutFile, F::PartTwice, F::NoWorkbookPart, F::SharedPart] {
        assert_eq!(read(&small(flaw)), Err(BookError::Damaged), "{flaw:?}");
    }
    for flaw in [F::SizesLie, F::UnpacksTooLarge, F::TooManyCells, F::LongCell, F::WideShared, F::ManyFormulas] {
        assert_eq!(read(&small(flaw)), Err(BookError::TooLarge), "{flaw:?}");
    }
    assert_eq!(read(&small(F::ResavedExport)), Err(BookError::Resaved));
    let mut work = Work::default();
    assert_eq!(read_counted(&small(F::WideSums), &mut work), Err(BookError::TooLarge));
    // 500 sums of 10,000 cells are added; the next is refused before any of it is.
    assert!(work.added > 4_989_000 && work.added <= 5_000_000, "{}", work.added);
    let mut work = Work::default();
    let far = read_counted(&small(F::FarCorner), &mut work).unwrap();
    assert_eq!((far.outcome, work.cells, work.added), (Outcome::Other, 2, 0));
}

// Sheets written by hand.

fn number(at: &str, value: &str) -> String {
    format!("<c r=\"{at}\"><v>{value}</v></c>")
}

fn words(at: &str, text: &str) -> String {
    format!("<c r=\"{at}\" t=\"inlineStr\"><is><t>{text}</t></is></c>")
}

fn formula(at: &str, text: &str, value: &str) -> String {
    format!("<c r=\"{at}\"><f>{text}</f><v>{value}</v></c>")
}

/// Cells in any order, put into rows.
fn rows_of(cells: &[String]) -> String {
    let row = |c: &String| -> u32 {
        let at = c.split('"').nth(1).expect("an address");
        at.trim_start_matches(|ch: char| ch.is_ascii_uppercase()).parse().expect("a row")
    };
    let mut rows = std::collections::BTreeMap::<u32, String>::new();
    for c in cells {
        *rows.entry(row(c)).or_default() += c;
    }
    rows.into_iter().map(|(r, cells)| format!("<row r=\"{r}\">{cells}</row>")).collect()
}

fn workbook(sheets: &[(&str, Vec<String>)]) -> Vec<u8> {
    hiding(sheets, &[])
}

/// A workbook of sheets written by hand, the sheets of these places hidden.
fn hiding(sheets: &[(&str, Vec<String>)], hidden: &[usize]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut put = |name: &str, body: String| {
        zip.start_file(name, SimpleFileOptions::default()).expect("a part");
        zip.write_all(body.as_bytes()).expect("memory");
    };
    let (mut listed, mut relations) = (String::new(), String::new());
    for (i, (name, cells)) in sheets.iter().enumerate() {
        let n = i + 1;
        let state = if hidden.contains(&i) { " state=\"hidden\"" } else { "" };
        listed += &format!("<sheet name=\"{name}\"{state} sheetId=\"{n}\" r:id=\"rId{n}\"/>");
        relations += &format!(
            "<Relationship Id=\"rId{n}\" Type=\"{REL}/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>"
        );
        let data = rows_of(cells);
        let body = format!("<worksheet xmlns=\"{MAIN}\"><sheetData>{data}</sheetData></worksheet>");
        put(&format!("xl/worksheets/sheet{n}.xml"), body);
    }
    let first = format!("<Relationship Id=\"r\" Type=\"{REL}/officeDocument\" Target=\"xl/workbook.xml\"/>");
    put("_rels/.rels", format!("<Relationships>{first}</Relationships>"));
    let book = format!("<workbook xmlns=\"{MAIN}\" xmlns:r=\"{REL}\"><sheets>{listed}</sheets></workbook>");
    put("xl/workbook.xml", book);
    put("xl/_rels/workbook.xml.rels", format!("<Relationships>{relations}</Relationships>"));
    zip.finish().expect("memory").into_inner()
}

/// Five categories in B to F, headings in row 1, one line each in rows 2 to 6, totals in row 7.
fn five(amounts: [&str; 5], totals: [&str; 5]) -> Vec<String> {
    let mut cells = Vec::new();
    for (i, column) in ["B", "C", "D", "E", "F"].iter().enumerate() {
        cells.push(words(&format!("{column}1"), &format!("H{i}")));
        cells.push(number(&format!("{column}{}", i + 2), amounts[i]));
        cells.push(formula(&format!("{column}7"), &format!("SUM({column}2:{column}6)"), totals[i]));
        cells.push(words(&format!("{column}8"), &format!("H{i}")));
    }
    cells
}

fn only(cells: Vec<String>) -> (Outcome, Sheet) {
    let book = read(&workbook(&[("S", cells)])).expect("a book");
    (book.outcome, book.sheets[0].clone())
}

fn said(sheet: &Sheet) -> Vec<(i64, i64)> {
    sheet.totals.iter().map(|t: &Total| (t.says.cents(), t.adds.cents())).collect()
}

const AMOUNTS: [&str; 5] = ["10", "20", "30", "40", "50"];

#[test]
fn a_wrong_total_is_told() {
    let (outcome, sheet) = only(five(AMOUNTS, ["12.10", "20", "30", "40", "50"]));
    assert_eq!((outcome, sheet.shape, sheet.rows.len()), (Outcome::Past, Shape::Columns, 5));
    assert_eq!(said(&sheet)[..2], [(1_210, 1_000), (2_000, 2_000)]);
    // Two of five still fit too few; three do.
    let (outcome, sheet) = only(five(AMOUNTS, ["11", "21", "31", "40", "50"]));
    assert_eq!((outcome, sheet.shape, sheet.rows.len()), (Outcome::Other, Shape::NoTotals, 0));
    assert_eq!(only(five(AMOUNTS, ["11", "21", "30", "40", "50"])).1.shape, Shape::Columns);
    // Turned signs: told as money out.
    let turned = five(["-10", "-20", "-30", "-40", "-50"], ["-12.10", "-20", "-30", "-40", "-50"]);
    let (_, sheet) = only(turned);
    assert_eq!((said(&sheet)[0], sheet.rows[0].amount), ((1_210, 1_000), money(1_000)));
    // Half a cent for each rough amount, and then no difference is told. One cent is too much for one.
    let mut cells = five(["7.345", "20", "30", "40", "50"], ["14.69", "20", "30", "40", "50"]);
    cells.push(number("B3", "7.345"));
    assert_eq!(said(&only(cells).1)[0], (1_469, 1_469));
    let (_, sheet) = only(five(["7.345", "20", "30", "40", "50"], ["7.34", "20", "30", "40", "50"]));
    assert_eq!(said(&sheet)[0], (734, 735));

    let (outcome, sheet) = only(five(["0"; 5], ["0"; 5]));
    assert_eq!((outcome, sheet.shape, sheet.rows.len()), (Outcome::Blank, Shape::NoAmounts, 0));
    let blocks = plan(vec![sheet_of(SheetKind::Blocks { months: 4 })]);
    assert_eq!(read(&make(&blocks).bytes).unwrap().outcome, Outcome::Other);
    let typed: Vec<String> = five(AMOUNTS, AMOUNTS)
        .into_iter()
        .map(|c| match (c.split_once("<f>"), c.split_once("</f>")) {
            (Some((open, _)), Some((_, rest))) => format!("{open}{rest}"),
            _ => c,
        })
        .collect();
    let (outcome, sheet) = only(typed);
    assert_eq!((outcome, sheet.shape), (Outcome::Other, Shape::NoTotals));
}

fn sheet_of(kind: SheetKind) -> SheetPlan {
    sheet("S", kind)
}

#[test]
fn what_decides_a_summary() {
    let typed_copy = vec![words("A1", "x"), number("A2", "10"), number("A3", "20"), number("A4", "99")];
    let book = read(&workbook(&[("S", five(AMOUNTS, AMOUNTS)), ("T", typed_copy)])).unwrap();
    assert_eq!(book.sheets[1].shape, Shape::Summary);
    // Half of the formulas point elsewhere.
    let mut cells = five(AMOUNTS, AMOUNTS);
    cells.extend((2..7).map(|r| formula(&format!("H{r}"), "Other!A1", "1")));
    assert_eq!(only(cells).1.shape, Shape::Summary);
    // More than half of the sums run along rows; an exclamation in a text is no link.
    let mut cells = five(AMOUNTS, AMOUNTS);
    cells.extend((2..13).map(|r| formula(&format!("H{r}"), &format!("SUM(B{r}:F{r})"), "1")));
    assert_eq!(only(cells).1.shape, Shape::Summary);
    let mut cells = five(AMOUNTS, AMOUNTS);
    cells.extend((2..13).map(|r| formula(&format!("H{r}"), "IF(1,\"ok!\",2)", "1")));
    cells.push(formula("H20", "SUM(B7:F7)", "150"));
    assert_eq!(only(cells).1.shape, Shape::Columns);
}

#[test]
fn what_a_row_holds() {
    let mut cells = five(AMOUNTS, ["10", "20", "30", "40", "50"]);
    cells.extend([words("A2", "Ox cart"), words("A3", "Ewe pen"), words("A4", "Ram 123456"), words("A5", "Ewe pen")]);
    cells.extend([words("G2", "card 4444 and 55555, not 333 or 7777777"), words("H3", "03/09/2024")]);
    cells.extend([words("H2", "monthly")]);
    let (_, sheet) = only(cells);
    let first = &sheet.rows[0];
    assert_eq!((first.name.as_deref(), first.day, first.day_text.as_deref()), (Some("Ox cart"), None, Some("monthly")));
    assert_eq!(first.paid_with, ["4444", "55555"]);
    assert_eq!(sheet.rows[4].name, None, "an empty name is no name in columns");
    assert_eq!(sheet.rows[2].paid_with, Vec::<String>::new(), "a name is no account");

    // An amount that is a shared bill, a sum or a link has no label.
    let mut cells = five(AMOUNTS, ["5", "20", "30", "40", "50"]);
    cells.retain(|c| !c.contains("r=\"B2\"") && !c.contains("r=\"C3\"") && !c.contains("r=\"D4\""));
    cells.extend([formula("B2", "10*0.5", "5"), formula("C3", "J1+J2", "20"), formula("D4", "Z!A1", "30")]);
    let (_, sheet) = only(cells);
    let sorts: Vec<Sort> = sheet.rows.iter().map(|r| r.sort).collect();
    assert_eq!(sorts, [Sort::Shared, Sort::Sum, Sort::Sum, Sort::Payment, Sort::Payment]);
}

/// Price in B, how often in C, their product in D, the total in D9.
fn lines(rows: &[(&str, &str, &str)], total: &str) -> Vec<String> {
    let mut cells = Vec::new();
    for (i, (price, times, result)) in rows.iter().enumerate() {
        let r = i + 2;
        cells.push(number(&format!("B{r}"), price));
        cells.push(number(&format!("C{r}"), times));
        cells.push(formula(&format!("D{r}"), &format!("MULTIPLY(B{r},C{r})"), result));
    }
    cells.push(formula("D9", "SUM(D2:D8)", total));
    cells
}

#[test]
fn how_often_is_told_by_the_whole_numbers() {
    let (_, sheet) = only(lines(&[("13.40", "5", "67"), ("70", "2", "140"), ("8.5", "1", "8.5")], "215.5"));
    let got: Vec<_> = sheet.rows.iter().map(|r| (r.amount.cents(), r.times, r.sort)).collect();
    assert_eq!((sheet.shape, &sheet.name[..]), (Shape::Lines, "S"));
    assert_eq!(got, [(1_340, 5, Sort::Payment), (7_000, 2, Sort::Payment), (850, 1, Sort::Payment)]);
    // Either could be how often: neither is taken for it.
    let (_, sheet) = only(lines(&[("5", "2", "10"), ("4", "3", "12"), ("6", "7", "42")], "64"));
    let got: Vec<_> = sheet.rows.iter().map(|r| (r.amount.cents(), r.times, r.sort)).collect();
    assert_eq!(got, [(1_000, 1, Sort::Estimate), (1_200, 1, Sort::Estimate), (4_200, 1, Sort::Estimate)]);
    // A function of two cells whose result is not their product is none.
    let (_, sheet) = only(lines(&[("13.40", "5", "68"), ("70", "2", "141"), ("8.5", "1", "9")], "218"));
    assert_eq!((sheet.shape, sheet.rows.len()), (Shape::NoTotals, 0));
}

/// He typed a result over its formula, or a number without its factors: the total counts it, so it is a
/// line, and the lines come to the total.
#[test]
fn what_the_total_counts_is_a_line_also_without_a_formula() {
    let mut cells = lines(&[("10", "2", "20"), ("4.5", "3", "13.5"), ("7.25", "4", "29")], "205.5");
    // 15.00 five times, typed; 20.00 twice, typed as 42.00; 26.00 without factors; and 0, which is nothing.
    for (row, factors, typed) in [(5, Some(("15", "5")), "75"), (6, Some(("20", "2")), "42"), (7, None, "26"), (8, None, "0")] {
        cells.push(words(&format!("A{row}"), "Hazel"));
        if let Some((price, times)) = factors {
            cells.push(number(&format!("B{row}"), price));
            cells.push(number(&format!("C{row}"), times));
        }
        cells.push(number(&format!("D{row}"), typed));
    }
    let (_, sheet) = only(cells);
    let found: Vec<(i32, i64, u32, Sort)> = sheet.rows.iter().map(|r| (r.at.top, r.amount.cents(), r.times, r.sort)).collect();
    assert_eq!(found[3..], [(5, 1_500, 5, Sort::Payment), (6, 4_200, 1, Sort::Estimate), (7, 2_600, 1, Sort::Estimate)]);
    let all: i64 = sheet.rows.iter().map(|r| r.amount.cents() * i64::from(r.times)).sum();
    assert_eq!(said(&sheet), [(all, all)]);
}

#[test]
fn hostile_sheets_stay_small_and_do_not_overflow() {
    let long = "h".repeat(32_000);
    let mut cells = five(["9999999999999"; 5], ["1", "2", "3", "4", "5"]);
    cells.retain(|c| !c.contains("r=\"B1\""));
    cells.push(words("B1", &long));
    // A sum that names itself, and one of the whole sheet, many times over.
    cells.push(formula("J20", "SUM(J1:J30)", "1"));
    cells.extend((21..200).map(|r| formula(&format!("J{r}"), "SUM(A1:XFD1048576,A1:XFD1048576)", "1")));
    let mut work = Work::default();
    let book = read_counted(&workbook(&[("S", cells)]), &mut work).unwrap();
    assert!(work.added <= 5_000_000);
    assert!(book.sheets[0].totals.iter().all(|t| t.heading.chars().count() <= 200));
    let mut cells = five(["9999999999999"; 5], ["49999999999995", "2", "3", "4", "5"]);
    cells.extend((1..=20).map(|r| formula(&format!("J{r}"), "SUM(B2:F6,B2:F6,B2:F6,B2:F6)", "9999999999999")));
    let book = read(&workbook(&[("S", cells)])).unwrap();
    assert_eq!((book.sheets[0].shape, book.sheets[0].rows.len()), (Shape::NoTotals, 0));
}

// K7.

fn letters(state: &mut u64) -> String {
    (0..9)
        .map(|_| {
            *state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            char::from(b'a' + ((*state >> 33) % 26) as u8)
        })
        .collect()
}

/// The words the generator writes around the rows, replaced in the file itself.
fn reworded(bytes: &[u8], state: &mut u64) -> Vec<u8> {
    let fixed = [
        "Day", "Paid to", "With", "What", "When", "Price", "Times", "Total", "All", "Overview", "Costs of 2024",
        "By month", "Money in", "Money out", "Kept", "Jan", "Feb", "Mar", "Apr",
    ];
    let new: Vec<String> = fixed.iter().map(|_| letters(state)).collect();
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("a container");
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut part = zip.by_index(i).expect("a part");
        let name = part.name().expect("a name").into_owned();
        let mut body = String::new();
        part.read_to_string(&mut body).expect("words");
        for (from, to) in fixed.iter().zip(&new) {
            body = body.replace(&format!(">{from}</t>"), &format!(">{to}</t>"));
        }
        out.start_file(name, SimpleFileOptions::default()).expect("a part");
        out.write_all(body.as_bytes()).expect("memory");
    }
    out.finish().expect("memory").into_inner()
}

/// What is read, without any word of a heading or a sheet's name.
fn bare(book: &Book) -> Vec<String> {
    let sheets = book.sheets.iter().map(|s| {
        let rows: Vec<_> = s.rows.iter().map(|r| format!("{:?}", { let mut s = shown(r); s.5 = ""; s })).collect();
        let totals: Vec<_> = s.totals.iter().map(|t| (t.at, t.says, t.adds)).collect();
        format!("{:?} {rows:?} {totals:?} {:?}", s.shape, s.outside)
    });
    std::iter::once(format!("{:?}", book.outcome)).chain(sheets).collect()
}

#[test]
fn words_decide_nothing() {
    let mut state = 7;
    for seed in 0..40 {
        let plan = seeded(seed, if seed % 2 == 0 { &[] } else { &ALL_TRAITS }, &[]);
        let before = bare(&read(&make(&plan).bytes).unwrap());
        let mut other = plan.clone();
        for sheet in &mut other.sheets {
            sheet.name = letters(&mut state);
            match &mut sheet.kind {
                SheetKind::Columns { headings, .. } => {
                    // The same row of headings stays the same row.
                    for heading in headings.iter_mut() {
                        let mut of = heading.bytes().fold(seed, |a, b| a.wrapping_mul(131) + u64::from(b));
                        *heading = letters(&mut of);
                    }
                }
                SheetKind::Lines { title, .. } => *title = title.as_ref().map(|_| letters(&mut state)),
                _ => {}
            }
        }
        let made = make(&other);
        let after = bare(&read(&reworded(&made.bytes, &mut state)).unwrap_or_else(|why| panic!("seed {seed}: {why}")));
        assert_eq!(before, after, "seed {seed}");
    }
}

#[test]
fn nothing_shows_what_a_file_holds() {
    let book = read(&make(&BookPlan::seeded(2, 2024)).bytes).unwrap();
    let shown = format!("{book:?} {:?} {:?}", book.sheets[0], book.sheets[0].rows.first());
    for word in ["Timber", "Costs", "TIN LANTERN", "Gravel"] {
        assert!(!shown.contains(word), "{shown}");
    }
}


// ---- where the headings stand, what a typed overview is, a total at the end of each line

const COLUMNS: [&str; 5] = ["B", "C", "D", "E", "F"];

/// A block of columns: headings in `top`, one line each below them, the totals under the lines.
fn block(top: u32, heading: &str, amounts: [&str; 5]) -> Vec<String> {
    let mut cells = Vec::new();
    for (i, column) in COLUMNS.iter().enumerate() {
        let line = top + 1 + i as u32;
        let total = top + 6;
        cells.push(words(&format!("{column}{top}"), &format!("{heading}{i}")));
        cells.push(number(&format!("{column}{line}"), amounts[i]));
        cells.push(formula(&format!("{column}{total}"), &format!("SUM({column}{}:{column}{})", top + 1, top + 5), amounts[i]));
    }
    cells
}

fn headings_and_rows(sheet: &Sheet) -> Vec<(String, i64)> {
    sheet.rows.iter().map(|r| (r.heading.clone(), r.amount.cents())).collect()
}

/// The heading of a column is the one over its own lines, never what stands under its total.
#[test]
fn two_blocks_one_over_the_other_each_have_their_own_headings() {
    let mut cells = block(1, "TOP", AMOUNTS);
    cells.extend(block(9, "LOW", ["11", "21", "31", "41", "51"]));
    let (outcome, sheet) = only(cells);
    assert_eq!((outcome, sheet.shape, sheet.rows.len()), (Outcome::Past, Shape::Columns, 10));
    let got = headings_and_rows(&sheet);
    let upper: Vec<_> = (0..5).map(|i| (format!("TOP{i}"), 1_000 * (i + 1))).collect();
    let lower: Vec<_> = (0..5).map(|i| (format!("LOW{i}"), 1_000 * (i + 1) + 100)).collect();
    assert_eq!(got, [upper, lower].concat());
    let totals: Vec<_> = sheet.totals.iter().map(|t| t.heading.clone()).collect();
    assert_eq!(totals[..5], ["TOP0", "TOP1", "TOP2", "TOP3", "TOP4"]);
}

/// A note under the totals is never a category.
#[test]
fn a_note_under_the_totals_is_no_heading() {
    let mut cells = block(1, "H", AMOUNTS);
    cells.extend(COLUMNS.iter().map(|c| words(&format!("{c}8"), "checked")));
    let (_, sheet) = only(cells);
    assert_eq!(sheet.shape, Shape::Columns);
    let got: Vec<_> = sheet.rows.iter().map(|r| r.heading.as_str()).collect();
    assert_eq!(got, ["H0", "H1", "H2", "H3", "H4"]);
    // With nothing over the lines, what stands directly under the totals is all there is.
    let mut cells = block(2, "H", AMOUNTS);
    cells.retain(|c| !c.contains("t=\"inlineStr\""));
    cells.extend(COLUMNS.iter().map(|c| words(&format!("{c}9"), "checked")));
    let (_, sheet) = only(cells);
    assert!(sheet.rows.iter().all(|r| r.heading == "checked"), "the only words there are");
}

/// The usual layout: headings at the top, the totals at the bottom, nothing under them.
#[test]
fn headings_at_the_top_with_totals_at_the_bottom_are_read() {
    let (outcome, sheet) = only(block(1, "H", AMOUNTS));
    assert_eq!((outcome, sheet.shape, sheet.rows.len()), (Outcome::Past, Shape::Columns, 5));
    assert_eq!(headings_and_rows(&sheet)[0], ("H0".to_owned(), 1_000));
    // Two cells over the first line, not three.
    let far = |row: u32| {
        let mut cells = block(3, "H", AMOUNTS);
        cells.retain(|c| !c.contains("t=\"inlineStr\""));
        cells.extend(COLUMNS.iter().map(|c| words(&format!("{c}{row}"), "far")));
        only(cells).1
    };
    assert!(far(2).rows.iter().all(|r| r.heading == "far"));
    assert_eq!(far(1).shape, Shape::NoTotals, "three cells over is no heading");
}

/// The totals in the very first row, the headings under them and the lines under those: the layout of
/// a long list that is added to at its end. The sums run far past the last line.
#[test]
fn headings_between_the_totals_on_top_and_the_lines_are_read() {
    let mut cells = Vec::new();
    for (i, column) in COLUMNS.iter().enumerate() {
        cells.push(formula(&format!("{column}1"), &format!("SUM({column}3:{column}900)"), &format!("{}", 10 * (i + 1))));
        cells.push(words(&format!("{column}2"), &format!("H{i}")));
        cells.push(number(&format!("{column}{}", i + 3), &format!("{}", 10 * (i + 1))));
    }
    let (outcome, sheet) = only(cells);
    assert_eq!((outcome, sheet.shape, sheet.rows.len()), (Outcome::Past, Shape::Columns, 5));
    assert_eq!(headings_and_rows(&sheet)[0], ("H0".to_owned(), 1_000));
    assert_eq!(headings_and_rows(&sheet)[4], ("H4".to_owned(), 5_000));
}

/// The generator's own plans: headings at the top only, a note under the totals.
#[test]
fn headings_of_the_generator_at_the_top_or_under_a_note() {
    for traits in [[BookTrait::HeadingsOnTop], [BookTrait::NoteUnder]] {
        for names in [Names::Left, Names::Right] {
            for seed in 0..3 {
                let mut p = plan(vec![sheet("Pots", columns(pots(), Place::Below, names))]);
                (p.seed, p.traits) = (seed, traits.to_vec());
                let book = equals_the_truth(&make(&p), &format!("{traits:?} {seed}"));
                assert_eq!(book.sheets[0].shape, Shape::Columns);
            }
        }
    }
}

/// A sheet's title does not take in the words that only name its total: `Pottery supplies`, then
/// `Total:` beside a number.
#[test]
fn a_title_does_not_take_the_words_of_its_total() {
    for seed in 0..3 {
        let one = SheetKind::Lines { total: Place::Below, title: Some("Pottery supplies".into()), rows: lines_of_two() };
        let mut p = plan(vec![sheet("Pots", one)]);
        (p.seed, p.traits) = (seed, vec![BookTrait::TitleTotal]);
        let book = equals_the_truth(&make(&p), &format!("seed {seed}"));
        assert_eq!(book.sheets[0].shape, Shape::Lines);
        assert_eq!(book.sheets[0].rows[0].heading, "Pottery supplies");
    }
}

/// A overview typed by hand has a line for each month and the sums of its columns, which are the totals
/// of other sheets: it repeats them, and lists no payment.
#[test]
fn a_typed_overview_of_other_sheets_lists_no_payments() {
    let month = |at: &str, value: &str| number(at, value);
    let mut overview = Vec::new();
    for (i, column) in COLUMNS.iter().enumerate() {
        overview.push(words(&format!("{column}1"), &format!("Cat{i}")));
        for line in 2..=9u32 {
            overview.push(month(&format!("{column}{line}"), &format!("{}", 10 * (i as u32 + 1) + line)));
        }
        let total: u32 = (2..=9).map(|line| 10 * (i as u32 + 1) + line).sum();
        overview.push(formula(&format!("{column}10"), &format!("SUM({column}2:{column}9)"), &total.to_string()));
        // The headings stand under the totals as well, as in the sheets of the report.
        overview.push(words(&format!("{column}11"), &format!("Cat{i}")));
    }
    // One sheet for each category with its total, as they stand in the file.
    let of = |i: usize| -> Vec<String> {
        let total: u32 = (2..=9).map(|line| 10 * (i as u32 + 1) + line).sum();
        let mut cells: Vec<String> = (2..=9u32).map(|l| number(&format!("B{l}"), &format!("{}", 10 * (i as u32 + 1) + l))).collect();
        cells.push(formula("B10", "SUM(B2:B9)", &total.to_string()));
        cells
    };
    let sheets: Vec<(String, Vec<String>)> = std::iter::once(("Overview".to_owned(), overview.clone()))
        .chain((0..5).map(|i| (format!("Cat{i}"), of(i))))
        .collect();
    let borrowed: Vec<(&str, Vec<String>)> = sheets.iter().map(|(n, c)| (n.as_str(), c.clone())).collect();
    let book = read(&workbook(&borrowed)).unwrap();
    assert_eq!((book.sheets[0].shape, book.sheets[0].rows.len()), (Shape::Summary, 0));
    // The same sheet beside one other sheet that has one of its totals is no overview.
    let two = read(&workbook(&borrowed[..2])).unwrap();
    assert_eq!(two.sheets[0].shape, Shape::Columns);
    assert_eq!(two.sheets[0].rows.len(), 8);
}

/// Lines of payments with a total at the end of each line, and totals of the columns too: rows.
fn listed(lines: u32, line_total: impl Fn(u32, i64) -> String) -> Vec<String> {
    let mut cells = Vec::new();
    let mut totals = [0i64; 5];
    for line in 0..lines {
        let (row, column) = (line + 2, line as usize % 5);
        let amount = 100 + i64::from(line);
        totals[column] += amount;
        cells.push(number(&format!("{}{row}", COLUMNS[column]), &amount.to_string()));
        cells.push(formula(&format!("G{row}"), &format!("SUM(B{row}:F{row})"), &line_total(row, amount)));
    }
    let last = lines + 1;
    for (i, column) in COLUMNS.iter().enumerate() {
        cells.push(words(&format!("{column}1"), &format!("H{i}")));
        cells.push(formula(&format!("{column}{}", last + 1), &format!("SUM({column}2:{column}{last})"), &totals[i].to_string()));
    }
    cells
}

#[test]
fn a_total_at_the_end_of_each_line_does_not_make_a_summary() {
    let (outcome, sheet) = only(listed(12, |_, amount| amount.to_string()));
    assert_eq!((outcome, sheet.shape, sheet.rows.len()), (Outcome::Past, Shape::Columns, 12));
    assert!(sheet.rows.iter().all(|r| r.sort == Sort::Payment));
    // A total that is not the sum of its line is no proof: a copy of other sheets is still a copy.
    let (_, sheet) = only(listed(12, |_, _| "1".to_owned()));
    assert_eq!((sheet.shape, sheet.rows.len()), (Shape::Summary, 0));
    // Nor where the columns have no totals.
    let mut no_columns = listed(12, |_, amount| amount.to_string());
    no_columns.retain(|c| !c.contains("r=\"B14\"") && !c.contains("r=\"C14\"") && !c.contains("r=\"D14\""));
    assert_eq!(only(no_columns).1.shape, Shape::Summary);
}

/// A hidden sheet is not used, so it changes nothing on the sheets that are.
#[test]
fn a_hidden_sheet_changes_nothing_on_the_others() {
    let visible = five(AMOUNTS, AMOUNTS);
    let copy: Vec<String> = ["B", "C", "D", "E", "F"]
        .iter()
        .zip(AMOUNTS)
        .flat_map(|(c, a)| [number(&format!("{c}2"), a), formula(&format!("{c}7"), &format!("SUM({c}2:{c}6)"), a)])
        .collect();
    let book = read(&hiding(&[("S", visible), ("T", copy)], &[1])).unwrap();
    assert_eq!((book.sheets[0].shape, book.sheets[0].rows.len(), book.sheets[1].shape), (Shape::Columns, 5, Shape::Hidden));
    // A hidden sheet with the title of a sheet that is used takes nothing from it.
    let kilns = |hidden| {
        let one = SheetKind::Lines { total: Place::Below, title: Some("Kilns".into()), rows: lines_of_two() };
        let mut hide = sheet("Old", one.clone());
        hide.hidden = hidden;
        plan(vec![sheet("One", one), hide])
    };
    equals_the_truth(&make(&kilns(true)), "a hidden sheet of the same title");
    let book = equals_the_truth(&make(&kilns(false)), "the same title twice");
    assert_eq!(book.sheets[0].rows[0].heading, "One", "two sheets of one title: each its name");
}

fn lines_of_two() -> Vec<RowPlan<Times>> {
    (0..4)
        .map(|i| RowPlan { name: Some(format!("Ox {i}")), day: DayPlan::None, paid_with: None, amount: Times { price: 6_100 + i, times: 200 } })
        .collect()
}

/// A sum of many areas is no sum: it is heavy and no spreadsheet program takes it.
#[test]
fn one_sum_of_many_areas_costs_nothing() {
    let mut cells = five(AMOUNTS, AMOUNTS);
    cells.extend((1..=1_000).map(|r| number(&format!("A{r}"), "1")));
    // 900 areas of 1,000 cells each, in one sum, and as many joined by plus signs.
    cells.push(formula("J1", &format!("SUM({})", vec!["A1:A1000"; 900].join(",")), "900000"));
    cells.push(formula("J2", &vec!["A1"; 2_000].join("+"), "2000"));
    let mut work = Work::default();
    let book = read_counted(&workbook(&[("S", cells)]), &mut work).unwrap();
    assert_eq!(book.sheets[0].shape, Shape::Columns);
    // The five column sums of 5 cells, and nothing for the two that are no sums.
    assert!(work.added < 100, "{}", work.added);
    // 255 areas are a sum, 256 are not.
    for (areas, is) in [(255, 255 * 1_000), (256, 0)] {
        let mut cells = vec![formula("B1", &format!("SUM({})", vec!["A1:A1000"; areas].join(",")), &is.to_string())];
        cells.extend((1..=1_000).map(|r| number(&format!("A{r}"), "1")));
        let mut work = Work::default();
        read_counted(&workbook(&[("S", cells)]), &mut work).unwrap();
        assert_eq!(work.added > 0, areas == 255, "{areas} areas: {}", work.added);
    }
}
