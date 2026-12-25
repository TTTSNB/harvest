//! `harvest-cli past-check` (W2-workbooks section 8, K20): what it counts, what it refuses, and that
//! nothing private reaches either stream. Every shop, heading, category and amount is invented.
#![cfg(target_os = "macos")]
use harvest_cli::past_check::{
    pairs_tsv, parse, percent, read_plan, refuse_out, rule_of, where_on_paper, BadLine, Labelled, Opened, Pair, Plan, Reach, Refused, Run,
};
use harvest_core::{
    file::past::{learn, How, Joined, Known, Labels, Payment, Row as PastJoinRow, RowId, Text},
    model::{
        ids::{DocumentId, TransactionId},
        Spot,
    },
    money::Money,
    read::{
        book::{Book, BookError, Outcome, PastRow, Sheet, Shape, Sort, Total},
        Date,
    },
    rows::Region,
};
use harvest_synth::workbook::{
    make, BookPlan, DayPlan, InColumn, NameYear, Names, Place, RowPlan, SheetKind, SheetPlan,
};
use std::{
    ffi::OsString,
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

fn date(year: i32, month: u8, day: u8) -> Date {
    Date { year, month, day }
}

fn row(day: Option<Date>, times: u32) -> PastRow {
    PastRow {
        at: Region { page: 1, left: 2, top: 3, right: 3, bottom: 4 },
        name: Some("NAME".into()),
        day,
        day_text: None,
        paid_with: vec![],
        heading: "H".into(),
        amount: Money::from_cents(100),
        times,
        sort: Sort::Payment,
    }
}

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

#[test]
fn the_arguments_are_each_given_once() {
    let ok = os(&["--year", "2025", "--papers", "p", "--books", "b.tsv", "--out", "o"]);
    let args = parse(&ok).unwrap();
    assert_eq!((args.year, args.papers, args.books, args.out), (2025, "p".into(), "b.tsv".into(), "o".into()));
    assert!(args.pdfium.is_none());
    let with = os(&["--year", "2025", "--papers", "p", "--books", "b", "--out", "o", "--pdfium", "lib"]);
    assert_eq!(parse(&with).unwrap().pdfium, Some(OsString::from("lib")));
    let bad: [&[&str]; 7] = [
        &[],
        &["--year", "2025", "--papers", "p", "--books", "b"],
        &["--year", "x", "--papers", "p", "--books", "b", "--out", "o"],
        &["--year", "2025", "--year", "2024", "--papers", "p", "--books", "b", "--out", "o"],
        &["--year", "2025", "--papers", "p", "--books", "b", "--out", "o", "--more", "x"],
        &["--year", "2025", "--papers", "p", "--books", "b", "--out"],
        &["--year", "2025", "--papers", "p", "--books", "b", "--out", "o", "--pdfium"],
    ];
    for args in bad {
        let why = parse(&os(args)).err().unwrap_or_default();
        assert!(why.starts_with("usage: harvest-cli past-check"), "{args:?}: {why}");
    }
}

#[test]
fn the_books_file_is_read_line_by_line() {
    let text = "# stands in for his clicks\n\nbook\tone.xlsx\t2024\nheading\tPottery\tClay\nheading\tRepairs\t\nbook\ttwo.xlsx\t2025\n";
    let plan = read_plan(text).unwrap();
    let wanted = Plan {
        books: vec![("one.xlsx".into(), 2024), ("two.xlsx".into(), 2025)],
        headings: vec![("Pottery".into(), Some("Clay".into())), ("Repairs".into(), None)],
    };
    assert_eq!(plan, wanted);
    assert_eq!(read_plan(&format!("\u{feff}{}", text.replace('\n', "\r\n"))), Ok(wanted));
    for (n, bad) in ["book\ta.xlsx", "book\ta.xlsx\t24", "book\ta.xlsx\tyear", "heading\tonly", "other\ta\tb", "book\t\t2024", "heading\t\tx"]
        .iter()
        .enumerate()
    {
        assert_eq!(read_plan(&format!("book\tx.xlsx\t2024\n{bad}\n")), Err(BadLine(2)), "{n}: {bad}");
    }
    // A heading said twice: the last word stands.
    let twice = read_plan("heading\tA\tOne\nheading\tA\tTwo\n").unwrap();
    assert_eq!(twice.headings, vec![("A".to_owned(), Some("Two".to_owned()))]);
}

/// A folder of his, as the command may use it: empty and his alone.
fn private(path: &Path) {
    std::fs::create_dir_all(path).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn an_out_folder_is_refused_for_each_reason() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let elsewhere = dir.path().join("elsewhere");
    private(&home);
    private(&elsewhere);
    let good = elsewhere.join("good");
    private(&good);
    assert!(refuse_out(&good, Some(&home)).is_ok());
    assert_eq!(refuse_out(&elsewhere.join("none"), Some(&home)), Err(Refused::Unusable));
    std::fs::write(elsewhere.join("file"), "x").unwrap();
    assert_eq!(refuse_out(&elsewhere.join("file"), Some(&home)), Err(Refused::Unusable));
    assert_eq!(refuse_out(&good, None), Err(Refused::Home));

    let full = elsewhere.join("full");
    private(&full);
    std::fs::write(full.join(".hidden"), "x").unwrap();
    assert_eq!(refuse_out(&full, Some(&home)), Err(Refused::NotEmpty));

    let open = elsewhere.join("open");
    private(&open);
    for mode in [0o750, 0o705, 0o770] {
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(refuse_out(&open, Some(&home)), Err(Refused::Readable), "{mode:o}");
    }

    // A repository in it, and one above it.
    let repo = elsewhere.join("repo");
    private(&repo.join(".git"));
    std::fs::set_permissions(&repo, std::fs::Permissions::from_mode(0o700)).unwrap();
    let above = repo.join("below");
    private(&above);
    assert_eq!(refuse_out(&above, Some(&home)), Err(Refused::Git));
    let inside = elsewhere.join("inside");
    private(&inside);
    std::fs::create_dir(inside.join(".git")).unwrap();
    assert_eq!(refuse_out(&inside, Some(&home)), Err(Refused::Git));

    // The folders that are copied to other places, also below others and through a link.
    for name in ["Desktop", "Documents", "Library/Mobile Documents", "Library/CloudStorage", "Dropbox", "Google Drive", "OneDrive"] {
        let synced = home.join(name);
        private(&synced);
        let below = synced.join("deeper/out");
        private(&below);
        assert_eq!(refuse_out(&synced.join("deeper"), Some(&home)), Err(Refused::Synced), "{name}");
        assert_eq!(refuse_out(&below, Some(&home)), Err(Refused::Synced), "{name}");
        let link = elsewhere.join(format!("link-{}", name.replace(['/', ' '], "-")));
        symlink(&below, &link).unwrap();
        assert_eq!(refuse_out(&link, Some(&home)), Err(Refused::Synced), "{name} by a link");
    }
    // A home folder that is itself reached by a link.
    let alias = dir.path().join("alias");
    symlink(&home, &alias).unwrap();
    assert_eq!(refuse_out(&home.join("Documents/deeper/out"), Some(&alias)), Err(Refused::Synced));
    // The words say nothing but the reason.
    for why in [Refused::Unusable, Refused::NotEmpty, Refused::Readable, Refused::Git, Refused::Synced, Refused::Home] {
        let text = why.to_string();
        assert!(text.starts_with("the output folder") && !text.contains('/'), "{text}");
    }
}

#[test]
fn the_rule_of_a_row_is_the_one_that_joined_it() {
    let days = [date(2025, 3, 10)];
    let dated = |d| row(Some(d), 1);
    assert_eq!(rule_of(&dated(date(2025, 3, 5)), None, &days), How::DayAndName);
    assert_eq!(rule_of(&dated(date(2025, 3, 15)), None, &days), How::DayAndName);
    assert_eq!(rule_of(&dated(date(2025, 3, 4)), None, &days), How::NameAlone);
    assert_eq!(rule_of(&dated(date(2025, 3, 16)), None, &days), How::NameAlone);
    assert_eq!(rule_of(&row(None, 1), None, &days), How::NameAlone);
    assert_eq!(rule_of(&dated(date(2025, 3, 10)), None, &[]), How::NameAlone);
    assert_eq!(rule_of(&row(None, 3), None, &days), How::Times);
    // The label knows: it is never second-guessed.
    assert_eq!(rule_of(&dated(date(2025, 3, 10)), Some(How::NameAlone), &days), How::NameAlone);
    assert_eq!(rule_of(&row(None, 1), Some(How::DayAndName), &days), How::DayAndName);
    // Across the end of a month and a year.
    assert_eq!(rule_of(&dated(date(2024, 12, 30)), None, &[date(2025, 1, 3)]), How::DayAndName);
    assert_eq!(rule_of(&dated(date(2024, 12, 27)), None, &[date(2025, 1, 3)]), How::NameAlone);
}

#[test]
fn shares_are_whole_per_cent_rounded_down() {
    assert_eq!(percent(2, 4), 50);
    assert_eq!(percent(4_310, 9_310), 46);
    assert_eq!(percent(1, 3), 33);
    assert_eq!(percent(2, 3), 66);
    assert_eq!(percent(0, 0), 0);
    assert_eq!(percent(5, 5), 100);
}

fn pair(rule: How, text: &str, row_day: Option<Date>, paid: &[Date]) -> Pair {
    Pair {
        rule,
        year: 2025,
        sheet: 1,
        cell: (2, 3),
        text: text.into(),
        day: row_day,
        amount: Money::from_cents(1_250),
        times: 1,
        charge_text: format!("{text} 01"),
        charge_days: paid.to_vec(),
        charge_amounts: vec![Money::from_cents(1_250); paid.len()],
        paper: "a/list.csv".into(),
        page: "row 7".into(),
    }
}

#[test]
fn pairs_come_doubtful_first_and_a_person_can_read_them() {
    let d = |m, day| Some(date(2025, m, day));
    let pairs = vec![
        pair(How::DayAndName, "ZED", d(3, 1), &[date(2025, 3, 2)]),
        pair(How::DayAndName, "ALF", d(3, 1), &[date(2025, 3, 6)]),
        pair(How::NameAlone, "MID", d(3, 1), &[date(2025, 3, 2)]),
        pair(How::DayAndName, "BEA", d(3, 1), &[date(2025, 3, 2)]),
        pair(How::NameAlone, "OLD", None, &[date(2025, 3, 2)]),
        pair(How::NameAlone, "FAR", d(1, 1), &[date(2025, 3, 2)]),
        Pair { times: 3, ..pair(How::Times, "TRI", None, &[date(2025, 3, 2), date(2025, 3, 9), date(2025, 4, 1)]) },
    ];
    let text = pairs_tsv(pairs, vec![]);
    let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
    let head = "rule\tyear\tsheet\tcell\ttext\tday\tamount\ttimes\tpayment\tpayment-day\tpayment-amount\tpaper\tpage";
    assert_eq!(text.lines().next(), Some(head));
    // Name alone first (no day first, then the days furthest apart), then the others by the days apart, then by shop.
    let order: Vec<&str> = lines[1..].iter().map(|f| f[4]).collect();
    assert_eq!(order, ["OLD", "FAR", "MID", "TRI", "ALF", "BEA", "ZED"]);
    let alf = &lines[5];
    let wanted = ["day-and-name", "2025", "1", "B3", "ALF", "2025-03-01", "12.50", "1", "ALF 01", "2025-03-06", "12.50", "a/list.csv", "row 7"];
    assert_eq!(alf[..], wanted);
    let tri = &lines[4];
    assert_eq!(tri[0..3], ["times", "2025", "1"]);
    assert_eq!(tri[5..11], ["", "12.50", "3", "TRI 01", "2025-03-02;2025-03-09;2025-04-01", "12.50;12.50;12.50"]);
    // A tab or a break inside a text cannot move a column.
    let odd = pairs_tsv(vec![pair(How::NameAlone, "A\tB\r\nC", None, &[date(2025, 3, 2)])], vec![]);
    assert_eq!(odd.lines().count(), 2);
    assert!(odd.lines().nth(1).unwrap().starts_with("name-alone\t2025\t1\tB3\tA B  C\t"), "{odd}");
    assert_eq!(pairs_tsv(vec![], vec![]).lines().count(), 1);
    // A text that begins like a formula is not one in a spreadsheet program.
    for lead in ["=SUM(A1)", "+1", "-1", "@x"] {
        let one = pairs_tsv(vec![pair(How::NameAlone, lead, None, &[date(2025, 3, 2)])], vec![]);
        let field = one.lines().nth(1).unwrap().split('\t').nth(4).unwrap().to_owned();
        assert_eq!(field, format!("'{lead}"));
    }
}

fn sheet(shape: Shape, sorts: &[Sort], totals: &[(i64, i64)]) -> Sheet {
    let at = Region { page: 1, left: 2, top: 3, right: 3, bottom: 4 };
    let rows = sorts.iter().map(|&sort| PastRow { sort, ..row(None, 1) }).collect();
    let totals = totals
        .iter()
        .map(|&(says, adds)| Total { at, heading: "H".into(), says: Money::from_cents(says), adds: Money::from_cents(adds) })
        .collect();
    Sheet { number: 1, name: "S".into(), shape, rows, totals, outside: vec![] }
}

fn tx(n: usize) -> TransactionId {
    TransactionId::parse(&format!("https://github.com/TTTSNB/harvest/id/t/{n:032x}")).unwrap()
}

fn at(line: u32) -> RowId {
    RowId { document: DocumentId::of(&[7; 32]), sheet: 1, row: line, column: 2 }
}

const REPORT: &str = "workbooks 9\nworkbooks-unreadable 1\nworkbooks-repeated 1\nworkbooks-past 1\nworkbooks-blank 1\n\
    workbooks-other 1\nworkbooks-old 1\nworkbooks-damaged 1\nworkbooks-too-large 1\nworkbooks-resaved 1\n\
    sheets-columns 1\nsheets-lines 2\nsheets-no-totals 3\nsheets-summary 4\nsheets-no-amounts 5\nsheets-hidden 6\n\
    rows-payment 1\nrows-several 2\nrows-empty 3\nrows-sum 4\nrows-shared 5\nrows-estimate 6\nrows-refund 7\n\
    totals-fit 1\ntotals-differ 1\n\
    rows-joined-day-and-name 1\nrows-joined-name-alone 1\nrows-joined-times 1\nrows-key 0\nrows-word 0\nrows-open 1\n\
    rows-carried-over 1\nrows-unmatched 1\n\
    labels 0\nlabels-day-and-name 0\nlabels-name-alone 0\nlabels-times 0\nlabels-key 0\nlabels-word 0\nshops 0\nshops-mixed 0\n\
    payments-asked 4\npayments-reached 2\nreach-by-number 50\nreach-by-money 46\n";

#[test]
fn the_report_has_its_counts_in_a_fixed_order() {
    // Each shape comes as often as its place in the order says, each sort too: so a line that counts
    // the wrong kind shows.
    let shapes = [Shape::Columns, Shape::Lines, Shape::NoTotals, Shape::Summary, Shape::NoAmounts, Shape::Hidden];
    let sorts = [Sort::Payment, Sort::Several, Sort::Empty, Sort::Sum, Sort::Shared, Sort::Estimate, Sort::Refund];
    let mut sheets: Vec<Sheet> = shapes.iter().enumerate().flat_map(|(n, &s)| (0..=n).map(move |_| sheet(s, &[], &[]))).collect();
    sheets[0].rows = sorts.iter().enumerate().flat_map(|(n, &sort)| (0..=n).map(move |_| PastRow { sort, ..row(None, 1) })).collect();
    sheets[0].totals = sheet(Shape::Columns, &[], &[(500, 500), (700, 650)]).totals;
    let book = |outcome, sheets| Opened::Book(Ok(Arc::new(Book { outcome, sheets })));
    let opened = [
        book(Outcome::Past, sheets),
        book(Outcome::Blank, vec![]),
        book(Outcome::Other, vec![]),
        Opened::Book(Err(BookError::Old)),
        Opened::Book(Err(BookError::Damaged)),
        Opened::Book(Err(BookError::TooLarge)),
        Opened::Book(Err(BookError::Resaved)),
        Opened::Unreadable,
        Opened::Repeated,
    ];
    let joined = |n: u32, row: PastRow, joined| (at(n), 2025, row, joined);
    let rows = [
        joined(1, row(Some(date(2025, 3, 5)), 1), Joined::To(vec![tx(1)])),
        joined(2, row(None, 1), Joined::To(vec![tx(2)])),
        joined(3, row(None, 3), Joined::To(vec![tx(3), tx(4), tx(5)])),
        joined(4, row(None, 1), Joined::Open { two_headings: false }),
        joined(5, row(None, 1), Joined::Carried),
        joined(6, row(None, 1), Joined::Unmatched),
        // A row that is no payment is not asked about its join.
        joined(7, PastRow { sort: Sort::Refund, ..row(None, 1) }, Joined::Unmatched),
    ];
    let labels = Labels::default();
    let day = |_: &TransactionId| -> Option<Date> { Some(date(2025, 3, 10)) };
    let reach = Reach { asked: 4, reached: 2, asked_cents: 9_310, reached_cents: 4_310 };
    let run = Run { opened: &opened, rows: &rows, labels: &labels, charge_days: &day, reach };
    assert_eq!(run.report(), REPORT);
    assert_eq!(run.report(), REPORT, "the same bytes twice");
    let nothing = Run { opened: &[], rows: &[], reach: Reach::default(), ..run };
    let report = nothing.report();
    assert!(report.starts_with("workbooks 0\nworkbooks-unreadable 0\n"), "{report}");
    assert!(report.ends_with("payments-asked 0\npayments-reached 0\nreach-by-number 0\nreach-by-money 0\n"), "{report}");
    assert_eq!(report.lines().count(), 45);
    assert_eq!(REPORT.lines().count(), 45);
}

/// Rows that are not joined, the one by the key of its text and the other by his word, are counted
/// apart, as are their labels; and `pairs.tsv` ends with a line for each of them.
#[test]
fn labels_by_key_and_by_word_are_counted_apart_and_listed() {
    use harvest_core::model::ids::{AccountId, CategoryId};
    let id = "https://github.com/TTTSNB/harvest/id/";
    let account = AccountId::parse(&format!("{id}a/{:032x}", 1)).unwrap();
    let category = CategoryId::parse(&format!("{id}c/{:032x}", 1)).unwrap();
    let charge = |n: usize, text: &str, merchant: u32| Payment {
        id: tx(n),
        account: account.clone(),
        day: date(2023, 1, 1),
        amount: Money::from_cents(999),
        texts: vec![Text::new(text)],
        merchant,
        may_be: true,
    };
    let charges = [charge(1, "CORNER CAFE 12", 1), charge(2, "ROSSO PIZZA DOWNTOWN 3", 2)];
    let named = |line: u32, name: &str| {
        let at = Region { page: 1, left: 4, top: line as i32, right: 5, bottom: line as i32 + 1 };
        PastRow { at, name: Some(name.into()), heading: "Supplies".into(), amount: Money::from_cents(100 * i64::from(line)), ..row(None, 1) }
    };
    let past = [named(1, "CORNER CAFE"), named(2, "Rosso Pizza"), named(3, "Ghost")];
    let joined_rows: Vec<PastJoinRow<'_>> = past.iter().enumerate().map(|(n, r)| PastJoinRow { id: at(n as u32 + 1), year: 2024, row: r }).collect();
    let headings = [(harvest_core::file::past::compared("Supplies"), category)].into();
    let (out, labels) = learn(&joined_rows, &charges, &Known { endings: vec![] }, &headings);
    let rows: Vec<_> = past.iter().zip(out).enumerate().map(|(n, (r, j))| (at(n as u32 + 1), 2024, r.clone(), j)).collect();
    let day = |_: &TransactionId| -> Option<Date> { None };
    let run = Run { opened: &[], rows: &rows, labels: &labels, charge_days: &day, reach: Reach::default() };
    let report = run.report();
    let line = |name: &str| report.lines().find(|l| l.starts_with(&format!("{name} "))).unwrap().to_owned();
    assert_eq!(
        ["rows-key", "rows-word", "rows-unmatched", "rows-open", "labels", "labels-key", "labels-word"].map(line),
        ["rows-key 1", "rows-word 1", "rows-unmatched 1", "rows-open 0", "labels 2", "labels-key 1", "labels-word 1"]
    );
    let labelled = |rule, text: &str, row: u32, shop: &str| Labelled { rule, year: 2024, sheet: 1, cell: (4, row), text: text.into(), shop: shop.into() };
    let pairs = vec![pair(How::DayAndName, "ZED", None, &[date(2025, 3, 2)])];
    let list = vec![labelled(How::Word, "Rosso lunch", 2, "ROSSO PIZZA 3"), labelled(How::Key, "CORNER\tCAFE", 1, "CORNER CAFE 12")];
    let text = pairs_tsv(pairs, list);
    let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert_eq!(lines[0].len(), 13);
    // Last, the key before the word, each with the shop's first text under `payment`.
    assert_eq!(lines[2], ["key", "2024", "1", "D1", "CORNER CAFE", "", "", "", "CORNER CAFE 12", "", "", "", ""]);
    assert_eq!(lines[3], ["word", "2024", "1", "D2", "Rosso lunch", "", "", "", "ROSSO PIZZA 3", "", "", "", ""]);
}

#[test]
fn a_place_on_paper_is_told_in_a_few_words() {
    let region = Region { page: 3, left: 10, top: 20, right: 30, bottom: 40 };
    assert_eq!(where_on_paper(Some(Spot::Cell { row: 8, column: 2 })), "row 8");
    assert_eq!(where_on_paper(Some(Spot::Page(region))), "page 3");
    assert_eq!(where_on_paper(None), "");
}

// ---- the command, over files of its own ----

fn library() -> PathBuf {
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from).unwrap_or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium/aarch64-apple-darwin/libpdfium.dylib")
    });
    assert!(path.is_file(), "PDFium is missing; run: python3 tools/fetch_pdfium.py");
    std::path::absolute(path).unwrap()
}

