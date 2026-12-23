//! Invented exports in, proven readings or named refusals out. The truth comes from the generator,
//! which does not depend on the reader.
use harvest_core::{
    money::Money,
    read::{kin, layout_of, printed, read_table, Cell, Date, Kind, Label, Method, Proof, Reading, Refusal},
    rows::{Region, Traced},
    table::{rows, Record},
};
use harvest_synth::table::{
    card_list_of, fed_app, fits_flaw, fits_trait, make_table, split, TableFlaw, TableMade, TablePlan, TableShape,
    TableTrait, TableTruth,
};
use sha2::Digest;
use std::collections::BTreeSet;

use TableShape::{AppList, AppMonth, AppRunning, BankList, CardList, PayList};

const SHAPES: [TableShape; 10] = [
    AppMonth(19),
    AppMonth(22),
    AppRunning(10),
    AppRunning(15),
    AppRunning(41),
    AppList,
    BankList,
    CardList,
    PayList,
    AppRunning(41),
];

const TRAITS: [TableTrait; 24] = [
    TableTrait::Bom,
    TableTrait::Crlf,
    TableTrait::NoLastLineEnd,
    TableTrait::BreakInNote,
    TableTrait::QuotesInNote,
    TableTrait::Emoji,
    TableTrait::FormulaInNote,
    TableTrait::Fee,
    TableTrait::Tip,
    TableTrait::PaidByBank,
    TableTrait::PaidByCard,
    TableTrait::TransferOut,
    TableTrait::Hold,
    TableTrait::Pending,
    TableTrait::Conversion,
    TableTrait::ConversionAlone,
    TableTrait::ConversionTwoPartners,
    TableTrait::ZeroRow,
    TableTrait::NoId,
    TableTrait::RepeatedId,
    TableTrait::EqualRows,
    TableTrait::UnknownType,
    TableTrait::YearTurn,
    TableTrait::BlankLineAtEnd,
];

fn plan(shape: TableShape, seed: u64, traits: &[TableTrait]) -> TablePlan {
    TablePlan { shape, seed, lines: 9, traits: traits.to_vec(), flaws: vec![] }
}

fn name(shape: TableShape) -> &'static str {
    match shape {
        AppMonth(_) => "app-month",
        AppRunning(_) => "app-running",
        AppList => "app-list",
        BankList => "bank-list",
        CardList => "card-list",
        PayList => "pay-list",
    }
}

fn proof(shape: TableShape) -> Proof {
    match shape {
        AppMonth(_) => Proof::Balanced,
        AppRunning(_) => Proof::Running,
        _ => Proof::Listed,
    }
}

fn day(d: Date) -> (i32, u8, u8) {
    (d.year, d.month, d.day)
}

fn region(column: u32, row: u32) -> Region {
    let (column, row) = (column as i32, row as i32);
    Region { page: 1, left: column, top: row, right: column + 1, bottom: row + 1 }
}

/// The text of the cell at a region is the value's text.
fn at<T>(records: &[Record], value: &Traced<T>) {
    let record = &records[value.region.top as usize - 1];
    assert_eq!(record.cells[value.region.left as usize - 1], value.text);
    assert_eq!(value.region, region(value.region.left as u32, record.number));
}

/// Everything read equals what the generator says it wrote.
fn same(reading: &Reading, bytes: &[u8], shape: TableShape, truth: &TableTruth, why: &str) {
    let records = rows(bytes).expect("a table");
    assert_eq!((reading.layout(), reading.proof(), reading.method()), (name(shape), proof(shape), Method::Table), "{why}");
    assert_eq!(reading.lines().len(), truth.lines.len(), "{why}");
    for (got, want) in reading.lines().iter().zip(&truth.lines) {
        let why = format!("{why}, row {}", want.row);
        assert_eq!(format!("{:?}", got.kind), want.kind, "{why}");
        assert_eq!(got.made.as_ref().map(|d| day(d.value)), Some(want.made), "{why}");
        assert_eq!(got.posted.as_ref().map(|d| day(d.value)), want.posted, "{why}");
        assert_eq!(got.amount.value.cents(), want.cents, "{why}");
        assert_eq!((got.amount.text.as_str(), got.amount.region), (want.text.as_str(), region(want.column, want.row)), "{why}");
        assert_eq!(got.reference.as_ref().map(|r| r.value.clone()), want.id, "{why}");
        assert_eq!(got.description.iter().map(|d| d.value.clone()).collect::<Vec<_>>(), want.description, "{why}");
        assert_eq!(got.through.as_ref().map(|d| d.value.clone()), want.through, "{why}");
        assert_eq!(got.fee.as_ref().map(|d| d.value.cents()), want.fee, "{why}");
        assert_eq!((got.merchant_code.is_none(), got.card.is_none()), (true, true));
        got.made.iter().chain(got.posted.iter()).for_each(|d| at(&records, d));
        got.description.iter().chain(got.reference.iter()).chain(got.through.iter()).for_each(|d| at(&records, d));
        got.fee.iter().chain([&got.amount]).for_each(|d| at(&records, d));
    }
    let aside: Vec<u32> = reading.set_aside().iter().map(|r| r.top as u32).collect();
    assert_eq!(aside, truth.set_aside(), "{why}");
    for r in reading.set_aside() {
        assert_eq!((r.left, r.right as usize, r.bottom), (1, records[r.top as usize - 1].cells.len() + 1, r.top + 1));
    }
    let cents = |t: Option<&Traced<Money>>| t.map(|t| t.value.cents());
    assert_eq!(cents(reading.previous()), truth.previous, "{why}");
    assert_eq!(cents(reading.new_balance()), truth.new, "{why}");
    assert_eq!(cents(reading.first_balance()), truth.first_balance, "{why}");
    reading.previous().into_iter().chain(reading.new_balance()).chain(reading.first_balance()).for_each(|t| at(&records, t));
    assert_eq!(reading.holder().map(|h| h.value.clone()), truth.holder, "{why}");
    reading.holder().into_iter().for_each(|h| at(&records, h));
    assert_eq!(Some(reading.period().map(day)), truth.period(), "{why}");
    assert!(reading.account().is_none() && reading.totals().is_empty() && reading.report_total().is_none());
}

