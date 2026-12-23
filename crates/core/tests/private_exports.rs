//! E10 and E10b. The two ignored tests run on the maintainer's computer over real files named by
//! `HARVEST_PRIVATE_ROWS`, a folder outside the repository:
//! - `exports/<n>.csv`, the files, and `exports/<n>.json`, an array of
//!   `{"day":"2025-03-04","cents":-4000}`: the rows expected, with the sign as printed;
//! - `statements/<n>.pdf`, the statements of the same card.
//!
//! What they print holds file numbers, layout names, refusal names, row numbers and counts: never an
//! amount, a day or a text. No message of theirs may hold a path.
use harvest_core::{
    pdf::Engine,
    read::{layout_of, printed, read, read_table, Cell, Date, Proof, Reading, Refusal},
    table::rows,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// Whether all is well, and what may be said about it.
struct Outcome {
    passed: bool,
    said: String,
}

/// The files `<n>.<extension>` of a folder, by number.
fn numbered(folder: &Path, extension: &str) -> Vec<(u32, PathBuf)> {
    let mut found: Vec<(u32, PathBuf)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|x| x == extension))
        .filter_map(|path| Some((path.file_stem()?.to_str()?.parse().ok()?, path)))
        .collect();
    found.sort();
    found
}

type Rows = BTreeMap<(String, i64), usize>;

/// The expected rows, strictly: anything else is `None`, never fewer rows.
fn expected(text: &str) -> Option<Rows> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let inside = text.strip_prefix('[')?.strip_suffix(']')?;
    let mut rows = Rows::new();
    if inside.is_empty() {
        return Some(rows);
    }
    for object in inside.strip_prefix('{')?.strip_suffix('}')?.split("},{") {
        let (mut day, mut cents) = (None, None);
        for pair in object.split(',') {
            match pair.split_once(':')? {
                ("\"day\"", value) => day = Some(value.strip_prefix('"')?.strip_suffix('"').filter(|d| d.len() == 10)?),
                ("\"cents\"", value) => cents = Some(value.parse::<i64>().ok()?),
                _ => return None,
            }
        }
        *rows.entry((day?.to_owned(), cents?)).or_default() += 1;
    }
    Some(rows)
}

fn iso(date: Date) -> String {
    format!("{}-{:02}-{:02}", date.year, date.month, date.day)
}

/// The day of a row that was set aside, which the reading does not give: in each form a layout prints.
fn day_of(cell: &str) -> Option<String> {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    if let Some((month, rest)) = cell.split_once(' ').filter(|(month, _)| MONTHS.contains(month)) {
        let (day, year) = rest.split_once(", ")?;
        let month = MONTHS.iter().position(|m| *m == month)? + 1;
        return Some(format!("{year}-{month:02}-{:02}", day.parse::<u8>().ok()?));
    }
    if cell.get(2..3) == Some("/") {
        return Some(format!("{}-{}-{}", cell.get(6..10)?, cell.get(..2)?, cell.get(3..5)?));
    }
    cell.get(..10).map(str::to_owned)
}

/// The day and amount, as printed, of each row the reading set aside.
fn set_aside(bytes: &[u8], reading: &Reading) -> Option<Vec<(String, i64)>> {
    let records = rows(bytes).ok()?;
    let column = |cells: &[String], names: &[&str]| {
        names.iter().find_map(|name| cells.iter().position(|c| c.trim() == *name))
    };
    let dates: &[&str] = &["Datetime", "Date", "Transaction Date"];
    let amounts: &[&str] = &["Amount (total)", "Gross", "Amount"];
    let heading = records.iter().find(|r| column(&r.cells, dates).is_some() && column(&r.cells, amounts).is_some())?;
    let (date, amount) = (column(&heading.cells, dates)?, column(&heading.cells, amounts)?);
    reading
        .set_aside()
        .iter()
        .map(|region| {
            let record = records.get(usize::try_from(region.top).ok()?.checked_sub(1)?)?;
            let value = printed(reading.layout(), Cell::Amount, record.cells.get(amount)?)?;
            Some((day_of(record.cells.get(date)?)?, value.cents()))
        })
        .collect()
}

