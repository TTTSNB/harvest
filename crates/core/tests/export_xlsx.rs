//! The writer of the accountant's workbook, proved by reading the file back with the reader of past
//! workbooks (`docs/specs/W3-export.md` sections 3 and 11, task A1). Every name and amount is invented.
use harvest_core::{
    export::{
        workbook,
        xlsx::{clean, sheet_name},
        Area, At, Cell, ExportError, Look, Mark, Plan, PlanCell, PlanSheet,
    },
    model::lit::Time,
    money::Money,
    read::{
        book::{open, BookError, Cell as Read, Grid, Value, Work},
        Date,
    },
};
use std::{collections::BTreeSet, io::Read as _};

const MARK: Mark = Mark { year: 2025, number: 3, check: 0x9f3a_21c7 };

fn at(row: u32, column: u32) -> At {
    At { row, column }
}

fn put(row: u32, column: u32, cell: Cell) -> PlanCell {
    PlanCell { at: at(row, column), cell, from: None }
}

fn text(row: u32, column: u32, t: &str) -> PlanCell {
    put(row, column, Cell::Text(t.to_owned()))
}

fn sheet(name: &str, cells: Vec<PlanCell>) -> PlanSheet {
    PlanSheet { name: name.to_owned(), cells, headings: 0, widths: Vec::new(), ..Default::default() }
}

fn plan(sheets: Vec<PlanSheet>) -> Plan {
    Plan { year: 2025, made: Time(1_771_586_040), sheets, papers: Vec::new(), open: Vec::new(), figures: Vec::new(), mark: MARK }
}

fn cents(c: i64) -> Money {
    Money::from_cents(c)
}

fn grids(bytes: &[u8]) -> Vec<Grid> {
    open(bytes, &mut Work::default()).expect("the reader opens it")
}

fn find(grid: &Grid, row: u32, column: u32) -> Option<&Read> {
    grid.cells.iter().find(|c| (c.row, c.column) == (row, column))
}

fn cell_of(grid: &Grid, row: u32, column: u32) -> &Read {
    find(grid, row, column).unwrap_or_else(|| panic!("no cell at row {row}, column {column}"))
}

fn stored(c: &Read) -> i64 {
    match c.value {
        Value::Money { cents, rough, .. } => {
            assert!(!rough, "a stored result is not rough");
            cents.cents()
        }
        other => panic!("not an amount: {other:?}"),
    }
}