fn whole(plan: &TablePlan) -> (TableMade, Reading) {
    let made = make_table(plan);
    let reading = match read_table(&made.csv) {
        Ok(reading) => reading,
        Err(why) => panic!("{plan:?} was refused: {why:?}"),
    };
    same(&reading, &made.csv, plan.shape, &made.truth, &format!("{plan:?}"));
    (made, reading)
}

/// E3
#[test]
fn each_layout_reads_whole() {
    let mut used = BTreeSet::new();
    for shape in SHAPES {
        for seed in 0..5 {
            whole(&plan(shape, seed, &[]));
        }
        let mut all = Vec::new();
        for t in TRAITS {
            if !fits_trait(shape, t) || (t == TableTrait::NoId && matches!(shape, AppMonth(_))) {
                continue;
            }
            used.insert(format!("{t:?}"));
            whole(&plan(shape, 3, &[t]));
            all.push(t);
        }
        all.retain(|t| !matches!(t, TableTrait::NoId | TableTrait::ConversionAlone | TableTrait::ConversionTwoPartners));
        for seed in 0..5 {
            whole(&plan(shape, seed, &all));
        }
    }
    assert_eq!(used.len(), TRAITS.len());
    // A fee in a monthly total is no line of its own.
    let (_, reading) = whole(&plan(AppMonth(22), 1, &[TableTrait::Fee]));
    assert!(reading.lines().iter().all(|l| l.kind != Kind::Fee) && reading.lines().iter().any(|l| l.fee.is_some()));
    for t in [TableTrait::ConversionAlone, TableTrait::ConversionTwoPartners] {
        let (_, reading) = whole(&plan(AppRunning(15), 2, &[t]));
        assert_eq!(reading.lines().iter().filter(|l| l.kind == Kind::Other).count(), 1);
    }
    let (_, reading) = whole(&plan(AppRunning(41), 2, &[TableTrait::Conversion]));
    assert!(reading.lines().iter().any(|l| l.description.iter().any(|d| d.value == "Invented Shop Abroad 0")));
    // Parts of one export, and an app with what feeds it.
    for part in split(&plan(AppRunning(41), 4, &[TableTrait::Fee]), &[[0, 1], [1, 3], [2, 9]]) {
        same(&read_table(&part.csv).expect("a part reads"), &part.csv, AppRunning(41), &part.truth, "part");
    }
    for shape in [AppList, AppMonth(19)] {
        let family = fed_app(shape, 5, 4);
        for (made, shape) in [(&family.app, shape), (&family.card, CardList), (&family.bank, BankList)] {
            same(&read_table(&made.csv).expect("fed"), &made.csv, shape, &made.truth, "fed");
        }
    }
}

/// The first row that holds a transaction, and the name of what was said.
fn refusal(plan: &TablePlan, flaws: &[TableFlaw]) -> (TableMade, Option<Refusal>) {
    let made = make_table(&TablePlan { flaws: flaws.to_vec(), ..plan.clone() });
    let got = read_table(&made.csv).err();
    (made, got)
}

/// E4
#[test]
fn each_flaw_has_its_name() {
    use TableFlaw as F;
    for shape in SHAPES {
        let plan = plan(shape, 2, &[]);
        let month = matches!(shape, AppMonth(_));
        let running = matches!(shape, AppRunning(_));
        let row = |n: usize| make_table(&plan).truth.rows[n].number as i32;
        let name = |flaw: F| {
            let got = refusal(&plan, &[flaw]).1;
            got.map(|r| r.name())
        };
        assert_eq!(name(F::CutInRow), Some("cut-short"), "{shape:?}");
        assert_eq!(name(F::CutInQuote), Some("cut-short"), "{shape:?}");
        match name(F::CutAfterRow(3)) {
            Some(got) => assert!(month && got == "missing-label", "{shape:?} {got}"),
            None => assert!(!month, "{shape:?}"),
        }
        for flaw in [F::RowMissing(3), F::AmountChanged(3)] {
            let (made, got) = refusal(&plan, &[flaw]);
            if month {
                assert_eq!(got, Some(Refusal::Balance), "{shape:?} {flaw:?}");
            } else if running {
                assert!(matches!(got, Some(Refusal::BrokenChain(r)) if r.top == row(3)), "{shape:?} {flaw:?} {got:?}");
            } else {
                assert_eq!(got, None, "{shape:?} {flaw:?}");
                assert_ne!(read_table(&made.csv).map(|r| r.lines().len()).ok(), None);
            }
        }
        assert_eq!(name(F::Windows1252), Some("resaved"), "{shape:?}");
        assert_eq!(name(F::Semicolons), Some("resaved"), "{shape:?}");
        assert_eq!(name(F::Tabs), Some("resaved"), "{shape:?}");
        assert_eq!(name(F::DatesReformatted), Some("bad-date"), "{shape:?}");
        assert_eq!(name(F::ExtraCell(3)), Some("bad-table"), "{shape:?}");
        assert_eq!(name(F::BareQuote), Some("bad-table"), "{shape:?}");
        assert_eq!(name(F::HeadingRenamed), Some("unknown-layout"), "{shape:?}");
        assert_eq!(name(F::HeadingTwice), Some("unknown-layout"), "{shape:?}");
        if fits_flaw(shape, F::IdsRounded) {
            assert_eq!(name(F::IdsRounded), Some("resaved"), "{shape:?}");
            assert_eq!(name(F::NoClosingRow), Some("missing-label"), "{shape:?}");
        }
        if fits_flaw(shape, F::UnknownStatus(3)) {
            assert!(matches!(refusal(&plan, &[F::UnknownStatus(3)]).1, Some(Refusal::UnknownWord(r)) if r.top == row(3)));
        }
        if fits_flaw(shape, F::NetWrong(3)) {
            assert!(matches!(refusal(&plan, &[F::NetWrong(3)]).1, Some(Refusal::RowSum(r)) if r.top == row(3)));
        }
    }
    let no_id = TablePlan { traits: vec![TableTrait::NoId], ..plan(AppMonth(19), 1, &[]) };
    assert!(matches!(refusal(&no_id, &[]).1, Some(Refusal::UnreadRow(_))));
}