/// The column, from 1, of the fee cell beside an amount.
fn fee_column(bytes: &[u8], reading: &Reading) -> Option<i32> {
    if !matches!(reading.layout(), "app-running" | "app-list") {
        return None;
    }
    let records = rows(bytes).ok()?;
    let at = records.iter().find_map(|r| r.cells.iter().position(|c| matches!(c.trim(), "Fee" | "Fees")))?;
    i32::try_from(at + 1).ok()
}

/// One export against its expected rows.
fn compared(number: u32, bytes: &[u8], wanted: &Rows) -> Outcome {
    let layout = layout_of(bytes).unwrap_or("unknown");
    let failed = |why: String| Outcome { passed: false, said: format!("file {number} {layout}: {why}\n") };
    let reading = match read_table(bytes) {
        Ok(reading) => reading,
        Err(refusal) => return failed(refused(&refusal)),
    };
    let Some(aside) = set_aside(bytes, &reading) else { return failed("a set aside row could not be read".to_owned()) };
    // A fee that a layout prints beside an amount is a line of its own, and no row. It is known by
    // its column, since the fee of a pending or held row has that row's kind.
    let fees = fee_column(bytes, &reading);
    let mut got = Rows::new();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for line in reading.lines() {
        *kinds.entry(format!("{:?}", line.kind)).or_default() += 1;
        if Some(line.amount.region.left) != fees {
            let day = line.made.as_ref().map_or_else(String::new, |d| iso(d.value));
            *got.entry((day, -line.amount.value.cents())).or_default() += 1;
        }
    }
    for row in aside {
        *got.entry(row).or_default() += 1;
    }
    let beyond = |a: &Rows, b: &Rows| a.iter().map(|(k, n)| n.saturating_sub(*b.get(k).unwrap_or(&0))).sum::<usize>();
    let (missing, extra) = (beyond(wanted, &got), beyond(&got, wanted));
    let other = kinds.get("Other").copied().unwrap_or(0);
    let counts: Vec<String> = kinds.iter().map(|(kind, n)| format!("{kind} {n}")).collect();
    let said = format!(
        "file {number} {}: rows {}, expected {}, missing {missing}, extra {extra}; {}\n",
        reading.layout(),
        got.values().sum::<usize>(),
        wanted.values().sum::<usize>(),
        counts.join(", ")
    );
    Outcome { passed: missing + extra + other == 0, said }
}

/// The refusal by name, with the row where it has one.
fn refused(refusal: &Refusal) -> String {
    let row = match refusal {
        Refusal::BadTable(at)
        | Refusal::UnknownWord(at)
        | Refusal::RowSum(at)
        | Refusal::BrokenChain(at)
        | Refusal::BadDate(at)
        | Refusal::BadAmount(at)
        | Refusal::UnreadRow(at) => format!(" at row {}", at.top),
        _ => String::new(),
    };
    format!("refused {refusal}{row}")
}

/// E10
fn exports_equal_the_expected_rows(folder: &Path) -> Outcome {
    let files = numbered(&folder.join("exports"), "csv");
    let mut all = Outcome { passed: !files.is_empty(), said: format!("files {}\n", files.len()) };
    for (number, path) in files {
        let wanted = std::fs::read_to_string(path.with_extension("json")).ok().and_then(|text| expected(&text));
        let one = match (std::fs::read(&path), wanted) {
            (Ok(bytes), Some(wanted)) => compared(number, &bytes, &wanted),
            (Err(_), _) => Outcome { passed: false, said: format!("file {number}: unreadable\n") },
            (_, None) => Outcome { passed: false, said: format!("file {number}: expected rows unreadable\n") },
        };
        all.passed &= one.passed;
        all.said += &one.said;
    }
    all
}

fn engine() -> Engine {
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from).unwrap_or_else(|| {
        let (target, name) =
            if cfg!(windows) { ("x86_64-pc-windows-msvc", "pdfium.dll") } else { ("aarch64-apple-darwin", "libpdfium.dylib") };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    });
    assert!(path.is_file(), "PDFium is missing; run: python3 tools/fetch_pdfium.py");
    Engine::load(&path).expect("the pinned library loads")
}

