//! Opening a workbook: cells exactly as in the file, and limits that stand before the memory is taken.
//! Every file here is invented.
use harvest_core::{
    money::Money,
    read::{
        book::{cell, open, Book, BookError, Cell, Grid, Outcome, PastRow, Shape, Sheet, Sort, Total, Value, Work},
        Date,
    },
    rows::Region,
};
use harvest_synth::{
    table::{make_table, TablePlan, TableShape},
    workbook::{make, BookFlaw, BookPlan},
};
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

type Parts = Vec<(String, Vec<u8>)>;

fn worksheet(data: &str) -> String {
    format!("<worksheet xmlns=\"{MAIN}\"><sheetData>{data}</sheetData></worksheet>")
}

/// A workbook of these sheets: name, state and the rows.
fn parts(sheets: &[(&str, &str, &str)], d1904: bool) -> Parts {
    let mut listed = String::new();
    let mut relations = String::new();
    let mut out: Parts = Vec::new();
    for (i, (name, state, data)) in sheets.iter().enumerate() {
        let n = i + 1;
        listed += &format!("<sheet name=\"{name}\" sheetId=\"{n}\" state=\"{state}\" r:id=\"rId{n}\"/>");
        relations += &format!("<Relationship Id=\"rId{n}\" Type=\"{REL}/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>");
        out.push((format!("xl/worksheets/sheet{n}.xml"), worksheet(data).into_bytes()));
    }
    let date = if d1904 { "<workbookPr date1904=\"1\"/>" } else { "" };
    let mut put = |name: &str, body: String| out.push((name.to_owned(), body.into_bytes()));
    put("_rels/.rels", format!("<Relationships><Relationship Id=\"r\" Type=\"{REL}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"));
    put("xl/workbook.xml", format!("<workbook xmlns=\"{MAIN}\" xmlns:r=\"{REL}\">{date}<sheets>{listed}</sheets></workbook>"));
    put("xl/_rels/workbook.xml.rels", format!("<Relationships>{relations}</Relationships>"));
    // Style 1 is a date, style 2 a time of day, style 3 a duration.
    put("xl/styles.xml", format!("<styleSheet xmlns=\"{MAIN}\"><numFmts><numFmt numFmtId=\"164\" formatCode=\"[h]:mm\"/></numFmts><cellXfs><xf/><xf numFmtId=\"14\"/><xf numFmtId=\"20\"/><xf numFmtId=\"164\"/></cellXfs></styleSheet>"));
    out
}

fn one(data: &str) -> Parts {
    parts(&[("One", "visible", data)], false)
}

fn zip_of(parts: &Parts) -> Vec<u8> {
    zipped(parts, CompressionMethod::Deflated)
}

