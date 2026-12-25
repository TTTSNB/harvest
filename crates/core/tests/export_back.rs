//! An export never comes back in as papers (W3-export section 6.3, task A10): the mark is found in
//! whatever he drops in again, and a file that has it is never a past workbook. Every name, shop and
//! amount here is invented.
use harvest_core::{
    export::{workbook, Area, At, Cell, Mark, Plan, PlanCell, PlanSheet},
    kind::{self, Class, NotTaken},
    model::lit::Time,
    money::Money,
    read::{
        book::{mark, open, read, BookError, Cell as Held, Grid, Value, Work},
        read_table, Refusal,
    },
};
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

const MARK: Mark = Mark { year: 2025, number: 3, check: 0x9f3a_21c7 };
/// An export of HARVEST that LibreOffice has saved again: `fixtures/synthetic/export-resaved-by-libreoffice.md`
/// says how it was made. Its mark is not the one of the tests above.
const RESAVED: &[u8] = include_bytes!("../../../fixtures/synthetic/export-resaved-by-libreoffice.xlsx");

fn put(row: u32, column: u32, cell: Cell) -> PlanCell {
    PlanCell { at: At { row, column }, cell, from: None }
}

fn words(row: u32, column: u32, t: &str) -> PlanCell {
    put(row, column, Cell::Text(t.to_owned()))
}

fn sheet(name: &str, cells: Vec<PlanCell>) -> PlanSheet {
    PlanSheet { name: name.to_owned(), cells, headings: 2, ..Default::default() }
}

/// A category sheet as HARVEST writes it: headings, the mark in the last one, two payments and a total.
fn category(name: &str, mark: &str) -> PlanSheet {
    let total = Cell::Sum { areas: vec![Area { from: At { row: 3, column: 2 }, to: At { row: 4, column: 2 } }], is: Money::from_cents(17_075) };
    sheet(
        name,
        vec![
            words(2, 1, "Shop"),
            words(2, 2, "Paid out"),
            words(2, 3, mark),
            words(3, 1, "Paper Plus"),
            put(3, 2, Cell::Money(Money::from_cents(12_550))),
            words(4, 1, "Ink Barn"),
            put(4, 2, Cell::Money(Money::from_cents(4_525))),
            put(1, 2, total),
        ],
    )
}

fn plan_of(sheets: Vec<PlanSheet>) -> Plan {
    Plan { year: 2025, made: Time(1_771_586_040), sheets, papers: Vec::new(), open: Vec::new(), figures: Vec::new(), mark: MARK }
}

/// The workbook of a plan, made as the program makes it.
fn made(sheets: Vec<PlanSheet>) -> Vec<u8> {
    workbook(&plan_of(sheets)).expect("writes")
}

/// "Start here", a category and "Not sorted", each with the mark.
fn export_of_two_sheets() -> Vec<u8> {
    let start = sheet("Start here", vec![words(1, 1, "2025 payments by category"), words(1, 5, &MARK.text())]);
    made(vec![start, category("Supplies", &MARK.text())])
}

fn grid(cells: Vec<(u32, u32, &str)>) -> Grid {
    let cell = |(row, column, text): (u32, u32, &str)| Held { column, row, value: Value::Words, text: text.to_owned(), formula: None };
    Grid { number: 1, name: "Sheet".into(), hidden: false, cells: cells.into_iter().map(cell).collect() }
}

// ---- where the mark is looked for ----

#[test]
fn the_mark_is_a_whole_cell_in_the_first_rows() {
    let line = MARK.text();
    assert_eq!(mark::mark(&[grid(vec![(1, 1, "Shop"), (2, 3, &line)])]), Some(MARK), "the last heading of a sheet");
    assert_eq!(mark::mark(&[grid(vec![(mark::ROWS, 40, &line)])]), Some(MARK), "the last of the rows looked at");
    assert_eq!(mark::mark(&[grid(vec![(1, 1, "x")]), grid(vec![(3, 9, &format!("  {line}\n"))])]), Some(MARK), "on any sheet; spaces around it do not matter");
    let mut hidden = grid(vec![(2, 2, &line)]);
    hidden.hidden = true;
    assert_eq!(mark::mark(&[hidden]), Some(MARK), "a sheet he hid is still a sheet of the file");
}