/// E10b
fn lists_stand_on_statements(folder: &Path) -> Outcome {
    let engine = engine();
    let mut out = Outcome { passed: true, said: String::new() };
    let mut statements: Vec<Reading> = Vec::new();
    for (number, path) in numbered(&folder.join("statements"), "pdf") {
        let pages = std::fs::read(&path).ok().and_then(|bytes| engine.pages(&bytes).ok());
        let why = match pages.map(|pages| read(&pages)) {
            // A yearly report repeats the charges of the statements.
            Some(Ok(reading)) => {
                if reading.proof() == Proof::Balanced {
                    statements.push(reading);
                }
                continue;
            }
            Some(Err(refusal)) => refused(&refusal),
            None => "unreadable".to_owned(),
        };
        out.passed = false;
        out.said += &format!("statement {number}: {why}\n");
    }
    let mut layouts: Vec<&str> = statements.iter().map(Reading::layout).collect();
    layouts.sort_unstable();
    layouts.dedup();
    let mut lists = 0;
    for (number, path) in numbered(&folder.join("exports"), "csv") {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        if layout_of(&bytes) != Some("card-list") {
            continue;
        }
        lists += 1;
        let list = match read_table(&bytes) {
            Ok(list) => list,
            Err(refusal) => {
                out.passed = false;
                out.said += &format!("file {number} card-list: {}\n", refused(&refusal));
                continue;
            }
        };
        // Each list is matched by itself, a line of a statement used once.
        let mut free: Vec<_> = statements.iter().flat_map(Reading::lines).collect();
        let (mut matched, mut unmatched, mut outside) = (0, 0, 0);
        for row in list.lines() {
            let made = row.made.as_ref().map(|d| d.value);
            let posted = row.posted.as_ref().map(|d| d.value);
            let like = |line: &&harvest_core::read::Line| {
                let day = line.made.as_ref().map(|d| d.value);
                let after = line.posted.as_ref().map(|d| d.value);
                line.amount.value == row.amount.value && day == made && (after.is_none() || after == posted)
            };
            let undated = |line: &&harvest_core::read::Line| {
                line.amount.value == row.amount.value && line.made.is_none() && line.posted.is_none()
            };
            if let Some(at) = free.iter().position(like).or_else(|| free.iter().position(undated)) {
                free.remove(at);
                matched += 1;
            } else if statements.iter().any(|s| posted.is_some_and(|d| d >= s.period()[0] && d <= s.period()[1])) {
                unmatched += 1;
            } else {
                outside += 1;
            }
        }
        out.passed &= unmatched == 0;
        out.said += &format!(
            "file {number} card-list against {}: matched {matched}, unmatched {unmatched}, outside {outside}\n",
            layouts.join(" and ")
        );
    }
    out.passed &= lists > 0 && !statements.is_empty();
    out
}

fn private() -> PathBuf {
    std::env::var_os("HARVEST_PRIVATE_ROWS").map(PathBuf::from).expect("HARVEST_PRIVATE_ROWS names the folder")
}

#[test]
#[ignore = "needs the maintainer's files"]
fn private_exports() {
    let outcome = exports_equal_the_expected_rows(&private());
    print!("{}", outcome.said);
    assert!(outcome.passed, "the rows differ");
}

#[test]
#[ignore = "needs the maintainer's files"]
fn private_list_beside_statements() {
    let outcome = lists_stand_on_statements(&private());
    print!("{}", outcome.said);
    assert!(outcome.passed, "rows of a list are on no statement");
}

mod on_generated_files {
    use super::*;
    use harvest_synth::{
        make,
        table::{card_list_of, make_table, TableFlaw, TablePlan, TableShape, TableTrait, TableTruth},
        Plan, Shape,
    };

    fn plan(shape: TableShape, seed: u64, traits: &[TableTrait]) -> TablePlan {
        TablePlan { shape, seed, lines: 6, traits: traits.to_vec(), flaws: vec![] }
    }