/// The table written again, every cell quoted where needed.
fn written(records: &[Record]) -> Vec<u8> {
    let cell = |c: &String| if c.contains([',', '"', '\r', '\n']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() };
    records.iter().map(|r| r.cells.iter().map(cell).collect::<Vec<_>>().join(",") + "\n").collect::<String>().into_bytes()
}

/// E5
#[test]
fn no_single_change_passes_unseen() {
    let shapes = [AppMonth(19), AppMonth(22), AppRunning(10), AppRunning(15), AppRunning(41)];
    let traits = [TableTrait::Fee, TableTrait::Tip, TableTrait::PaidByBank, TableTrait::ZeroRow, TableTrait::Hold];
    let mut tried = 0;
    for seed in 0..500u64 {
        let shape = shapes[seed as usize % 5];
        let traits: Vec<_> = traits.into_iter().filter(|t| fits_trait(shape, *t)).collect();
        let made = make_table(&plan(shape, seed, &traits));
        let records = rows(&made.csv).unwrap();
        let reading = read_table(&made.csv).expect("it reads before the change");
        let through: BTreeSet<i32> = reading.lines().iter().filter(|l| l.through.is_some()).map(|l| l.amount.region.top).collect();
        let head = records.iter().find(|r| r.cells.iter().any(|c| c == "Type")).unwrap().cells.clone();
        let column = |name: &str| head.iter().position(|h| h == name);
        let money: Vec<usize> = ["Amount (total)", "Gross", "Amount", "Fee", "Fees", "Net", "Total", "Balance", "Beginning Balance", "Ending Balance"]
            .into_iter()
            .filter_map(column)
            .collect();
        let first_row = made.truth.rows[0].number;
        let last_row = made.truth.rows.last().unwrap().number;
        let mut choice = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 7;
        let mut pick = |n: usize| {
            choice = choice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (choice >> 33) as usize % n
        };
        let mut changed = records.clone();
        if seed % 2 == 0 {
            // One digit of one amount, fee or balance.
            let cells: Vec<(usize, usize)> = (0..records.len())
                .flat_map(|r| money.iter().map(move |c| (r, *c)))
                .filter(|(r, c)| records[*r].cells.get(*c).is_some_and(|t| t.contains(|d: char| d.is_ascii_digit()) && !head.contains(t)))
                .collect();
            let (r, c) = cells[pick(cells.len())];
            let row = records[r].number;
            let digits: Vec<usize> =
                records[r].cells[c].char_indices().filter(|(_, d)| d.is_ascii_digit()).map(|(i, _)| i).collect();
            let at = digits[pick(digits.len())];
            let old = records[r].cells[c].as_bytes()[at] - b'0';
            let new = (old + 1 + pick(9) as u8) % 10;
            changed[r].cells[c].replace_range(at..=at, &new.to_string());
            // `-0.00` and `0.00` are the same nothing.
            let first_of_running = matches!(shape, AppRunning(_)) && row == first_row && column("Balance") != Some(c) && shape == AppRunning(10);
            if through.contains(&(row as i32)) || made.truth.set_aside().contains(&row) && !matches!(shape, AppRunning(_)) || first_of_running {
                continue;
            }
        } else {
            // One inner row removed.
            let inner: Vec<usize> = (0..records.len())
                .filter(|r| records[*r].number > first_row && records[*r].number < last_row)
                .collect();
            let r = inner[pick(inner.len())];
            let row = records[r].number;
            if through.contains(&(row as i32)) || made.truth.set_aside().contains(&row) {
                continue;
            }
            changed.remove(r);
        }
        tried += 1;
        assert!(read_table(&written(&changed)).is_err(), "seed {seed}");
    }
    assert!(tried > 400, "{tried}");
}

