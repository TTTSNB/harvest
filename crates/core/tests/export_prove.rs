//! Reading the files back against the plan (W3-export section 11, task A6). Each case makes one thing
//! wrong in the BYTES of a finished workbook, with the plan left as it was, and asks `prove` to say no
//! and to say which kind of cell it was. Every name and amount is invented.
#[path = "common/house.rs"]
mod house;
mod common;

use harvest_core::{
    export::{plan, prove, workbook, Area, Asked, At, Cell, ExportError, ExportRows, Group, Layout, Mark, Piece, Plan, PlanCell, PlanSheet, YearAccount, YearPaper},
    file::ledger::{Complete, OutIn, Place, Totals, Year},
    model::{ids::*, lit::Time, CategoryKind, Spot},
    money::Money,
    read::{
        book::{read, Shape, Sort},
        Date,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Read, Write},
};

const MARK: Mark = Mark { year: 2025, number: 3, check: 0x9f3a_21c7 };
/// Sheet 0 is "Start here", then the category with three payments, the one with a single payment (its
/// name holds an apostrophe and an ampersand), and "Not sorted".
const START: usize = 0;
const SUPPLIES: usize = 1;
const SINGLE: usize = 2;
const SINGLE_NAME: &str = "Tom's & Co";

fn at(row: u32, column: u32) -> At {
    At { row, column }
}

fn cents(c: i64) -> Money {
    Money::from_cents(c)
}

fn put(row: u32, column: u32, cell: Cell) -> PlanCell {
    PlanCell { at: at(row, column), cell, from: None }
}

fn text(row: u32, column: u32, t: &str) -> PlanCell {
    put(row, column, Cell::Text(t.to_owned()))
}

fn area(from: At, to: At) -> Area {
    Area { from, to }
}

/// The three payments of "Supplies": a price, how often, and what they come to.
const PAID: [(&str, (i32, u8, u8), i64); 3] = [("SHOP ALDER", (2025, 3, 4), 12_550), ("SHOP BIRCH", (2025, 3, 9), -2_000), ("SHOP CEDAR", (2025, 4, 1), 40_001)];

fn date((year, month, day): (i32, u8, u8)) -> Date {
    Date { year, month, day }
}

fn lines(sheet_head: &str, payments: &[(&str, (i32, u8, u8), i64)]) -> Vec<PlanCell> {
    let mut cells = vec![text(1, 1, sheet_head), text(1, 5, "Total"), text(2, 1, "Shop or person"), text(2, 4, "Amount"), text(2, 10, &MARK.text())];
    let all: i64 = payments.iter().map(|p| p.2).sum();
    let last = u32::try_from(payments.len()).expect("few") + 2;
    cells.push(put(1, 6, Cell::Sum { areas: vec![area(at(3, 6), at(last, 6))], is: cents(all) }));
    for ((shop, day, amount), row) in payments.iter().zip(3..) {
        cells.push(text(row, 1, shop));
        cells.push(put(row, 2, Cell::Day(date(*day))));
        cells.push(text(row, 3, "Checking 4417"));
        cells.push(put(row, 4, Cell::Money(cents(*amount))));
        cells.push(put(row, 5, Cell::Count(1)));
        cells.push(put(row, 6, Cell::Product { price: at(row, 4), times: at(row, 5), is: cents(*amount) }));
    }
    cells
}

fn sheet(name: &str, cells: Vec<PlanCell>) -> PlanSheet {
    PlanSheet { name: name.to_owned(), cells, headings: 2, ..Default::default() }
}