    fn rows_of(truth: &TableTruth) -> Vec<String> {
        truth.rows.iter().map(|r| format!("{{\"day\":\"{}-{:02}-{:02}\",\"cents\":{}}}", r.day.0, r.day.1, r.day.2, r.printed)).collect()
    }

    fn put(folder: &Path, number: u32, bytes: &[u8], expected: &[String]) {
        std::fs::create_dir_all(folder.join("exports")).unwrap();
        std::fs::write(folder.join(format!("exports/{number}.csv")), bytes).unwrap();
        std::fs::write(folder.join(format!("exports/{number}.json")), format!("[\n {}\n]\n", expected.join(",\n "))).unwrap();
    }

    /// Nothing of a file's amounts, days or texts is in what was said.
    fn says_nothing_of(said: &str, truth: &TableTruth) {
        for line in &truth.lines {
            for text in line.description.iter().chain(line.id.iter()).chain([&line.text]) {
                assert!(!said.contains(text.as_str()), "{said}");
            }
            assert!(!said.contains(&line.cents.unsigned_abs().to_string()), "{said}");
            assert!(!said.contains(&format!("{}-{:02}", line.made.0, line.made.1)), "{said}");
        }
    }

    #[test]
    fn expected_rows_are_compared() {
        use TableShape::{AppList, AppMonth, AppRunning, BankList, CardList, PayList};
        use TableTrait as T;
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        assert!(!exports_equal_the_expected_rows(root).passed, "no files is no proof");
        let plans = [
            plan(AppMonth(22), 1, &[T::Fee, T::PaidByBank, T::ZeroRow]),
            plan(AppRunning(41), 2, &[T::Fee, T::Conversion, T::Pending, T::ZeroRow]),
            plan(AppList, 3, &[T::Fee, T::ZeroRow]),
            plan(BankList, 4, &[T::ZeroRow]),
            plan(CardList, 5, &[T::Fee, T::ZeroRow]),
            plan(PayList, 6, &[T::EqualRows]),
        ];
        let made: Vec<_> = plans.iter().map(make_table).collect();
        for (n, made) in made.iter().enumerate() {
            put(root, n as u32 + 1, &made.csv, &rows_of(&made.truth));
        }
        let outcome = exports_equal_the_expected_rows(root);
        assert!(outcome.passed, "{}", outcome.said);
        for (n, name) in ["app-month", "app-running", "app-list", "bank-list", "card-list", "pay-list"].iter().enumerate() {
            let start = format!("file {} {name}: ", n + 1);
            let line = outcome.said.lines().find(|l| l.starts_with(&start)).unwrap_or_default();
            assert!(line.contains("missing 0, extra 0"), "{}", outcome.said);
            assert!(line.contains(&format!("rows {}", made[n].truth.rows.len())), "{}", outcome.said);
        }
        assert!(outcome.said.contains("Paid ") && outcome.said.contains("Fee "), "{}", outcome.said);
        made.iter().for_each(|m| says_nothing_of(&outcome.said, &m.truth));

        // One row too few and one of another amount.
        let mut expected = rows_of(&made[3].truth);
        expected.remove(0);
        expected[0] = "{\"cents\":1,\"day\":\"2000-01-01\"}".to_owned();
        put(root, 4, &made[3].csv, &expected);
        let outcome = exports_equal_the_expected_rows(root);
        assert!(!outcome.passed && outcome.said.contains("file 4 bank-list: rows "), "{}", outcome.said);
        assert!(outcome.said.contains("missing 1, extra 2"), "{}", outcome.said);
        says_nothing_of(&outcome.said, &made[3].truth);
        // An unknown word of a row is no failure of the reader, but no line may be `Other`.
        let unknown = make_table(&plan(PayList, 7, &[T::UnknownType]));
        put(root, 4, &unknown.csv, &rows_of(&unknown.truth));
        let outcome = exports_equal_the_expected_rows(root);
        assert!(!outcome.passed && outcome.said.contains("Other 1"), "{}", outcome.said);
        // A refusal is named with its row.
        let broken = make_table(&TablePlan { flaws: vec![TableFlaw::ExtraCell(2)], ..plan(BankList, 4, &[]) });
        put(root, 4, &broken.csv, &rows_of(&broken.truth));
        let outcome = exports_equal_the_expected_rows(root);
        assert!(!outcome.passed, "{}", outcome.said);
        assert!(outcome.said.contains("file 4 bank-list: refused bad-table at row 4\n"), "{}", outcome.said);
        says_nothing_of(&outcome.said, &broken.truth);
        // Expected rows that cannot be read are not taken for none.
        put(root, 4, &made[3].csv, &["{\"day\":1}".to_owned()]);
        let outcome = exports_equal_the_expected_rows(root);
        assert!(!outcome.passed && outcome.said.contains("file 4: expected rows unreadable"), "{}", outcome.said);
    }