/// E6
#[test]
fn amount_forms() {
    let cents = |layout: &str, cell, text: &str| printed(layout, cell, text).map(Money::cents);
    let amount = |layout: &str, text: &str| cents(layout, Cell::Amount, text);
    let reads = [
        ("app-month", "+ $1,250.00", 125_000),
        ("app-month", "- $40.00", -4_000),
        ("app-running", "-40.00", -4_000),
        ("app-running", "1,250.00", 125_000),
        ("app-list", "-$40.00", -4_000),
        ("app-list", "$2,202.82", 220_282),
        ("bank-list", "- $40.5", -4_050),
        ("bank-list", "- $40", -4_000),
        ("bank-list", "$40.55", 4_055),
        ("bank-list", "+ $40.5", 4_050),
        ("card-list", "-40.00", -4_000),
        ("card-list", "9999.99", 999_999),
        ("pay-list", "-40.000000", -4_000),
        ("pay-list", "-1,398.540000", -139_854),
    ];
    for (layout, text, want) in reads {
        assert_eq!(amount(layout, text), Some(want), "{layout} {text}");
    }
    let layouts = ["app-month", "app-running", "app-list", "bank-list", "card-list", "pay-list"];
    for text in ["=1+1", "$-4.00", "", " 40.00", "40.00 ", "1,23.00", ",123.00", "--1.00", "(1.00)", "1.00-", "99999999999999999999.00"] {
        for layout in layouts {
            assert_eq!(amount(layout, text), None, "{layout} {text}");
        }
    }
    let refused = [
        ("app-month", "$40.00"),
        ("app-month", "-$40.00"),
        ("app-month", "- $40.5"),
        ("app-month", "-$ 40.00"),
        ("app-running", "$40.00"),
        ("app-running", "+40.00"),
        ("app-running", "40.5"),
        ("app-list", "40.00"),
        ("app-list", "- $40.00"),
        ("bank-list", "-$40.5"),
        ("bank-list", "- $40."),
        ("bank-list", "- $40.555"),
        ("card-list", "$40.00"),
        ("card-list", "40"),
        ("pay-list", "-40.123400"),
        ("pay-list", "-40.00"),
        ("nothing", "40.00"),
    ];
    for (layout, text) in refused {
        assert_eq!(amount(layout, text), None, "{layout} {text}");
    }
    // Balances and fees have forms of their own.
    assert_eq!(cents("app-month", Cell::Balance, "$40.00"), Some(4_000));
    assert_eq!(cents("app-month", Cell::Balance, "-$40.00"), Some(-4_000));
    assert_eq!(cents("app-month", Cell::Balance, "+ $40.00"), None);
    assert_eq!(cents("app-month", Cell::Fee, "- $1.31"), Some(-131));
    assert_eq!(cents("app-month", Cell::Fee, "$1.31"), None);
    assert_eq!(cents("app-running", Cell::Balance, "-40.00"), Some(-4_000));
    assert_eq!(cents("app-running", Cell::Fee, "-1.31"), Some(-131));
    assert_eq!(cents("app-running", Cell::Net, "40.00"), Some(4_000));
    // Printed without a sign, it always lowers the net.
    assert_eq!(cents("app-list", Cell::Fee, "$1.31"), Some(-131));
    assert_eq!(cents("app-list", Cell::Fee, "-$1.31"), None);
    assert_eq!(cents("app-list", Cell::Net, "-$1.31"), Some(-131));
    for layout in ["app-list", "bank-list", "card-list", "pay-list"] {
        assert_eq!(cents(layout, Cell::Balance, "$40.00"), None, "{layout}");
    }
    assert_eq!(cents("bank-list", Cell::Fee, "- $40"), None);
    assert_eq!(cents("card-list", Cell::Net, "40.00"), None);
    assert_eq!(kin("card-list"), ["card-list", "two-date-card", "one-date-card", "card-year-report"]);
    assert_eq!(kin("one-date-card"), kin("card-list"));
    assert_eq!(kin("bank-list"), ["bank-list"]);
    assert_eq!(kin("app-month"), ["app-month"]);
    assert!(kin("nothing").is_empty());
}

/// E7
#[test]
fn rows_paid_elsewhere_do_not_move_the_balance() {
    for shape in [AppMonth(19), AppMonth(22)] {
        let (_, reading) = whole(&plan(shape, 6, &[TableTrait::PaidByBank, TableTrait::TransferOut]));
        assert_eq!(reading.proof(), Proof::Balanced);
        let through: Vec<_> = reading.lines().iter().filter(|l| l.through.is_some()).collect();
        assert_eq!(through.len(), 1);
        assert!(through[0].kind == Kind::Paid);
        assert_eq!(reading.lines().iter().filter(|l| l.kind == Kind::Transfer && l.through.is_none()).count(), 1);
        let moved: i64 = reading.lines().iter().filter(|l| l.through.is_none()).map(|l| l.amount.value.cents()).sum();
        assert_eq!(reading.previous().unwrap().value.cents() + moved, reading.new_balance().unwrap().value.cents());
    }
}

#[test]
fn kinds_that_do_not_ask_and_names_of_refusals() {
    let asks = [Kind::Paid, Kind::Received, Kind::Other, Kind::Purchase, Kind::Payment, Kind::Credit, Kind::Fee];
    assert!(asks.iter().all(|k| k.asks()));
    assert!(![Kind::Transfer, Kind::Hold, Kind::Pending].iter().any(|k| k.asks()));
    let at = region(1, 1);
    let named = [
        (Refusal::NoRows, "no-rows"),
        (Refusal::CutShort, "cut-short"),
        (Refusal::BadTable(at), "bad-table"),
        (Refusal::Resaved, "resaved"),
        (Refusal::TooLarge, "too-large"),
        (Refusal::UnknownWord(at), "unknown-word"),
        (Refusal::RowSum(at), "row-sum"),
        (Refusal::BrokenChain(at), "broken-chain"),
    ];
    assert!(named.iter().all(|(r, name)| r.name() == *name && r.to_string() == *name));
    assert!(Proof::Balanced < Proof::Running && Proof::Running < Proof::TotalOnly && Proof::TotalOnly < Proof::Listed);
}