#[test]
fn a_line_he_quotes_in_a_cell_of_his_own_is_his() {
    let line = MARK.text();
    let quoted = [
        format!("see {line}"),
        format!("{line} and more"),
        format!("\"{line}\""),
        format!("{line}."),
        line.to_uppercase(),
        line.replace("2025-3", "2025-03"),
        line.replace("9f3a21c7", "9f3a21c"),
        line.replace("9f3a21c7", "9f3a21c7a"),
        line.replace("9f3a21c7", "9F3A21C7"),
        line.replace("HARVEST", "Harvest"),
        line.replace(", ", ","),
        line.replace("2025", "x"),
        String::new(),
    ];
    for text in &quoted {
        assert_eq!(mark::mark(&[grid(vec![(2, 1, text)])]), None, "{text:?}");
    }
    // The whole line, but not where HARVEST writes it: below the first rows.
    assert_eq!(mark::mark(&[grid(vec![(mark::ROWS + 1, 1, &line)])]), None, "far below the headings");
    // His own formula that gives the line is no mark: HARVEST writes the line as a text.
    let mut formula = grid(vec![(2, 1, &line)]);
    formula.cells[0].formula = Some("\"HARVEST export 2025-3, 9f3a21c7\"".into());
    assert_eq!(mark::mark(&[formula]), None);
    // A number or a day is no text.
    let mut number = grid(vec![(2, 1, &line)]);
    number.cells[0].value = Value::Nothing;
    assert_eq!(mark::mark(&[number]), None);
}

#[test]
fn a_workbook_of_his_that_quotes_the_line_is_read_as_his() {
    let line = MARK.text();
    let his = made(vec![category("Supplies", &format!("copied from the accountant's note: {line}"))]);
    let book = read(&his).expect("his own workbook, read as any other");
    assert_eq!(book.sheets.len(), 1);
    // The same line alone in a cell, but below the rows where HARVEST puts it.
    let mut far = category("Supplies", "Notes");
    far.cells.push(words(mark::ROWS + 1, 5, &line));
    assert!(read(&made(vec![far])).is_ok());
}

// ---- a workbook ----

#[test]
fn an_export_is_never_a_past_workbook() {
    let marked = export_of_two_sheets();
    assert_eq!(read(&marked).err(), Some(BookError::Own));
    // The same sheet without the mark is a list for the reader: it is the mark that turns it away.
    let plain = made(vec![category("Supplies", "Notes")]);
    assert!(read(&plain).is_ok(), "without the mark it would be taught from");
}

#[test]
fn each_sheet_of_an_export_is_known_alone() {
    // A file of one tab copied out of an export, whichever tab it is.
    for sheets in [
        vec![sheet("Start here", vec![words(1, 1, "2025 payments"), words(1, 5, &MARK.text())])],
        vec![category("Supplies", &MARK.text())],
        vec![category("Not sorted", &MARK.text())],
        vec![category("Supplies", &MARK.text()), category("Rent", &MARK.text())],
    ] {
        let bytes = made(sheets);
        assert_eq!(read(&bytes).err(), Some(BookError::Own));
    }
    // One tab with the mark among others that have none, or the mark of another export, or of other records.
    let other = Mark { number: 9, check: 7, ..MARK };
    for marks in [("Notes".to_owned(), MARK.text()), (other.text(), "Notes".to_owned())] {
        let bytes = made(vec![category("A", &marks.0), category("B", &marks.1)]);
        assert_eq!(read(&bytes).err(), Some(BookError::Own), "{marks:?}");
    }
}