fn zipped(parts: &Parts, method: CompressionMethod) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(method);
    for (name, data) in parts {
        zip.start_file(name.as_str(), options).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The parts with `name` added, or put in its place.
fn with(mut parts: Parts, name: &str, body: impl Into<Vec<u8>>) -> Parts {
    parts.retain(|p| p.0 != name);
    parts.push((name.to_owned(), body.into()));
    parts
}

fn tried(bytes: &[u8]) -> (Result<Vec<Grid>, BookError>, Work) {
    let mut work = Work::default();
    let result = open(bytes, &mut work);
    (result, work)
}

fn grids(bytes: &[u8]) -> Vec<Grid> {
    tried(bytes).0.expect("it reads")
}

fn at(grid: &Grid, column: u32, row: u32) -> Option<&Cell> {
    grid.cells.iter().find(|c| (c.column, c.row) == (column, row))
}

/// The value and the text of each cell of the first row, by column.
fn first_row(data: &str, d1904: bool) -> Vec<(u32, Value, String)> {
    let grid = grids(&zip_of(&parts(&[("One", "visible", data)], d1904))).remove(0);
    grid.cells.iter().map(|c| (c.column, c.value, c.text.clone())).collect()
}

fn money(cents: i64, rough: bool, number: f64) -> Value {
    Value::Money { cents: Money::from_cents(cents), rough, number }
}

fn day(year: i32, month: u8, day: u8) -> Value {
    Value::Day(Date { year, month, day })
}

fn words(text: &str) -> String {
    format!("<c t=\"inlineStr\"><is><t>{text}</t></is></c>")
}

#[test]
fn cells_by_hand() {
    let row = "<row r=\"1\"><c r=\"A1\"><v>64.069999999999993</v></c><c><v>7.345</v></c><c><v>-7.345</v></c>\
               <c><v>13.4</v></c><c><v>5</v></c><c><v>-0.5</v></c><c><v>0.1</v></c><c><v>1.005</v></c>\
               <c><v>3.4499999999999997</v></c><c><v>24.974999999999998</v></c><c><v>-2.8749999999999996</v></c>\
               <c><v>434.99999999999994</v></c><c><v>0.005</v></c></row>";
    let expected = [
        (6407, false, 64.07, "64.07"),
        (735, true, 7.345, "7.345"),
        (-735, true, -7.345, "-7.345"),
        (1340, false, 13.4, "13.40"),
        (500, false, 5.0, "5"),
        (-50, false, -0.5, "-0.50"),
        (10, false, 0.1, "0.10"),
        (101, true, 1.005, "1.005"),
        // Seventeen digits are stored, fifteen are shown: 1.15 times 2.5 is 2.875.
        (345, false, 3.4499999999999997, "3.45"),
        (2498, true, 24.974999999999998, "24.974999999999998"),
        (-288, true, -2.8749999999999996, "-2.8749999999999996"),
        (43_500, false, 434.99999999999994, "435"),
        (1, true, 0.005, "0.005"),
    ];
    let expected: Vec<_> = (1..).zip(expected).map(|(column, e)| (column, money(e.0, e.1, e.2), e.3.to_owned())).collect();
    assert_eq!(first_row(row, false), expected);

    // Both calendars give one day.
    let dated = |number: u32| format!("<row><c s=\"1\"><v>{number}</v></c></row>");
    let march = vec![(1, day(2024, 3, 4), "2024-03-04".to_owned())];
    assert_eq!(first_row(&dated(45_355), false), march);
    assert_eq!(first_row(&dated(43_893), true), march);

    let serials = "<row><c s=\"1\"><v>60</v></c><c s=\"1\"><v>61</v></c><c s=\"1\"><v>45355.75</v></c></row>";
    let days: Vec<_> = first_row(serials, false).into_iter().map(|c| c.1).collect();
    assert_eq!(days, [Value::Words, day(1900, 3, 1), day(2024, 3, 4)]);

    let texts = ["3/4/25", "2025-03-04", "03/04/2025", "monthly", "3/4/2025", "2/30/25", "13/1/25", "2025-3-4", "3/4/25/1", "+3/4/25", "20x5-03-04"];
    let cells: String = texts.iter().map(|t| words(t)).collect();
    let got = first_row(&format!("<row>{cells}</row>"), false);
    let march = day(2025, 3, 4);
    let values = [march, march, march].into_iter().chain([Value::Words; 8]);
    let expected: Vec<_> = (1..).zip(values).zip(texts).map(|((c, v), t)| (c, v, t.to_owned())).collect();
    assert_eq!(got, expected);

    // Every other kind of cell.
    let row = "<row><c><f>1+1</f></c><c t=\"e\"><v>#REF!</v></c><c t=\"b\"><v>1</v></c><c t=\"b\"><v>0</v></c>\
               <c t=\"d\"><v>2025-03-04T10:00:00</v></c><c t=\"d\"><v>soon</v></c><c s=\"2\"><v>0.5</v></c>\
               <c s=\"3\"><v>2</v></c><c><v>10000000000000</v></c><c s=\"1\"><v>3000000</v></c>\
               <c t=\"str\"><v> </v></c><c/><c s=\"1\"/><c t=\"str\"><f>A1</f><v>made</v></c></row>";
    let expected = [
        (1, Value::Nothing, ""),
        (3, Value::Words, "TRUE"),
        (4, Value::Words, "FALSE"),
        (5, day(2025, 3, 4), "2025-03-04T10:00:00"),
        (6, Value::Words, "soon"),
        (7, Value::Words, "0.50"),
        (8, Value::Words, "2"),
        (9, Value::Words, "10000000000000"),
        (10, Value::Words, "3000000"),
        (14, Value::Words, "made"),
    ];
    assert_eq!(first_row(row, false), expected.map(|(c, v, t)| (c, v, t.to_owned())));
}

#[test]
fn a_cell_has_an_exact_place() {
    let rows = format!("<row r=\"7\"><c r=\"C7\"><v>1</v></c>{}</row><row><c><f>SUM(C7:C7)</f><v>1</v></c></row>", words("x"));
    let bytes = zip_of(&parts(&[("One", "visible", ""), ("Two", "hidden", &rows), ("Three", "veryHidden", "")], false));
    let all = grids(&bytes);
    let seen: Vec<_> = all.iter().map(|g| (g.number, g.name.as_str(), g.hidden, g.cells.len())).collect();
    assert_eq!(seen, [(1, "One", false, 0), (2, "Two", true, 3), (3, "Three", true, 0)]);
    let region = Region { page: 2, left: 4, top: 7, right: 5, bottom: 8 };
    assert_eq!(at(&all[1], 4, 7).map(|c| c.region(2)), Some(region));
    assert_eq!(at(&all[1], 1, 8).and_then(|c| c.formula.as_deref()), Some("SUM(C7:C7)"));

    let place = |page, left, top| Region { page, left, top, right: left + 1, bottom: top + 1 };
    assert_eq!(cell(&bytes, &region), Ok(Some("x".to_owned())));
    assert_eq!(cell(&bytes, &place(2, 3, 7)), Ok(Some("1".to_owned())));
    assert_eq!(cell(&bytes, &place(2, 9, 9)), Ok(None));
    assert_eq!(cell(&bytes, &place(9, 1, 1)), Ok(None));
    // A formula without a result has no text.
    let empty = zip_of(&one("<row><c><f>1+1</f></c></row>"));
    assert_eq!(cell(&empty, &place(1, 1, 1)), Ok(None));
    assert_eq!(cell(b"not a workbook", &region), Err(BookError::Damaged));
}

#[test]
fn shared_formulas_are_written_out_for_each_cell() {
    let data = "<row r=\"1\"><c r=\"A1\"><f t=\"shared\" ref=\"A1:C1\" si=\"0\">SUM(A2:A9)</f><v>1</v></c>\
                <c r=\"B1\"><f t=\"shared\" si=\"0\"/><v>1</v></c><c r=\"C1\"><f t=\"shared\" si=\"0\"/><v>1</v></c></row>\
                <row r=\"2\"><c r=\"E2\"><f t=\"shared\" ref=\"E2:E3\" si=\"1\">C2*$D2</f><v>1</v></c></row>\
                <row r=\"3\"><c r=\"E3\"><f t=\"shared\" si=\"1\"/><v>1</v></c><c r=\"F3\"><f t=\"shared\" si=\"7\"/><v>1</v></c>\
                <c r=\"G3\"><f t=\"array\" ref=\"G3:H3\">A1:B1</f><v>1</v></c><c r=\"H3\"><v>1</v></c><c r=\"I3\"><f></f><v>1</v></c></row>";
    let grid = grids(&zip_of(&one(data))).remove(0);
    let formulas: Vec<_> = grid.cells.iter().map(|c| c.formula.as_deref()).collect();
    let expected = [Some("SUM(A2:A9)"), Some("SUM(B2:B9)"), Some("SUM(C2:C9)"), Some("C2*$D2"), Some("C3*$D3"), None, Some("A1:B1"), None, None];
    assert_eq!(formulas, expected);
}

#[test]
fn a_written_out_text_is_counted_before_and_after_it_is_made() {
    // 6,249 cells of one text of 8,000 characters leave 8,000 of the total.
    let full = format!("LEN(\"{}\")", "a".repeat(7_993));
    assert_eq!(full.len(), 8_000);
    let mut rows = format!("<row r=\"1\"><c><f t=\"shared\" ref=\"A1:A6249\" si=\"0\">{full}</f></c></row>");
    rows += &"<row><c><f t=\"shared\" si=\"0\"/></c></row>".repeat(6_248);
    // A second text of `length` characters on a first cell and on one far below, where its twenty
    // references are written out longer.
    let second = |length: usize| {
        let refs = "A1+".repeat(20);
        let text = format!("{refs}LEN(\"{}\")", "a".repeat(length - refs.len() - 7));
        assert_eq!(text.len(), length);
        format!(
            "{rows}<row r=\"6250\"><c><f t=\"shared\" ref=\"A6250:A500000\" si=\"1\">{}</f></c></row>\
             <row r=\"500000\"><c><f t=\"shared\" si=\"1\"/></c></row>",
            text.replace('"', "&quot;")
        )
    };
    let prior = 6_249 * 8_000;
    // No room for the text as it stands: it is never written out, and only its length is added.
    let (result, work) = tried(&zip_of(&one(&second(4_001))));
    assert_eq!((result.err(), work.formula_chars), (Some(BookError::TooLarge), prior + 2 * 4_001));
    // Room for the text as it stands, and not for what it grows to.
    let (result, work) = tried(&zip_of(&one(&second(3_990))));
    assert_eq!(result.err(), Some(BookError::TooLarge));
    assert!(work.formula_chars > 50_000_000 && work.formula_chars < 50_000_200, "{work:?}");
    let (result, work) = tried(&zip_of(&one(&second(3_800))));
    assert!(result.is_ok() && work.formula_chars > prior + 2 * 3_800, "{work:?}");
}

#[test]
fn an_index_used_twice_and_a_shift_off_the_sheet() {
    let first = |at: &str, index: u32, text: &str| format!("<c r=\"{at}\"><f t=\"shared\" ref=\"{at}\" si=\"{index}\">{text}</f></c>");
    let next = |at: &str, index: u32| format!("<c r=\"{at}\"><f t=\"shared\" si=\"{index}\"/><v>1</v></c>");
    let formulas = |cells: &[String]| {
        let grid = grids(&zip_of(&one(&format!("<row>{}</row>", cells.concat())))).remove(0);
        grid.cells.into_iter().map(|c| (c.column, c.row, c.formula)).collect::<Vec<_>>()
    };
    let got = |column, row, text: Option<&str>| (column, row, text.map(str::to_owned));
    // The first cell of an index holds: a second one keeps its own text and gives it to no other.
    let twice = [first("B1", 0, "A1"), first("C1", 0, "Z9"), next("D1", 0)];
    assert_eq!(formulas(&twice), [got(2, 1, Some("A1")), got(3, 1, Some("Z9")), got(4, 1, Some("C1"))]);
    // A reference that would leave the sheet makes it no formula; the value stays.
    let edges = [
        first("B2", 0, "a1+$A$1"),
        next("B1", 0),
        next("A2", 0),
        next("B3", 0),
        first("C5", 1, "SUM(A1:B2)"),
        next("C4", 1),
        first("D6", 2, "XFD1048576"),
        next("D7", 2),
        next("E6", 2),
    ];
    let expected = [
        got(2, 2, Some("a1+$A$1")),
        got(2, 1, None),
        got(1, 2, None),
        got(2, 3, Some("A2+$A$1")),
        got(3, 5, Some("SUM(A1:B2)")),
        got(3, 4, None),
        got(4, 6, Some("XFD1048576")),
        got(4, 7, None),
        got(5, 6, None),
    ];
    assert_eq!(formulas(&edges), expected);
    // Half a sheet and more from its first cell is no formula either.
    let far = [first("A1", 0, "A1"), next("A524290", 0), next("XFD1", 0), next("A524289", 0)];
    let texts: Vec<_> = formulas(&far).into_iter().map(|c| c.2).collect();
    assert_eq!(texts, [Some("A1".to_owned()), None, None, Some("A524289".to_owned())]);
    // Another sheet is named after writing out too, whatever its name has become.
    let linked = [first("A1", 0, "Q1!B2"), next("A2", 0)];
    assert!(formulas(&linked).iter().all(|c| c.2.as_deref().is_some_and(|f| f.contains('!'))));
}

/// The workbook the generator makes with this flaw.
fn flawed(flaw: BookFlaw) -> Vec<u8> {
    make(&BookPlan { flaws: vec![flaw], ..BookPlan::seeded(5, 2024) }).bytes
}

#[test]
fn each_flaw_has_its_error() {
    use BookError as E;
    use BookFlaw as F;
    let expected = [
        (F::OldForm, E::Old),
        (F::Password, E::Old),
        (F::CutFile, E::Damaged),
        (F::PartTwice, E::Damaged),
        (F::NoWorkbookPart, E::Damaged),
        (F::SizesLie, E::TooLarge),
        (F::UnpacksTooLarge, E::TooLarge),
        (F::TooManyCells, E::TooLarge),
        (F::LongCell, E::TooLarge),
        (F::WideShared, E::TooLarge),
        (F::ManyFormulas, E::TooLarge),
        (F::SharedPart, E::Damaged),
        (F::ResavedExport, E::Resaved),
    ];
    for (flaw, error) in expected {
        assert_eq!(tried(&flawed(flaw)).0.err(), Some(error), "{flaw:?}");
    }
    // Unpacking stops within one buffer of the limit, and the library never sees the file. A part
    // that claims less than it holds is stopped sooner, at its claim.
    let work = tried(&flawed(F::UnpacksTooLarge)).1;
    assert!(work.unpacked > 50_000_000 && work.unpacked <= 50_000_000 + 65_536, "{work:?}");
    assert!(!work.handed_over);
    let work = tried(&flawed(F::SizesLie)).1;
    assert!(work.unpacked < 200_000 && !work.handed_over, "{work:?}");
    let work = tried(&flawed(F::TooManyCells)).1;
    assert_eq!(work.content, 300_001, "{work:?}");
    let work = tried(&flawed(F::WideShared)).1;
    assert!(work.formula_chars > 50_000_000 && work.formula_chars <= 50_008_192, "{work:?}");

    // Every formula text kept counts toward one total, and it stops within one formula of it.
    let work = tried(&flawed(F::ManyFormulas)).1;
    assert!(work.formula_chars > 50_000_000 && work.formula_chars <= 50_008_192, "{work:?}");
    let work = tried(&flawed(F::SharedPart)).1;
    assert_eq!(work.cells, 0, "{work:?}");

    let (far, work) = tried(&flawed(F::FarCorner));
    let far = far.expect("two cells at opposite corners read");
    assert_eq!((work.cells, work.content), (2, 2));
    let places: Vec<_> = far[0].cells.iter().map(|c| (c.column, c.row)).collect();
    assert_eq!(places, [(1, 1), (16_384, 1_048_576)]);
    // No error here: the sums are for the reader of shapes to count.
    for flaw in [F::WideSums, F::TotalWrong, F::NoResults, F::ErrorCells] {
        assert!(tried(&flawed(flaw)).0.is_ok(), "{flaw:?}");
    }
}

#[test]
fn the_cells_of_a_made_workbook_read_as_planned() {
    for seed in 0..6 {
        let made = make(&BookPlan::seeded(seed, 2024));
        let all = grids(&made.bytes);
        for (place, text) in &made.cells {
            let found = at(&all[place.page as usize - 1], place.left, place.top);
            assert_eq!(found.map(|c| c.text.as_str()), Some(text.as_str()), "seed {seed} {place:?}");
        }
        assert_eq!(all.iter().filter(|g| g.hidden).count(), 1, "seed {seed}");
    }
}

/// The rows of a table as the cells of a spreadsheet.
fn as_sheet(cells: &[Vec<String>]) -> String {
    let escaped = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let row = |r: &Vec<String>| format!("<row>{}</row>", r.iter().map(|c| words(&escaped(c))).collect::<String>());
    cells.iter().map(row).collect()
}

#[test]
fn an_export_saved_as_a_workbook_is_told() {
    use TableShape as S;
    for shape in [S::BankList, S::CardList, S::AppMonth(19), S::AppRunning(41), S::AppList, S::PayList] {
        let made = make_table(&TablePlan { shape, seed: 3, lines: 30, traits: vec![], flaws: vec![] });
        let bytes = zip_of(&one(&as_sheet(&made.truth.cells)));
        assert_eq!(tried(&bytes).0.err(), Some(BookError::Resaved), "{shape:?}");
        // Only the first sheet counts.
        let second = as_sheet(&made.truth.cells);
        let bytes = zip_of(&parts(&[("Costs", "visible", ""), ("List", "visible", &second)], false));
        assert!(tried(&bytes).0.is_ok(), "{shape:?}");
    }
    // Only the first bytes are asked, however long the first rows are.
    let long = format!("<row>{}</row>", words(&"a".repeat(32_000))).repeat(4);
    assert!(tried(&zip_of(&one(&long))).0.is_ok());
    // A comma or a quote in a cell does not make two headings of one.
    let bytes = zip_of(&one(&as_sheet(&[vec!["Date,Description,Amount,Running Bal.".into(), "a \"b\"".into()]])));
    assert!(tried(&bytes).0.is_ok());
}

/// Refused by the walk, before the library was given the file.
fn stopped(parts: &Parts, error: BookError, what: &str) {
    let (result, work) = tried(&zip_of(parts));
    assert_eq!(result.err(), Some(error), "{what}");
    assert!(!work.handed_over, "{what}: {work:?}");
}

#[test]
fn what_opening_reads_is_counted_first() {
    use BookError as E;
    let base = || one("");
    // The limit itself passes; one more does not. The part's name does not matter.
    let floods = [
        ("si", 300_000),
        ("xf", 65_490),
        ("font", 65_536),
        ("x:fill", 65_536),
        ("border", 65_536),
        ("name", 65_536),
        ("numFmt", 4_096),
        ("definedName", 65_536),
    ];
    for (tag, limit) in floods {
        let flood = |n: usize| with(base(), "xl/any.bin", format!("<a>{}</a>", format!("<{tag}/>").repeat(n)));
        assert!(tried(&zip_of(&flood(limit - 4))).1.handed_over, "{tag}");
        stopped(&flood(limit + 1), E::TooLarge, tag);
    }
    // The styles of cells and the named styles they start from are counted apart.
    let styles = |named: usize, cell: usize| {
        let (named, cell) = ("<xf/>".repeat(named), "<xf/>".repeat(cell));
        let body = format!("<styleSheet><cellStyleXfs>{named}</cellStyleXfs><x:cellXfs>{cell}</x:cellXfs></styleSheet>");
        with(base(), "xl/styles.xml", body)
    };
    assert!(tried(&zip_of(&styles(65_490, 65_490))).0.is_ok());
    stopped(&styles(65_491, 0), E::TooLarge, "named styles");
    stopped(&styles(0, 65_491), E::TooLarge, "cell styles");
    let relations = "<Relationship/>".repeat(65_537);
    stopped(&with(base(), "xl/x.rels", relations), E::TooLarge, "relationships");
    let sheets: Vec<_> = (0..61).map(|i| format!("S{i}")).collect();
    let sheets: Vec<_> = sheets.iter().map(|n| (n.as_str(), "visible", "")).collect();
    stopped(&parts(&sheets, false), E::TooLarge, "61 sheets");
    assert_eq!(grids(&zip_of(&parts(&sheets[..60], false))).len(), 60);

    // What is copied many times is short.
    for (tag, limit) in [("numFmt", 1_024), ("name", 1_024), ("sheet", 4_096), ("Relationship", 8_192)] {
        let long = |quoted: &str| format!("<{tag} a=\"{quoted}{}\"/>", "x".repeat(limit));
        stopped(&with(base(), "xl/long.xml", long("")), E::TooLarge, tag);
        // A sign that ends a tag does not end it between quotes.
        stopped(&with(base(), "xl/long.xml", long(">")), E::TooLarge, tag);
        let short = format!("<{tag} a='{}'/>", "x".repeat(limit - 20));
        assert!(tried(&zip_of(&with(base(), "xl/long.xml", short))).1.handed_over, "{tag}");
    }
    // A tag that never ends is no concern of the walk.
    assert!(tried(&zip_of(&with(base(), "xl/open.xml", "<name"))).1.handed_over);

}

#[test]
fn only_utf8_of_the_parts_the_library_reads() {
    // Another encoding would hide tags from the count.
    let utf16: Vec<u8> = "<a/>".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let marked: Vec<u8> = [vec![0xFF, 0xFE], utf16.clone()].concat();
    let big: Vec<u8> = "<a/>".encode_utf16().flat_map(u16::to_be_bytes).collect();
    let mut others = vec![utf16, marked, big, vec![0xFE, 0xFF, 0, 0]];
    for declared in ["<?xml version=\"1.0\" encoding=\"ISO-2022-JP\"?>", "<a/><?xml encoding = 'gbk' ?>", "<?xml encoding=utf-8?>", "<?xml version=\"1.0\""] {
        others.push(declared.into());
    }
    let read = ["_rels/.rels", "xl/workbook.xml", "xl/_rels/workbook.xml.rels", "xl/styles.xml", "xl/sharedStrings.xml", "xl/theme/theme1.xml", "xl/worksheets/sheet1.xml"];
    for body in &others {
        for part in read {
            let (result, work) = tried(&zip_of(&with(one(""), part, body.clone())));
            assert_eq!((result.err(), work.cells), (Some(BookError::Damaged), 0), "{part} {body:?}");
        }
        // A part the library never opens, such as a picture, may be written as it likes.
        assert!(tried(&zip_of(&with(one(""), "xl/media/drawing.svg", body.clone()))).0.is_ok(), "{body:?}");
    }
    for declared in ["<?xml version=\"1.0\" encoding=\"utf-8\"?>", "<?xml version='1.0' encoding = 'UTF-8' ?>", "<?xml version=\"1.0\"?>", "<?xml-stylesheet a?>"] {
        let body = format!("{declared}<styleSheet></styleSheet>");
        assert!(tried(&zip_of(&with(one(""), "xl/styles.xml", body))).0.is_ok(), "{declared}");
    }
}

#[test]
fn two_sheets_never_read_one_part() {
    // Sheet 2 is led to the part of sheet 1: by the same id, or by another one with a target that
    // the library takes for the same.
    let cells = "<row><c><v>1</v></c></row>";
    let led = |from: &str, to: &str, part: &str| {
        let sheets = parts(&[("A", "visible", cells), ("B", "visible", cells)], false);
        sheets.into_iter().map(|(name, body)| {
            let body = if name == part { String::from_utf8(body).unwrap().replace(from, to).into_bytes() } else { body };
            (name, body)
        }).collect::<Parts>()
    };
    let relations = "xl/_rels/workbook.xml.rels";
    let cases = [
        led("r:id=\"rId2\"", "r:id=\"rId1\"", "xl/workbook.xml"),
        led("worksheets/sheet2.xml", "worksheets/sheet1.xml", relations),
        led("worksheets/sheet2.xml", "Worksheets\\SHEET1.xml", relations),
        led("worksheets/sheet2.xml", "/xl/worksheets/sheet1.xml", relations),
    ];
    for case in cases {
        let (result, work) = tried(&zip_of(&case));
        assert_eq!((result.err(), work.cells), (Some(BookError::Damaged), 0));
    }
    // Sixty sheets naming one long part of empty rows: no row of it is ever read.
    let names: Vec<_> = (0..60).map(|i| format!("S{i}")).collect();
    let listed: Vec<_> = names.iter().map(|n| (n.as_str(), "visible", "")).collect();
    let many: Parts = parts(&listed, false).into_iter().map(|(name, body)| {
        let body = match name.as_str() {
            "xl/workbook.xml" => {
                let text = String::from_utf8(body).unwrap();
                (2..=60).fold(text, |t, i| t.replace(&format!("r:id=\"rId{i}\""), "r:id=\"rId1\"")).into_bytes()
            }
            "xl/worksheets/sheet1.xml" => worksheet(&"<row/>".repeat(1_000_000)).into_bytes(),
            _ => body,
        };
        (name, body)
    }).collect();
    assert_eq!(tried(&zip_of(&many)).0.err(), Some(BookError::Damaged));
    // A chart's part is not read, so two charts may name one.
    assert_eq!(grids(&zip_of(&led("worksheets/sheet2.xml", "worksheets/sheet1.xml", "nothing"))).len(), 2);
}

#[test]
fn the_container_is_checked_before_the_library() {
    use BookError as E;
    let many = |n: usize| (0..n).map(|i| (format!("p{i}"), Vec::new())).collect::<Parts>();
    stopped(&many(1_001), E::TooLarge, "1,001 parts");
    let whole: Parts = [one(""), many(1_000 - one("").len())].concat();
    assert_eq!(tried(&zip_of(&whole)).1.parts, 1_000);
    assert!(tried(&zip_of(&whole)).0.is_ok());
    // The library takes these for one part.
    stopped(&with(one(""), "XL\\Styles.xml", "<a/>"), E::Damaged, "one name twice");

    let (result, work) = tried(&vec![b'P'; 51_000_001]);
    assert_eq!((result.err(), work.parts), (Some(E::TooLarge), 0));
    assert_eq!(tried(b"PK but no more").0.err(), Some(E::Damaged));

    // A part that claims more packed bytes than the file has.
    let mut bytes = zip_of(&one(""));
    let entry = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    bytes[entry + 20..entry + 24].copy_from_slice(&40_000u32.to_le_bytes());
    let (result, work) = tried(&bytes);
    assert_eq!((result.err(), work.unpacked), (Some(E::Damaged), 0));

    // A byte of a part turned: its check sum no longer holds.
    let mut bytes = zip_of(&one("<row><c><v>1</v></c></row>"));
    bytes[14] ^= 1;
    let entry = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    bytes[entry + 16] ^= 1;
    assert_eq!(tried(&bytes).0.err(), Some(E::Damaged));
}

#[test]
fn the_limits_of_the_cells() {
    use BookError as E;
    let outcome = |parts: Parts| tried(&zip_of(&parts));
    let rows = |n: usize, row: &str| row.repeat(n);
    // Visited, with no content.
    let empty = format!("<row>{}</row>", "<c/>".repeat(16_000));
    let (result, work) = outcome(one(&rows(125, &empty)));
    assert_eq!((result.map(|g| g[0].cells.len()), work.cells, work.content), (Ok(0), 2_000_000, 0));
    let (result, work) = outcome(one(&(rows(125, &empty) + "<row><c/></row>")));
    assert_eq!((result.err(), work.cells), (Some(E::TooLarge), 2_000_001));
    // All sheets count together.
    let half = rows(63, &empty);
    let two = parts(&[("A", "visible", &half), ("B", "visible", &half)], false);
    assert_eq!(outcome(two).0.err(), Some(E::TooLarge));

    // Past the last column and the last row.
    let wide = format!("<row>{}</row>", "<c><v>1</v></c>".repeat(16_385));
    assert_eq!(outcome(one(&wide)).0.err(), Some(E::TooLarge));
    let tall = rows(1_048_576, "<row></row>") + "<row><c><v>1</v></c></row>";
    assert_eq!(outcome(one(&tall)).0.err(), Some(E::TooLarge));
    assert_eq!(outcome(one("<row><c r=\"XFE1\"/></row>")).0.err(), Some(E::Damaged));

    let text = |n: usize| one(&format!("<row>{}</row>", words(&"é".repeat(n))));
    assert!(outcome(text(32_767)).0.is_ok());
    assert_eq!(outcome(text(32_768)).0.err(), Some(E::TooLarge));
    assert_eq!(outcome(text(200_000)).0.err(), Some(E::TooLarge));
    let formula = |n: usize| one(&format!("<row><c><f>{}</f><v>1</v></c></row>", "1".repeat(n)));
    assert!(outcome(formula(8_192)).0.is_ok());
    assert_eq!(outcome(formula(8_193)).0.err(), Some(E::TooLarge));

    // One long shared text on many cells: stopped as it is copied.
    let shared = format!("<sst><si><t>{}</t></si></sst>", "a".repeat(32_767));
    let cells = "<row><c t=\"s\"><v>0</v></c></row>".repeat(2_000);
    let (result, work) = outcome(with(one(&cells), "xl/sharedStrings.xml", shared));
    assert_eq!(result.err(), Some(E::TooLarge));
    assert!(work.text_chars > 50_000_000 && work.text_chars <= 50_032_767 && work.content < 1_600, "{work:?}");
}

#[test]
fn what_the_library_refuses_is_damaged() {
    use BookError as E;
    let cases = [
        ("no package", one("").into_iter().filter(|p| p.0 != "_rels/.rels").collect()),
        ("no sheet", parts(&[], false)),
        ("two of one name", parts(&[("A", "visible", ""), ("a", "visible", "")], false)),
        ("a sheet without its part", one("").into_iter().filter(|p| !p.0.ends_with("sheet1.xml")).collect()),
        ("a text that is not there", one("<row><c t=\"s\"><v>3</v></c></row>")),
        ("broken rows", one("<row><c><v>1</v>")),
        ("no sheet data", with(one(""), "xl/worksheets/sheet1.xml", "<worksheet/>")),
    ];
    for (what, parts) in cases {
        let (result, work) = tried(&zip_of(&parts));
        assert_eq!((result.err(), work.handed_over), (Some(E::Damaged), true), "{what}");
    }
    // A chart has a place among the sheets and no cells.
    let charts = one("").into_iter().map(|(name, body)| {
        let body = String::from_utf8(body).unwrap();
        let body = body.replace("relationships/worksheet\" Target=\"worksheets/sheet1", "relationships/chartsheet\" Target=\"worksheets/sheet1");
        (name, body.into_bytes())
    });
    assert_eq!(grids(&zip_of(&charts.collect())), []);
}

/// A small workbook of many kinds of cell, for breaking.
fn small() -> Parts {
    let data = "<row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"B1\" s=\"1\"><v>45355</v></c><c><v>7.345</v></c></row>\
                <row r=\"2\"><c r=\"A2\"><f t=\"shared\" ref=\"A2:B2\" si=\"0\">SUM(A1:A9)</f><v>1</v></c><c><f t=\"shared\" si=\"0\"/><v>1</v></c></row>\
                <row><c t=\"inlineStr\"><is><r><t>a</t></r></is></c><c t=\"e\"><v>#N/A</v></c><c t=\"d\"><v>2025-03-04</v></c></row>";
    with(one(data), "xl/sharedStrings.xml", "<sst uniqueCount=\"1\"><si><t>name &amp; more</t></si></sst>")
}

#[test]
fn no_bytes_panic() {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut below = move |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % n.max(1) as u64) as usize
    };
    let mut damage = |bytes: &mut Vec<u8>, other: &[u8]| {
        const PIECES: [&[u8]; 14] =
            [b"<", b">", b"\"", b"/", b"&", b"999999999999", b"-1", b"A0", b"XFD1048576", b":", b"$", b"<c>", b"</row>", b"\xFF"];
        for _ in 0..=below(3) {
            let at = below(bytes.len() + 1);
            match below(5) {
                0 => bytes.truncate(at),
                1 if at < bytes.len() => bytes[at] ^= 1 << below(8),
                2 => {
                    let from = below(other.len());
                    let to = from + below((other.len() - from).min(200));
                    bytes.splice(at..(at + below(50)).min(bytes.len()), other[from..to].iter().copied());
                }
                3 => {
                    bytes.splice(at..at, PIECES[below(PIECES.len())].iter().copied());
                }
                _ => {
                    let end = (at + below(20)).min(bytes.len());
                    bytes.drain(at..end);
                }
            }
        }
    };
    let parts = small();
    let whole = zip_of(&parts);
    assert!(tried(&whole).0.is_ok());
    let other = make(&BookPlan::seeded(2, 2024)).bytes;
    let mut reached = 0;
    for i in 0..20_000 {
        let bytes = if i % 2 == 0 {
            // The file itself.
            let mut bytes = whole.clone();
            damage(&mut bytes, &other);
            bytes
        } else {
            // A part, packed again, so that the damage gets past the check sums to the readers.
            let mut broken = parts.clone();
            let which = i / 2 % broken.len();
            let others = parts[i / 7 % parts.len()].1.clone();
            damage(&mut broken[which].1, &others);
            // Packing them again without compression keeps this quick unoptimised.
            zipped(&broken, CompressionMethod::Stored)
        };
        reached += usize::from(tried(&bytes).1.handed_over);
    }
    assert!(reached > 5_000, "only {reached} reached the library");
}