/// A small generator, so that a failure is the same on every run.
fn seeded(seed: u64) -> impl FnMut() -> u64 {
    let mut state = seed;
    move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[test]
fn text_is_never_a_formula() {
    let texts = [
        "=1+1",
        "+5",
        "-7",
        "@SUM(1)",
        "\t=1+1",
        "\r+5",
        "=cmd|' /C calc'!A0",
        "_x000D_",
        "a\u{0}b\u{1b}c\u{ffff}d",
        "ab\u{202e}cd\u{200f}\u{2067}ef",
        "plain words",
        " =kept as text",
    ];
    let long = "x".repeat(40_000);
    let mut cells: Vec<PlanCell> = texts.iter().zip(1..).map(|(t, row)| text(row, 1, t)).collect();
    cells.push(text(100, 1, &long));
    let bytes = workbook(&plan(vec![sheet("Start here", cells)])).expect("writes");
    let grid = &grids(&bytes)[0];
    for (wanted, row) in texts.iter().zip(1..) {
        let got = cell_of(grid, row, 1);
        assert_eq!(got.formula, None, "{wanted:?} is no formula");
        assert_eq!(got.value, Value::Words, "{wanted:?}");
        assert_eq!(got.text, clean(wanted), "{wanted:?}");
    }
    assert_eq!(cell_of(grid, 1, 1).text, "=1+1");
    assert_eq!(cell_of(grid, 2, 1).text, "+5");
    assert_eq!(cell_of(grid, 4, 1).text, "@SUM(1)");
    assert_eq!(cell_of(grid, 5, 1).text, "\t=1+1");
    assert_eq!(cell_of(grid, 8, 1).text, "_x000D_", "an escape that is written is not read as a character");
    assert_eq!(cell_of(grid, 9, 1).text, "abcd", "forbidden characters are removed");
    assert_eq!(cell_of(grid, 10, 1).text, "abcdef", "marks that turn the writing are removed");
    let cut = &cell_of(grid, 100, 1).text;
    assert_eq!(cut.chars().count(), 1_000);
    assert!(cut.ends_with('\u{2026}'));
    assert!(cut.starts_with("xxx"));
}

#[test]
fn text_that_looks_like_a_formula_keeps_a_quote_prefix() {
    let cells = vec![text(1, 1, "=1+1"), text(2, 1, "+5"), text(3, 1, "-7"), text(4, 1, "@x"), text(5, 1, "\t1"), text(6, 1, "safe")];
    let bytes = workbook(&plan(vec![sheet("Start here", cells)])).expect("writes");
    let styles = part(&bytes, "xl/styles.xml");
    let prefixed = styles.matches("quotePrefix=\"1\"").count();
    assert!(prefixed >= 1, "one style carries the prefix: {styles}");
    let sheet1 = part(&bytes, "xl/worksheets/sheet1.xml");
    let cells: Vec<&str> = sheet1.split("<c ").skip(1).collect();
    let style_of = |c: &str| c.split("s=\"").nth(1).and_then(|s| s.split('"').next()).map(str::to_owned);
    let first_six: BTreeSet<_> = cells[..5].iter().map(|c| style_of(c)).collect();
    assert_eq!(first_six.len(), 1, "all five share the prefixed style");
    assert!(first_six.iter().next().is_some_and(Option::is_some), "and it is not the plain one");
    assert_ne!(style_of(cells[5]), *first_six.iter().next().expect("one"), "a plain text has not the prefixed style");
    assert!(!styles.contains("<b/>") || styles.matches("quotePrefix").count() == 1, "no weight where none was asked");
}

#[test]
fn money_is_exact() {
    let mut next = seeded(7);
    let amounts: Vec<i64> = (0..20_000).map(|_| (next() % 2_000_000_000) as i64 - 1_000_000_000).collect();
    let mut cells: Vec<PlanCell> = amounts.iter().zip(1..).map(|(&c, row)| put(row, 1, Cell::Money(cents(c)))).collect();
    let total: i64 = amounts.iter().sum();
    cells.push(put(
        1,
        2,
        Cell::Sum { areas: vec![Area { from: at(1, 1), to: at(20_000, 1) }], is: cents(total) },
    ));
    let bytes = workbook(&plan(vec![sheet("Start here", cells)])).expect("writes");
    let grid = &grids(&bytes)[0];
    let mut added = 0;
    for (&wanted, row) in amounts.iter().zip(1..) {
        let got = stored(cell_of(grid, row, 1));
        assert_eq!(got, wanted, "row {row}");
        added += got;
    }
    assert_eq!(added, total);
    // The reader allows a millionth; the file may not. The text of each number is the amount's own.
    let xml = part(&bytes, "xl/worksheets/sheet1.xml");
    let numbers = numbers_of(&xml);
    for (&wanted, row) in amounts.iter().zip(1..) {
        assert_eq!(numbers[&format!("A{row}")], decimal(wanted), "row {row}");
    }
    assert_eq!(numbers["B1"], decimal(total), "the stored result");
    let sum = cell_of(grid, 1, 2);
    assert_eq!(stored(sum), total, "the stored result is the exact sum");
    assert_eq!(sum.formula.as_deref(), Some("SUM(A1:A20000)"));
}

#[test]
fn the_largest_amounts_and_the_smallest_are_exact() {
    let all = [0, 1, -1, 5, 10, 99, 100, 101, -250, 1_250_005, 999_999_999_999, -999_999_999_999];
    let cells: Vec<PlanCell> = all.iter().zip(1..).map(|(&c, row)| put(row, 1, Cell::Money(cents(c)))).collect();
    let bytes = workbook(&plan(vec![sheet("Start here", cells)])).expect("writes");
    let grid = &grids(&bytes)[0];
    for (&wanted, row) in all.iter().zip(1..) {
        assert_eq!(stored(cell_of(grid, row, 1)), wanted);
    }
    let too_big = plan(vec![sheet("Start here", vec![put(1, 1, Cell::Money(cents(1_000_000_000_000)))])]);
    assert_eq!(workbook(&too_big), Err(ExportError::Fault("an amount the records cannot hold")));
}

#[test]
fn the_result_is_stored() {
    let cells = vec![
        put(3, 4, Cell::Money(cents(1235))),
        put(3, 5, Cell::Count(3)),
        put(3, 7, Cell::Product { price: at(3, 4), times: at(3, 5), is: cents(3705) }),
        put(4, 4, Cell::Money(cents(100))),
        put(4, 5, Cell::Count(2)),
        put(4, 7, Cell::Product { price: at(4, 4), times: at(4, 5), is: cents(200) }),
        put(1, 7, Cell::Sum { areas: vec![Area { from: at(3, 7), to: at(4, 7) }], is: cents(3905) }),
        put(
            2,
            7,
            Cell::Sum {
                areas: vec![Area { from: at(3, 7), to: at(3, 7) }, Area { from: at(4, 7), to: at(4, 7) }],
                is: cents(3905),
            },
        ),
    ];
    let overview = vec![put(1, 1, Cell::Link { sheet: 0, at: at(1, 7), is: cents(3905) })];
    let bytes = workbook(&plan(vec![sheet("Supplies", cells), sheet("Overview", overview)])).expect("writes");
    let all = grids(&bytes);
    let (supplies, overview) = (&all[0], &all[1]);

    let product = cell_of(supplies, 3, 7);
    assert_eq!(product.formula.as_deref(), Some("D3*E3"));
    assert_eq!(stored(product), 3705);
    let sum = cell_of(supplies, 1, 7);
    assert_eq!(sum.formula.as_deref(), Some("SUM(G3:G4)"));
    assert_eq!(stored(sum), 3905);
    assert_eq!(cell_of(supplies, 2, 7).formula.as_deref(), Some("SUM(G3:G3,G4:G4)"));
    let link = cell_of(overview, 1, 1);
    assert_eq!(link.formula.as_deref(), Some("'Supplies'!G1"));
    assert_eq!(stored(link), 3905);
    // The cells the formulas name add up to what is stored.
    assert_eq!(stored(cell_of(supplies, 3, 4)) * 3, stored(product));
}

#[test]
fn a_sheet_with_an_apostrophe_can_be_linked() {
    let name = "Dad's repairs";
    let first = sheet(name, vec![put(1, 7, Cell::Money(cents(120_000)))]);
    let overview = sheet("Overview", vec![put(1, 1, Cell::Link { sheet: 0, at: at(1, 7), is: cents(120_000) })]);
    let bytes = workbook(&plan(vec![first, overview])).expect("writes");
    let all = grids(&bytes);
    assert_eq!(all[0].name, name);
    let link = cell_of(&all[1], 1, 1);
    assert_eq!(link.formula.as_deref(), Some("'Dad''s repairs'!G1"), "the apostrophe is doubled");
    assert_eq!(stored(link), 120_000);
    let workbook_xml = part(&bytes, "xl/workbook.xml");
    assert!(workbook_xml.contains("Dad&apos;s repairs") || workbook_xml.contains("Dad's repairs"));
    // A name with a sign that formulas treat apart is quoted too.
    let amp = plan(vec![sheet("Fees & dues", vec![put(1, 1, Cell::Money(cents(5)))]), sheet("Overview", vec![put(1, 1, Cell::Link { sheet: 0, at: at(1, 1), is: cents(5) })])]);
    let all = grids(&workbook(&amp).expect("writes"));
    assert_eq!(cell_of(&all[1], 1, 1).formula.as_deref(), Some("'Fees & dues'!A1"));
}

#[test]
fn sheet_names_are_allowed() {
    let none: Vec<String> = Vec::new();
    // At most 31 characters.
    let long = sheet_name(&"A".repeat(50), &none);
    assert_eq!(long.chars().count(), 31);
    assert_eq!(sheet_name(&"\u{e9}".repeat(40), &none).chars().count(), 31, "characters, not bytes");
    // None of [ ] : \ / ? *
    for bad in ['[', ']', ':', '\\', '/', '?', '*'] {
        let got = sheet_name(&format!("Meals{bad}Travel"), &none);
        assert_eq!(got, "Meals Travel", "{bad}");
    }
    // No apostrophe at an end; one inside stays.
    assert_eq!(sheet_name("'Repairs'", &none), "Repairs");
    assert_eq!(sheet_name("Dad's repairs", &none), "Dad's repairs");
    assert_eq!(sheet_name("''", &none), "Sheet", "nothing is left");
    assert_eq!(sheet_name("", &none), "Sheet");
    // Not "History", in any case.
    assert_eq!(sheet_name("History", &none), "History (2)");
    assert_eq!(sheet_name("hIsToRy", &none), "hIsToRy (2)");
    // All different, without regard to capitals.
    let taken = vec!["Supplies".to_owned()];
    assert_eq!(sheet_name("SUPPLIES", &taken), "SUPPLIES (2)");
    let taken = vec!["Supplies".to_owned(), "supplies (2)".to_owned()];
    assert_eq!(sheet_name("Supplies", &taken), "Supplies (3)");
    // The number is added inside the 31 characters.
    let taken = vec!["A".repeat(31)];
    let got = sheet_name(&"A".repeat(31), &taken);
    assert_eq!(got.chars().count(), 31);
    assert!(got.ends_with("(2)"), "{got}");
    // A name that is already right stays as it is.
    assert_eq!(sheet_name("Start here", &none), "Start here");
    // The library takes every name the function gives.
    let mut names: Vec<String> = Vec::new();
    for wanted in ["History", "history", "A:B", "[x]", "'q'", &"z".repeat(60), &"z".repeat(60), "", "Supplies", "supplies"] {
        let name = sheet_name(wanted, &names);
        names.push(name);
    }
    let sheets = names.iter().map(|n| sheet(n, vec![text(1, 1, "x")])).collect();
    let all = grids(&workbook(&plan(sheets)).expect("writes"));
    let read: Vec<&str> = all.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(read, names.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn a_plan_with_a_wrong_sheet_name_is_refused() {
    for bad in ["History", "a:b", "'x", "x'", &"n".repeat(32), ""] {
        let got = workbook(&plan(vec![sheet(bad, vec![text(1, 1, "x")])]));
        assert_eq!(got, Err(ExportError::Fault("a sheet name")), "{bad:?}");
    }
    let twice = plan(vec![sheet("Supplies", vec![]), sheet("SUPPLIES", vec![])]);
    assert_eq!(workbook(&twice), Err(ExportError::Fault("a sheet name")));
}

#[test]
fn same_plan_same_bytes() {
    let cells = vec![
        text(1, 1, "Candles"),
        put(2, 1, Cell::Day(Date { year: 2025, month: 3, day: 9 })),
        put(2, 2, Cell::Money(cents(1999))),
        put(2, 3, Cell::Count(1)),
        put(3, 2, Cell::Sum { areas: vec![Area { from: at(2, 2), to: at(2, 2) }], is: cents(1999) }),
    ];
    let one = plan(vec![sheet("Start here", cells.clone()), sheet("Candles", cells)]);
    let (a, b) = (workbook(&one).expect("writes"), workbook(&one.clone()).expect("writes"));
    assert_eq!(a, b);
    let mut later = one.clone();
    later.made = Time(one.made.0 + 60);
    assert_ne!(workbook(&later).expect("writes"), a, "the creation time is the time of the click");
    let core = String::from_utf8(part_bytes(&a, "docProps/core.xml")).expect("text");
    assert!(core.contains("2026-02-20T"), "{core}");
    // The same cells in another order are the same file.
    let mut shuffled = one.clone();
    shuffled.sheets[0].cells.reverse();
    assert_eq!(workbook(&shuffled).expect("writes"), a);
}

#[test]
fn days_are_days() {
    let days = [
        Date { year: 2025, month: 1, day: 1 },
        Date { year: 2025, month: 12, day: 31 },
        Date { year: 2024, month: 2, day: 29 },
        Date { year: 1900, month: 3, day: 1 },
        Date { year: 2999, month: 12, day: 31 },
    ];
    let cells: Vec<PlanCell> = days.iter().zip(1..).map(|(&d, row)| put(row, 1, Cell::Day(d))).collect();
    let bytes = workbook(&plan(vec![sheet("Start here", cells)])).expect("writes");
    let grid = &grids(&bytes)[0];
    for (&d, row) in days.iter().zip(1..) {
        assert_eq!(cell_of(grid, row, 1).value, Value::Day(d), "{d:?}");
    }
    let sheet_xml = part(&bytes, "xl/worksheets/sheet1.xml");
    assert!(sheet_xml.contains("<v>45658</v>"), "Jan 1, 2025 is serial 45658 in the 1900 calendar");
    assert!(part(&bytes, "xl/styles.xml").contains("mm/dd/yyyy"));
    assert!(!part(&bytes, "xl/workbook.xml").contains("date1904=\"1\""));
    let early = plan(vec![sheet("Start here", vec![put(1, 1, Cell::Day(Date { year: 1900, month: 2, day: 28 }))])]);
    assert_eq!(workbook(&early), Err(ExportError::Fault("a day before March 1900")));
}

#[test]
fn nothing_to_warn_about() {
    let cells = vec![text(1, 1, "=1+1"), put(2, 1, Cell::Money(cents(500))), put(3, 1, Cell::Sum { areas: vec![Area { from: at(2, 1), to: at(2, 1) }], is: cents(500) })];
    let mut first = sheet("Start here", cells.clone());
    first.headings = 1;
    first.widths = vec![30, 12];
    let second = sheet("Supplies", cells);
    let overview = sheet("Overview", vec![put(1, 1, Cell::Link { sheet: 1, at: at(3, 1), is: cents(500) })]);
    let bytes = workbook(&plan(vec![first, second, overview])).expect("writes");

    let names: BTreeSet<String> = zip::ZipArchive::new(std::io::Cursor::new(&bytes[..])).expect("a zip").file_names().map(|n| n.expect("a name").into_owned()).collect();
    let expected: BTreeSet<String> = [
        "[Content_Types].xml",
        "_rels/.rels",
        "docProps/app.xml",
        "docProps/core.xml",
        "docProps/custom.xml",
        "xl/_rels/workbook.xml.rels",
        "xl/sharedStrings.xml",
        "xl/styles.xml",
        "xl/theme/theme1.xml",
        "xl/workbook.xml",
        "xl/worksheets/sheet1.xml",
        "xl/worksheets/sheet2.xml",
        "xl/worksheets/sheet3.xml",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    assert_eq!(names, expected, "the parts of the file, by name");

    for n in 1..=3 {
        let xml = part(&bytes, &format!("xl/worksheets/sheet{n}.xml"));
        for forbidden in ["<hyperlink", "<legacyDrawing", "<drawing", "<sheetProtection", "<conditionalFormatting", "<dataValidation", "hidden=", "state=\"hidden\"", "<picture", "<extLst", "<tableParts"] {
            assert!(!xml.contains(forbidden), "sheet {n} holds {forbidden}");
        }
    }
    let book_xml = part(&bytes, "xl/workbook.xml");
    for forbidden in ["state=\"hidden\"", "externalReference", "<workbookProtection", "vbaProject", "date1904=\"1\""] {
        assert!(!book_xml.contains(forbidden), "workbook holds {forbidden}");
    }
    let all_text: String = names.iter().map(|n| part(&bytes, n)).collect();
    for forbidden in ["http://", "https://"] {
        let allowed = all_text.replace("http://schemas.openxmlformats.org", "").replace("http://purl.org", "").replace("http://www.w3.org", "").replace("http://schemas.microsoft.com", "");
        assert!(!allowed.contains(forbidden), "an address stands in the file: {forbidden}");
    }
    // Headings frozen; printed on the width of one page with the headings repeated.
    let sheet1 = part(&bytes, "xl/worksheets/sheet1.xml");
    assert!(sheet1.contains("<pane"), "frozen");
    assert!(sheet1.contains("fitToWidth") || sheet1.contains("fitToPage"), "one page wide");
    assert!(book_xml.contains("_xlnm.Print_Titles"), "headings repeat");
    assert!(!part(&bytes, "xl/worksheets/sheet2.xml").contains("<pane"), "a sheet without headings is not frozen");
    // The mark stays with the file whichever program saves it again.
    assert!(part(&bytes, "docProps/custom.xml").contains(&MARK.text()));
}

#[test]
fn the_limits_are_those_of_the_reader() {
    let sixty: Vec<PlanSheet> = (0..60).map(|n| sheet(&format!("S{n}"), vec![text(1, 1, "x")])).collect();
    let all = grids(&workbook(&plan(sixty.clone())).expect("60 sheets are written"));
    assert_eq!(all.len(), 60);
    let mut sixty_one = sixty;
    sixty_one.push(sheet("S60", vec![text(1, 1, "x")]));
    assert_eq!(workbook(&plan(sixty_one)), Err(ExportError::TooLarge));

    let cells = |n: u32| -> Vec<PlanCell> { (0..n).map(|i| put(i / 100 + 1, i % 100 + 1, Cell::Count(1))).collect() };
    assert_eq!(workbook(&plan(vec![sheet("Big", cells(150_001)), sheet("Big too", cells(150_000))])), Err(ExportError::TooLarge));
    assert_eq!(workbook(&plan(vec![sheet("Big", cells(150_000)), sheet("Big too", cells(150_000))])).map(|b| !b.is_empty()), Ok(true), "300,000 are inside");
}

#[test]
fn a_wrong_cell_is_a_fault_not_a_file() {
    let two = plan(vec![sheet("Start here", vec![text(1, 1, "a"), text(1, 1, "b")])]);
    assert_eq!(workbook(&two), Err(ExportError::Fault("two cells in one place")));
    for (row, column) in [(0, 1), (1, 0), (1_048_577, 1), (1, 16_385)] {
        let off = plan(vec![sheet("Start here", vec![text(row, column, "a")])]);
        assert_eq!(workbook(&off), Err(ExportError::Fault("a cell off the sheet")), "{row},{column}");
    }
    let link = plan(vec![sheet("Start here", vec![put(1, 1, Cell::Link { sheet: 4, at: at(1, 1), is: cents(1) })])]);
    assert_eq!(workbook(&link), Err(ExportError::Fault("a link to no sheet")));
    for (a, b) in [(at(0, 1), at(1, 1)), (at(1, 1), at(1, 20_000))] {
        let sum = plan(vec![sheet("Start here", vec![put(5, 5, Cell::Sum { areas: vec![Area { from: a, to: b }], is: cents(0) })])]);
        assert_eq!(workbook(&sum), Err(ExportError::Fault("a cell off the sheet")));
    }
    let empty = plan(vec![sheet("Start here", vec![put(5, 5, Cell::Sum { areas: Vec::new(), is: cents(0) })])]);
    assert_eq!(workbook(&empty), Err(ExportError::Fault("a sum of nothing")));
    assert_eq!(workbook(&plan(Vec::new())), Err(ExportError::Fault("no sheet")));
}

#[test]
fn a_file_that_is_no_workbook_is_not_one() {
    assert_eq!(open(b"not a zip", &mut Work::default()).err(), Some(BookError::Damaged));
}

#[test]
fn nothing_the_records_hold_shows_in_a_debug_line() {
    use harvest_core::{
        export::{
            About, Asked, Entry, ExportRows, Figure, From, Group, Layout, LeftOut, Of, OpenItem, Packet, PastExport, Piece, PlaceKind, PlanPaper, QuietGap,
            YearAccount, YearPaper,
        },
        file::ledger::{Complete, OutIn, Place, Totals, Year},
        model::{ids::*, vocab::ID, CategoryKind, Spot},
    };
    let planted = ["Zorblat", "123456", "12345678", "123,456", "12,345,678", "Quuxville"];
    let big = cents(12_345_678);
    let id = |kind: &str, c: char| format!("{ID}{kind}/{}", c.to_string().repeat(32));
    let account = AccountId::parse(&id("a", 'a')).expect("an id");
    let category = CategoryId::parse(&id("c", 'c')).expect("an id");
    let charge = TransactionId::parse(&id("t", 'b')).expect("an id");
    let answer = AnswerId::parse(&id("x", 'd')).expect("an id");
    let document = DocumentId::parse(&format!("{ID}d/{}", "e".repeat(64))).expect("an id");
    let spot = Spot::Cell { row: 123_456, column: 1 };
    let day = Date { year: 2025, month: 3, day: 9 };

    let piece = Piece {
        charge: charge.clone(),
        place: Place::Business(category.clone()),
        amount: big,
        whole: big,
        day,
        shop: "Zorblat Hardware".to_owned(),
        account: account.clone(),
        reason: Some("Zorblat paint".to_owned()),
        printed: Some(big),
        sent_back: false,
        on: vec![(document.clone(), spot)],
        answer: Some(answer.clone()),
        also: vec![category.clone()],
    };
    let figure = Figure { of: Of::Category(category.clone()), count: 2, amount: big };
    let gap = QuietGap {
        account: account.clone(),
        whose_open: true,
        costs: OutIn { count: 3, out: big, into: cents(0) },
        income: OutIn::default(),
        missing: vec![(day, day)],
        breaks: vec![(day, day)],
        list_ends: vec![day],
    };
    let past = PastExport {
        answer: answer.clone(),
        year: 2025,
        number: 2,
        day: Some(day),
        workbook: [1; 32],
        packet: [2; 32],
        workbook_name: "Zorblat 2025 workbook.xlsx".to_owned(),
        packet_name: "Zorblat 2025 ALL papers.zip".to_owned(),
        only_sums: true,
        figures: vec![figure.clone(), Figure { of: Of::Place(PlaceKind::Held), count: 1, amount: big }],
    };
    let paper = YearPaper {
        document: document.clone(),
        number: None,
        name: "Zorblat 12345678.pdf".to_owned(),
        group: Group::Counted,
        what: "Statement".to_owned(),
        media: "application/pdf".to_owned(),
        left_out: Some(LeftOut::Gone),
        account: Some(account.clone()),
        first: Some(day),
        last: Some(day),
        payments: 4,
        personal_only: false,
    };
    let year_account = YearAccount { account: account.clone(), name: "Quuxville Checking".to_owned(), ending: "4417".to_owned(), personal_only: false, covered: vec![(day, day)] };
    let rows = ExportRows {
        for_year: 2025,
        pieces: vec![piece.clone()],
        papers: vec![paper.clone()],
        accounts: vec![year_account.clone()],
        categories: vec![(category.clone(), "Zorblat supplies".to_owned(), CategoryKind::Expense)],
        year: Year::default(),
        totals: Totals::default(),
        complete: Complete { papers: true, sorted: true, open: Vec::new() },
        quiet: vec![gap.clone()],
        ends: vec![(account.clone(), day)],
        own_return: Some(true),
        last: Some(past.clone()),
    };
    let asked = Asked { year: 2025, now: Time(1), today: day, only_sums: false, mark: MARK, gone: BTreeSet::from([document.clone()]) };
    let plan_paper = PlanPaper {
        document: document.clone(),
        entry: Entry::Out { why: LeftOut::TakenOut, number: Some(12) },
        name: "Zorblat 12345678.pdf".to_owned(),
        named_in_workbook: false,
        media: "application/pdf".to_owned(),
        what: "Statement".to_owned(),
        account: Some("Quuxville Checking 4417".to_owned()),
        first: Some(day),
        last: Some(day),
        payments: 4,
        folder: "Statements/Quuxville".to_owned(),
    };
    let open_item = OpenItem { says: "Zorblat $123,456.78".to_owned(), touches: Some("Zorblat".to_owned()), about: About::Documents(vec![document.clone()]) };
    let packet = Packet { entries: 3, bytes: 12_345_678, hash: [7; 32], missing: vec![document.clone()] };
    let froms = [
        From::Paper(vec![(document.clone(), spot)]),
        From::Answer { id: answer.clone(), reason: "Zorblat reason".to_owned(), paper: Some((document.clone(), spot)) },
        From::Answer { id: answer, reason: "Zorblat reason".to_owned(), paper: None },
        From::Pieces(vec![(charge, big)]),
        From::Cells(vec![harvest_core::export::CellAt { sheet: 1, at: at(1, 1) }]),
    ];
    let cells = [
        Cell::Text("Zorblat Hardware".to_owned()),
        Cell::Money(big),
        Cell::Count(12_345_678),
        Cell::Day(day),
        Cell::Product { price: at(1, 1), times: at(1, 2), is: big },
        Cell::Sum { areas: vec![Area { from: at(1, 1), to: at(2, 1) }], is: big },
        Cell::Link { sheet: 0, at: at(1, 1), is: big },
    ];
    let plan_cells: Vec<PlanCell> = cells.iter().cloned().zip(1..).map(|(c, row)| PlanCell { at: at(row, 1), cell: c, from: froms.first().cloned() }).collect();
    let mut one = plan(vec![PlanSheet { name: "Quuxville".to_owned(), cells: plan_cells.clone(), headings: 1, widths: vec![12_345], ..Default::default() }]);
    one.papers = vec![plan_paper.clone()];
    one.open = vec![open_item.clone()];
    one.figures = vec![figure.clone()];

    let mut lines: Vec<String> = vec![
        format!("{piece:?}"),
        format!("{figure:?}"),
        format!("{gap:?}"),
        format!("{past:?}"),
        format!("{paper:?}"),
        format!("{year_account:?}"),
        format!("{rows:?}"),
        format!("{asked:?}"),
        format!("{plan_paper:?}"),
        format!("{open_item:?}"),
        format!("{packet:?}"),
        format!("{one:?}"),
        format!("{:?}", one.sheets[0]),
        format!("{:?}", plan_cells[1]),
        format!("{MARK:?}"),
        format!("{:?}", [About::Unsorted, About::Account(account.clone()), About::Year, About::Pending, About::Nothing]),
        format!("{:?}", Layout::default()),
        format!("{:?}", ExportError::Fault("a sum of nothing")),
    ];
    lines.extend(froms.iter().map(|f| format!("{f:?}")));
    lines.extend(cells.iter().map(|c| format!("{c:?}")));
    for line in &lines {
        for word in planted {
            assert!(!line.contains(word), "{line} shows {word}");
        }
    }
    // What they do say is the count.
    assert_eq!(format!("{rows:?}"), "ExportRows(1 pieces, 1 papers, 1 accounts, 1 categories, 1 quiet)");
    assert_eq!(format!("{one:?}"), "Plan(2025, 1 sheets, 1 papers, 1 open, 1 figures)");
    assert_eq!(format!("{packet:?}"), "Packet(3 entries, 1 missing)");
    assert_eq!(format!("{asked:?}"), "Asked(2025, 1 gone)");
}

#[test]
fn the_mark_is_read_back_exactly() {
    assert_eq!(MARK.text(), "HARVEST export 2025-3, 9f3a21c7");
    assert_eq!(Mark::parse(&MARK.text()), Some(MARK));
    for bad in ["HARVEST export 02025-3, 9f3a21c7", "HARVEST export 2025-03, 9f3a21c7", "HARVEST export 2025-0, 9f3a21c7", "", "HARVEST export 2025-3, 9f3a21c", "HARVEST export 2025-3, 9F3A21C7", "HARVEST export 2025-3,9f3a21c7", "HARVEST export -3, 9f3a21c7", "harvest export 2025-3, 9f3a21c7", "HARVEST export 2025-x, 9f3a21c7", "HARVEST export 2025, 9f3a21c7", "HARVEST export 2025-3, 9f3a21cg"] {
        assert_eq!(Mark::parse(bad), None, "{bad:?}");
    }
    assert_eq!(ExportError::TooLarge.code(), "export_too_large");
    assert_eq!(ExportError::Fault("x").code(), "export_fault");
    assert_eq!(ExportError::Check("x").code(), "export_check");
    assert_eq!(ExportError::Stopped.code(), "export_stopped");
    assert_eq!(ExportError::Full.code(), "export_full");
    assert_eq!(ExportError::Place.code(), "export_place");
}

fn part_bytes(zip: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).expect("a zip");
    let mut out = Vec::new();
    archive.by_name(name).unwrap_or_else(|_| panic!("no part {name}")).read_to_end(&mut out).expect("reads");
    out
}

fn part(zip: &[u8], name: &str) -> String {
    String::from_utf8(part_bytes(zip, name)).expect("text")
}

#[test]
fn a_kept_export_is_made_into_a_past_export_and_back_without_loss() {
    use harvest_core::export::{Of, PlaceKind};
    use harvest_core::file::ledger::{Place, Why};
    use harvest_core::model::{ids::*, vocab::ID, Held};
    // The nine names the records store, as kinds of place: each way back gives the same name.
    let stored = ["personal", "set-aside", "moved", "twin", "other-books", "not-final", "waiting", "held", "not-filed"];
    for name in stored {
        let kind = PlaceKind::from_name(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(kind.name(), name);
        assert_eq!(Of::Place(kind), Of::Place(PlaceKind::from_name(kind.name()).expect("back")));
    }
    assert_eq!(PlaceKind::ALL.len(), stored.len());
    assert_eq!(PlaceKind::from_name("business"), None);
    // Every place that is no category is counted under exactly one kind.
    let account = AccountId::parse(&format!("{ID}a/{}", "a".repeat(32))).expect("an id");
    let category = CategoryId::parse(&format!("{ID}c/{}", "c".repeat(32))).expect("an id");
    assert_eq!(PlaceKind::of(&Place::Business(category)), None);
    let places = [
        (Place::Personal, "personal"),
        (Place::SetAside, "set-aside"),
        (Place::Moved, "moved"),
        (Place::Twin, "twin"),
        (Place::OtherBooks, "other-books"),
        (Place::NotFinal, "not-final"),
        (Place::Waiting(account), "waiting"),
        (Place::Held(Why::Model(Held::SplitDiffers)), "held"),
        (Place::NotFiled, "not-filed"),
    ];
    for (place, name) in places {
        assert_eq!(PlaceKind::of(&place).map(PlaceKind::name), Some(name));
    }
}

/// The text of an amount, made from its cents alone: `1250.5`, `-0.05`, `0`.
fn decimal(cents: i64) -> String {
    let (sign, a) = (if cents < 0 { "-" } else { "" }, cents.unsigned_abs());
    match (a / 100, a % 100) {
        (whole, 0) => format!("{sign}{whole}"),
        (whole, part) if part % 10 == 0 => format!("{sign}{whole}.{}", part / 10),
        (whole, part) => format!("{sign}{whole}.{part:02}"),
    }
}

/// What stands in `<v>` of each cell of a sheet's XML, by the cell's name.
fn numbers_of(xml: &str) -> std::collections::HashMap<String, String> {
    xml.split("<c r=\"")
        .skip(1)
        .filter_map(|c| {
            let name = c.split('"').next()?.to_owned();
            let value = c.split("<v>").nth(1)?.split("</v>").next()?.to_owned();
            Some((name, value))
        })
        .collect()
}

/// The style number of a cell, from the sheet's XML.
fn style_of(xml: &str, name: &str) -> usize {
    let tag = xml.split(&format!("<c r=\"{name}\"")).nth(1).unwrap_or_else(|| panic!("no cell {name}")).split('>').next().expect("a tag");
    tag.split("s=\"").nth(1).and_then(|r| r.split('"').next()).map_or(0, |n| n.parse().expect("a number"))
}

/// The `xf` of a style number, as its text.
fn xf_of(styles: &str, index: usize) -> String {
    let block = styles.split("<cellXfs").nth(1).and_then(|b| b.split("</cellXfs>").next()).expect("cellXfs");
    block.split("<xf ").nth(index + 1).unwrap_or_else(|| panic!("no style {index}")).to_owned()
}

fn attr(tag: &str, name: &str) -> Option<String> {
    tag.split(&format!("{name}=\"")).nth(1).and_then(|r| r.split('"').next()).map(str::to_owned)
}

fn code_of(styles: &str, style: usize) -> Option<String> {
    let id = attr(&xf_of(styles, style), "numFmtId")?;
    styles.split("<numFmt ").skip(1).find(|n| attr(n, "numFmtId").as_deref() == Some(id.as_str())).and_then(|n| attr(n, "formatCode"))
}

#[test]
fn amounts_and_formulas_carry_the_money_format() {
    let cells = vec![
        put(3, 4, Cell::Money(cents(-1235))),
        put(3, 5, Cell::Count(3)),
        put(3, 7, Cell::Product { price: at(3, 4), times: at(3, 5), is: cents(-3705) }),
        put(1, 7, Cell::Sum { areas: vec![Area { from: at(3, 7), to: at(3, 7) }], is: cents(-3705) }),
        put(1, 1, Cell::Link { sheet: 1, at: at(1, 1), is: cents(5) }),
        put(2, 1, Cell::Day(Date { year: 2025, month: 1, day: 1 })),
    ];
    let other = sheet("Other", vec![put(1, 1, Cell::Money(cents(5)))]);
    let bytes = workbook(&plan(vec![sheet("Supplies", cells), other])).expect("writes");
    let styles = part(&bytes, "xl/styles.xml");
    let xml = part(&bytes, "xl/worksheets/sheet1.xml");
    for name in ["D3", "G3", "G1", "A1"] {
        let style = style_of(&xml, name);
        let code = code_of(&styles, style).unwrap_or_default();
        assert!(code == "$#,##0.00" || code == "&quot;$&quot;#,##0.00", "{name} has the format {code:?}");
    }
    assert_eq!(code_of(&styles, style_of(&xml, "A2")).as_deref(), Some("mm/dd/yyyy"));
    assert_eq!(code_of(&styles, style_of(&xml, "E3")).as_deref(), Some("#,##0"), "a count has a thousands mark and no money format");
}

#[test]
fn a_heading_keeps_its_quote_prefix_and_its_weight() {
    let mut first = sheet("Supplies", vec![text(1, 1, "=Supplies"), text(1, 2, "Shop"), text(2, 1, "=a shop"), text(2, 2, "a shop")]);
    first.headings = 1;
    let bytes = workbook(&plan(vec![first])).expect("writes");
    let styles = part(&bytes, "xl/styles.xml");
    let xml = part(&bytes, "xl/worksheets/sheet1.xml");
    let a1 = xf_of(&styles, style_of(&xml, "A1"));
    assert_eq!(attr(&a1, "quotePrefix").as_deref(), Some("1"), "a heading that begins with = is text: {a1}");
    let b1 = xf_of(&styles, style_of(&xml, "B1"));
    assert_eq!(attr(&b1, "quotePrefix"), None);
    assert_ne!(attr(&a1, "fontId").as_deref(), Some("0"), "a heading is bold");
    assert_eq!(attr(&xf_of(&styles, style_of(&xml, "A2")), "quotePrefix").as_deref(), Some("1"));
}

#[test]
fn a_result_the_records_cannot_hold_is_refused_in_every_formula() {
    let big = cents(1_000_000_000_000);
    let too_big = "an amount the records cannot hold";
    let product = Cell::Product { price: at(1, 1), times: at(1, 2), is: big };
    let sum = Cell::Sum { areas: vec![Area { from: at(1, 1), to: at(1, 2) }], is: big };
    let link = Cell::Link { sheet: 0, at: at(1, 1), is: big };
    for (name, cell) in [("product", product), ("sum", sum), ("link", link)] {
        let got = workbook(&plan(vec![sheet("Start here", vec![put(2, 3, cell)])]));
        assert_eq!(got, Err(ExportError::Fault(too_big)), "{name}");
    }
    let low = cents(-1_000_000_000_000);
    let got = workbook(&plan(vec![sheet("Start here", vec![put(2, 3, Cell::Sum { areas: vec![Area { from: at(1, 1), to: at(1, 2) }], is: low })])]));
    assert_eq!(got, Err(ExportError::Fault(too_big)));
}

#[test]
fn a_formula_that_names_itself_is_refused() {
    let names_itself = ExportError::Fault("a formula that names itself");
    let area = |a: At, b: At| vec![Area { from: a, to: b }];
    let sum = |at_: At, areas| plan(vec![sheet("Start here", vec![put(at_.row, at_.column, Cell::Sum { areas, is: cents(0) })])]);
    assert_eq!(workbook(&sum(at(3, 1), area(at(1, 1), at(5, 1)))), Err(names_itself), "a sum over its own cell");
    assert_eq!(workbook(&sum(at(1, 1), area(at(1, 1), at(1, 1)))), Err(names_itself));
    let product = |price: At, times: At| plan(vec![sheet("Start here", vec![put(3, 7, Cell::Product { price, times, is: cents(0) })])]);
    assert_eq!(workbook(&product(at(3, 7), at(3, 5))), Err(names_itself), "a product of itself");
    assert_eq!(workbook(&product(at(3, 4), at(3, 7))), Err(names_itself));
    assert_eq!(workbook(&product(at(4, 4), at(3, 5))), Err(ExportError::Fault("a product outside its row")));
    assert_eq!(workbook(&product(at(3, 4), at(2, 5))), Err(ExportError::Fault("a product outside its row")));
    // A cell that names it back: two links, and a sum over a link that leads back to it.
    let two = plan(vec![
        sheet("One", vec![put(1, 1, Cell::Link { sheet: 1, at: at(1, 1), is: cents(1) })]),
        sheet("Two", vec![put(1, 1, Cell::Link { sheet: 0, at: at(1, 1), is: cents(1) })]),
    ]);
    assert_eq!(workbook(&two), Err(names_itself));
    let round = plan(vec![
        sheet("One", vec![put(10, 1, Cell::Sum { areas: area(at(1, 1), at(9, 1)), is: cents(1) }), put(1, 1, Cell::Link { sheet: 1, at: at(1, 1), is: cents(1) })]),
        sheet("Two", vec![put(1, 1, Cell::Link { sheet: 0, at: at(10, 1), is: cents(1) })]),
    ]);
    assert_eq!(workbook(&round), Err(names_itself), "a ring of three");
    // What is fine stays fine: a sum over products, a link to a sum, a sum of links.
    let fine = plan(vec![
        sheet(
            "One",
            vec![
                put(1, 4, Cell::Money(cents(100))),
                put(1, 5, Cell::Count(2)),
                put(1, 7, Cell::Product { price: at(1, 4), times: at(1, 5), is: cents(200) }),
                put(2, 7, Cell::Sum { areas: area(at(1, 7), at(1, 7)), is: cents(200) }),
            ],
        ),
        sheet("Two", vec![put(1, 1, Cell::Link { sheet: 0, at: at(2, 7), is: cents(200) }), put(2, 1, Cell::Sum { areas: area(at(1, 1), at(1, 1)), is: cents(200) })]),
    ]);
    assert!(workbook(&fine).is_ok());
    // The same cell a link names may be named twice.
    let twice = plan(vec![
        sheet("One", vec![put(1, 1, Cell::Money(cents(100)))]),
        sheet("Two", vec![put(1, 1, Cell::Link { sheet: 0, at: at(1, 1), is: cents(100) }), put(2, 1, Cell::Link { sheet: 0, at: at(1, 1), is: cents(100) })]),
    ]);
    assert!(workbook(&twice).is_ok());
}

#[test]
fn an_area_that_runs_backward_is_refused() {
    let backward = ExportError::Fault("an area runs backward");
    for (from, to) in [(at(5, 1), at(1, 1)), (at(1, 5), at(1, 1)), (at(2, 3), at(1, 4))] {
        let p = plan(vec![sheet("Start here", vec![put(10, 10, Cell::Sum { areas: vec![Area { from, to }], is: cents(0) })])]);
        assert_eq!(workbook(&p), Err(backward), "{from:?} {to:?}");
    }
    let one_cell = plan(vec![sheet("Start here", vec![put(10, 10, Cell::Sum { areas: vec![Area { from: at(1, 1), to: at(1, 1) }], is: cents(0) })])]);
    assert!(workbook(&one_cell).is_ok());
}

#[test]
fn a_day_that_is_none_is_never_another_day() {
    let none = ExportError::Fault("a day that does not exist");
    let day = |year, month, day| plan(vec![sheet("Start here", vec![put(1, 1, Cell::Day(Date { year, month, day }))])]);
    assert_eq!(workbook(&day(2025, 2, 29)), Err(none), "Feb 29 of a year that is not a leap year");
    assert_eq!(workbook(&day(2025, 13, 1)), Err(none));
    assert_eq!(workbook(&day(2025, 0, 1)), Err(none));
    assert_eq!(workbook(&day(2025, 4, 31)), Err(none));
    assert_eq!(workbook(&day(2025, 1, 0)), Err(none));
    assert_eq!(workbook(&day(10_000, 1, 1)), Err(ExportError::Fault("a day Excel cannot hold")));
    assert_eq!(workbook(&day(1900, 2, 28)), Err(ExportError::Fault("a day before March 1900")));
    let last = workbook(&day(9999, 12, 31)).expect("the last day Excel knows");
    assert!(part(&last, "xl/worksheets/sheet1.xml").contains("<v>2958465</v>"));
    assert!(workbook(&day(2024, 2, 29)).is_ok());
}

#[test]
fn a_name_is_cut_by_what_the_programs_count() {
    let none: Vec<String> = Vec::new();
    let units = |s: &str| s.encode_utf16().count();
    let wanted = [
        "\u{1f3e0}".repeat(31),
        "\u{1f3e0}".repeat(16),
        format!("{}\u{1f3e0}", "a".repeat(30)),
        "Repairs and maintenance, house \u{1f3e0}".to_owned(),
        format!("{}\u{1f3e0}'", "a".repeat(29)),
    ];
    for want in &wanted {
        let name = sheet_name(want, &none);
        assert!(units(&name) <= 31, "{name}: {} units", units(&name));
        let all = grids(&workbook(&plan(vec![sheet(&name, vec![text(1, 1, "x")])])).expect("the library takes it"));
        assert_eq!(all[0].name, name);
        // A second sheet of the same name is numbered inside the same room.
        let second = sheet_name(want, std::slice::from_ref(&name));
        assert!(units(&second) <= 31 && second != name, "{second}");
        let both = plan(vec![sheet(&name, vec![text(1, 1, "x")]), sheet(&second, vec![text(1, 1, "x")])]);
        assert_eq!(grids(&workbook(&both).expect("writes")).len(), 2);
    }
    assert_eq!(sheet_name(&"\u{1f3e0}".repeat(31), &none), "\u{1f3e0}".repeat(15), "a letter of 4 bytes counts as two");
}

#[test]
fn a_name_goes_through_the_rule_for_text() {
    let none: Vec<String> = Vec::new();
    assert_eq!(sheet_name("A\u{202e}B\u{ffff}C\u{fffe}D\u{200f}E", &none), "ABCDE");
    assert_eq!(sheet_name("\u{202e}", &none), "Sheet");
    let name = sheet_name("Re\u{202e}pairs\u{ffff}", &none);
    let bytes = workbook(&plan(vec![sheet(&name, vec![text(1, 1, "x")])])).expect("writes");
    let book = part(&bytes, "xl/workbook.xml");
    assert!(!book.contains('\u{202e}') && !book.contains("_xFFFF_"), "{book}");
    let marked = plan(vec![sheet("Re\u{202e}pairs", vec![text(1, 1, "x")])]);
    assert_eq!(workbook(&marked), Err(ExportError::Fault("a sheet name")));
}

#[test]
fn a_line_end_is_one_line_end() {
    assert_eq!(clean("a\r\nb"), "a\nb");
    assert_eq!(clean("a\rb"), "a\nb");
    assert_eq!(clean("a\n\rb"), "a\n\nb");
    assert_eq!(clean("\r\n\r\n"), "\n\n");
    let bytes = workbook(&plan(vec![sheet("Start here", vec![text(1, 1, "a\r\nb"), text(2, 1, "a\rb")])])).expect("writes");
    let grid = &grids(&bytes)[0];
    assert_eq!(cell_of(grid, 1, 1).text, "a\nb");
    assert_eq!(cell_of(grid, 2, 1).text, "a\nb");
    assert!(!part(&bytes, "xl/sharedStrings.xml").contains("_x000D_"));
}

/// W1 to W6 of the review of A5: how a sheet looks and prints. The file has no new part, no fill, and
/// the same plan still gives the same bytes.
#[test]
fn a_sheet_has_a_look() {
    let cells = vec![
        text(1, 1, "Title"),
        text(2, 1, "Head"),
        text(3, 1, "A long sentence that wraps"),
        put(3, 2, Cell::Count(12_000)),
        put(4, 2, Cell::Money(cents(500))),
        text(5, 1, "Total"),
    ];
    let mut looked = sheet("Fish & Chips", cells);
    looked.headings = 2;
    looked.landscape = true;
    looked.wrap = vec![1];
    looked.looks = vec![(1, Look::Title), (2, Look::Head), (5, Look::Total)];
    looked.print_columns = 2;
    looked.numbers = vec![2];
    looked.cells.push(text(2, 2, "Amount"));
    looked.frozen_columns = 1;
    looked.widths = vec![40, 10, 4];
    let plain = sheet("Plain", vec![text(1, 1, "x"), text(1, 3, "mark")]);
    let one = plan(vec![looked, plain]);
    let bytes = workbook(&one).expect("writes");
    assert_eq!(bytes, workbook(&one).expect("writes"), "the same plan, the same bytes");

    let (first, second, styles, book) = (part(&bytes, "xl/worksheets/sheet1.xml"), part(&bytes, "xl/worksheets/sheet2.xml"), part(&bytes, "xl/styles.xml"), part(&bytes, "xl/workbook.xml"));
    // W1: Letter paper, across the page where asked.
    assert!(first.contains("orientation=\"landscape\""), "landscape");
    assert!(first.contains("paperSize=\"1\"") && second.contains("paperSize=\"1\""), "Letter");
    assert!(!second.contains("landscape"), "upright is the default");
    // W2: the long sentence wraps, the sheet that asked for none has no wrap at all.
    assert!(styles.contains("wrapText=\"1\"") && styles.contains("vertical=\"top\""), "wrapped and top-aligned");
    // W3: one accent on the font, thin lines, no fill.
    assert!(styles.contains("1F5F3F"), "the accent");
    assert!(styles.contains("<top style=\"thin\"") && styles.contains("<bottom style=\"thin\""), "thin lines above and below");
    assert!(!styles.contains("patternType=\"solid\""), "no fill, so it prints in black and white");
    assert!(styles.contains("sz val=\"14\""), "a larger title");
    // W4: the print area stops before the mark, and the footer holds the mark, the page and the sheet.
    assert!(book.contains("_xlnm.Print_Area") && book.contains("$A$1:$B$5"), "{book}");
    assert!(first.contains("<oddFooter>") && first.contains(&MARK.text()) && first.contains("Page &amp;P of &amp;N") && first.contains("Fish &amp;&amp; Chips"), "{first}");
    // W5: a column stays in view beside the frozen rows.
    assert!(first.contains("xSplit=\"1\"") && first.contains("ySplit=\"2\""), "{first}");
    // A heading over figures stands to the right.
    assert!(styles.contains("horizontal=\"right\"") && !styles.contains("indent"), "{styles}");
    // W6: a count has a thousands mark.
    assert!(styles.contains("#,##0"), "counts read 12,000");
    assert!(find(&grids(&bytes)[0], 3, 2).is_some(), "the reader still finds the count");
}

/// A text that wraps is set in from the figure to its left, and its heading with it; the heading of a
/// column that does not wrap stands where its texts stand.
#[test]
fn a_heading_stands_over_its_column() {
    let look = |wrap: Vec<u32>| {
        let mut s = sheet("Notes", vec![text(1, 1, "Title"), text(2, 1, "Shop"), text(2, 2, "Note"), text(3, 1, "A"), text(3, 2, "b")]);
        (s.headings, s.wrap, s.looks) = (2, wrap, vec![(2, Look::Head)]);
        let bytes = workbook(&plan(vec![s])).expect("writes");
        (part(&bytes, "xl/worksheets/sheet1.xml"), part(&bytes, "xl/styles.xml"))
    };
    // The formats that are set in, by their number, and the cells that have one of them.
    let set_in = |(xml, styles): (String, String)| -> Vec<&'static str> {
        let formats = styles.split("<cellXfs").nth(1).expect("formats").split("</cellXfs>").next().expect("formats");
        let which: Vec<String> = formats.split("<xf ").skip(1).enumerate().filter(|(_, f)| f.contains("indent=\"1\"")).map(|(i, _)| format!("s=\"{i}\"")).collect();
        ["A2", "B2", "A3", "B3"]
            .into_iter()
            .filter(|at| {
                let cell = xml.split(&format!("<c r=\"{at}\"")).nth(1).expect("the cell").split('>').next().expect("its start");
                which.iter().any(|w| cell.contains(w.as_str()))
            })
            .collect()
    };
    assert_eq!(set_in(look(vec![2])), ["B2", "B3"]);
    assert_eq!(set_in(look(vec![1])), [""; 0]);
}

#[test]
fn a_sheet_that_asks_for_nothing_looks_as_it_did() {
    let mut plain = sheet("Plain", vec![text(1, 1, "Head"), text(2, 1, "x")]);
    plain.headings = 1;
    let bytes = workbook(&plan(vec![plain])).expect("writes");
    let (xml, styles) = (part(&bytes, "xl/worksheets/sheet1.xml"), part(&bytes, "xl/styles.xml"));
    assert!(!xml.contains("landscape") && !xml.contains("xSplit"), "{xml}");
    assert!(!styles.contains("wrapText") && !styles.contains("1F5F3F") && !styles.contains("<top style"), "no wrap, no accent, no line above");
    assert!(styles.contains("<b/>"), "its heading row is bold");
}