#[test]
fn words_and_balances_seen_in_real_running_exports() {
    let row = |time: &str, kind: &str, net: &str, balance: &str| {
        format!("03/04/2025,{time},PST,Shop,{kind},Completed,USD,{net},0.00,{net},{balance},")
    };
    let rows = [
        // It changes nothing and is set aside, so the first line's balance is the next row's.
        row("08:00:00", "General Payment", "0.00", "5.00"),
        row("09:00:00", "Mass Pay Payment", "20.00", "25.00"),
        row("10:00:00", "Payment Refund", "7.00", "32.00"),
        row("10:00:00", "General Withdrawal", "-7.00", "25.00"),
    ];
    let mut text = vec![RUNNING];
    text.extend(rows.iter().map(String::as_str));
    let reading = table(&text).expect("it reads");
    let kinds: Vec<Kind> = reading.lines().iter().map(|l| l.kind).collect();
    assert_eq!(kinds, [Kind::Received, Kind::Received, Kind::Transfer]);
    let first = reading.first_balance().expect("a first balance");
    assert_eq!((first.value.cents(), first.region.top), (-2_500, 3));
}

/// Text from the rows of a table, to be read by hand.
fn table(rows: &[&str]) -> Result<Reading, Refusal> {
    read_table((rows.join("\n") + "\n").as_bytes())
}

const RUNNING: &str = "Date,Time,TimeZone,Name,Type,Status,Currency,Gross,Fee,Net,Balance,Transaction ID";
const MONTH: &str = ",ID,Datetime,Type,Status,Note,From,To,Amount (total),Amount (tip),Amount (fee),Funding Source,Destination,Beginning Balance,Ending Balance,Statement Period X Fees,Disclaimer";