#[test]
fn nothing_shows_what_a_file_holds() {
    let grid = grids(&zip_of(&one(&format!("<row>{}<c><v>12.34</v></c></row>", words("Zebra Stores"))))).remove(0);
    let region = Region { page: 1, left: 1, top: 1, right: 2, bottom: 2 };
    let secret = "Zebra Stores".to_owned();
    let row = PastRow {
        at: region,
        name: Some(secret.clone()),
        day: None,
        day_text: Some(secret.clone()),
        paid_with: vec!["1234".into()],
        heading: secret.clone(),
        amount: Money::from_cents(1234),
        times: 1,
        sort: Sort::Payment,
    };
    let total = Total { at: region, heading: secret.clone(), says: Money::from_cents(1234), adds: Money::from_cents(1234) };
    let sheet = Sheet { number: 1, name: secret, shape: Shape::Lines, rows: vec![row.clone()], totals: vec![total.clone()], outside: vec![] };
    let book = Book { outcome: Outcome::Past, sheets: vec![sheet.clone()] };
    let shown = format!("{grid:?} {:?} {:?} {row:?} {total:?} {sheet:?} {book:?}", grid.cells, BookError::Damaged);
    let values: Vec<_> = [money(1234, false, 12.34), day(2024, 3, 4), Value::Words, Value::Nothing].into();
    let shown = format!("{shown} {values:?}");
    for planted in ["Zebra", "12.34", "1234", "2024"] {
        assert!(!shown.contains(planted), "{planted}: {shown}");
    }
    assert!(shown.contains("2 cells") && shown.contains("1 rows, 1 totals") && shown.contains("Money"));
}

#[test]
fn each_outcome_has_its_stored_name() {
    use Outcome as O;
    let names = [O::Past, O::Blank, O::Other, O::Old, O::Damaged, O::TooLarge].map(|o| o.name());
    assert_eq!(names, ["past-workbook", "blank-workbook", "other-spreadsheet", "old-workbook", "damaged", "workbook-too-large"]);
    assert_eq!(BookError::Resaved.to_string(), "an export saved as a workbook");
}

/// The test reads a part of a made file, so that the flaw it relies on is there.
#[test]
fn the_wide_shared_formula_is_one_text_on_many_cells() {
    let mut zip = ZipArchive::new(Cursor::new(flawed(BookFlaw::WideShared))).unwrap();
    let mut names: Vec<_> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned()).collect();
    names.retain(|n| n.starts_with("xl/worksheets/"));
    let mut xml = String::new();
    zip.by_name(names.last().unwrap()).unwrap().read_to_string(&mut xml).unwrap();
    assert_eq!((xml.matches("si=\"0\"").count(), xml.matches("LEN(").count()), (7_000, 1));
    assert!(xml.len() < 1_000_000);
}