#[test]
fn a_workbook_saved_again_by_libreoffice_is_still_an_export() {
    assert_eq!(read(RESAVED).err(), Some(BookError::Own));
    let grids = open(RESAVED, &mut Work::default()).expect("opens");
    assert_eq!(mark::mark(&grids), Some(Mark { year: 2025, number: 1, check: 0x1234_5678 }));
    assert_eq!(kind::of(RESAVED).media_type, kind::WORKBOOK);
}

#[test]
fn a_renamed_export_is_found_by_what_is_in_it() {
    // No name is looked at: the bytes are all there is.
    assert_eq!(kind::of(&export_of_two_sheets()).class, Class::ReadNow);
}

// ---- a table of one tab ----

#[test]
fn a_table_of_one_tab_with_the_mark_is_an_export() {
    let line = MARK.text();
    let texts = [
        format!("Shop,Paid out,\"{line}\"\nPaper Plus,125.50,\n"),
        format!("\u{feff}Shop;Paid out;{line}\r\nPaper Plus;125,50;\r\n"),
        format!("Shop\tPaid out\t\"{line}\"\nPaper Plus\t125.50\t\n"),
        format!("{line}\n"),
        format!("{line}\n\nIndex of papers for 2025\n"),
    ];
    for text in &texts {
        assert_eq!(mark::in_table(text.as_bytes()), Some(MARK), "{text:?}");
        assert_eq!(read_table(text.as_bytes()).err(), Some(Refusal::OwnExport), "{text:?}");
    }
    for text in [format!("Shop,Paid out,\"see {line}\"\n"), format!("Shop,Paid out,\"{line} more\"\n"), format!("{line} more\n"), "Shop,Paid out\n".to_owned(), String::new()] {
        assert_eq!(mark::in_table(text.as_bytes()), None, "{text:?}");
    }
    let low = format!("{}{line}\n", "a,b\n".repeat(mark::ROWS as usize));
    assert_eq!(mark::in_table(low.as_bytes()), None, "below the first rows");
    assert_eq!(mark::in_table(&[0xff, 0xfe, b'x', 0]), None, "bytes that are no text");
    assert_eq!(Refusal::OwnExport.name(), "own-export");
}

#[test]
fn a_table_that_is_not_an_export_is_read_as_before() {
    let list = "Transaction Date,Transaction Description,Amount\n2025-03-04,SHOP ALDER,- $12.50\n";
    assert_eq!(mark::in_table(list.as_bytes()), None);
    assert!(read_table(list.as_bytes()).is_ok());
}

// ---- a packet ----