    #[test]
    fn list_rows_are_looked_for_on_statements() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        assert!(!lists_stand_on_statements(root).passed, "no files is no proof");
        let statement = |shape, month| {
            make(&Plan { shape, seed: u64::from(month), closing: (2025, month, 20), lines: 8, flaws: vec![], traits: vec![] })
        };
        for shape in [Shape::OneDateCard, Shape::TwoDateCard] {
            let folder = tempfile::tempdir().unwrap();
            let root = folder.path();
            std::fs::create_dir_all(root.join("statements")).unwrap();
            let months = [statement(shape, 3), statement(shape, 5)];
            for (n, made) in months.iter().enumerate() {
                std::fs::write(root.join(format!("statements/{}.pdf", n + 1)), &made.pdf).unwrap();
            }
            let total: usize = months.iter().map(|m| m.truth.lines.len()).sum();
            // The same list twice: each file is matched by itself.
            let list = card_list_of(&[&months[0].truth, &months[1].truth], 1);
            put(root, 1, &list.csv, &[]);
            put(root, 2, &list.csv, &[]);
            let outcome = lists_stand_on_statements(root);
            assert!(outcome.passed, "{}", outcome.said);
            let wanted = format!("matched {total}, unmatched 0, outside 0");
            assert_eq!(outcome.said.lines().filter(|l| l.contains(&wanted)).count(), 2, "{}", outcome.said);
            assert!(outcome.said.contains("card-list"), "{}", outcome.said);
            says_nothing_of(&outcome.said, &list.truth);

            // A month without a statement is outside; a charge of a covered month that no statement has is not.
            let more = statement(shape, 9);
            let list = card_list_of(&[&months[0].truth, &months[1].truth, &more.truth], 1);
            put(root, 1, &list.csv, &[]);
            std::fs::remove_file(root.join("exports/2.csv")).unwrap();
            let outcome = lists_stand_on_statements(root);
            let wanted = format!("matched {total}, unmatched 0, outside {}", more.truth.lines.len());
            assert!(outcome.passed && outcome.said.contains(&wanted), "{}", outcome.said);
            let mut other = months[1].truth.clone();
            other.lines[0].cents.value += 1;
            let list = card_list_of(&[&months[0].truth, &other], 1);
            put(root, 1, &list.csv, &[]);
            let outcome = lists_stand_on_statements(root);
            assert!(!outcome.passed && outcome.said.contains("unmatched 1,"), "{}", outcome.said);
            says_nothing_of(&outcome.said, &list.truth);
        }
        // A statement that is refused is named.
        std::fs::create_dir_all(root.join("statements")).unwrap();
        std::fs::write(root.join("statements/1.pdf"), b"%PDF-nothing").unwrap();
        let outcome = lists_stand_on_statements(root);
        assert!(!outcome.passed && outcome.said.contains("statement 1: unreadable"), "{}", outcome.said);
        let flawed = make(&Plan { shape: Shape::OneDateCard, seed: 1, closing: (2025, 6, 20), lines: 5, flaws: vec![harvest_synth::Flaw::NewBalanceWrong], traits: vec![] });
        std::fs::write(root.join("statements/1.pdf"), flawed.pdf).unwrap();
        let outcome = lists_stand_on_statements(root);
        assert!(!outcome.passed && outcome.said.contains("statement 1: refused balance"), "{}", outcome.said);
    }
}