#[test]
fn what_the_layouts_refuse() {
    let pay = "Date,Type,Description,Amount";
    let line = "\"Mar 04, 2025\",Payment,Shop,-40.000000";
    assert_eq!(table(&[pay, line]).map(|r| r.lines().len()), Ok(1));
    assert_eq!(table(&[pay]).err(), Some(Refusal::NoRows));
    assert_eq!(table(&[pay, "\"Mar 04, 2025\",Payment,Shop,0.000000"]).err(), Some(Refusal::NoRows));
    assert_eq!(table(&[]).err(), Some(Refusal::UnknownLayout));
    assert_eq!(table(&["some,notes", "1,2"]).err(), Some(Refusal::UnknownLayout));
    // Nothing above the heading is dropped in silence.
    assert!(matches!(table(&["A title", pay, line]).err(), Some(Refusal::UnreadRow(r)) if r.top == 1));
    assert_eq!(table(&["", pay, line]).map(|r| r.lines().len()), Ok(1));
    // The heading is among the first five rows.
    assert_eq!(table(&["", "", "", "", "", pay, line]).err(), Some(Refusal::UnknownLayout));
    for date in ["Mar 04 2025", "Mar 4, 2025", "March 04, 2025", "Mar 32, 2025", "Feb 29, 2025", "Mar 04, 25", "Mar +4, 2025"] {
        let row = format!("\"{date}\",Payment,Shop,-40.000000");
        assert!(matches!(table(&[pay, &row]).err(), Some(Refusal::BadDate(r)) if r.left == 1), "{date}");
    }
    assert!(matches!(table(&[pay, "\"Mar 04, 2025\",Payment,Shop,"]).err(), Some(Refusal::BadAmount(r)) if r.left == 4));
    // Both of one layout's headings in one file.
    let card = "Transaction Date,Post Date,Description,Category,Type,Amount,Memo";
    assert_eq!(table(&[pay, card]).err(), Some(Refusal::AmbiguousLayout));
    let both = "Date,Time,TimeZone,Name,Type,Status,Currency,Gross,Fee,Net,Amount,Fees,Total,Balance";
    assert_eq!(table(&[both]).err(), Some(Refusal::AmbiguousLayout));
    assert_eq!(table(&["Date,Time,TimeZone,Name,Type,Status,Currency,Amount,Fees,Balance"]).err(), Some(Refusal::UnknownLayout));

    let date = "03/04/2025,10:00:00,PST,Shop,Express Checkout Payment";
    let run = |rows: &[&str]| table(&[&[RUNNING], rows].concat());
    let ok = format!("{date},Completed,USD,-40.00,0.00,-40.00,60.00,A1");
    assert_eq!(run(&[&ok]).map(|r| r.lines().len()), Ok(1));
    for (row, column) in [
        (format!("{date},Completed,usd,-40.00,0.00,-40.00,60.00,A1"), 7),
        (format!("{date},Completed,,-40.00,0.00,-40.00,60.00,A1"), 7),
        (format!("{date},Complete,USD,-40.00,0.00,-40.00,60.00,A1"), 6),
    ] {
        assert!(matches!(run(&[&row]).err(), Some(Refusal::UnknownWord(r)) if r.left == column), "{row}");
    }
    assert!(matches!(run(&[&format!("{date},Completed,USD,-40.00,0.00,-40.00,6O.00,A1")]).err(), Some(Refusal::BadAmount(r)) if r.left == 11));
    for id in ["3.5E+18", "4E+18"] {
        assert_eq!(run(&[&format!("{date},Completed,USD,-40.00,0.00,-40.00,60.00,{id}")]).err(), Some(Refusal::Resaved));
    }
    let rounded = format!("{date},Completed,USD,-40.00,0.00,-40.00,60.00,1234567890123450000");
    assert_eq!(run(&[&rounded]).err(), Some(Refusal::Resaved));
    // Each currency has a balance of its own, and it too must continue.
    let euro = |balance: &str| format!("{date},Completed,EUR,-5.00,0.00,-5.00,{balance},B1");
    assert_eq!(run(&[&ok, &euro("9.00"), &euro("4.00")]).map(|r| r.set_aside().len()), Ok(2));
    assert!(matches!(run(&[&ok, &euro("9.00"), &euro("4.01")]).err(), Some(Refusal::BrokenChain(r)) if r.top == 4));
    assert_eq!(run(&[&euro("9.00")]).err(), Some(Refusal::NoRows));

    let open = ",,,,,,,,,,,,,$10.00,,,";
    let close = |end: &str| format!(",,,,,,,,,,,,,,{end},,");
    let row = ",7,2025-03-04T10:15:00,Payment,Complete,n,a,b,- $4.00,,,,,,,,";
    let month = |title: &str, rows: &[&str]| table(&[&[title, MONTH], rows].concat());
    let title = "Statement - (@pat) - March";
    assert_eq!(month(title, &[open, row, &close("$6.00")]).map(|r| r.holder().map(|h| h.value.clone())), Ok(Some("pat".to_owned())));
    for title in ["Statement", "Statement (@) x", "Statement (@pat"] {
        assert_eq!(month(title, &[open, row, &close("$6.00")]).err(), Some(Refusal::MissingLabel(Label::Account)), "{title}");
    }
    let two = table(&["x (@pat)", "y (@sam)", MONTH, open, row, &close("$6.00")]);
    assert_eq!(two.err(), Some(Refusal::LabelConflict(Label::Account)));
    assert!(matches!(table(&["x (@pat),5", MONTH, open, row, &close("$6.00")]).err(), Some(Refusal::UnreadRow(_))));
    assert_eq!(month(title, &[row, &close("$6.00")]).err(), Some(Refusal::MissingLabel(Label::PreviousBalance)));
    assert_eq!(month(title, &[open, row]).err(), Some(Refusal::MissingLabel(Label::NewBalance)));
    assert_eq!(month(title, &[open]).err(), Some(Refusal::MissingLabel(Label::NewBalance)));
    assert_eq!(month(title, &[]).err(), Some(Refusal::MissingLabel(Label::PreviousBalance)));
    assert_eq!(month(title, &[open, &close("$10.00")]).err(), Some(Refusal::NoRows));
    assert!(matches!(month(title, &[open, row, &close("6.00")]).err(), Some(Refusal::BadAmount(_))));
    let held = ",7,2025-03-04T10:15:00,Payment,Complete,n,a,b,- $4.00,,,,,$1.00,,,";
    assert!(matches!(month(title, &[open, held, &close("$6.00")]).err(), Some(Refusal::UnreadRow(r)) if r.top == 4));
    assert!(matches!(month(title, &[open, &close("$6.00"), &close("$6.00")]).err(), Some(Refusal::UnreadRow(r)) if r.top == 4));
    let busy = ",9,,,,,,,,,,,,$10.00,,,";
    assert!(matches!(month(title, &[busy, row, &close("$6.00")]).err(), Some(Refusal::UnreadRow(r)) if r.top == 3));
}

#[test]
fn nothing_read_is_shown_in_debug() {
    let made = make_table(&plan(AppRunning(41), 1, &[TableTrait::Fee]));
    let reading = read_table(&made.csv).unwrap();
    let said = format!("{reading:?} {:?}", rows(&made.csv).unwrap());
    for line in &made.truth.lines {
        for text in line.description.iter().chain(line.id.iter()).chain([&line.text]) {
            assert!(!said.contains(text.as_str()));
        }
    }
    assert!(!said.contains("cents") && !said.contains("Money("), "no amount");
}

#[test]
fn a_file_is_known_by_its_heading_alone() {
    for shape in SHAPES {
        let made = make_table(&plan(shape, 1, &[]));
        assert_eq!(layout_of(&made.csv), Some(name(shape)));
    }
    assert_eq!(layout_of(b"just,notes\n"), None);
}

#[test]
fn a_list_of_a_cards_charges_reads() {
    use harvest_synth::{make, Plan, Shape};
    let statement = make(&Plan { shape: Shape::OneDateCard, seed: 2, closing: (2025, 6, 20), lines: 8, flaws: vec![], traits: vec![] });
    let list = card_list_of(&[&statement.truth], 1);
    let reading = read_table(&list.csv).expect("it reads");
    same(&reading, &list.csv, CardList, &list.truth, "list");
    assert_eq!(reading.lines().len(), statement.truth.lines.len());
}

#[test]
fn broken_tables_never_make_it_panic() {
    let mut state = 5u64;
    let mut below = |n: usize| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (state >> 33) as usize % n
    };
    for shape in SHAPES {
        let made = make_table(&plan(shape, 7, &[TableTrait::BreakInNote]));
        for _ in 0..300 {
            let mut bytes = made.csv.clone();
            match below(3) {
                0 => bytes.truncate(below(bytes.len() + 1)),
                1 => {
                    let at = below(bytes.len());
                    bytes[at] = [b'"', b',', b'\n', b'\r', b'0', b'-', b';', 0xFF][below(8)];
                }
                _ => {
                    let at = below(bytes.len());
                    bytes.drain(at..bytes.len().min(at + 1 + below(30)));
                }
            }
            let _ = read_table(&bytes);
        }
    }
}