const HEADINGS: [&str; 5] = ["Pottery supplies", "Repairs", "Meals", "Office", "Travel"];

/// A name, a day, the column of the category and the cents.
type Line<'a> = (&'a str, (i32, u8, u8), usize, i64);

fn book(year: i32, rows: &[Line<'_>]) -> Vec<u8> {
    let rows = rows
        .iter()
        .map(|&(name, day, column, cents)| RowPlan {
            name: Some(name.to_owned()),
            day: DayPlan::Real(day),
            paid_with: None,
            amount: InColumn::One { column, cents },
        })
        .collect();
    let kind = SheetKind::Columns {
        total: Place::Below,
        names: Names::Left,
        headings: HEADINGS.iter().map(|h| (*h).to_owned()).collect(),
        rows,
        outside: None,
    };
    let sheets = vec![SheetPlan { name: "Costs".into(), hidden: false, kind }];
    make(&BookPlan { seed: 5, year, name_year: NameYear::None, sheets, traits: vec![], flaws: vec![] }).bytes
}

/// Two years of one list, and a workbook of each: 2024 holds the cafe, the clay and a cash job; 2025
/// the clay again, the stationer and a toll no paper shows.
struct Case {
    dir: tempfile::TempDir,
    home: PathBuf,
    tmp: PathBuf,
    out: PathBuf,
    books: PathBuf,
}

const LIST: &str = "Transaction Date,Transaction Description,Amount\n\
    2024-03-04,CEDAR CLAY SUPPLY,- $31.40\n\
    2024-05-10,BLUE KETTLE CAFE,- $12.50\n\
    2025-03-04,CEDAR CLAY SUPPLY,- $25.10\n\
    2025-06-02,BLUE KETTLE CAFE,- $18.00\n\
    2025-07-01,NORTHSTAR PAPER GOODS,- $40.00\n\
    2025-08-01,LOCAL GAS STATION,- $10.00\n";

fn case() -> Case {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (home, tmp, out) = (root.join("home"), root.join("tmp"), root.join("out"));
    for folder in [&home, &tmp, &out] {
        private(folder);
    }
    std::fs::create_dir_all(root.join("papers/walnut")).unwrap();
    std::fs::write(root.join("papers/walnut/list.csv"), LIST).unwrap();
    std::fs::write(root.join("secretname-2024.xlsx"), book(2024, &[
        ("CEDAR CLAY SUPPLY", (2024, 3, 4), 0, 3_140),
        ("BLUE KETTLE CAFE", (2024, 5, 10), 2, 1_250),
        ("Cash job", (2024, 6, 1), 1, 999),
    ]))
    .unwrap();
    std::fs::write(root.join("secretname-2025.xlsx"), book(2025, &[
        ("CEDAR CLAY SUPPLY", (2025, 3, 4), 0, 2_510),
        ("NORTHSTAR PAPER GOODS", (2025, 7, 1), 3, 4_000),
        ("Roadside tolls", (2025, 9, 9), 4, 700),
        // The cafe, but not an amount the papers have: it only says which shop he meant.
        ("BLUE KETTLE CAFE", (2025, 5, 5), 2, 555),
    ]))
    .unwrap();
    let books = root.join("books.tsv");
    let text = format!(
        "book\t{0}/secretname-2024.xlsx\t2024\nbook\t{0}/secretname-2025.xlsx\t2025\n\
         heading\tPottery supplies\tClay stock\nheading\tRepairs\t\nheading\tMeals\tCafe meals\n\
         heading\tOffice\tPaper\nheading\tTravel\tJourneys\n",
        root.display()
    );
    std::fs::write(&books, text).unwrap();
    Case { dir, home, tmp, out, books }
}

struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Case {
    fn run_into(&self, out: &Path) -> Ran {
        let output = Command::new(env!("CARGO_BIN_EXE_harvest-cli"))
            .args(["past-check", "--year", "2025", "--papers"])
            .arg(self.dir.path().join("papers"))
            .arg("--books")
            .arg(&self.books)
            .arg("--out")
            .arg(out)
            .arg("--pdfium")
            .arg(library())
            .env("HOME", &self.home)
            .env("TMPDIR", &self.tmp)
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        Ran { code: output.status.code(), out: text(output.stdout), err: text(output.stderr) }
    }
    fn run(&self) -> Ran {
        self.run_into(&self.out)
    }
    /// Nothing of the run is left where it was made.
    fn scratch_is_empty(&self) -> bool {
        std::fs::read_dir(&self.tmp).unwrap().next().is_none()
    }
}

const COUNTS: &str = "workbooks 2\nworkbooks-unreadable 0\nworkbooks-repeated 0\nworkbooks-past 2\nworkbooks-blank 0\n\
    workbooks-other 0\nworkbooks-old 0\nworkbooks-damaged 0\nworkbooks-too-large 0\nworkbooks-resaved 0\n\
    sheets-columns 2\nsheets-lines 0\nsheets-no-totals 0\nsheets-summary 0\nsheets-no-amounts 0\nsheets-hidden 0\n\
    rows-payment 7\nrows-several 0\nrows-empty 0\nrows-sum 0\nrows-shared 0\nrows-estimate 0\nrows-refund 0\n\
    totals-fit 10\ntotals-differ 0\n\
    rows-joined-day-and-name 4\nrows-joined-name-alone 0\nrows-joined-times 0\nrows-key 1\nrows-word 0\nrows-open 0\n\
    rows-carried-over 0\nrows-unmatched 2\n\
    labels 5\nlabels-day-and-name 4\nlabels-name-alone 0\nlabels-times 0\nlabels-key 1\nlabels-word 0\nshops 3\nshops-mixed 0\n\
    payments-asked 4\npayments-reached 2\nreach-by-number 50\nreach-by-money 46\n";

/// K20. Exact counts over papers and workbooks of two years; the reach leaves out the workbook of
/// the year itself (the stationer is in it, and is not counted); nothing private on either stream;
/// the same bytes twice; nothing of the records is left.
#[test]
fn check_by_hand() {
    let c = case();
    let first = c.run();
    assert_eq!((first.code, first.err.as_str()), (Some(0), ""), "{}", first.err);
    assert_eq!(first.out, COUNTS);
    assert!(c.scratch_is_empty(), "the records of the run were left");

    // Planted words, in every place: file names, shops, headings, categories, amounts, days, folders.
    let planted = [
        "secretname", "walnut", "list.csv", "CEDAR", "KETTLE", "NORTHSTAR", "STATION", "Cash job", "Roadside", "Pottery", "Clay stock",
        "Cafe meals", "Journeys", "Paper", "31.40", "3140", "1250", "2024", "2025", "03-04", "home", "tmp", "books.tsv", "out",
    ];
    for word in planted {
        assert!(!first.out.contains(word) && !first.err.contains(word), "{word}");
    }

    let pairs = std::fs::read_to_string(c.out.join("pairs.tsv")).unwrap();
    assert_eq!(std::fs::read_dir(&c.out).unwrap().count(), 1);
    let lines: Vec<Vec<&str>> = pairs.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(lines.len(), 6, "{pairs}");
    let shops: Vec<&str> = lines[1..5].iter().map(|f| f[4]).collect();
    assert_eq!(shops, ["BLUE KETTLE CAFE", "CEDAR CLAY SUPPLY", "CEDAR CLAY SUPPLY", "NORTHSTAR PAPER GOODS"]);
    // At the end, the row that only has a shop's key, with the first text of that shop's payments.
    let (rule, rest) = (lines[5][0], &lines[5][4..]);
    assert_eq!((rule, rest[0], rest[4]), ("key", "BLUE KETTLE CAFE", "BLUE KETTLE CAFE"), "{pairs}");
    assert_eq!(lines[5].len(), 13);
    let cafe = &lines[1];
    assert_eq!((cafe[0], cafe[1], cafe[2], cafe[5], cafe[6], cafe[7]), ("day-and-name", "2024", "1", "2024-05-10", "12.50", "1"));
    assert!(cafe[3].chars().next().is_some_and(|c| c.is_ascii_uppercase()) && cafe[3].ends_with(|c: char| c.is_ascii_digit()), "{}", cafe[3]);
    // The payment's text, day and amount, then the paper and where in it.
    assert_eq!(cafe[8..], ["BLUE KETTLE CAFE", "2024-05-10", "12.50", "walnut/list.csv", "row 3"]);

    // Two runs, the same bytes.
    let again = std::fs::create_dir(c.dir.path().join("out2")).map(|()| c.dir.path().join("out2")).unwrap();
    private(&again);
    let second = c.run_into(&again);
    assert_eq!((second.code, second.out.as_str()), (Some(0), COUNTS));
    assert_eq!(std::fs::read_to_string(again.join("pairs.tsv")).unwrap(), pairs);
    assert!(c.scratch_is_empty());
}

/// Each reason to refuse the folder: code 2 and fixed words, nothing written, nothing made.
#[test]
fn an_out_folder_is_refused_before_anything_is_written() {
    let c = case();
    let root = c.dir.path();
    let say = |ran: &Ran, words: &str| {
        assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (Some(2), "", words), "{}", ran.err);
        assert!(c.scratch_is_empty());
    };
    let full = root.join("full");
    private(&full);
    std::fs::write(full.join("keep"), "mine").unwrap();
    say(&c.run_into(&full), "the output folder is not empty\n");
    assert_eq!(std::fs::read_to_string(full.join("keep")).unwrap(), "mine");
    assert_eq!(std::fs::read_dir(&full).unwrap().count(), 1);

    let open = root.join("open");
    private(&open);
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
    say(&c.run_into(&open), "the output folder can be read by others\n");

    let repo = root.join("repo/out");
    private(&repo);
    private(&root.join("repo/.git"));
    say(&c.run_into(&repo), "the output folder is in a repository\n");

    let synced = c.home.join("Documents/out");
    private(&synced);
    let link = root.join("link");
    symlink(&synced, &link).unwrap();
    say(&c.run_into(&link), "the output folder is in a folder that is copied to other places\n");
    say(&c.run_into(&root.join("none")), "the output folder cannot be used\n");
    assert!(!root.join("none").exists());
    for folder in [&open, &repo, &synced] {
        assert_eq!(std::fs::read_dir(folder).unwrap().count(), 0);
    }
}