/// A plan with every kind of cell: texts (one that looks like a formula), amounts, counts, days,
/// products, sums and links, one of the links to a sheet whose name holds an apostrophe.
fn the_plan() -> Plan {
    let supplies_total: i64 = PAID.iter().map(|p| p.2).sum();
    let single = [("SHOP DOVE", (2025, 5, 6), 3_300)];
    let start = vec![
        text(1, 1, "2025 payments by category"),
        text(1, 5, &MARK.text()),
        text(3, 1, "Supplies"),
        put(3, 2, Cell::Link { sheet: SUPPLIES, at: at(1, 6), is: cents(supplies_total) }),
        text(4, 1, SINGLE_NAME),
        put(4, 2, Cell::Link { sheet: SINGLE, at: at(1, 6), is: cents(3_300) }),
        text(5, 1, "All costs"),
        put(5, 2, Cell::Sum { areas: vec![area(at(3, 2), at(4, 2))], is: cents(supplies_total + 3_300) }),
        text(6, 1, "=1+1, kept as a text"),
    ];
    let unsorted = vec![
        text(1, 1, "Not sorted"),
        text(1, 5, &MARK.text()),
        text(3, 1, "Paid out"),
        put(3, 2, Cell::Money(cents(7_000))),
        put(4, 2, Cell::Money(cents(-310))),
        put(5, 2, Cell::Sum { areas: vec![area(at(3, 2), at(4, 2))], is: cents(6_690) }),
    ];
    Plan {
        year: 2025,
        made: Time(1_771_586_040),
        sheets: vec![
            sheet("Start here", start),
            sheet("Supplies", lines("Supplies", &PAID)),
            sheet(SINGLE_NAME, lines(SINGLE_NAME, &single)),
            sheet("Not sorted", unsorted),
        ],
        papers: Vec::new(),
        open: Vec::new(),
        figures: Vec::new(),
        mark: MARK,
    }
}

fn the_bytes(plan: &Plan) -> Vec<u8> {
    workbook(plan).expect("writes")
}

/// The file with one part changed (`None`: taken out). Every other part stays as it was.
fn patched(bytes: &[u8], part: &str, change: impl Fn(&str) -> Option<String>) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("a zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut found = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("an entry");
        let name = entry.name().expect("a name").into_owned();
        let mut body = Vec::new();
        entry.read_to_end(&mut body).expect("reads");
        if name == part {
            found = true;
            let Some(new) = change(&String::from_utf8(body).expect("text")) else { continue };
            body = new.into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).expect("starts");
        out.write_all(&body).expect("writes");
    }
    assert!(found, "no part {part}");
    out.finish().expect("finishes").into_inner()
}

/// The file as the shape reader is given it here: without the mark. A file that has it is `own-export`
/// and is refused by the reader (task A10, `tests/export_back.rs`), so the reading of its sheets is
/// tried on the same sheets with the mark's text made a plain one.
fn unmarked(bytes: &[u8]) -> Vec<u8> {
    let plain = patched(bytes, "xl/sharedStrings.xml", |xml| Some(xml.replace(&MARK.text(), "Notes")));
    assert_eq!(harvest_core::read::book::read(bytes).err(), Some(harvest_core::read::book::BookError::Own), "it has the mark");
    plain
}

fn xml_of(sheet: usize) -> String {
    format!("xl/worksheets/sheet{}.xml", sheet + 1)
}

/// `from` stands once in `xml`, and `to` takes its place.
fn once(xml: &str, from: &str, to: &str) -> String {
    assert_eq!(xml.matches(from).count(), 1, "{from} stands once");
    xml.replacen(from, to, 1)
}

/// The cell `address` of a sheet: from its opening tag to its closing one.
fn with_cell(xml: &str, address: &str, change: &dyn Fn(&str) -> String) -> String {
    let begin = xml.find(&format!("<c r=\"{address}\"")).unwrap_or_else(|| panic!("no cell {address}"));
    let end = begin + xml[begin..].find("</c>").expect("closes") + 4;
    format!("{}{}{}", &xml[..begin], change(&xml[begin..end]), &xml[end..])
}

/// The file with one cell of one sheet changed.
fn edit(bytes: &[u8], sheet: usize, address: &str, change: impl Fn(&str) -> String) -> Vec<u8> {
    patched(bytes, &xml_of(sheet), |x| Some(with_cell(x, address, &change)))
}