fn fixtures() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic")
}

#[test]
fn committed_tables_are_what_the_generator_makes_and_read() {
    let tables = harvest_synth::table::committed_tables();
    assert_eq!(tables.len(), 6);
    for (file, plan) in tables {
        let bytes = std::fs::read(fixtures().join(file)).unwrap_or_default();
        assert_eq!(bytes, make_table(&plan).csv, "{file}");
        let reading = read_table(&bytes).expect("a committed export reads");
        assert!(file.starts_with(reading.layout()));
    }
}

fn say<T: std::fmt::Debug>(out: &mut String, name: &str, value: Option<(T, &str)>) {
    if let Some((value, text)) = value {
        out.push_str(&format!("{name} {value:?} {text:?}\n"));
    }
}

/// Everything a reading of a statement says except the places, which differ a little between systems.
/// The form of version 1: it must not change, or its line in `readings.txt` says nothing.
fn everything(r: &Reading) -> String {
    let of = |t: &Option<Traced<String>>| t.as_ref().map(|t| (t.value.clone(), t.text.clone()));
    let mut out = format!("{} {:?} {:?}\n", r.layout(), r.proof(), r.period());
    for l in r.lines() {
        out.push_str(&format!("line {:?}\n", l.kind));
        say(&mut out, "made", l.made.as_ref().map(|d| (d.value, d.text.as_str())));
        say(&mut out, "posted", l.posted.as_ref().map(|d| (d.value, d.text.as_str())));
        for d in &l.description {
            say(&mut out, "description", Some((&d.value, d.text.as_str())));
        }
        say(&mut out, "amount", Some((l.amount.value, l.amount.text.as_str())));
        for (name, t) in [("reference", &l.reference), ("merchant", &l.merchant_code), ("card", &l.card)] {
            out.push_str(&format!("{name} {:?}\n", of(t)));
        }
    }
    for (kind, t) in r.totals() {
        say(&mut out, &format!("total {kind:?}"), Some((t.value, t.text.as_str())));
    }
    for (name, t) in [("report", r.report_total()), ("previous", r.previous()), ("new", r.new_balance())] {
        say(&mut out, name, t.map(|t| (t.value, t.text.as_str())));
    }
    for (name, t) in [("opening", r.opening()), ("closing", r.closing())] {
        say(&mut out, name, t.map(|t| (t.value, t.text.as_str())));
    }
    let account = r.account().map(|a| (a.value.as_str(), a.text.as_str()));
    out.push_str(&format!("account {:?}\nset aside {}\n", account, r.set_aside().len()));
    out
}

/// What a reading of an export says beyond that.
fn more(r: &Reading) -> String {
    let mut out = everything(r);
    for l in r.lines() {
        say(&mut out, "through", l.through.as_ref().map(|t| (&t.value, t.text.as_str())));
        say(&mut out, "fee", l.fee.as_ref().map(|t| (t.value, t.text.as_str())));
    }
    say(&mut out, "holder", r.holder().map(|t| (&t.value, t.text.as_str())));
    say(&mut out, "first", r.first_balance().map(|t| (t.value, t.text.as_str())));
    out
}

