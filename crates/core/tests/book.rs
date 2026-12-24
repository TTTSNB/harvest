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
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut put = |name: &str, body: String| {
        zip.start_file(name, SimpleFileOptions::default()).expect("a part");
        zip.write_all(body.as_bytes()).expect("memory");
    };
    let (mut listed, mut relations) = (String::new(), String::new());
    for (i, (name, cells)) in sheets.iter().enumerate() {
        let n = i + 1;
        listed += &format!("<sheet name=\"{name}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>");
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