/// A zip of `entries`, each stored or packed, in this order.
fn zip_of(entries: &[(&str, &[u8], CompressionMethod)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body, method) in entries {
        zip.start_file(*name, SimpleFileOptions::default().compression_method(*method)).unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

const MARK_ENTRY: &str = "harvest-export.txt";

fn packet() -> Vec<u8> {
    let line = MARK.text();
    let paper = vec![b'x'; 300_000];
    zip_of(&[
        (MARK_ENTRY, line.as_bytes(), CompressionMethod::Stored),
        ("Statements/Checking 4417/P3 march.pdf", &paper, CompressionMethod::Stored),
        ("Index of papers.txt", line.as_bytes(), CompressionMethod::Stored),
    ])
}

#[test]
fn a_packet_is_told_by_its_first_entry() {
    let bytes = packet();
    assert_eq!(mark::made_by_harvest(&bytes), Some(MARK));
    assert_eq!(kind::of(&bytes).class, Class::NotTaken(NotTaken::OwnPacket));
    // Only the first entry is needed: the start of the file is enough, as for a packet of many gigabytes.
    assert_eq!(mark::made_by_harvest(&bytes[..mark::HEAD.min(bytes.len())]), Some(MARK));
    assert_eq!(kind::of(&bytes[..mark::HEAD]).class, Class::NotTaken(NotTaken::OwnPacket));
    // The same entry, packed.
    let line = MARK.text();
    let packed = zip_of(&[(MARK_ENTRY, line.as_bytes(), CompressionMethod::Deflated)]);
    assert_eq!(mark::made_by_harvest(&packed), Some(MARK));
}

#[test]
fn a_zip_that_is_not_a_packet_of_harvest_is_not_told_for_one() {
    let line = MARK.text();
    let stored = CompressionMethod::Stored;
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("the mark is not the first entry", zip_of(&[("a.txt", b"x", stored), (MARK_ENTRY, line.as_bytes(), stored)])),
        ("another name", zip_of(&[("notes.txt", line.as_bytes(), stored)])),
        ("a folder of that name", zip_of(&[("2025 papers/harvest-export.txt", line.as_bytes(), stored)])),
        ("another text", zip_of(&[(MARK_ENTRY, b"hello", stored)])),
        ("the line among words", zip_of(&[(MARK_ENTRY, format!("this is {line}").as_bytes(), stored)])),
        ("two lines", zip_of(&[(MARK_ENTRY, format!("{line}\n{line}").as_bytes(), stored)])),
        ("empty", zip_of(&[(MARK_ENTRY, b"", stored)])),
        ("no entry", zip_of(&[])),
        ("not a zip", b"PK\x03\x04 and then no more".to_vec()),
        ("a workbook", export_of_two_sheets()),
    ];
    for (why, bytes) in cases {
        assert_eq!(mark::made_by_harvest(&bytes), None, "{why}");
        assert_ne!(kind::of(&bytes).class, Class::NotTaken(NotTaken::OwnPacket), "{why}");
    }
    assert_eq!(kind::of(&export_of_two_sheets()).class, Class::ReadNow);
}

/// A first header that says what no honest zip says, with nothing behind it.
fn hostile(name_length: u16, extra: u16, packed: u32, plain: u32, method: u16, flags: u16) -> Vec<u8> {
    let mut head = b"PK\x03\x04".to_vec();
    head.extend([20, 0]);
    head.extend(flags.to_le_bytes());
    head.extend(method.to_le_bytes());
    head.extend([0; 4]);
    head.extend([0; 4]);
    head.extend(packed.to_le_bytes());
    head.extend(plain.to_le_bytes());
    head.extend(name_length.to_le_bytes());
    head.extend(extra.to_le_bytes());
    head.extend(MARK_ENTRY.bytes());
    head
}

#[test]
fn a_hostile_zip_costs_nothing() {
    // Four billion bytes claimed, a name and an extra field of 65,535, an unknown method, a password:
    // each is told "no" from the first header, and no more than the head is ever looked at.
    let cases = [
        hostile(18, 0, u32::MAX, u32::MAX, 0, 0),
        hostile(u16::MAX, u16::MAX, 10, 10, 0, 0),
        hostile(18, 0, 10, 10, 99, 0),
        hostile(18, 0, 10, 10, 0, 1),
        hostile(18, 0, 0, 0, 0, 8),
        hostile(18, 0, 1 << 20, 1 << 20, 8, 0),
    ];
    for bytes in cases {
        assert_eq!(mark::made_by_harvest(&bytes), None);
        let mut big = bytes.clone();
        big.resize(mark::HEAD * 4, 0);
        assert_eq!(mark::made_by_harvest(&big), None);
        assert_ne!(kind::of(&big).class, Class::NotTaken(NotTaken::OwnPacket));
    }
    // A packet's first entry packed to almost nothing from a huge text is refused by its claimed size.
    let bomb = zip_of(&[(MARK_ENTRY, &vec![b'a'; 3_000_000], CompressionMethod::Deflated)]);
    assert!(bomb.len() < mark::HEAD);
    assert_eq!(mark::made_by_harvest(&bomb), None);
}