#[test]
fn what_cannot_be_done_is_told_in_fixed_words() {
    let c = case();
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_harvest-cli")).arg("past-check").args(args).env("TMPDIR", &c.tmp).output().unwrap();
        (output.status.code(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap())
    };
    let (code, out, err) = run(&["--year"]);
    assert!(code == Some(2) && out.is_empty() && err.starts_with("usage:"), "{err}");

    // A books file that is not in its form: the number of the line, and nothing else.
    std::fs::write(&c.books, "book\tsecretname.xlsx\t2024\nsecret words\n").unwrap();
    let out = c.out.display().to_string();
    let papers = c.dir.path().join("papers").display().to_string();
    let books = c.books.display().to_string();
    let lib = library().display().to_string();
    let args = ["--year", "2025", "--papers", &papers, "--books", &books, "--out", &out, "--pdfium", &lib];
    let (code, out, err) = run(&args);
    assert_eq!((code, out.as_str(), err.as_str()), (Some(2), "", "line 2 of the books file is not in its form\n"));
    // No books file; a file that is not there.
    let gone = c.dir.path().join("gone.tsv").display().to_string();
    let args2 = ["--year", "2025", "--papers", &papers, "--books", &gone, "--out", &c.out.display().to_string(), "--pdfium", &lib];
    let (code, out, err) = run(&args2);
    assert_eq!((code, out.as_str(), err.as_str()), (Some(2), "", "the books file cannot be read\n"));
    // A year nobody can use.
    std::fs::write(&c.books, format!("book\t{}/secretname-2024.xlsx\t1800\n", c.dir.path().display())).unwrap();
    let (code, out, err) = run(&args);
    assert_eq!((code, out.as_str(), err.as_str()), (Some(2), "", "the workbooks could not be set up\n"));
    // Papers that give nothing.
    std::fs::write(&c.books, "").unwrap();
    let empty = c.dir.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    let args3 = ["--year", "2025", "--papers", &empty.display().to_string(), "--books", &books, "--out", &c.out.display().to_string(), "--pdfium", &lib];
    let (code, out, err) = run(&args3);
    assert_eq!((code, out.as_str(), err.as_str()), (Some(2), "", "no paper could be filed\n"));
    assert!(c.scratch_is_empty(), "the records are removed after an error too");
    assert_eq!(std::fs::read_dir(&c.out).unwrap().count(), 0);
}