fn hash(text: &str) -> String {
    sha2::Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// E8, and the line of this version.
#[test]
fn every_pdf_reads_as_before() {
    let library = std::env::var_os("HARVEST_PDFIUM").map(std::path::PathBuf::from).unwrap_or_else(|| {
        let (target, name) =
            if cfg!(windows) { ("x86_64-pc-windows-msvc", "pdfium.dll") } else { ("aarch64-apple-darwin", "libpdfium.dylib") };
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    });
    assert!(library.is_file(), "PDFium is missing; run: python3 tools/fetch_pdfium.py");
    let engine = harvest_core::pdf::Engine::load(&library).expect("the pinned library loads");
    let mut files: Vec<_> = std::fs::read_dir(fixtures()).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    let (mut pdfs, mut all) = (String::new(), String::new());
    for path in files {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(&path).unwrap();
        if file.ends_with(".pdf") {
            let reading = harvest_core::read::read(&engine.pages(&bytes).unwrap()).expect("a committed statement proves");
            assert_eq!(reading.method(), Method::Text);
            assert!(reading.holder().is_none() && reading.first_balance().is_none());
            pdfs.push_str(&format!("{file}\n{}", everything(&reading)));
            all.push_str(&format!("{file}\n{}", more(&reading)));
        } else if file.ends_with(".csv") {
            all.push_str(&format!("{file}\n{}", more(&read_table(&bytes).expect("it reads"))));
        }
    }
    let pinned = std::fs::read_to_string(fixtures().join("readings.txt")).unwrap_or_default().replace('\r', "");
    let lines: Vec<&str> = pinned.lines().collect();
    assert_eq!(lines.first().copied(), Some(format!("1 {}", hash(&pdfs)).as_str()), "statements are read differently");
    let now = format!("{} {}", harvest_core::read::VERSION, hash(&all));
    assert_eq!(lines.last().copied(), Some(now.as_str()), "raise read::VERSION and add this line to readings.txt");
}

/// A table error, `resaved` and `cut-short` are only said of a file whose headings are found.
#[test]
fn a_text_of_no_layout_is_unknown_whatever_its_form() {
    let texts: [&[u8]; 9] = [
        b"{\"a\": 1}\n",
        b"Note to self: he said \"call the bank\" on Monday.\n",
        b"pipe 5\" long\nsecond line\n",
        b"caf\xe9 receipt\n",
        b"one\rtwo\rthree",
        b"\"Quote of the day\nby nobody\n",
        b"<html><body class=\"x\">hi</body></html>\n",
        b"a,\"b\"c\n1,2\n",
        b"just words\n",
    ];
    for text in texts {
        assert_eq!(read_table(text).err(), Some(Refusal::UnknownLayout), "{}", String::from_utf8_lossy(text));
    }
    let large = vec![b'x'; 20_000_001];
    assert_eq!(read_table(&large).err(), Some(Refusal::UnknownLayout));
}

/// Both sides, for each layout: broken, a known export keeps the name of its trouble; the same file
/// with a heading renamed is of no layout.
#[test]
fn a_broken_known_export_is_refused_by_its_own_name() {
    use TableFlaw as F;
    for shape in SHAPES {
        let plan = plan(shape, 2, &[]);
        for (flaw, name) in [
            (F::BareQuote, "bad-table"),
            (F::ExtraCell(3), "bad-table"),
            (F::Windows1252, "resaved"),
            (F::CutInQuote, "cut-short"),
            (F::CutInRow, "cut-short"),
        ] {
            assert_eq!(refusal(&plan, &[flaw]).1.map(|r| r.name()), Some(name), "{shape:?} {flaw:?}");
            let renamed = refusal(&plan, &[F::HeadingRenamed, flaw]).1;
            assert_eq!(renamed, Some(Refusal::UnknownLayout), "{shape:?} {flaw:?}");
        }
        // Line ends of another program, and a stray quote above or in the heading row.
        let lone = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("\r\n", "\n").replace('\n', "\r").into_bytes();
        let made = make_table(&plan);
        assert_eq!(read_table(&lone(&made.csv)).map_err(|r| r.name()).err(), Some("bad-table"), "{shape:?}");
        let renamed = make_table(&TablePlan { flaws: vec![F::HeadingRenamed], ..plan.clone() });
        assert_eq!(read_table(&lone(&renamed.csv)).err(), Some(Refusal::UnknownLayout), "{shape:?}");
        let text = String::from_utf8(made.csv).unwrap();
        let quoted = text.replacen(",", "\"x,", 1);
        let found = read_table(quoted.as_bytes()).err().map(|r| r.name());
        assert!(matches!(found, Some("bad-table" | "unknown-layout")), "{shape:?} {found:?}");
    }
}

/// F2: the fee of money that has not moved, or is only held, has not moved either.
#[test]
fn a_split_fee_follows_a_pending_or_held_row() {
    let date = "03/04/2025,10:00:00,PST,Shop";
    let cases = [
        ("Website Payment", "Pending", [Kind::Pending, Kind::Pending]),
        ("Account Hold for Open Authorization", "Completed", [Kind::Hold, Kind::Hold]),
        ("Account Hold for Open Authorization", "Pending", [Kind::Hold, Kind::Hold]),
        ("General Card Deposit", "Pending", [Kind::Transfer, Kind::Fee]),
        ("Website Payment", "Completed", [Kind::Received, Kind::Fee]),
    ];
    for (word, status, kinds) in cases {
        let row = format!("{date},{word},{status},USD,100.00,-3.20,96.80,196.80,A1");
        let reading = table(&[RUNNING, &row]).expect("it reads");
        assert_eq!(reading.lines().iter().map(|l| l.kind).collect::<Vec<_>>(), kinds, "{word} {status}");
    }
    // The generator gives a pending row a fee too.
    let (_, reading) = whole(&plan(AppRunning(41), 8, &[TableTrait::Pending, TableTrait::Fee]));
    assert_eq!(reading.lines().iter().filter(|l| l.kind == Kind::Pending).count(), 2);
    let (_, reading) = whole(&plan(AppRunning(15), 8, &[TableTrait::Hold, TableTrait::Fee]));
    assert_eq!(reading.lines().iter().filter(|l| l.kind == Kind::Hold).count(), 3);
}

/// F5: the type decides Transfer and Hold before the status is looked at.
#[test]
fn a_transfer_or_a_hold_is_never_pending() {
    for (word, kind) in [
        ("General Card Deposit", Kind::Transfer),
        ("General Withdrawal", Kind::Transfer),
        ("Bank Deposit to App Account", Kind::Transfer),
        ("Account Hold for Open Authorization", Kind::Hold),
        ("Reversal of General Account Hold", Kind::Hold),
        ("Website Payment", Kind::Pending),
        ("Invented Mystery Move", Kind::Pending),
    ] {
        let row = format!("03/04/2025,10:00:00,PST,Shop,{word},Pending,USD,-40.00,0.00,-40.00,60.00,A1");
        let reading = table(&[RUNNING, &row]).expect("it reads");
        assert_eq!(reading.lines()[0].kind, kind, "{word}");
    }
}

/// F4: only `app-month` and `app-list` say which account paid.
#[test]
fn an_account_column_of_a_running_export_is_not_who_paid() {
    let row = "03/04/2025,10:00:00,PST,Shop,Website Payment,Completed,USD,-40.00,0.00,-40.00,60.00,A1,Visa 1234";
    let reading = table(&[&format!("{RUNNING},Account"), row]).expect("it reads");
    assert!(reading.lines()[0].through.is_none());
}
