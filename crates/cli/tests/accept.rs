//! `harvest-cli accept` (W4-release task T6): that a yes is true, that nothing private reaches a stream, and
//! what the tables lead to. Every name, amount, day and account is invented. The papers are an invented
//! card of three years: a statement for each 31 days, each opening with what the one before closed with,
//! and the card's own list of every charge.
#![cfg(target_os = "macos")]
use harvest_cli::accept::{
    chain, folder, hex, numbers, overlap, overlap_with, printed_as_read, papers, parse, places, repeat, screen, signed, trace, BadLine, Check, Class, Finding, Judged, Look, Seen, Side,
    signed_with, Sign, Signed, Stub, Traced, Twice, USAGE, YEARS,
};
use harvest_core::{
    export::{Area, At, Cell, CellAt, From as Src, Plan, PlanCell, PlanSheet},
    model::{ids::TransactionId, lit::Time},
    money::Money,
    read::Date,
};
use harvest_synth::{make, table::card_list_of, Flaw, Plan as Statement, Shape, Trait, Truth};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn date(year: i32, month: u8, day: u8) -> Date {
    Date { year, month, day }
}

fn money(cents: i64) -> Money {
    Money::from_cents(cents)
}

// ---- the arguments, the folder, the signed file ----

#[test]
fn the_arguments_are_each_given_once() {
    let args = parse(&os(&["--folder", "d"])).unwrap();
    assert_eq!((args.folder, args.pdfium), ("d".into(), None));
    assert_eq!(parse(&os(&["--folder", "d", "--pdfium", "lib"])).unwrap().pdfium, Some(OsString::from("lib")));
    let bad: [&[&str]; 6] = [&[], &["--folder"], &["--pdfium", "lib"], &["--folder", "a", "--folder", "b"], &["--folder", "a", "--more", "b"], &["--folder", "a", "--pdfium"]];
    for args in bad {
        assert_eq!(parse(&os(args)).unwrap_err(), USAGE, "{args:?}");
    }
}

/// The text of the help holds the layout of the folder and the lines of the screen.
#[test]
fn the_usage_tells_the_layout_and_the_screen() {
    assert!(USAGE.starts_with("usage: harvest-cli accept --folder"));
    for word in ["papers/", "signed.tsv", "out/", "targets.txt", "books.tsv", "statements", "exports", "layouts", "filing", "chain", "overlap", "trace", "repeat", "signed", "yes", "no", "nothing"] {
        assert!(USAGE.contains(word), "{word}");
    }
}

fn private(path: &Path) -> PathBuf {
    let mut folder = std::fs::DirBuilder::new();
    folder.recursive(true);
    std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
    folder.create(path).unwrap();
    path.to_owned()
}

fn laid(root: &Path) -> PathBuf {
    let dir = private(&root.join("dir"));
    private(&dir.join("papers"));
    private(&dir.join("out"));
    std::fs::write(dir.join("signed.tsv"), "").unwrap();
    // His workbooks and his targets are read by the run: none, and none, until a test says otherwise.
    std::fs::write(dir.join("books.tsv"), "").unwrap();
    std::fs::write(dir.join("targets.txt"), "").unwrap();
    dir
}