fn refused(plan: &Plan, bytes: &[u8]) -> &'static str {
    match prove(plan, bytes) {
        Err(ExportError::Check(why)) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn the_file_of_the_plan_is_proved() {
    let plan = the_plan();
    assert_eq!(prove(&plan, &the_bytes(&plan)), Ok(()));
}

/// One thing wrong in the bytes, for each kind of cell and each thing that can be wrong with it.
#[test]
fn prove_sees_a_wrong_cell() {
    let plan = the_plan();
    let good = the_bytes(&plan);
    let strings = |from: &str, to: &str| patched(&good, "xl/sharedStrings.xml", |x| Some(once(x, from, to)));
    let supplies = |address: &str, change: &dyn Fn(&str) -> String| edit(&good, SUPPLIES, address, change);
    let start = |address: &str, change: &dyn Fn(&str) -> String| edit(&good, START, address, change);
    let book = |change: &dyn Fn(&str) -> String| patched(&good, "xl/workbook.xml", |x| Some(change(x)));
    let rows = |change: &dyn Fn(&str) -> String| patched(&good, &xml_of(SUPPLIES), |x| Some(change(x)));
    let cases: Vec<(&str, Vec<u8>, &str)> = vec![
        // text
        ("a text with a letter changed", strings("SHOP ALDER", "SHOP ALDEE"), "a text"),
        ("a text that is a formula", supplies("A3", &|_| "<c r=\"A3\" t=\"str\"><f>\"SHOP ALDER\"</f><v>SHOP ALDER</v></c>".into()), "a text that is a formula"),
        ("a text that is an amount", supplies("A3", &|_| "<c r=\"A3\"><v>12</v></c>".into()), "a text"),
        // money
        ("one cent more", supplies("D3", &|c| once(c, "<v>125.5</v>", "<v>125.51</v>")), "an amount"),
        ("one cent less", supplies("D3", &|c| once(c, "<v>125.5</v>", "<v>125.49</v>")), "an amount"),
        ("an amount that is not whole to the cent", supplies("D3", &|c| once(c, "<v>125.5</v>", "<v>125.503</v>")), "an amount"),
        ("an amount that is a text", supplies("D3", &|_| "<c r=\"D3\" t=\"inlineStr\"><is><t>125.5</t></is></c>".into()), "an amount"),
        ("an amount that is a formula", supplies("D3", &|_| "<c r=\"D3\"><f>125.5</f><v>125.5</v></c>".into()), "a figure that is a formula"),
        // count
        ("a count of 2", supplies("E3", &|c| once(c, "<v>1</v>", "<v>2</v>")), "a count"),
        ("a count that is a formula", supplies("E3", &|_| "<c r=\"E3\"><f>1</f><v>1</v></c>".into()), "a figure that is a formula"),
        // day
        ("a day later", supplies("B3", &|c| once(c, "<v>45720</v>", "<v>45721</v>")), "a day"),
        ("a day that is a plain amount", supplies("B3", &|_| "<c r=\"B3\"><v>5</v></c>".into()), "a day"),
        // product
        ("a product's result one cent off", supplies("F3", &|c| once(c, "<v>125.5</v>", "<v>125.51</v>")), "a product's result"),
        ("a product of other cells", supplies("F3", &|c| once(c, "<f>D3*E3</f>", "<f>D3*D3</f>")), "a product's formula"),
        ("a product that is a number", supplies("F3", &|_| "<c r=\"F3\"><v>125.5</v></c>".into()), "a product's formula"),
        // sum
        ("a sum's result one cent off", supplies("F1", &|c| once(c, "<v>505.51</v>", "<v>505.5</v>")), "a sum's result"),
        ("a sum that leaves out a row", supplies("F1", &|c| once(c, "SUM(F3:F5)", "SUM(F3:F4)")), "a sum's formula"),
        ("a sum that is a number", supplies("F1", &|_| "<c r=\"F1\"><v>505.51</v></c>".into()), "a sum's formula"),
        // link
        ("a link's result one cent off", start("B3", &|c| once(c, "<v>505.51</v>", "<v>505.52</v>")), "a link's result"),
        ("a link to another cell", start("B3", &|c| once(c, "!F1<", "!F2<")), "a link's formula"),
        ("a link to another sheet", start("B3", &|c| once(c, "'Supplies'!", "'Not sorted'!")), "a link's formula"),
        ("a link that is a number", start("B3", &|_| "<c r=\"B3\"><v>505.51</v></c>".into()), "a link's formula"),
        // the shape of the file
        ("a row left out", supplies("A5", &|_| String::new()), "a cell is missing"),
        ("a row too many", rows(&|x| once(x, "</sheetData>", "<row r=\"9\"><c r=\"A9\" t=\"inlineStr\"><is><t>SHOP EXTRA</t></is></c></row></sheetData>")), "a cell too many"),
        ("a cell twice", supplies("D3", &|c| format!("{c}{c}")), "a cell too many"),
        ("a cell too many in a row", supplies("F3", &|c| format!("{c}<c r=\"G3\"><v>1</v></c>")), "a cell too many"),
        ("a sheet missing", book(&|x| once(x, "<sheet name=\"Not sorted\" sheetId=\"4\" r:id=\"rId4\"/>", "")), "the sheets"),
        ("a sheet with another name", book(&|x| once(x, "name=\"Supplies\"", "name=\"Supplier\"")), "the sheets"),
        ("a sheet hidden", book(&|x| once(x, "<sheet name=\"Supplies\"", "<sheet state=\"hidden\" name=\"Supplies\"")), "the sheets"),
        ("not a workbook", b"PK nothing".to_vec(), "the file cannot be opened"),
    ];
    assert_eq!(prove(&plan, &good), Ok(()), "the file before anything is changed");
    for (what, bytes, why) in cases {
        assert_ne!(bytes, good, "{what}: the bytes were changed");
        assert_eq!(refused(&plan, &bytes), why, "{what}");
    }
}

#[test]
fn sheets_in_another_order_are_refused() {
    let plan = the_plan();
    let good = the_bytes(&plan);
    let swapped = patched(&good, "xl/workbook.xml", |x| {
        let (a, b) = ("<sheet name=\"Supplies\" sheetId=\"2\" r:id=\"rId2\"/>", "<sheet name=\"Tom's &amp; Co\" sheetId=\"3\" r:id=\"rId3\"/>");
        assert!(x.contains(a) && x.contains(b), "{x}");
        Some(x.replace(a, "@@").replace(b, a).replace("@@", b))
    });
    assert_eq!(refused(&plan, &swapped), "the sheets");
}

#[test]
fn the_mark_is_on_every_sheet_and_is_this_exports() {
    let plan = the_plan();
    let good = the_bytes(&plan);
    // A sheet without it, the plan left as it was.
    let none = edit(&good, SUPPLIES, "J2", |_| String::new());
    assert_eq!(refused(&plan, &none), "the mark");
    // Another export's mark in every cell that holds one, and in the property alone.
    let other = patched(&good, "xl/sharedStrings.xml", |x| Some(x.replace("2025-3, 9f3a21c7", "2025-4, 9f3a21c7")));
    assert_eq!(refused(&plan, &other), "the mark");
    let check = patched(&good, "xl/sharedStrings.xml", |x| Some(x.replace("2025-3, 9f3a21c7", "2025-3, 9f3a21c8")));
    assert_eq!(refused(&plan, &check), "the mark");
    let property = patched(&good, "docProps/custom.xml", |x| Some(once(x, "2025-3, 9f3a21c7", "2025-4, 9f3a21c7")));
    assert_eq!(refused(&plan, &property), "the mark");
    let gone = patched(&good, "docProps/custom.xml", |_| None);
    assert_eq!(refused(&plan, &gone), "the mark");
    // The mark of another export is not this one's, whatever the plan says of the file.
    let mut elsewhere = plan.clone();
    elsewhere.mark = Mark { number: 4, ..MARK };
    assert_eq!(refused(&elsewhere, &good), "the mark");
}

/// What the reader does with a category of one payment is no fault of the file: `prove` compares cells,
/// not shapes.
#[test]
fn one_payment_alone_is_no_fault() {
    let plan = the_plan();
    let bytes = the_bytes(&plan);
    let book = harvest_core::read::book::read(&unmarked(&bytes)).expect("read");
    let single = book.sheets.iter().find(|s| s.name == SINGLE_NAME);
    assert!(single.is_none_or(|s| s.rows.is_empty()), "the reader finds no list on a sheet of one payment");
    assert_eq!(prove(&plan, &bytes), Ok(()));
}

/// A plan that does not add up is refused too: the proof adds the cells again from the file, it does not
/// take the plan's word.
#[test]
fn a_plan_that_does_not_add_up_is_not_proved() {
    let set = |plan: &mut Plan, sheet: usize, row: u32, column: u32, cell: Cell| {
        let i = plan.sheets[sheet].cells.iter().position(|c| c.at == at(row, column)).expect("a cell");
        plan.sheets[sheet].cells[i].cell = cell;
    };
    let off = |change: &dyn Fn(&mut Plan)| {
        let mut plan = the_plan();
        change(&mut plan);
        let bytes = the_bytes(&plan);
        refused(&plan, &bytes)
    };
    // The link and the sum over the links agree with a total of 505.52, which its own cells do not make.
    let agree = |p: &mut Plan| {
        set(p, START, 3, 2, Cell::Link { sheet: SUPPLIES, at: at(1, 6), is: cents(50_552) });
        set(p, START, 5, 2, Cell::Sum { areas: vec![area(at(3, 2), at(4, 2))], is: cents(50_552 + 3_300) });
    };
    // A product that is not its price times how often.
    assert_eq!(off(&|p| set(p, SUPPLIES, 3, 6, Cell::Product { price: at(3, 4), times: at(3, 5), is: cents(12_551) })), "a product added again");
    // A sum that is not what its cells come to.
    assert_eq!(
        off(&|p| {
            set(p, SUPPLIES, 1, 6, Cell::Sum { areas: vec![area(at(3, 6), at(5, 6))], is: cents(50_552) });
            agree(p);
        }),
        "a sum added again"
    );
    // A link whose total is another figure than the link's.
    assert_eq!(off(&|p| agree(p)), "a link's total");
    // A sum over a day.
    assert_eq!(off(&|p| set(p, SUPPLIES, 1, 6, Cell::Sum { areas: vec![area(at(3, 2), at(5, 2))], is: cents(0) })), "a sum added again");
}

/// A text inside the area of a sum is not added, as in the program that opens the file; a blank text and a
/// text cell with a text beside a blank one are held as the writer holds them.
#[test]
fn a_text_in_a_sum_is_not_added() {
    let mut plan = the_plan();
    plan.sheets = vec![sheet("Start here", vec![text(1, 1, &MARK.text()), text(3, 1, "Costs"), put(4, 1, Cell::Money(cents(500))), put(5, 1, Cell::Sum { areas: vec![area(at(3, 1), at(4, 1))], is: cents(500) }), text(6, 1, "  ")])];
    assert_eq!(prove(&plan, &the_bytes(&plan)), Ok(()));
    // A blank text that the file holds as a cell is a cell too many.
    let bytes = the_bytes(&plan);
    assert_eq!(refused(&plan, &edit(&bytes, 0, "A5", |c| format!("{c}<c r=\"A6\" t=\"inlineStr\"><is><t>x</t></is></c>"))), "a cell too many");
}

/// What a text becomes in the file is what the proof expects: nothing is refused that the writer was
/// right to change, and a text that was cut is not mistaken for the whole.
#[test]
fn a_text_the_writer_changed_is_proved() {
    let odd = ["=1+1", "+5", "-7", "@SUM(1)", "\t=1+1", "\r+5", "a\r\nb\rc", "a\u{0}b\u{1b}c\u{ffff}d", "ab\u{202e}cd\u{200f}\u{2067}ef", "_x000D_", "  padded  ", "   ", "", "2025-03-04", "03/04/2025"];
    let long = "x".repeat(40_000);
    let mut cells: Vec<PlanCell> = odd.iter().zip(1..).map(|(t, row)| text(row, 1, t)).collect();
    cells.push(text(100, 1, &long));
    cells.push(text(101, 1, &"é".repeat(1_000)));
    cells.push(text(102, 1, &"é".repeat(1_001)));
    cells.push(text(103, 1, &MARK.text()));
    let mut plan = the_plan();
    plan.sheets = vec![sheet("Start here", cells)];
    let bytes = the_bytes(&plan);
    assert_eq!(prove(&plan, &bytes), Ok(()));
    // A text cut at another place is another text.
    let cut = patched(&bytes, "xl/sharedStrings.xml", |x| Some(x.replacen("xxx", "xx", 1)));
    assert_eq!(refused(&plan, &cut), "a text");
}

/// A long sheet of one category, each cell of it proved.
#[test]
fn a_long_sheet_is_proved() {
    let payments: Vec<(&str, (i32, u8, u8), i64)> = (0..3_000).map(|n| ("SHOP ALDER", (2025, 1 + u8::try_from(n % 12).expect("small"), 1 + u8::try_from(n % 28).expect("small")), 1_000 + n * 7 - 5_000)).collect();
    let mut plan = the_plan();
    plan.sheets = vec![sheet("Start here", vec![text(1, 1, &MARK.text())]), sheet("Supplies", lines("Supplies", &payments))];
    let bytes = the_bytes(&plan);
    assert_eq!(prove(&plan, &bytes), Ok(()));
    let off = edit(&bytes, 1, "D2999", |c| c.replace("<v>", "<v>1"));
    assert_eq!(refused(&plan, &off), "an amount");
}

// ---- the reader of past workbooks finds the payments again ----

const ROOT: &str = "https://github.com/TTTSNB/harvest/id/";

fn category(n: u128) -> CategoryId {
    CategoryId::parse(&format!("{ROOT}c/{n:032x}")).expect("an id")
}

fn supplies() -> CategoryId {
    house::category()
}

fn piece(n: u64, place: Place, cents: i64, shop: &str, day: (i32, u8, u8)) -> Piece {
    Piece {
        charge: house::charge_id(n),
        place,
        amount: cents_of(cents),
        whole: cents_of(cents),
        day: date(day),
        shop: shop.to_owned(),
        account: house::account(1),
        reason: None,
        printed: None,
        sent_back: false,
        on: vec![(common::doc(1), Spot::Cell { row: 2 + u32::try_from(n).expect("small"), column: 1 })],
        answer: None,
        also: vec![],
    }
}

fn cents_of(c: i64) -> Money {
    Money::from_cents(c)
}

fn business(c: &CategoryId) -> Place {
    Place::Business(c.clone())
}

fn out_in(o: &mut OutIn, amount: Money) {
    o.count += 1;
    if amount.cents() < 0 {
        o.into = o.into + -amount;
    } else {
        o.out = o.out + amount;
    }
}

/// The figures of the year as the ledger would count them from the pieces.
fn settled(mut r: ExportRows) -> ExportRows {
    let mut places: BTreeMap<Place, (u32, Money)> = BTreeMap::new();
    let mut totals = Totals::default();
    for p in &r.pieces {
        let held = places.entry(p.place.clone()).or_insert((0, Money::ZERO));
        *held = (held.0 + 1, held.1 + p.amount);
        if let Place::Business(c) = &p.place {
            match r.categories.iter().find(|x| x.0 == *c).map(|x| x.2) {
                Some(CategoryKind::Income) => totals.income = totals.income - p.amount,
                Some(CategoryKind::Expense) => totals.expenses = totals.expenses + p.amount,
                _ => out_in(&mut totals.own_only, p.amount),
            }
        }
    }
    r.year = Year { places, you_and_business: Money::ZERO, on_the_way: Money::ZERO, share: None };
    r.totals = totals;
    r
}

/// A year with a split, a refund, a pay-back on an income sheet, a changed amount, and a sheet of one
/// payment, of two, and of three at two shops; and the optional columns.
fn the_year() -> ExportRows {
    let (rent, fuel, notes, postage) = (category(2), category(3), category(4), category(5));
    let mut pieces = vec![
        piece(1, business(&supplies()), 12_500, "SHOP ALDER", (2025, 3, 4)),
        piece(2, business(&supplies()), 8_000, "SHOP BIRCH", (2025, 3, 9)),
        piece(3, business(&supplies()), -2_000, "SHOP CEDAR", (2025, 4, 1)),
        piece(4, business(&supplies()), 4_500, "SHOP ALDER", (2025, 5, 2)),
        // A payment of 51.24 split: 30.62 of it here, 20.62 for himself.
        piece(5, business(&supplies()), 3_062, "SHOP DOVE", (2025, 5, 20)),
        piece(5, Place::Personal, 2_062, "SHOP DOVE", (2025, 5, 20)),
        // One he changed: the statement says 913.70.
        piece(6, business(&supplies()), 91_000, "SHOP ELM", (2025, 6, 11)),
        // Income, and one pay-back on its sheet.
        piece(7, business(&rent), -150_000, "TENANT ONE", (2025, 3, 1)),
        piece(8, business(&rent), -150_000, "TENANT TWO", (2025, 4, 1)),
        piece(9, business(&rent), -160_000, "TENANT THREE", (2025, 5, 1)),
        piece(10, business(&rent), 30_000, "TENANT THREE", (2025, 6, 3)),
        // Two payments, three payments at two shops, and one payment.
        piece(11, business(&fuel), 4_000, "SHOP FIR", (2025, 3, 8)),
        piece(12, business(&fuel), 4_100, "SHOP GUM", (2025, 3, 18)),
        piece(13, business(&notes), 3_300, "SHOP HAZEL", (2025, 3, 12)),
        piece(14, business(&notes), 700, "SHOP HAZEL", (2025, 3, 22)),
        piece(15, business(&notes), -300, "SHOP IVY", (2025, 4, 2)),
        piece(16, business(&postage), 640, "SHOP JADE", (2025, 4, 9)),
    ];
    for p in &mut pieces {
        if p.charge == house::charge_id(5) {
            p.whole = cents_of(5_124);
            p.reason = Some("half of it for the business".to_owned());
        }
        if p.charge == house::charge_id(6) {
            p.printed = Some(cents_of(91_370));
            p.reason = Some("a refund was netted".to_owned());
        }
        if p.charge == house::charge_id(1) {
            // Also on a second paper.
            p.on.push((common::doc(2), Spot::Cell { row: 9, column: 1 }));
        }
    }
    // The payments of the workbook that stand on a paper, once each.
    let on = |n: u8| u32::try_from(pieces.iter().filter(|p| !matches!(p.place, Place::Personal)).filter(|p| p.on.iter().any(|o| o.0 == common::doc(n))).map(|p| &p.charge).collect::<BTreeSet<_>>().len()).expect("few");
    let paper = |n: u8, name: &str| YearPaper {
        document: common::doc(n),
        number: Some(u32::from(n)),
        name: name.to_owned(),
        group: Group::Counted,
        what: "List".into(),
        media: "text/csv".into(),
        left_out: None,
        account: Some(house::account(1)),
        first: None,
        last: None,
        payments: on(n),
        personal_only: false,
    };
    let papers = vec![paper(1, "march.csv"), paper(2, "april.csv")];
    settled(ExportRows {
        for_year: 2025,
        pieces,
        papers,
        accounts: vec![YearAccount { account: house::account(1), name: "Checking".into(), ending: "4417".into(), personal_only: false, covered: vec![(date((2025, 1, 1)), date((2025, 12, 31)))] }],
        categories: vec![
            (rent, "Rent".into(), CategoryKind::Income),
            (supplies(), "Supplies".into(), CategoryKind::Expense),
            (fuel, "Fuel".into(), CategoryKind::Expense),
            (notes, "My notes".into(), CategoryKind::NotCounted),
            (postage, "Postage".into(), CategoryKind::Expense),
        ],
        year: Year::default(),
        totals: Totals::default(),
        complete: Complete { papers: true, sorted: true, open: vec![] },
        quiet: vec![],
        ends: vec![],
        own_return: Some(false),
        last: None,
    })
}

fn texts(plan: &Plan, sheet: &str, row: u32) -> Vec<String> {
    let s = plan.sheets.iter().find(|s| s.name == sheet).expect("a sheet");
    let mut cells: Vec<_> = s.cells.iter().filter(|c| c.at.row == row).collect();
    cells.sort_by_key(|c| c.at);
    cells.iter().filter_map(|c| if let Cell::Text(t) = &c.cell { Some(t.clone()) } else { None }).collect()
}

/// What the plan says a category sheet lists: its rows, as (shop, day, amount, how often), and the
/// total its first row says.
fn listed(plan: &Plan, sheet: &str) -> (Vec<(String, Date, i64, i64)>, i64) {
    let s = plan.sheets.iter().find(|s| s.name == sheet).expect("a sheet");
    let at = |row: u32, column: u32| s.cells.iter().find(|c| c.at == At { row, column }).map(|c| &c.cell);
    let mut rows = vec![];
    for row in 3.. {
        let Some(Cell::Text(shop)) = at(row, 1) else { break };
        let (Some(Cell::Day(day)), Some(Cell::Money(price)), Some(Cell::Count(times))) = (at(row, 2), at(row, 4), at(row, 5)) else { panic!("a row of {sheet}") };
        rows.push((shop.clone(), *day, price.cents(), i64::from(*times)));
    }
    let Some(Cell::Sum { is, .. }) = at(1, 6) else { panic!("a total") };
    (rows, is.cents())
}

/// The reader of past workbooks finds the same payments again on every category sheet but the three of
/// the spec: fewer than 3 payments, fewer than 3 shops, and a sheet that is read as a summary. A fourth
/// is not widened for: it stops this test.
#[test]
fn the_reader_finds_the_payments_again() {
    let asked = Asked { year: 2025, now: common::NOW, today: date((2026, 3, 1)), only_sums: false, mark: MARK, gone: BTreeSet::new() };
    let plan = plan(&the_year(), &Layout::Own, &asked).expect("a plan");
    let bytes = the_bytes(&plan);
    assert_eq!(prove(&plan, &bytes), Ok(()));
    // The optional columns are on the sheet the split, the changed amount and the second paper are on.
    let heads = texts(&plan, "Supplies", 2);
    for wanted in ["Whole payment", "Share", "Changed", "Paper", "Where", "Also on"] {
        assert!(heads.iter().any(|h| h == wanted), "{wanted} is a column of Supplies");
    }
    let book = read(&unmarked(&bytes)).expect("the reader reads it");
    let found = |name: &str| book.sheets.iter().find(|s| s.name == name);
    // Lists and totals of the sheets that carry them. Each total is the sheet's own.
    let mut count = 0;
    for name in ["Supplies", "Rent"] {
        let (rows, total) = listed(&plan, name);
        let sheet = found(name).unwrap_or_else(|| panic!("{name} is a list for the reader"));
        assert_eq!(sheet.shape, Shape::Lines, "{name}");
        let mut got: Vec<(String, Date, i64, i64)> = sheet
            .rows
            .iter()
            .map(|r| (r.name.clone().expect("a name"), r.day.expect("a day"), r.amount.cents(), i64::from(r.times)))
            .collect();
        let mut wanted = rows;
        got.sort();
        wanted.sort();
        assert_eq!(got, wanted, "{name}: the same rows");
        assert_eq!(sheet.totals.len(), 1, "{name}: one total");
        assert_eq!((sheet.totals[0].says.cents(), sheet.totals[0].adds.cents()), (total, total), "{name}: the same total, and it adds up");
        // A refund and a pay-back are rows like the others.
        count += sheet.rows.len();
    }
    assert_eq!(count, 6 + 4, "six payments of Supplies, the split's other share on no sheet, and four of Rent");
    let supplies = found("Supplies").expect("a sheet");
    assert!(supplies.rows.iter().any(|r| r.sort == Sort::Refund || r.amount.cents() < 0), "the refund is a row");
    // The three that are not found, and why each is not.
    // Fewer than 3 payments: no list for the reader, however the file is.
    for name in ["Fuel", "Postage"] {
        assert!(found(name).is_some_and(|s| s.shape == Shape::NoTotals && s.rows.is_empty()), "{name} has too few payments to be a list for the reader");
    }
    // Fewer than 3 shops: the rows and the total are found, the names are not.
    let notes = found("My notes").expect("a sheet");
    let (rows, total) = listed(&plan, "My notes");
    assert_eq!((notes.shape, notes.rows.len(), notes.totals.len()), (Shape::Lines, rows.len(), 1));
    assert_eq!((notes.totals[0].says.cents(), notes.totals[0].adds.cents()), (total, total));
    let mut amounts: Vec<(Date, i64)> = notes.rows.iter().map(|r| (r.day.expect("a day"), r.amount.cents())).collect();
    amounts.sort();
    let mut planned: Vec<(Date, i64)> = rows.iter().map(|r| (r.1, r.2)).collect();
    planned.sort();
    assert_eq!(amounts, planned, "the days and amounts are found");
    assert!(notes.rows.iter().all(|r| r.name.as_deref().is_some_and(|n| n.starts_with("line "))), "and each shop is named by its line");
}