/// A file that is no workbook, one twice, and one that is not there are counted, never named.
#[test]
fn files_that_are_no_workbooks_are_counted() {
    let c = case();
    let root = c.dir.path();
    std::fs::write(root.join("bad.xlsx"), b"not a workbook").unwrap();
    std::fs::copy(root.join("secretname-2024.xlsx"), root.join("copy.xlsx")).unwrap();
    let mut text = std::fs::read_to_string(&c.books).unwrap();
    text.push_str(&format!("book\t{0}/bad.xlsx\t2023\nbook\t{0}/copy.xlsx\t2024\nbook\t{0}/missing.xlsx\t2022\n", root.display()));
    std::fs::write(&c.books, text).unwrap();
    let ran = c.run();
    assert_eq!((ran.code, ran.err.as_str()), (Some(0), ""), "{}", ran.err);
    let wanted = COUNTS
        .replace("workbooks 2\nworkbooks-unreadable 0\nworkbooks-repeated 0\nworkbooks-past 2", "workbooks 5\nworkbooks-unreadable 1\nworkbooks-repeated 1\nworkbooks-past 2")
        .replace("workbooks-damaged 0", "workbooks-damaged 1");
    assert_eq!(ran.out, wanted);
    for word in ["bad", "copy", "missing", "secretname"] {
        assert!(!ran.out.contains(word) && !ran.err.contains(word), "{word}");
    }
}