#[test]
fn the_folder_holds_what_the_command_reads() {
    let root = tempfile::tempdir().unwrap();
    let home = private(&root.path().join("home"));
    let dir = laid(root.path());
    let found = folder(&dir, Some(&home)).unwrap();
    assert_eq!((found.papers, found.signed, found.out), (dir.join("papers"), dir.join("signed.tsv"), dir.join("out").canonicalize().unwrap()));
    let words = "the folder does not hold papers and signed.tsv";
    std::fs::remove_file(dir.join("signed.tsv")).unwrap();
    assert_eq!(folder(&dir, Some(&home)).unwrap_err(), words);
    std::fs::write(dir.join("signed.tsv"), "").unwrap();
    std::fs::remove_dir(dir.join("papers")).unwrap();
    assert_eq!(folder(&dir, Some(&home)).unwrap_err(), words);
    std::fs::write(dir.join("papers"), "a file").unwrap();
    assert_eq!(folder(&dir, Some(&home)).unwrap_err(), words);
    std::fs::remove_file(dir.join("papers")).unwrap();
    private(&dir.join("papers"));
    // The output folder is held to the rules of every command that writes into one.
    std::fs::write(dir.join("out/x"), "").unwrap();
    assert_eq!(folder(&dir, Some(&home)).unwrap_err(), "the output folder is not empty");
    std::fs::remove_file(dir.join("out/x")).unwrap();
    std::fs::set_permissions(dir.join("out"), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(folder(&dir, Some(&home)).unwrap_err(), "the output folder can be read by others");
    std::fs::set_permissions(dir.join("out"), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(folder(&dir, None).unwrap_err(), "the output folder cannot be checked without a home folder");
}

#[test]
fn the_signed_file_is_read_line_by_line() {
    let (a, b) = ("ab".repeat(32), "01".repeat(32));
    let text = format!("# his words\n\npaper\t{a}\tscan is lost\nchain\t{b}\ta statement is gone\npaper\t{b}\tscan is lost too\n");
    let signed = Signed::read(&text).unwrap();
    assert_eq!(signed.0.len(), 3);
    assert_eq!((signed.0[0].0, hex(&signed.0[0].1), signed.0[0].2.as_str()), (Sign::Paper, a.clone(), "scan is lost"));
    assert_eq!(signed.0[1].0, Sign::Chain);
    assert_eq!(Signed::read(&format!("\u{feff}paper\t{a}\tr")).unwrap().0.len(), 1);
    for bad in [
        format!("paper\t{a}"),
        format!("paper\t{a}\t "),
        format!("paper\t{}\tr", a.to_uppercase()),
        format!("paper\t{}\tr", &a[2..]),
        format!("page\t{a}\tr"),
        format!("paper\t{a}\tr\tmore"),
        format!("paper\t{a}\tr\npaper\t{a}\tagain"),
        "nothing".to_owned(),
    ] {
        let text = format!("# first\n{bad}\n");
        assert_eq!(Signed::read(&text), Err(BadLine(if bad.contains("again") { 3 } else { 2 })), "{bad}");
    }
    // The same hash is signed once as a paper and once as a break.
    assert!(Signed::read(&format!("paper\t{a}\tr\nchain\t{a}\tr\n")).is_ok());
    assert_eq!(BadLine(7).to_string(), "line 7 of signed.tsv is not in its form");
}

// ---- the checks of the papers ----

fn judged(n: u8, list: bool, class: Class, filed: bool) -> Judged {
    Judged { sha: [n; 32], path: format!("p{n}"), list, class, filed, why: "" }
}

fn good() -> Vec<Judged> {
    vec![judged(1, false, Class::Proved, true), judged(2, false, Class::Proved, true), judged(3, true, Class::Proved, true), judged(4, false, Class::Other, false)]
}

#[test]
fn papers_that_all_prove_are_yes() {
    let [statements, exports, layouts, filing] = papers(&good(), &Signed::default());
    assert_eq!((statements.line().as_str(), exports.line().as_str()), ("statements files 2 proved 2 refused 0 signed 0 open 0 yes", "exports files 1 proved 1 refused 0 signed 0 open 0 yes"));
    assert_eq!(layouts.line(), "layouts files 3 unknown 0 signed 0 open 0 yes");
    assert_eq!(filing.line(), "filing proved 3 filed 3 left 0 signed 0 open 0 yes");
    for check in [&statements, &exports, &layouts, &filing] {
        assert_eq!(check.table.lines().count(), 1, "{}: only the heading", check.name);
    }
}

#[test]
fn a_refused_statement_is_no_until_it_is_signed_and_the_table_leads_to_it() {
    let mut all = good();
    all.push(judged(5, false, Class::Refused("section-total", Some((2, 14_000))), false));
    let [statements, _, _, filing] = papers(&all, &Signed::default());
    assert_eq!(statements.line(), "statements files 3 proved 2 refused 1 signed 0 open 1 no");
    let row: Vec<&str> = statements.table.lines().nth(1).unwrap().split('\t').collect();
    assert_eq!(row, ["p5", &hex(&[5; 32]), "section-total", "2", "14000", "no"]);
    // A refused paper is not filed, and not asked about again there.
    assert_eq!(filing.line(), "filing proved 3 filed 3 left 0 signed 0 open 0 yes");
    let line = format!("paper\t{}\tthe scan is lost\n", hex(&[5; 32]));
    let [statements, ..] = papers(&all, &Signed::read(&line).unwrap());
    assert_eq!(statements.line(), "statements files 3 proved 2 refused 1 signed 1 open 0 yes");
    assert!(statements.table.contains("\tyes\n"));
}

#[test]
fn a_file_that_cannot_be_opened_cannot_be_signed() {
    let mut all = good();
    all.push(Judged { sha: [0; 32], ..judged(6, false, Class::Unopened, false) });
    let zeros = format!("paper\t{}\tno way in\n", "0".repeat(64));
    let [statements, _, layouts, _] = papers(&all, &Signed::read(&zeros).unwrap());
    assert_eq!(statements.line(), "statements files 3 proved 2 refused 1 signed 0 open 1 no");
    assert!(statements.table.contains("p6\t\tunopened\t"));
    assert_eq!(layouts.line(), "layouts files 3 unknown 0 signed 0 open 0 yes");
}

#[test]
fn an_unknown_layout_is_refused_and_is_signed_by_its_hash() {
    let mut all = good();
    all.push(judged(7, false, Class::Unknown("unknown-layout"), false));
    all.push(judged(8, true, Class::Unknown("ambiguous-layout"), false));
    let [statements, exports, layouts, filing] = papers(&all, &Signed::default());
    assert_eq!(layouts.line(), "layouts files 5 unknown 2 signed 0 open 2 no");
    assert!(layouts.table.contains("p7\t") && layouts.table.contains("ambiguous-layout"));
    // The statements and the lists that are read are not touched by it.
    assert_eq!((statements.yes, exports.yes, filing.yes), (true, true, true));
    let line = format!("paper\t{}\tnot a bank's\npaper\t{}\tnot a bank's\n", hex(&[7; 32]), hex(&[8; 32]));
    let [_, _, layouts, _] = papers(&all, &Signed::read(&line).unwrap());
    assert_eq!(layouts.line(), "layouts files 5 unknown 2 signed 2 open 0 yes");
}

#[test]
fn a_paper_that_reads_and_is_not_taken_is_no() {
    let mut all = good();
    all.push(judged(9, true, Class::Proved, false));
    let [_, exports, _, filing] = papers(&all, &Signed::default());
    assert_eq!(exports.line(), "exports files 2 proved 2 refused 0 signed 0 open 0 yes");
    assert_eq!(filing.line(), "filing proved 4 filed 3 left 1 signed 0 open 1 no");
    assert!(filing.table.contains("p9\t") && filing.table.contains("not-filed"));
    let line = format!("paper\t{}\tit is another account's\n", hex(&[9; 32]));
    assert!(papers(&all, &Signed::read(&line).unwrap())[3].yes);
}

#[test]
fn a_check_with_nothing_to_look_at_says_so_and_is_no() {
    let [statements, exports, layouts, filing] = papers(&[judged(1, false, Class::Other, false)], &Signed::default());
    assert_eq!(statements.line(), "statements files 0 proved 0 refused 0 signed 0 open 0 nothing 1 no");
    assert_eq!(exports.line(), "exports files 0 proved 0 refused 0 signed 0 open 0 nothing 1 no");
    assert_eq!(layouts.line(), "layouts files 0 unknown 0 signed 0 open 0 nothing 1 no");
    assert_eq!(filing.line(), "filing proved 0 filed 0 left 0 signed 0 open 0 nothing 1 no");
    let none = papers(&[], &Signed::default());
    assert!(none.iter().all(|c| !c.yes));
}

#[test]
fn a_signed_line_that_fits_nothing_is_no() {
    let mut all = good();
    all.push(judged(5, false, Class::Refused("balance", None), false));
    let breaks = BTreeSet::from([[9u8; 32]]);
    let line = |kind: &str, n: u8| format!("{kind}\t{}\treason {n}\n", hex(&[n; 32]));
    let text = line("paper", 5) + &line("chain", 9);
    let fine = signed(&all, &Signed::read(&text).unwrap(), &breaks);
    assert_eq!(fine.line(), "signed lines 2 fit 2 stale 0 yes");
    // A paper that is fine, a hash that is no paper, a break that is no more, and a paper's hash as a break.
    let text = line("paper", 1) + &line("paper", 77) + &line("chain", 5) + &line("chain", 10);
    let stale = signed(&all, &Signed::read(&text).unwrap(), &breaks);
    assert_eq!(stale.line(), "signed lines 4 fit 0 stale 4 no");
    assert_eq!(stale.table.lines().count(), 5);
    assert!(stale.table.contains("reason 77") && stale.table.contains(&hex(&[10; 32])));
    // No signed line at all has nothing wrong in it.
    assert_eq!(signed(&all, &Signed::default(), &breaks).line(), "signed lines 0 fit 0 stale 0 yes");
    // A file that cannot be opened has no hash.
    let unopened = [Judged { sha: [0; 32], ..judged(6, false, Class::Unopened, false) }];
    let zeros = format!("paper\t{}\tno way in\n", "0".repeat(64));
    assert_eq!(signed(&unopened, &Signed::read(&zeros).unwrap(), &breaks).line(), "signed lines 1 fit 0 stale 1 no");
}

// ---- balances, overlap ----

fn stub(n: u8, account: &str, month: u8, previous: i64, new: i64) -> Stub {
    Stub { path: format!("s{n}"), sha: [n; 32], account: account.to_owned(), closing: date(2024, month, 20), previous: money(previous), new: money(new), page: 1 }
}

#[test]
fn balances_that_follow_each_other_chain() {
    let (check, breaks) = chain(&[stub(2, "A", 2, 500, 900), stub(1, "A", 1, 100, 500), stub(3, "A", 3, 900, 0), stub(4, "B", 1, 7, 8)], &Signed::default());
    assert_eq!(check.line(), "chain statements 4 accounts 2 pairs 2 again 0 broken 0 signed 0 open 0 yes");
    assert!(breaks.is_empty());
    assert_eq!(check.table.lines().count(), 1);
}

#[test]
fn a_statement_that_is_missing_breaks_the_chain_and_the_break_is_signed_by_the_next() {
    // The statement of February is gone: March opens with 900, and January closed with 500.
    let stubs = [stub(1, "A", 1, 100, 500), stub(3, "A", 3, 900, 0)];
    let (check, breaks) = chain(&stubs, &Signed::default());
    assert_eq!(check.line(), "chain statements 2 accounts 1 pairs 1 again 0 broken 1 signed 0 open 1 no");
    assert_eq!(breaks, BTreeSet::from([[3u8; 32]]));
    let row: Vec<&str> = check.table.lines().nth(1).unwrap().split('\t').collect();
    assert_eq!(row, ["s3", "1", "5.00", "9.00", "2024-03-20", "s1", &hex(&[3; 32]), "no"]);
    let line = format!("chain\t{}\tthe statement of February is lost\n", hex(&[3; 32]));
    let (check, _) = chain(&stubs, &Signed::read(&line).unwrap());
    assert_eq!(check.line(), "chain statements 2 accounts 1 pairs 1 again 0 broken 1 signed 1 open 0 yes");
    // A paper's signature is no signature of a break.
    let line = format!("paper\t{}\tthe statement of February is lost\n", hex(&[3; 32]));
    assert!(!chain(&stubs, &Signed::read(&line).unwrap()).0.yes);
}

#[test]
fn the_same_statement_saved_twice_is_counted_and_the_chain_goes_on() {
    // January twice, in two files, with the same balances; February opens with what January closed with.
    let twice = [stub(1, "A", 1, 100, 500), stub(7, "A", 1, 100, 500), stub(2, "A", 2, 500, 900)];
    let (check, breaks) = chain(&twice, &Signed::default());
    assert_eq!(check.line(), "chain statements 3 accounts 1 pairs 1 again 1 broken 0 signed 0 open 0 yes");
    assert!(breaks.is_empty());
    // Two statements of one closing day with other balances stay a break.
    let other = [stub(1, "A", 1, 100, 500), stub(7, "A", 1, 100, 600), stub(2, "A", 2, 500, 900)];
    let (check, _) = chain(&other, &Signed::default());
    assert_eq!(check.counts.iter().find(|c| c.0 == "again").map(|c| c.1), Some(0));
    assert!(!check.yes && check.counts.iter().find(|c| c.0 == "broken").map(|c| c.1) >= Some(1), "{}", check.line());
    // A copy that is the last of its account is no pair of its own.
    let (check, _) = chain(&[stub(1, "A", 1, 100, 500), stub(2, "A", 1, 100, 500)], &Signed::default());
    assert_eq!(check.line(), "chain statements 2 accounts 1 pairs 0 again 1 broken 0 signed 0 open 0 nothing 1 no");
}

#[test]
fn a_paper_the_records_do_not_take_says_what_they_answered() {
    let mut asks = judged(1, false, Class::Proved, false);
    asks.why = "asks-which-account";
    let mut other = judged(2, true, Class::Proved, false);
    other.why = "asks-something-else";
    let mut refused = judged(3, false, Class::Proved, false);
    refused.why = "refused";
    let all = [asks, other, refused, judged(4, false, Class::Proved, false), judged(5, false, Class::Proved, true)];
    let [_, _, _, filing] = papers(&all, &Signed::default());
    let problems: Vec<String> = filing.table.lines().skip(1).map(|l| l.split('\t').nth(2).unwrap().to_owned()).collect();
    assert_eq!(problems, ["asks-which-account", "asks-something-else", "refused", "not-filed"]);
}

#[test]
fn nothing_to_overlap_is_a_yes_only_while_it_is_signed_and_nothing_is_there() {
    let none = side(&[], &[]);
    let said = Signed::read("nothing\toverlap\tno month has both\n").unwrap();
    assert_eq!(said.0.len(), 1);
    assert_eq!(overlap_with(&none, &none, &none, &|_| String::new(), &Signed::default()).line(), "overlap accounts 0 months 0 both 0 differ 0 nothing 1 no");
    assert_eq!(overlap_with(&none, &none, &none, &|_| String::new(), &said).line(), "overlap accounts 0 months 0 both 0 differ 0 nothing 1 yes");
    // With a month both cover, the check is what it finds, and the signed line is stale.
    let (s, l) = (side(&[(2024, 1, 3, 500)], &WHOLE), side(&[(2024, 1, 3, 500)], &WHOLE));
    let both = side(&[(2024, 1, 3, 500)], &WHOLE);
    assert_eq!(overlap_with(&s, &l, &both, &|_| String::new(), &said).line(), "overlap accounts 1 months 1 both 1 differ 0 yes");
    let wrong = side(&[(2024, 1, 3, 501)], &WHOLE);
    assert!(!overlap_with(&s, &wrong, &both, &|_| String::new(), &said).yes);
    let marks = BTreeSet::new();
    assert_eq!(signed_with(&[], &said, &BTreeSet::new(), &marks).line(), "signed lines 1 fit 0 stale 1 no");
    let marks = BTreeSet::from([(Sign::Nothing, [0u8; 32])]);
    assert_eq!(signed_with(&[], &said, &BTreeSet::new(), &marks).line(), "signed lines 1 fit 1 stale 0 yes");
    // For no other check, and once.
    for bad in ["nothing\tchain\tr", "nothing\toverlap\t ", "nothing\toverlap", "nothing\toverlap\tr\nnothing\toverlap\tagain"] {
        assert!(Signed::read(bad).is_err(), "{bad}");
    }
}

#[test]
fn balances_with_nothing_to_follow_are_no() {
    let (check, _) = chain(&[stub(1, "A", 1, 1, 2), stub(2, "B", 2, 5, 6)], &Signed::default());
    assert_eq!(check.line(), "chain statements 2 accounts 2 pairs 0 again 0 broken 0 signed 0 open 0 nothing 1 no");
    assert!(!chain(&[], &Signed::default()).0.yes);
}

type Day = (i32, u8, u8);

fn side(totals: &[(i32, u8, u32, i64)], covered: &[(Day, Day)]) -> Side {
    Side {
        totals: totals.iter().map(|(y, m, n, c)| (("a".to_owned(), *y, *m), (*n, *c))).collect(),
        covered: covered.iter().map(|(from, to)| ("a".to_owned(), date(from.0, from.1, from.2), date(to.0, to.1, to.2))).collect(),
    }
}

const WHOLE: [(Day, Day); 2] = [((2024, 1, 1), (2024, 1, 31)), ((2024, 2, 1), (2024, 3, 31))];

#[test]
fn one_total_from_statements_from_lists_and_from_both() {
    let months = [(2024, 1, 3, 1_000), (2024, 2, 2, 500), (2024, 3, 1, 70)];
    let [s, l, b] = [side(&months, &WHOLE), side(&months, &WHOLE), side(&months, &WHOLE)];
    let check = overlap(&s, &l, &b, &|_| "paper".to_owned());
    assert_eq!(check.line(), "overlap accounts 1 months 3 both 3 differ 0 yes");
    assert_eq!(check.table.lines().count(), 1);
}

#[test]
fn a_paper_read_twice_by_two_ways_with_another_total_is_no() {
    let months = [(2024, 1, 3, 1_000), (2024, 2, 2, 500)];
    let other = [(2024, 1, 3, 1_000), (2024, 2, 2, 501)];
    let (s, l) = (side(&months, &WHOLE), side(&other, &WHOLE));
    // The records took one of the two, as they do where the second disagrees.
    let check = overlap(&s, &l, &s, &|key| format!("paper of {key}"));
    assert_eq!(check.line(), "overlap accounts 1 months 2 both 2 differ 1 no");
    let row: Vec<&str> = check.table.lines().nth(1).unwrap().split('\t').collect();
    assert_eq!(row, ["paper of a", "2024-02", "2 payments 5.00", "2 payments 5.01", "2 payments 5.00"]);
    // Or the records took both and counted a payment twice.
    let twice = side(&[(2024, 1, 3, 1_000), (2024, 2, 3, 1_000)], &WHOLE);
    assert!(!overlap(&s, &s, &twice, &|_| String::new()).yes);
}

#[test]
fn a_month_that_one_side_covers_has_what_that_side_says() {
    let months = [(2024, 1, 3, 1_000), (2024, 2, 2, 500)];
    // The statements stop at the middle of February: February is the lists' alone.
    let s = side(&months[..1], &[((2024, 1, 1), (2024, 2, 14))]);
    let l = side(&months, &WHOLE);
    let b = side(&months, &WHOLE);
    let check = overlap(&s, &l, &b, &|_| String::new());
    assert_eq!(check.line(), "overlap accounts 1 months 2 both 1 differ 0 yes");
    // What the lists alone give for that month is what both give.
    let wrong = side(&[(2024, 1, 3, 1_000), (2024, 2, 2, 400)], &WHOLE);
    let check = overlap(&s, &l, &wrong, &|_| String::new());
    assert_eq!((check.line().as_str(), check.table.lines().count()), ("overlap accounts 1 months 2 both 1 differ 1 no", 2));
    assert!(check.table.contains("not covered"));
    // And the statements alone where the lists have none.
    let check = overlap(&side(&months, &WHOLE), &side(&[], &[]), &side(&months, &WHOLE), &|_| String::new());
    assert_eq!(check.line(), "overlap accounts 1 months 2 both 0 differ 0 nothing 1 no");
}

#[test]
fn papers_that_meet_cover_the_days_between_and_papers_that_do_not_leave_a_month_open() {
    let covered = side(&[], &[((2024, 1, 1), (2024, 1, 20)), ((2024, 1, 21), (2024, 2, 10)), ((2024, 2, 5), (2024, 2, 29))]);
    assert!(covered.covers_for_test("a", 2024, 1) && covered.covers_for_test("a", 2024, 2));
    let apart = side(&[], &[((2024, 1, 1), (2024, 1, 20)), ((2024, 1, 22), (2024, 1, 31))]);
    assert!(!apart.covers_for_test("a", 2024, 1));
    // December runs into the next year, and the year's end is covered.
    let december = side(&[], &[((2023, 12, 1), (2023, 12, 31))]);
    assert!(december.covers_for_test("a", 2023, 12) && !december.covers_for_test("b", 2023, 12));
}

trait Covers {
    fn covers_for_test(&self, key: &str, year: i32, month: u8) -> bool;
}

impl Covers for Side {
    /// Through the check, which compares a month only where a side covers it.
    fn covers_for_test(&self, key: &str, year: i32, month: u8) -> bool {
        let mut totals = BTreeMap::new();
        totals.insert((key.to_owned(), year, month), (1, 1));
        let probe = Side { totals, covered: vec![] };
        // Covered by this side alone, the side's own total (none) differs from the probe's.
        overlap(self, &Side::default(), &probe, &|_| String::new()).counts[1].1 == 1
    }
}

// ---- the trace ----

fn look(text: Seen, expected: i64) -> Look {
    Look { file: "f".into(), at: "page 1".into(), expected: money(expected), seen: text }
}

#[test]
fn a_bank_list_amount_with_sign_space_dollar_and_thousands_reads_as_the_number() {
    let printed = |t: &str| Seen::Printed(t.to_owned());
    let good = [look(printed("- $500.00"), 50_000), look(printed("- $1,005.30"), 100_530), look(printed("+ $1,005.30"), -100_530)];
    assert_eq!(places(2024, &good), vec![]);
    // A truly other amount in the same form is still found, with what is printed.
    let bad = places(2024, &[look(printed("- $1,005.31"), 100_530)]);
    assert_eq!((bad.len(), bad[0].found.as_str()), (1, "-1005.31"));
}

#[test]
fn an_amount_a_list_prints_in_the_form_of_its_layout_is_read_as_the_reader_reads_it() {
    // The bank's list may print no decimals, or one: the reader takes them, and so does the check.
    for (text, read) in [("- $500", "-500.00"), ("$5.5", "5.50"), ("- $1,005.30", "-1005.30"), ("- $500.00", "-500.00")] {
        assert_eq!(printed_as_read(Some("bank-list"), text), read, "{text}");
    }
    let printed = |t: &str| Seen::Printed(printed_as_read(Some("bank-list"), t));
    assert_eq!(places(2024, &[look(printed("- $500"), 50_000), look(printed("$5.5"), 550)]), vec![]);
    // A truly other amount in the same form is still found, and so is a text that is no amount to the reader.
    let found = places(2024, &[look(printed("- $501"), 50_000), look(printed("about $500"), 50_000)]);
    assert_eq!(found.iter().map(|f| f.found.as_str()).collect::<Vec<_>>(), ["-501.00", "no amount"]);
    // Where the layout is not known the text is told as it is.
    assert_eq!(printed_as_read(None, "- $500"), "- $500");
}

#[test]
fn a_number_whose_place_says_something_else_is_found() {
    let printed = |t: &str| Seen::Printed(t.to_owned());
    let good = [look(printed("$1,234.56"), 123_456), look(printed("- $50.00"), 5_000), look(printed("(3.10)"), -310), look(printed("3.10-"), 310)];
    assert_eq!(places(2024, &good), vec![]);
    let bad = [look(printed("$1,234.56"), 123_455), look(printed("twelve"), 100), look(Seen::Answer(None), 1), look(Seen::Answer(Some(" ".into())), 1), look(Seen::Answer(Some("rent".into())), 1), look(Seen::Nowhere, 1)];
    let found = places(2024, &bad);
    let whats: Vec<&str> = found.iter().map(|f| f.what).collect();
    assert_eq!(whats, ["the place reads as another value", "the place reads as another value", "an answer without a reason", "an answer without a reason", "a number without a place"]);
    assert_eq!(found[0], Finding { year: 2024, what: "the place reads as another value", file: "f".into(), at: "page 1".into(), expected: "1234.55".into(), found: "1234.56".into() });
    assert_eq!(found[1].found, "no amount");
}

fn cell(row: u32, column: u32, cell: Cell, from: Option<Src>) -> PlanCell {
    PlanCell { at: At { row, column }, cell, from }
}

fn piece(cents: i64) -> (TransactionId, Money) {
    (TransactionId::parse(&format!("{}t/{:032x}", harvest_core::model::vocab::ID, cents.unsigned_abs())).unwrap(), money(cents))
}

fn plan(sheets: Vec<(&str, Vec<PlanCell>)>) -> Plan {
    let mark = harvest_core::export::Mark { year: 2024, number: 1, check: 1 };
    let sheets = sheets.into_iter().map(|(name, cells)| PlanSheet { name: name.to_owned(), cells, ..Default::default() }).collect();
    Plan { year: 2024, made: Time(1), sheets, papers: vec![], open: vec![], figures: vec![], mark }
}

fn at(row: u32, column: u32) -> At {
    At { row, column }
}

fn sum(row: u32, to: u32, is: i64, cells: &[u32]) -> PlanCell {
    let from = Some(Src::Cells(cells.iter().map(|r| CellAt { sheet: 0, at: at(*r, 4) }).collect()));
    cell(row, 4, Cell::Sum { areas: vec![Area { from: at(3, 4), to: at(to, 4) }], is: money(is) }, from)
}

fn money_cell(row: u32, cents: i64) -> PlanCell {
    cell(row, 4, Cell::Money(money(cents)), Some(Src::Pieces(vec![piece(cents)])))
}

#[test]
fn every_number_of_a_plan_has_its_source() {
    let sheet = vec![cell(1, 1, Cell::Text("Supplies".into()), None), money_cell(3, 1_000), money_cell(4, 250), sum(1, 4, 1_250, &[3, 4])];
    let (count, found) = numbers(2024, &plan(vec![("Supplies", sheet)]));
    assert_eq!((count, found), (3, vec![]));
}

#[test]
fn a_number_that_is_not_what_its_source_says_is_found() {
    let a = piece(1_000);
    let sheet = vec![
        // A number without a source, a text with one.
        cell(2, 1, Cell::Count(2), None),
        cell(2, 2, Cell::Text("x".into()), Some(Src::Pieces(vec![]))),
        money_cell(3, 1_000),
        money_cell(4, 250),
        // A total that is not its cells added, and one with a cell that is no number.
        sum(1, 4, 1_251, &[3, 4]),
        cell(1, 5, Cell::Sum { areas: vec![Area { from: at(3, 4), to: at(4, 4) }], is: money(1) }, Some(Src::Cells(vec![CellAt { sheet: 0, at: at(9, 9) }]))),
        cell(1, 6, Cell::Sum { areas: vec![Area { from: at(2, 1), to: at(2, 1) }], is: money(1) }, Some(Src::Cells(vec![CellAt { sheet: 0, at: at(2, 1) }]))),
        // A product of other cells, a link to another cell, a count of other payments.
        cell(5, 4, Cell::Product { price: at(3, 4), times: at(4, 4), is: money(1) }, Some(Src::Cells(vec![CellAt { sheet: 0, at: at(4, 4) }]))),
        cell(5, 5, Cell::Link { sheet: 0, at: at(3, 4), is: money(1) }, Some(Src::Cells(vec![CellAt { sheet: 0, at: at(4, 4) }]))),
        cell(6, 1, Cell::Count(2), Some(Src::Pieces(vec![a.clone()]))),
        // A sum of payments that is none of their sides, and days that lead nowhere.
        cell(6, 2, Cell::Money(money(77)), Some(Src::Pieces(vec![a.clone(), piece(-300)]))),
        cell(7, 1, Cell::Day(date(2024, 1, 2)), Some(Src::Paper(vec![]))),
        cell(7, 2, Cell::Day(date(2024, 1, 2)), Some(Src::Pieces(vec![a.clone(), piece(5)]))),
    ];
    let (count, found) = numbers(2024, &plan(vec![("Supplies", sheet)]));
    assert_eq!(count, 12);
    let mut whats: Vec<&str> = found.iter().map(|f| f.what).collect();
    whats.sort_unstable();
    let mut wanted = vec![
        "a number without a source",
        "a text with a source",
        "a total that is not its cells",
        "a total that is not its cells",
        "a total that is not its cells",
        "a product that is not its two cells",
        "a link that is not its one cell",
        "a count that is not its payments",
        "a sum that is not its payments",
        "a day without a paper",
        "a day of other than one payment",
    ];
    wanted.sort_unstable();
    assert_eq!(whats, wanted);
    let total = found.iter().find(|f| f.expected == "12.51").unwrap();
    assert_eq!((total.year, total.file.as_str(), total.at.as_str(), total.found.as_str()), (2024, "sheet 1", "D1", "12.50"));
}

#[test]
fn the_parts_of_moved_money_on_the_first_sheet_lead_to_all_of_it() {
    let moved = |label: &str, cents: i64| {
        vec![
            cell(2, 1, Cell::Text(label.to_owned()), None),
            cell(2, 3, Cell::Money(money(cents)), Some(Src::Pieces(vec![piece(1_000), piece(-300)]))),
        ]
    };
    for (label, wrong) in [("of these, between you and the business", false), ("on the way", false), ("something", true)] {
        let (_, found) = numbers(2024, &plan(vec![("Start here", moved(label, 400))]));
        assert_eq!(!found.is_empty(), wrong, "{label}");
    }
    // A first cell that is no text says nothing of the row.
    let mut sheet = moved("x", 400);
    sheet[0] = cell(2, 1, Cell::Count(1), Some(Src::Pieces(vec![])));
    assert!(!numbers(2024, &plan(vec![("Start here", sheet)])).1.is_empty());
    // The sides of the payments are fine anywhere.
    for cents in [1_000, 300, 700, -700, 0] {
        assert!(numbers(2024, &plan(vec![("Other", moved("x", cents))])).1.is_empty(), "{cents}");
    }
}

fn traced(year: i32, numbers: u64, places: u64, wrong: usize) -> Option<Traced> {
    let found = Finding { year, what: "w", file: "f".into(), at: "a".into(), expected: "e".into(), found: "g".into() };
    Some(Traced { year, numbers, places, findings: vec![found; wrong] })
}

#[test]
fn the_trace_is_yes_when_every_year_is_planned_and_followed() {
    let all = [traced(2023, 10, 4, 0), traced(2024, 10, 4, 0), traced(2025, 10, 4, 0)];
    assert_eq!(trace(&all).line(), "trace years 3 planned 3 numbers 30 places 12 wrong 0 yes");
    let wrong = [traced(2023, 10, 4, 0), traced(2024, 10, 4, 2), traced(2025, 10, 4, 0)];
    let check = trace(&wrong);
    assert_eq!(check.line(), "trace years 3 planned 3 numbers 30 places 12 wrong 2 no");
    assert_eq!(check.table.lines().count(), 3);
    // A year without a plan, and a plan without a payment.
    assert_eq!(trace(&[traced(2023, 10, 4, 0), None, traced(2025, 10, 4, 0)]).line(), "trace years 3 planned 2 numbers 20 places 8 wrong 0 no");
    assert_eq!(trace(&[traced(2023, 10, 0, 0)]).line(), "trace years 1 planned 1 numbers 10 places 0 wrong 0 nothing 1 no");
    assert!(!trace(&[]).yes);
}

#[test]
fn two_exports_are_one_file() {
    let year = |year, a: Option<&[u8]>, b: Option<&[u8]>| Twice { year, first: a.map(<[u8]>::to_vec), second: b.map(<[u8]>::to_vec) };
    let same = [year(2023, Some(b"abc"), Some(b"abc")), year(2024, Some(b"x"), Some(b"x")), year(2025, Some(b""), Some(b""))];
    assert_eq!(repeat(&same).line(), "repeat years 3 made 3 same 3 yes");
    let other = [year(2023, Some(b"abc"), Some(b"abd")), year(2024, Some(b"x"), Some(b"xy")), year(2025, Some(b"z"), None), year(2026, None, None)];
    let check = repeat(&other);
    assert_eq!(check.line(), "repeat years 4 made 2 same 0 no");
    let rows: Vec<&str> = check.table.lines().skip(1).collect();
    assert_eq!(rows, ["2023\t3\t3\t2", "2024\t1\t2\t1", "2025\t1\tnone\t", "2026\tnone\tnone\t"]);
    assert!(!repeat(&[]).yes);
    // Made every time and not the same: no.
    let check = repeat(&[year(2023, Some(b"abc"), Some(b"abd")), year(2024, Some(b"x"), Some(b"x"))]);
    assert_eq!(check.line(), "repeat years 2 made 2 same 1 no");
}

#[test]
fn the_screen_is_a_line_for_each_check_and_a_verdict() {
    let check = |name, yes, looked| Check { name, counts: vec![("files", 3)], looked, yes, table: String::new() };
    let (out, all) = screen(&[check("a", true, 3), check("b", true, 3)]);
    assert_eq!((out.as_str(), all), ("a files 3 yes\nb files 3 yes\nresult yes\n", true));
    let (out, all) = screen(&[check("a", true, 3), check("b", false, 0)]);
    assert_eq!((out.as_str(), all), ("a files 3 yes\nb files 3 nothing 1 no\nresult no\n", false));
    assert_eq!(YEARS, [2023, 2024, 2025]);
}

// ---- the command, over an invented card of three years ----

fn library() -> PathBuf {
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium/aarch64-apple-darwin/libpdfium.dylib"));
    assert!(path.is_file(), "PDFium is missing; run: python3 tools/fetch_pdfium.py");
    std::path::absolute(path).unwrap()
}

/// The day number of a day, and the day of a number (Howard Hinnant's).
fn days(d: (i32, u8, u8)) -> i64 {
    let y = i64::from(d.0) - i64::from(d.1 <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(d.1);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d.2) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn civil(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    ((yoe + era * 400 + i64::from(month <= 2)) as i32, month as u8, (doy - (153 * mp + 2) / 5 + 1) as u8)
}

/// The statements: 35 of them, the first closing on 31 January 2023 and each 31 days after the one
/// before, so that their periods meet. Each opens with what the one before closed with.
const STATEMENTS: usize = 35;
const ENDING: u16 = 4747;

struct Card {
    /// Each statement: its place below the papers' folder, and its bytes.
    files: Vec<(String, Vec<u8>)>,
    truths: Vec<Truth>,
    /// The card's own list of every charge.
    list: Vec<u8>,
}

fn name_of(n: usize) -> String {
    format!("Maple Folder/Birch-Bank-{n:02}.pdf")
}

/// `change` may add flaws to the statement it is given the number of, or give it more lines.
fn card(change: impl Fn(usize, &mut Statement)) -> Card {
    let (mut files, mut truths, mut opening) = (vec![], Vec::<Truth>::new(), 10_000);
    for n in 0..STATEMENTS {
        let mut plan = Statement {
            shape: Shape::OneDateCard,
            seed: 7_000 + n as u64,
            closing: civil(days((2023, 1, 31)) + 31 * n as i64),
            lines: 4,
            flaws: vec![],
            traits: vec![Trait::Chained(ENDING, opening)],
        };
        change(n, &mut plan);
        let made = make(&plan);
        opening = made.truth.new.as_ref().unwrap().value;
        files.push((name_of(n), made.pdf));
        truths.push(made.truth);
    }
    let list = card_list_of(&truths.iter().collect::<Vec<_>>(), 5).csv;
    Card { files, truths, list }
}

const LIST_NAME: &str = "Maple Folder/Birch-Bank-list.csv";

/// What nobody but the maintainer may read: every description, amount, day, name of a file and the
/// ending of the account, in the forms they are printed in and written in.
fn private_words(card: &Card) -> Vec<String> {
    let mut out = vec![ENDING.to_string(), "Maple Folder".to_owned(), "Birch-Bank".to_owned(), ".pdf".to_owned(), ".csv".to_owned()];
    for truth in &card.truths {
        for line in &truth.lines {
            out.extend(line.description.iter().map(|d| d.value.clone()));
            let cents = line.cents.value.abs();
            out.push(format!("{}.{:02}", cents / 100, cents % 100));
            out.push(line.cents.text.clone());
            for day in [line.made.as_ref(), line.posted.as_ref()].into_iter().flatten() {
                let (y, m, d) = day.value;
                out.extend([format!("{y:04}-{m:02}-{d:02}"), format!("{m:02}/{d:02}/{y:04}"), day.text.clone()]);
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn written(dir: &Path, files: &[(&str, &[u8])]) {
    for (name, bytes) in files {
        let path = dir.join("papers").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
}

fn lay(root: &Path, card: &Card, signed: &str, without: &[usize]) -> PathBuf {
    let dir = laid(root);
    let files: Vec<(&str, &[u8])> = card.files.iter().enumerate().filter(|(n, _)| !without.contains(n)).map(|(_, f)| (f.0.as_str(), f.1.as_slice())).collect();
    written(&dir, &files);
    written(&dir, &[(LIST_NAME, &card.list)]);
    std::fs::write(dir.join("signed.tsv"), signed).unwrap();
    dir
}

struct Run {
    code: Option<i32>,
    out: String,
    err: String,
}

fn accept(dir: &Path, home: &Path) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_harvest-cli"))
        .args(["accept", "--folder"])
        .arg(dir)
        .arg("--pdfium")
        .arg(library())
        .env("HOME", home)
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    Run { code: output.status.code(), out: text(output.stdout), err: text(output.stderr) }
}

/// Each line: the name of the check, its counts and its word.
fn lines(out: &str) -> BTreeMap<String, (BTreeMap<String, u64>, String)> {
    let mut found = BTreeMap::new();
    for line in out.lines().filter(|l| !l.starts_with("result ")) {
        let words: Vec<&str> = line.split(' ').collect();
        let counts = words[1..words.len() - 1].chunks(2).map(|c| (c[0].to_owned(), c[1].parse().unwrap())).collect();
        found.insert(words[0].to_owned(), (counts, words[words.len() - 1].to_owned()));
    }
    found
}

/// The lines of the screen in their order: the papers (T6), his workbooks (T7), and what is signed.
const CHECKS: [&str; 13] = ["statements", "exports", "layouts", "filing", "chain", "overlap", "trace", "repeat", "workbooks", "lines", "totals", "effort", "signed"];
/// The lines that ask for his workbooks: with no books.tsv to speak of they have nothing to look at.
const BOOKS: [&str; 4] = ["workbooks", "lines", "totals", "effort"];

/// The lines about the papers that say no. A card of papers alone has no workbooks, so that the others do.
fn no(run: &Run) -> Vec<String> {
    lines(&run.out).into_iter().filter(|(name, l)| l.1 != "yes" && !BOOKS.contains(&name.as_str())).map(|l| l.0).collect()
}

fn table(dir: &Path, name: &str) -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(dir.join("out").join(format!("{name}.tsv"))).unwrap();
    text.lines().skip(1).map(|l| l.split('\t').map(str::to_owned).collect()).collect()
}

/// Nothing of the papers is on either stream, in any form.
#[track_caller]
fn nothing_private(run: &Run, words: &[String], root: &Path) {
    for stream in [&run.out, &run.err] {
        for word in words.iter().map(String::as_str).chain([root.to_str().unwrap(), "/private", "/var/folders"]) {
            assert!(!stream.contains(word), "{word:?} is on the screen: {stream}");
        }
    }
}

#[test]
fn a_good_card_of_three_years_is_yes_in_every_line_and_nothing_private_is_said() {
    let root = tempfile::tempdir().unwrap();
    let home = private(&root.path().join("home"));
    let card = card(|_, _| {});
    let dir = lay(root.path(), &card, "", &[]);
    let run = accept(&dir, &home);
    // Every line about the papers says yes; his workbooks are none, so that the others say so, and it is a no.
    assert_eq!((run.code, no(&run)), (Some(1), Vec::<String>::new()), "{}{}", run.out, run.err);
    assert_eq!(run.out.lines().count(), 14);
    assert!(run.out.ends_with("result no\n"));
    for name in BOOKS {
        assert!(run.out.lines().any(|l| l.starts_with(&format!("{name} ")) && l.ends_with("nothing 1 no")), "{name}: {}", run.out);
    }
    assert_eq!(run.out.lines().map(|l| l.split(' ').next().unwrap()).collect::<Vec<_>>(), [&CHECKS[..], &["result"]].concat());
    let got = lines(&run.out);
    assert_eq!(got["statements"].0["files"], STATEMENTS as u64);
    assert_eq!((got["exports"].0["files"], got["layouts"].0["files"], got["filing"].0["filed"]), (1, STATEMENTS as u64 + 1, STATEMENTS as u64 + 1));
    assert_eq!((got["chain"].0["pairs"], got["chain"].0["broken"]), (STATEMENTS as u64 - 1, 0));
    assert_eq!((got["trace"].0["planned"], got["repeat"].0["same"], got["signed"].0["lines"]), (3, 3, 0));
    assert!(got["overlap"].0["both"] > 20 && got["trace"].0["numbers"] > 0 && got["trace"].0["places"] > 0, "{}", run.out);
    // Counts and words only, and how far it is on the other stream, in counts.
    for line in run.out.lines().chain(run.err.lines()) {
        assert!(line.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b' ' || b == b'-'), "{line}");
    }
    assert!(run.err.lines().all(|l| l.split(' ').count() == 4 && l.split(' ').nth(2) == Some("of")), "{}", run.err);
    assert!(run.err.contains("reading 36 of 36") && run.err.contains("exporting 3 of 3"), "{}", run.err);
    nothing_private(&run, &private_words(&card), root.path());
    // A table for each check, and nothing in any of those of the papers; and the table of the places.
    for name in CHECKS.iter().filter(|n| !BOOKS.contains(*n)) {
        assert_eq!(table(&dir, name), Vec::<Vec<String>>::new(), "{name}");
    }
    assert_eq!(std::fs::read_dir(dir.join("out")).unwrap().count(), CHECKS.len() + 1);
    assert!(dir.join("out/spots.tsv").is_file());
    // The folder of the papers is as it was, and the records of the run are gone.
    assert_eq!(std::fs::read_dir(dir.join("papers/Maple Folder")).unwrap().count(), STATEMENTS + 1);
    assert!(std::fs::read_dir(std::env::temp_dir()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().starts_with(&format!("harvest-accept-{}", std::process::id()))));
}

/// Runs the card with a change, and checks which lines say no and that nothing private is said.
#[track_caller]
fn fault(card: &Card, signed: &str, without: &[usize], failing: &[&str]) -> (Run, PathBuf, tempfile::TempDir) {
    let root = tempfile::tempdir().unwrap();
    let home = private(&root.path().join("home"));
    let dir = lay(root.path(), card, signed, without);
    let run = accept(&dir, &home);
    let mut want: Vec<String> = failing.iter().map(|s| (*s).to_owned()).collect();
    want.sort();
    assert_eq!((run.code, no(&run)), (Some(1), want), "{}{}", run.out, run.err);
    assert!(run.out.ends_with("result no\n"));
    nothing_private(&run, &private_words(card), root.path());
    (run, dir, root)
}

#[test]
fn a_changed_cent_is_a_statement_that_does_not_prove() {
    let card = card(|n, plan| {
        if n == 9 {
            plan.flaws.push(Flaw::LineOffByCent(1));
        }
    });
    // Its month is a hole in the chain as well.
    let (run, dir, _root) = fault(&card, "", &[], &["statements", "chain"]);
    let got = lines(&run.out);
    assert_eq!((got["statements"].0["refused"], got["statements"].0["open"], got["chain"].0["broken"]), (1, 1, 1), "{}", run.out);
    let rows = table(&dir, "statements");
    assert_eq!((rows.len(), rows[0][0].as_str(), rows[0][2].as_str(), rows[0][5].as_str()), (1, name_of(9).as_str(), "section-total", "no"), "{rows:?}");
}

#[test]
fn a_missing_page_is_a_statement_that_does_not_prove() {
    let card = card(|n, plan| {
        if n == 20 {
            plan.lines = 90;
            plan.traits.push(Trait::PageDropped(1));
        }
    });
    let (run, dir, _root) = fault(&card, "", &[], &["statements", "chain"]);
    assert_eq!(lines(&run.out)["statements"].0["open"], 1, "{}", run.out);
    assert_eq!(table(&dir, "statements").len(), 1);
}

#[test]
fn a_paper_read_twice_by_two_ways_with_another_total_is_no_in_overlap_and_filing() {
    let mut card = card(|_, _| {});
    let mut changed = card.truths.clone();
    changed[10].lines[0].cents.value += 100;
    card.list = card_list_of(&changed.iter().collect::<Vec<_>>(), 5).csv;
    let (run, dir, _root) = fault(&card, "", &[], &["filing", "overlap"]);
    assert_eq!(lines(&run.out)["overlap"].0["differ"].min(1), 1, "{}", run.out);
    // The table leads to the account's paper and the month, with what each side says.
    let rows = table(&dir, "overlap");
    assert!(!rows.is_empty() && rows[0].len() == 5 && rows[0][0].ends_with(".pdf"), "{rows:?}");
    assert!(table(&dir, "filing")[0][0].ends_with(".csv"));
}

#[test]
fn a_signed_line_that_fits_nothing_in_a_run_is_no() {
    let card = card(|_, _| {});
    let signed = format!("paper\t{}\tit was lost\n", "ab".repeat(32));
    let (run, dir, _root) = fault(&card, &signed, &[], &["signed"]);
    assert_eq!(lines(&run.out)["signed"].0["stale"], 1);
    assert_eq!(table(&dir, "signed"), vec![vec!["paper".to_owned(), "ab".repeat(32), "it was lost".to_owned()]]);
}

#[test]
fn an_unknown_layout_is_refused_until_it_is_signed() {
    let mut card = card(|_, _| {});
    let note = make(&Statement { shape: Shape::OneDateCard, seed: 99, closing: (2024, 6, 20), lines: 4, flaws: vec![Flaw::UnknownLayout], traits: vec![] });
    card.files.push(("Maple Folder/Loose-Note.pdf".to_owned(), note.pdf.clone()));
    let (run, dir, root) = fault(&card, "", &[], &["layouts"]);
    assert_eq!(lines(&run.out)["layouts"].0["open"], 1);
    let row = table(&dir, "layouts").remove(0);
    assert_eq!((row[0].as_str(), row[2].as_str(), row[5].as_str()), ("Maple Folder/Loose-Note.pdf", "unknown-layout", "no"));
    // Signed by the hash the table gave, it is a yes, and the signature fits.
    let signed = format!("paper\t{}\tnot a bank's\n", row[1]);
    let home = private(&root.path().join("again-home"));
    let again = tempfile::tempdir().unwrap();
    let dir = lay(again.path(), &card, &signed, &[]);
    let run = accept(&dir, &home);
    assert_eq!((run.code, no(&run)), (Some(1), Vec::<String>::new()), "{}{}", run.out, run.err);
    assert_eq!((lines(&run.out)["layouts"].0["signed"], lines(&run.out)["signed"].0["fit"]), (1, 1));
}

#[test]
fn a_missing_statement_breaks_the_chain_until_the_break_is_signed() {
    let card = card(|_, _| {});
    let (run, dir, _root) = fault(&card, "", &[14], &["chain"]);
    let row = table(&dir, "chain").remove(0);
    assert_eq!((row[0].as_str(), row[5].as_str(), row[7].as_str()), (name_of(15).as_str(), name_of(13).as_str(), "no"), "{}", run.out);
    // The expected balance is the one before, and what was found the one after.
    assert_ne!(row[2], row[3]);
    let signed = format!("chain\t{}\tthe statement of that month is lost\n", row[6]);
    let root = tempfile::tempdir().unwrap();
    let home = private(&root.path().join("home"));
    let dir = lay(root.path(), &card, &signed, &[14]);
    let run = accept(&dir, &home);
    assert_eq!((run.code, no(&run)), (Some(1), Vec::<String>::new()), "{}{}", run.out, run.err);
    assert_eq!((lines(&run.out)["chain"].0["signed"], lines(&run.out)["signed"].0["fit"]), (1, 1));
}

#[test]
fn odd_papers_are_counted_and_none_is_named() {
    let card = card(|_, _| {});
    let root = tempfile::tempdir().unwrap();
    let home = private(&root.path().join("home"));
    let dir = lay(root.path(), &card, "", &[]);
    let (papers, secret) = (dir.join("papers"), "SECRET-OF-THE-NOTE");
    // The same statement under another name, a PDF that is none, a file that cannot be opened, a picture,
    // a note that has no layout, and a text too large to be a table.
    std::fs::copy(papers.join(name_of(3)), papers.join("copy-of-three.pdf")).unwrap();
    std::fs::write(papers.join("broken-SECRET.pdf"), "%PDF-1.7 nothing").unwrap();
    let dated = make(&Statement { shape: Shape::OneDateCard, seed: 98, closing: (2024, 7, 20), lines: 4, flaws: vec![Flaw::BadDate], traits: vec![] });
    std::fs::write(papers.join("bad-date-SECRET.pdf"), dated.pdf).unwrap();
    std::fs::write(papers.join("locked-SECRET.pdf"), "%PDF-1.7 nothing else").unwrap();
    std::fs::set_permissions(papers.join("locked-SECRET.pdf"), std::fs::Permissions::from_mode(0o000)).unwrap();
    std::fs::write(papers.join("picture-SECRET.bin"), [0u8, 1, 2, 3]).unwrap();
    std::fs::write(papers.join("note-SECRET.txt"), format!("{secret}\n12.34 something\n")).unwrap();
    let head = "Transaction Date,Transaction Description,Amount\n";
    std::fs::write(papers.join("large-SECRET.csv"), head.repeat(21_000_000 / head.len() + 2_000)).unwrap();
    let run = accept(&dir, &home);
    std::fs::set_permissions(papers.join("locked-SECRET.pdf"), std::fs::Permissions::from_mode(0o644)).unwrap();
    // Three PDFs and the large text are refused, the note has no layout, the picture is none of them.
    assert_eq!((run.code, no(&run)), (Some(1), ["exports", "layouts", "statements"].map(str::to_owned).to_vec()), "{}{}", run.out, run.err);
    let got = lines(&run.out);
    assert_eq!((got["statements"].0["refused"], got["statements"].0["files"]), (3, STATEMENTS as u64 + 3));
    assert_eq!((got["exports"].0["refused"], got["layouts"].0["unknown"]), (1, 1));
    // The copy is one paper, and the picture is neither read nor counted as one.
    assert_eq!(got["filing"].0["proved"], STATEMENTS as u64 + 1);
    let rows = table(&dir, "statements");
    let problems: Vec<&str> = rows.iter().map(|r| r[2].as_str()).collect();
    assert_eq!(problems, ["bad-date", "unreadable", "unopened"]);
    // A refusal that has a place on a page leads to it.
    assert!(rows[0][3].parse::<u32>().unwrap() >= 1 && rows[0][4].parse::<i32>().is_ok(), "{rows:?}");
    assert_eq!((rows[1][3].as_str(), rows[1][4].as_str()), ("", ""));
    assert_eq!(table(&dir, "exports")[0][2], "too-large");
    let mut words = private_words(&card);
    words.extend(["SECRET", secret, "12.34", "copy-of-three"].map(str::to_owned));
    nothing_private(&run, &words, root.path());
}

#[test]
fn a_folder_with_nothing_to_read_is_no_in_every_line_and_says_so() {
    let root = tempfile::tempdir().unwrap();
    let home = private(&root.path().join("home"));
    let dir = laid(root.path());
    std::fs::write(dir.join("papers/holiday-SECRET.jpg"), [0u8, 255, 3]).unwrap();
    let run = accept(&dir, &home);
    assert_eq!(run.code, Some(1), "{}{}", run.out, run.err);
    let got = lines(&run.out);
    for name in ["statements", "exports", "layouts", "filing", "chain", "overlap", "trace", "repeat"] {
        assert_eq!((got[name].1.as_str(), run.out.contains(&format!("{name} ")) ), ("no", true), "{name}");
    }
    assert!(run.out.lines().filter(|l| l.contains("nothing 1 no")).count() >= 6, "{}", run.out);
    assert_eq!(got["signed"].1, "yes");
    nothing_private(&run, &["SECRET".to_owned(), "holiday".to_owned()], root.path());
}

#[test]
fn a_broken_folder_is_told_in_fixed_words_and_nothing_is_written() {
    let root = tempfile::tempdir().unwrap();
    let home = private(&root.path().join("home"));
    let tried = |dir: &Path| accept(dir, &home);
    let words = |run: &Run, said: &str| {
        assert_eq!((run.code, run.out.as_str(), run.err.trim_end()), (Some(2), "", said), "{}", run.err);
        assert!(!run.err.contains(root.path().to_str().unwrap()));
    };
    // Nothing there, and a folder without its papers.
    words(&tried(&root.path().join("none")), "the folder does not hold papers and signed.tsv");
    let dir = laid(root.path());
    std::fs::remove_dir(dir.join("papers")).unwrap();
    words(&tried(&dir), "the folder does not hold papers and signed.tsv");
    private(&dir.join("papers/SECRET-name"));
    // The signed file in no form: the number of the line, not its words.
    std::fs::write(dir.join("signed.tsv"), "# SECRET\npaper\tSECRET\treason\n").unwrap();
    let run = tried(&dir);
    words(&run, "line 2 of signed.tsv is not in its form");
    // The books and the targets in no form, or not there: the number of the line, or fixed words.
    std::fs::write(dir.join("signed.tsv"), "").unwrap();
    std::fs::write(dir.join("books.tsv"), "# SECRET\nbook\tSECRET\n").unwrap();
    words(&tried(&dir), "line 2 of the books file is not in its form");
    std::fs::remove_file(dir.join("books.tsv")).unwrap();
    words(&tried(&dir), "books.tsv cannot be read");
    std::fs::write(dir.join("books.tsv"), "").unwrap();
    std::fs::write(dir.join("targets.txt"), "# SECRET\ndecisions\tSECRET\t5\n").unwrap();
    words(&tried(&dir), "line 2 of targets.txt is not in its form");
    std::fs::remove_file(dir.join("targets.txt")).unwrap();
    words(&tried(&dir), "targets.txt cannot be read");
    std::fs::write(dir.join("targets.txt"), "").unwrap();
    // An output folder that is not empty is refused before the papers are opened.
    std::fs::write(dir.join("signed.tsv"), "").unwrap();
    std::fs::write(dir.join("out/SECRET"), "").unwrap();
    words(&tried(&dir), "the output folder is not empty");
    assert!(!dir.join("out/statements.tsv").exists());
    // Without a library, and with arguments that do not fit, the usage.
    std::fs::remove_file(dir.join("out/SECRET")).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_harvest-cli")).args(["accept", "--folder"]).arg(&dir).args(["--pdfium", "/nowhere/pdfium"]).env("HOME", &home).output().unwrap();
    assert_eq!((run.status.code(), String::from_utf8(run.stderr).unwrap().trim_end().to_owned()), (Some(2), "PDFium could not be loaded".to_owned()));
    let run = Command::new(env!("CARGO_BIN_EXE_harvest-cli")).args(["accept", "--folder"]).output().unwrap();
    assert_eq!(run.status.code(), Some(2));
    assert!(String::from_utf8(run.stderr).unwrap().starts_with("usage: harvest-cli accept --folder"));
    // The output folder is never written into by a refused run, and the papers are as they were.
    assert_eq!(std::fs::read_dir(dir.join("out")).unwrap().count(), 0);
}

/// A panic inside the run says nothing of the paper that caused it.
#[test]
fn a_panic_is_told_in_fixed_words() {
    let root = tempfile::tempdir().unwrap();
    let home = private(&root.path().join("home"));
    let card = card(|_, _| {});
    let dir = lay(root.path(), &card, "", &[]);
    let word = card.truths[0].lines[0].description[0].value.clone();
    let run = Command::new(env!("CARGO_BIN_EXE_harvest-cli"))
        .args(["accept", "--folder"])
        .arg(&dir)
        .arg("--pdfium")
        .arg(library())
        .env("HOME", &home)
        .env("HARVEST_TEST_PANIC", &word)
        .output()
        .unwrap();
    let (out, err) = (String::from_utf8(run.stdout).unwrap(), String::from_utf8(run.stderr).unwrap());
    assert_eq!((run.status.code(), out.as_str()), (Some(2), ""), "{err}");
    assert!(err.trim_end().ends_with("the check stopped"), "{err}");
    assert!(!err.contains(&word) && !err.contains(root.path().to_str().unwrap()), "{err}");
    assert!(!err.contains("panicked"));
}

/// The papers of the invented family as lists, his three workbooks and his targets, laid in `dir`; the
/// headings in `no_cost` are said to be no cost of the business.
fn lay_family(dir: &Path, no_cost: &[&str]) {
    use harvest_synth::workbook::years;
    let family = years(7, 2025);
    for n in 0..family.papers.papers.len() {
        let mut list = String::from("Transaction Date,Transaction Description,Amount\n");
        for r in family.papers.rows.iter().filter(|r| r.paper == n) {
            let (y, m, d) = r.day;
            let sign = if r.cents > 0 { "- " } else { "" };
            list += &format!("{y:04}-{m:02}-{d:02},{},{sign}${}.{:02}\n", r.text, r.cents.abs() / 100, r.cents.abs() % 100);
        }
        std::fs::write(dir.join(format!("papers/list-{n}.csv")), list).unwrap();
    }
    let mut books = String::new();
    for (n, (year, made)) in family.books.iter().enumerate() {
        std::fs::write(dir.join(format!("book-{n}.xlsx")), &made.bytes).unwrap();
        // A path below the folder, as he writes it.
        books += &format!("book\tbook-{n}.xlsx\t{year}\n");
    }
    for heading in ["Supplies", "Repairs", "Meals", "Office", "Office costs", "Travel", "Postage"] {
        // A heading that is said to be no cost of the business has no category.
        let category = if no_cost.contains(&heading) { String::new() } else { format!("Category {}", heading.split(' ').next().unwrap()) };
        books += &format!("heading\t{heading}\t{category}\n");
    }
    std::fs::write(dir.join("books.tsv"), books).unwrap();
    std::fs::write(dir.join("targets.txt"), "decisions\t2023\t1000\ndecisions\t2024\t1000\ndecisions\t2025\t1000\n").unwrap();
}

/// Nothing here can say that every line is yes (the papers are lists, with no statement to chain), but his
/// workbooks are read, answered and set against the plan, and nothing of them is said.
#[test]
fn his_workbooks_are_read_answered_and_set_against_the_plan_and_nothing_private_is_said() {
    let root = tempfile::tempdir().unwrap();
    let home = private(&root.path().join("home"));
    let dir = laid(root.path());
    lay_family(&dir, &[]);
    let run = accept(&dir, &home);
    assert!(matches!(run.code, Some(0 | 1)), "{}{}", run.out, run.err);
    assert_eq!(run.out.lines().map(|l| l.split(' ').next().unwrap()).collect::<Vec<_>>(), [&CHECKS[..], &["result"]].concat(), "{}", run.out);
    let got = lines(&run.out);
    // The figures are those of the family (seed 7) and each has its reason. Rows: 28 in 2023 (24 paid in
    // cash and 4 names with a word in common with a shop: the oldest year has no paper), 110 in 2024 and
    // 120 in 2025; 258 in all, none empty, every heading given, no sheet unused, every answer taken.
    assert_eq!(
        run.out.lines().filter(|l| l.starts_with("workbooks ")).collect::<Vec<_>>(),
        ["workbooks years 3 without 0 lines 258 empty 0 outside 0 unsaid 0 unused 0 refused 0 unplanned 0 yes"]
    );
    // Every amount of the plans leads to a place whose text, as the reader of its layout reads it, is that
    // amount: the lists print `- $1,005.30`, and none is found wrong.
    assert_eq!(run.out.lines().filter(|l| l.starts_with("trace ")).collect::<Vec<_>>(), ["trace years 3 planned 3 numbers 442 places 207 wrong 0 yes"]);
    // Joined 68. Carried 6: each of the two later workbooks was begun as a copy and keeps 3 rows. Open 7:
    // rows of one price that two payments of the same day could be. Typed 0: the family writes none. The
    // other 177 are not joined: 113 are missing (no payment of their amount is on any paper of the year, and
    // the 28 of 2023, which has no paper, are among them) and 64 are unsure (a payment of their amount is on
    // the papers and joined to no line: the bank writes the shop in a way that no word of his fits).
    // Many of the missing have their payments on the 51 of 76 lists that the records do not take (`filing`,
    // below), so that none of theirs is there. Nothing is signed, so 190 are left,
    // and there are no payments HARVEST counts that his book lacks, for no answer files one that is not his.
    assert_eq!(
        run.out.lines().filter(|l| l.starts_with("lines ")).collect::<Vec<_>>(),
        ["lines lines 258 joined 68 missing 113 unsure 64 carried 6 typed 0 open 7 payments 0 signed 0 left 190 no"]
    );
    assert_eq!(got["filing"].0["left"], 51, "{}", run.out);
    assert_eq!(table(&dir, "filing").iter().filter(|r| r[2] == "asks-which-account").count(), 51);
    // Each unsure line gives the payments it may be, each missing line none.
    let unjoined: Vec<Vec<String>> = [2023, 2024, 2025].iter().flat_map(|y| table(&dir, &format!("lines-{y}"))).collect();
    assert_eq!(unjoined.iter().filter(|r| r[0] == "unsure" && !r[13].is_empty()).count(), 64);
    assert!(unjoined.iter().filter(|r| r[0] == "missing").all(|r| r[13].is_empty()));
    assert_eq!(table(&dir, "lines-2023").len(), 28);
    assert!(table(&dir, "lines-2023").iter().all(|r| r[0] == "missing"));
    // 6 headings in 3 years. Postage has no line and no payment: equal. The others differ by exactly the
    // lines that no payment is joined to (his figure less HARVEST's), and none is left over. 2023 has no
    // payment at all, so HARVEST's figure there is 0.
    assert_eq!(
        run.out.lines().filter(|l| l.starts_with("totals ")).collect::<Vec<_>>(),
        ["totals years 3 categories 18 equal 3 explained 15 wrong 0 yes"]
    );
    assert!(table(&dir, "totals").iter().filter(|r| r[0] == "2023").all(|r| r[3] == "0.00" && r[6] == "0.00"));
    // 2023 has no paper, so nothing to sort; 2024 and 2025 take 6 and 7 answers; the targets are 1000.
    assert_eq!(
        run.out.lines().filter(|l| l.starts_with("effort ")).collect::<Vec<_>>(),
        ["effort years 3 targets 3 decisions 13 over 0 yes"]
    );
    // A table for each year of what is not joined, and the places where something is not as it should be.
    for name in ["lines-2023", "lines-2024", "lines-2025", "spots", "workbooks", "lines", "totals", "effort"] {
        assert!(dir.join("out").join(format!("{name}.tsv")).is_file(), "{name}");
    }
    // What is not joined is listed with a mark to sign it by, and the mark is a hash.
    let marks: Vec<String> = table(&dir, "lines-2023").into_iter().map(|r| r[11].clone()).collect();
    assert!(!marks.is_empty() && marks.iter().all(|m| m.len() == 64 || m.is_empty()), "{marks:?}");
    for word in ["CEDARBROOK", "KETTLE", "NORTHSTAR", "Cedar bread", "Category", "book-", "list-", "Supplies"] {
        assert!(!run.out.contains(word) && !run.err.contains(word), "{word}");
    }
    nothing_private(&run, &[], root.path());
    for line in run.out.lines().chain(run.err.lines()) {
        assert!(line.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b' ' || b == b'-'), "{line}");
    }
    assert!(run.err.lines().all(|l| l.split(' ').count() == 4 && l.split(' ').nth(2) == Some("of")), "{}", run.err);
}

#[test]
fn a_heading_that_is_no_cost_is_filed_as_personal_and_is_in_none_of_his_totals() {
    let root = tempfile::tempdir().unwrap();
    let home = private(&root.path().join("home"));
    let dir = laid(root.path());
    lay_family(&dir, &["Meals"]);
    let run = accept(&dir, &home);
    let screen = |name: &str| run.out.lines().find(|l| l.starts_with(&format!("{name} "))).unwrap().to_owned();
    // Meals is no category now: 5 headings in 3 years, Postage equal; the lines and their classes are the same.
    assert_eq!(screen("totals"), "totals years 3 categories 15 equal 3 explained 12 wrong 0 yes", "{}", run.out);
    assert_eq!(screen("lines"), "lines lines 258 joined 68 missing 113 unsure 64 carried 6 typed 0 open 7 payments 0 signed 0 left 134 no", "{}", run.out);
    // 134 is the 190 of the other run less the lines of Meals that no payment is joined to: 56 are listed as not needed.
    let not_needed: usize = [2023, 2024, 2025].iter().map(|y| table(&dir, &format!("lines-{y}")).iter().filter(|r| r[12] == "not needed").count()).sum();
    assert_eq!(not_needed, 56);
    assert!(table(&dir, "totals").iter().all(|r| r[1] != "Category Meals"));
    // His Meals lines that no payment is joined to are listed, and need no signature.
    let meals: Vec<Vec<String>> = table(&dir, "lines-2023").into_iter().filter(|r| r[5] == "Meals").collect();
    assert!(!meals.is_empty() && meals.iter().all(|r| r[6] == "no cost of the business" && r[12] == "not needed"), "{meals:?}");
}