/// A family of three workbooks and the papers of two years, as lists: the same bytes twice, and a
/// line of `pairs.tsv` for each row joined.
#[test]
fn a_family_of_years_is_checked() {
    use harvest_synth::workbook::years;
    let family = years(7, 2025);
    let c = case();
    let root = c.dir.path();
    std::fs::remove_dir_all(root.join("papers")).unwrap();
    std::fs::create_dir(root.join("papers")).unwrap();
    for n in 0..family.papers.papers.len() {
        let mut list = String::from("Transaction Date,Transaction Description,Amount\n");
        for r in family.papers.rows.iter().filter(|r| r.paper == n) {
            let (y, m, d) = r.day;
            let sign = if r.cents > 0 { "- " } else { "" };
            list += &format!("{y:04}-{m:02}-{d:02},{},{sign}${}.{:02}\n", r.text, r.cents.abs() / 100, r.cents.abs() % 100);
        }
        std::fs::write(root.join(format!("papers/list-{n}.csv")), list).unwrap();
    }
    let mut text = String::new();
    for (n, (year, made)) in family.books.iter().enumerate() {
        std::fs::write(root.join(format!("book-{n}.xlsx")), &made.bytes).unwrap();
        text += &format!("book\t{}/book-{n}.xlsx\t{year}\n", root.display());
    }
    for heading in ["Supplies", "Repairs", "Meals", "Office", "Travel", "Postage"] {
        text += &format!("heading\t{heading}\tCategory {heading}\n");
    }
    std::fs::write(&c.books, text).unwrap();
    let first = c.run();
    assert_eq!(first.code, Some(0), "{}", first.err);
    let number = |name: &str| -> usize {
        let line = first.out.lines().find(|l| l.starts_with(&format!("{name} "))).unwrap();
        line.rsplit(' ').next().unwrap().parse().unwrap()
    };
    assert_eq!((number("workbooks"), number("workbooks-past"), number("sheets-columns") > 0), (3, 3, true), "{}", first.out);
    let joined = number("rows-joined-day-and-name") + number("rows-joined-name-alone") + number("rows-joined-times");
    assert!(joined > 0 && number("labels") >= joined && number("payments-asked") > 0, "{}", first.out);
    let pairs = std::fs::read_to_string(c.out.join("pairs.tsv")).unwrap();
    let by_text = number("rows-key") + number("rows-word");
    assert_eq!(pairs.lines().count() - 1, joined + by_text, "a line for each joined row, and for each label by key or word");
    assert!(pairs.lines().filter(|l| l.starts_with("word\t")).count() == number("labels-word"), "{}", first.out);
    for word in ["CEDARBROOK", "KETTLE", "NORTHSTAR", "Cedar bread", "Category", "book-", "list-"] {
        assert!(!first.out.contains(word) && !first.err.contains(word), "{word}");
    }
    let again = root.join("again");
    private(&again);
    let second = c.run_into(&again);
    assert_eq!((second.code, &second.out), (Some(0), &first.out));
    assert_eq!(std::fs::read_to_string(again.join("pairs.tsv")).unwrap(), pairs);
    assert!(c.scratch_is_empty());
}

/// Without a workbook nothing is said by anyone, and the papers still stand: nothing is reached.
#[test]
fn without_workbooks_nothing_is_reached() {
    let c = case();
    std::fs::write(&c.books, "# nothing yet\n").unwrap();
    let ran = c.run();
    assert_eq!((ran.code, ran.err.as_str()), (Some(0), ""), "{}", ran.err);
    let wanted = "workbooks 0\n";
    assert!(ran.out.starts_with(wanted) && ran.out.contains("labels 0\n") && ran.out.contains("payments-asked 4\npayments-reached 0\n"));
    assert!(ran.out.ends_with("reach-by-number 0\nreach-by-money 0\n"));
    assert_eq!(std::fs::read_to_string(c.out.join("pairs.tsv")).unwrap().lines().count(), 1);
}
