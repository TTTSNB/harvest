//! The yearly check: totals only, on invented files.
use std::{
    path::Path,
    process::{Command, Output},
};

const BIN: &str = env!("CARGO_BIN_EXE_harvest-cli");
const MARLOW: &str = "MARLOW HARDWARE";
const CORNER: &str = "CORNER BEAN CAFE";
const PIXEL: &str = "PIXEL PARCEL CO";
const NOODLE: &str = "NOODLE LANTERN";
const BUSINESS: bool = true;
const PERSONAL: bool = false;

/// The lines of one year, one charge a day from 1 January, each with an id of its own.
fn year(year: u32, charges: &[(&str, bool, usize)]) -> Vec<String> {
    let all = charges.iter().flat_map(|&(text, business, count)| std::iter::repeat_n((text, business), count));
    all.enumerate()
        .map(|(i, (text, business))| {
            let label = if business { "business" } else { "personal" };
            format!("{year}{i:03}\t{year}-{:02}-{:02}\t62.10\t{label}\t{text}", i / 28 + 1, i % 28 + 1)
        })
        .collect()
}

/// 25 charges on each side, each at a shop of its own side.
fn first_year() -> Vec<String> {
    year(2023, &[(MARLOW, BUSINESS, 25), (CORNER, PERSONAL, 25)])
}

/// Three years with a shop answered both ways in the first, so that every block has figures.
fn three_years() -> Vec<String> {
    let of = |y| year(y, &[(MARLOW, BUSINESS, 25), (CORNER, PERSONAL, 25), (PIXEL, BUSINESS, 1), (PIXEL, PERSONAL, 2), (NOODLE, PERSONAL, 1)]);
    [of(2023), of(2024), of(2025)].concat()
}

struct Checked {
    code: Option<i32>,
    out: String,
    err: String,
    log: String,
}

impl Checked {
    /// All that is printed but the seconds, which differ from run to run.
    fn figures(&self) -> String {
        self.out.lines().filter(|line| !line.starts_with("seconds")).map(|line| format!("{line}\n")).collect()
    }
    /// What is printed about one year.
    fn year(&self, year: u32) -> &str {
        let from = self.out.find(&format!("year {year}\n")).unwrap_or_else(|| panic!("no year {year}: {}", self.out));
        let block = &self.out[from..];
        block[5..].find("year ").map_or(block, |end| &block[..end + 5])
    }
    /// The number after `name` in the block of `year`.
    fn number(&self, year: u32, name: &str) -> f64 {
        let block = self.year(year);
        let line = block.lines().find_map(|line| line.strip_prefix(name)).unwrap_or_else(|| panic!("no {name}: {block}"));
        line.split_whitespace().next().unwrap().parse().unwrap()
    }
    /// The replay of `year`: filed and wrong on the business side, then on the personal side.
    fn replay(&self, year: u32, version: &str) -> [(u32, u32); 2] {
        ["business", "personal"].map(|side| {
            let start = format!("replay {version} {side} filed ");
            let line = self.year(year).lines().find_map(|line| line.strip_prefix(&start)).unwrap();
            let (filed, wrong) = line.split_once(" wrong ").unwrap();
            (filed.parse().unwrap(), wrong.parse().unwrap())
        })
    }
    fn events(&self, name: &str) -> Vec<&str> {
        self.log.lines().filter(|line| line.contains(&format!(r#""ev":"{name}""#))).collect()
    }
    /// Every event is a line of its own, a run has its start and its end, and each stage that starts ends.
    fn log_is_whole(&self) {
        let log = &self.log;
        assert!(log.ends_with('\n') && log.lines().all(|line| line.starts_with(r#"{"t":"20"#) && line.ends_with('}')), "{log}");
        assert!(log.lines().next().unwrap().contains(r#""ev":"run_start""#), "{log}");
        assert!(log.lines().last().unwrap().contains(r#""ev":"run_end""#), "{log}");
        assert_eq!((self.events("run_start").len(), self.events("run_end").len()), (1, 1), "{log}");
        let mut open = None;
        for line in log.lines() {
            // The stage and its year, which stand side by side.
            let stage = line.split_once(r#""stage":"#).map(|(_, rest)| rest.split(',').take(2).filter(|f| !f.contains(r#""in""#) && !f.contains(r#""s""#)).collect::<Vec<_>>());
            if line.contains(r#""ev":"stage_start""#) {
                assert!(open.is_none(), "{log}");
                open = Some(stage.unwrap().join(",").trim_end_matches('}').to_owned());
            } else if line.contains(r#""ev":"stage_end""#) {
                assert_eq!(open.take(), Some(stage.unwrap().join(",")), "{log}");
                assert!(line.contains(r#""s":"#) && line.contains(r#""in":"#) && line.contains(r#""out":"#), "{log}");
            }
        }
        assert!(open.is_none(), "{log}");
    }
}

fn command(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(BIN).arg("suggest-check").args(args).output().unwrap()
}

fn checked(input: &Path, log: &Path) -> Checked {
    let got = command(&[input.as_os_str(), "--log".as_ref(), log.as_os_str()]);
    Checked {
        code: got.status.code(),
        out: String::from_utf8(got.stdout).unwrap(),
        err: String::from_utf8(got.stderr).unwrap(),
        log: std::fs::read_to_string(log).unwrap_or_default(),
    }
}

fn check_bytes(bytes: &[u8]) -> Checked {
    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("invented-charges.tsv");
    std::fs::write(&input, bytes).unwrap();
    checked(&input, &folder.path().join("run.jsonl"))
}

fn check(lines: &[String]) -> Checked {
    check_bytes((lines.join("\n") + "\n").as_bytes())
}

fn says_nothing_private(got: &Checked) {
    let said = [got.out.as_str(), &got.err, &got.log].concat();
    for word in ["MARLOW", "CORNER", "PIXEL", "NOODLE", "62.10", "invented-charges", "run.jsonl", "2023000", "2024001", "panic"] {
        assert!(!said.contains(word), "{word}: {said}");
    }
}

#[test]
fn prints_totals_and_no_names() {
    let got = check(&three_years());
    assert_eq!((got.code, got.err.as_str()), (Some(0), ""), "{}", got.out);
    assert!(got.out.starts_with("charges 162\nskipped lines 0\n"), "{}", got.out);
    assert_eq!(got.out.lines().filter(|line| line.starts_with("year ")).collect::<Vec<_>>(), ["year 2024", "year 2025"]);
    for year in [2024, 2025] {
        for part in ["all", "without-both-ways"] {
            let start = format!("{part} band ");
            let bands: Vec<&str> = got.year(year).lines().filter_map(|line| line.strip_prefix(&start)?.split(' ').next()).collect();
            assert_eq!(bands, ["0-10", "10-30", "30-50", "50-70", "70-90", "90-100"]);
        }
        assert_eq!(got.number(year, "all rows "), 54.0);
        assert_eq!(got.number(year, "without-both-ways rows "), 51.0);
        assert!(got.number(year, "seconds to learn ") > 0.0);
        assert_eq!(got.number(year, "learned from "), if year == 2024 { 54.0 } else { 108.0 });
    }
    says_nothing_private(&got);
}

#[test]
fn says_how_many_years_were_scored() {
    let first = year(2023, &[(MARLOW, BUSINESS, 5), (CORNER, PERSONAL, 25)]);
    let skipped = year(2024, &[(MARLOW, BUSINESS, 25)]);
    for (lines, scored) in [(three_years(), 2), (first_year(), 0), ([first, skipped].concat(), 0)] {
        let got = check(&lines);
        assert_eq!(got.code, Some(0));
        assert!(got.out.ends_with(&format!("\nyears scored {scored}\n")), "{}", got.out);
    }
}

#[test]
fn sorts_by_date() {
    let mut lines = three_years();
    let got = check(&lines);
    assert_eq!(got.code, Some(0));
    lines.reverse();
    assert_eq!(check(&lines).figures(), got.figures());
}

#[test]
fn skips_and_counts_bad_lines() {
    let mut lines = three_years();
    let clean = check(&lines);
    lines.insert(0, format!("x1\t2023-02-30\t62.10\tbusiness\t{MARLOW}"));
    lines.insert(30, format!("x2\t2023-03-04\t62.1\tbusiness\t{MARLOW}"));
    lines.insert(60, format!("x3\t2023-03-04\t62.10\tboth\t{MARLOW}"));
    lines.push("x4\t2023-03-04\t62.10\tbusiness".to_owned());
    let got = check(&lines);
    assert_eq!(got.code, Some(0));
    assert!(got.out.contains("skipped lines 4\n"), "{}", got.out);
    assert_eq!(got.figures().replace("skipped lines 4\n", "skipped lines 0\n"), clean.figures());
    assert!(got.events("stage_end")[0].contains(r#","in":166,"out":162"#), "{}", got.log);
    says_nothing_private(&got);
}

#[test]
fn nothing_readable_is_an_error() {
    for (bytes, skipped) in [("", 0), ("MARLOW\nMARLOW HARDWARE 62.10\n", 2)] {
        let got = check_bytes(bytes.as_bytes());
        assert_eq!((got.code, got.out.as_str()), (Some(2), ""));
        assert_eq!(got.err.trim_end(), format!("no line can be read, skipped lines {skipped}"));
        says_nothing_private(&got);
    }
}

#[test]
fn skips_a_year_with_little_history() {
    let first = year(2023, &[(MARLOW, BUSINESS, 5), (CORNER, PERSONAL, 25)]);
    let got = check(&[first, year(2024, &[(MARLOW, BUSINESS, 25)]), year(2025, &[(MARLOW, BUSINESS, 3)])].concat());
    assert_eq!(got.code, Some(0));
    assert!(got.out.contains("year 2024 skipped too-little-history business 5 personal 25 needed 20\n"), "{}", got.out);
    assert!(!got.out.contains("year 2024\n"), "{}", got.out);
    assert_eq!(got.number(2025, "all rows "), 3.0);
    let skipped = got.events("branch");
    assert_eq!(skipped.len(), 1, "{}", got.log);
    assert!(skipped[0].contains(r#""took":"year-skipped","year":2024,"business":5,"personal":25"#), "{}", got.log);
    got.log_is_whole();
    // Nothing was asked in the skipped year, so none of its charges is his answer: of the three he answers
    // two, and the third is filed.
    for version in ["mistakes-left", "mistakes-corrected"] {
        assert_eq!(got.replay(2025, version), [(1, 0), (0, 0)], "{version}");
    }
    // What goes into each stage and what comes out; nothing is learned for the skipped year.
    let learned = [("read", "", 58, 58), ("learn", r#","year":2024"#, 30, 0), ("learn", r#","year":2025"#, 55, 55), ("score", r#","year":2025"#, 3, 3), ("replay", r#","year":2025"#, 3, 3)];
    let stages = got.events("stage_end");
    assert_eq!(stages.len(), learned.len(), "{}", got.log);
    for (line, (name, year, into, out)) in stages.iter().zip(learned) {
        assert!(line.contains(&format!(r#""stage":"{name}"{year},"s":"#)) && line.contains(&format!(r#","in":{into},"out":{out}"#)), "{name}{year}: {line}");
    }
}

/// Charges without a readable name, on both sides: each is a merchant of its own that he never answered, so
/// no year has them answered both ways, and none is ever filed.
#[test]
fn charges_without_a_name_are_scored_and_never_filed() {
    let unnamed = |y| year(y, &[("0042", BUSINESS, 3), ("0042", PERSONAL, 3), ("", BUSINESS, 2), ("***", PERSONAL, 1)]);
    let first = year(2023, &[(MARLOW, BUSINESS, 25), (CORNER, PERSONAL, 25), ("0042", BUSINESS, 2), ("0042", PERSONAL, 2)]);
    let got = check(&[first, unnamed(2024), unnamed(2025)].concat());
    for year in [2024, 2025] {
        assert_eq!((got.number(year, "all rows "), got.number(year, "without-both-ways rows ")), (9.0, 9.0));
        for version in ["mistakes-left", "mistakes-corrected"] {
            assert_eq!(got.replay(year, version), [(0, 0), (0, 0)], "{year}, {version}");
        }
    }
}

/// By hand. The first year has only one-sided shops, so both prior numbers are the smallest, 0.001.
/// Scored: MARLOW is at 25.001 of 25.002 and CORNER at 0.001 of 25.002, so only CORNER's business charge
/// is called wrong. Replayed: he answers twice at each shop, then it files.
#[test]
fn replay_by_hand() {
    let second = year(2024, &[(MARLOW, BUSINESS, 4), (CORNER, PERSONAL, 3), (CORNER, BUSINESS, 1), (CORNER, PERSONAL, 1)]);
    let got = check(&[first_year(), second].concat());
    assert!(got.year(2024).contains("all accuracy 0.888889 correct 8\n"), "{}", got.out);
    assert_eq!(got.number(2024, "all rows "), 9.0);
    assert_eq!(got.replay(2024, "mistakes-left"), [(2, 0), (3, 1)]);
    assert_eq!(got.replay(2024, "mistakes-corrected"), [(2, 0), (2, 1)]);
    let logged = r#""mistakes_left":{"business":{"filed":2,"wrong":0},"personal":{"filed":3,"wrong":1}},"mistakes_corrected":{"business":{"filed":2,"wrong":0},"personal":{"filed":2,"wrong":1}}}"#;
    assert!(got.events("stage_end").last().unwrap().ends_with(logged), "{}", got.log);
}

#[test]
fn the_log_tells_the_run() {
    let got = check(&three_years());
    got.log_is_whole();
    let start = got.events("run_start")[0];
    let settings = r#""filing":{"business":0.95,"personal":0.95,"min_answers":3,"min_own":2,"floor":0.9,"max_below":0.2},"least_history":20"#;
    assert!(start.contains(settings), "{start}");
    let bytes = three_years().join("\n").len() + 1;
    assert!(start.contains(&format!(r#""version":"{}""#, env!("CARGO_PKG_VERSION"))), "{start}");
    assert!(start.contains(&format!(r#""bytes":{bytes},"lines":162"#)), "{start}");
    let load: f64 = start.split(r#""load_s":"#).nth(1).expect(start).trim_end_matches('}').parse().unwrap();
    assert!(load > 0.0, "{start}");
    let stages: Vec<&str> = got.events("stage_end").iter().map(|line| line.split(r#""stage":""#).nth(1).unwrap().split('"').next().unwrap()).collect();
    assert_eq!(stages, ["read", "learn", "score", "replay", "learn", "score", "replay"]);
    let seconds = |line: &str| line.split(r#""s":"#).nth(1).unwrap().split([',', '}']).next().unwrap().parse::<f64>().unwrap();
    assert!(got.events("stage_end").into_iter().chain(got.events("run_end")).all(|line| seconds(line) > 0.0), "{}", got.log);
    assert_eq!(seconds(got.events("stage_end")[1]), got.number(2024, "seconds to learn "));
    // The printed figures are in the log.
    let error = format!(r#""mean_squared_error":{:.6}"#, got.number(2024, "all mean-squared-error "));
    assert!(got.events("stage_end")[2].contains(&error), "{error}: {}", got.log);
    assert!(got.events("stage_end")[3].contains(r#""mistakes_left":{"business":{"filed":"#), "{}", got.log);
    assert!(got.events("run_end")[0].contains(r#""outcome":"ok","s":"#), "{}", got.log);

    for bytes in ["", "MARLOW HARDWARE\n"] {
        let got = check_bytes(bytes.as_bytes());
        got.log_is_whole();
        assert_eq!(got.events("stage_end").len(), 1);
        assert!(got.events("error")[0].contains(r#""reason":"no-readable-line""#), "{}", got.log);
        assert!(got.events("run_end")[0].contains(r#""outcome":"failed","s":"#), "{}", got.log);
    }
}

/// A second and a third year of business charges only: the average over the earlier years is 1/2, then 3/4.
#[test]
fn the_average_is_of_earlier_years() {
    let got = check(&[first_year(), year(2024, &[(MARLOW, BUSINESS, 50)]), year(2025, &[(MARLOW, BUSINESS, 7)])].concat());
    for part in ["all", "without-both-ways"] {
        assert_eq!(got.number(2024, &format!("{part} error-of-the-average ")), 0.25);
        assert_eq!(got.number(2025, &format!("{part} error-of-the-average ")), 0.0625);
    }
}

/// A repeated id, columns after the fifth, a line that is not UTF-8 and line ends of CR LF.
#[test]
fn counts_each_reason_to_skip() {
    let lines = three_years();
    let clean = check(&lines);
    let mut bytes = Vec::new();
    for line in &lines {
        bytes.extend_from_slice(format!("{line}\t\tMARLOW seventh\r\n").as_bytes());
    }
    let good = |id: &str| format!("{id}\t2023-05-05\t62.10\tbusiness\t{MARLOW}");
    // `b1` stood on a line that was skipped, and still occurred before.
    for line in [good("b1").replace("05-05", "13-05"), good("b2").replace("62.10", "62"), good("b3").replace("62.10", ""), good("b4").replace("business", "Business"), good("2023000"), good("b1"), String::new()] {
        bytes.extend_from_slice(line.as_bytes());
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(b"b5\t2023-05-05\t62.10\tbusiness\tMARLOW \xff");
    let got = check_bytes(&bytes);
    assert_eq!(got.figures().replace("skipped lines 8\n", "skipped lines 0\n"), clean.figures());
    let skipped = got.events("branch");
    assert_eq!(skipped.len(), 1, "{}", got.log);
    let reasons = r#""took":"lines-skipped","amount":2,"columns":1,"date":1,"label":1,"not-utf-8":1,"repeated-id":2}"#;
    assert!(skipped[0].ends_with(reasons), "{}", got.log);
    assert!(clean.events("branch").is_empty());
    says_nothing_private(&got);
}

/// The mark some programs put before the first line is not part of the first id.
#[test]
fn a_byte_order_mark_is_no_part_of_the_first_id() {
    let line = format!("1\t2023-05-05\t62.10\tbusiness\t{MARLOW}\n");
    let got = check_bytes(["\u{feff}", &line, &line].concat().as_bytes());
    assert!(got.out.starts_with("charges 1\nskipped lines 1\n"), "{}", got.out);
    assert!(got.events("branch")[0].ends_with(r#""repeated-id":1}"#), "{}", got.log);
    // At the start of the file only: anywhere else it is part of what stands there.
    let got = check_bytes([line.as_str(), "\u{feff}", &line].concat().as_bytes());
    assert!(got.out.starts_with("charges 2\nskipped lines 0\n"), "{}", got.out);
}

/// With lines that end in CR alone the whole file is one line, and a second charge would vanish in the first.
#[test]
fn a_line_that_holds_a_cr_is_skipped() {
    let line = |id: &str| format!("{id}\t2023-05-05\t62.10\tbusiness\t{MARLOW}");
    let got = check_bytes([line("1"), line("2")].join("\r").as_bytes());
    assert_eq!((got.code, got.err.trim_end()), (Some(2), "no line can be read, skipped lines 1"), "{}", got.out);
    // Only the damaged line is lost, and it has the reason `columns`.
    let got = check_bytes([line("1"), line("2") + "\r" + &line("3"), line("4")].join("\r\n").as_bytes());
    assert!(got.out.starts_with("charges 2\nskipped lines 1\n"), "{}", got.out);
    assert!(got.events("branch")[0].ends_with(r#""took":"lines-skipped","columns":1}"#), "{}", got.log);
}

#[test]
fn a_date_must_exist() {
    let with = |date: &str| check(&[first_year(), vec![format!("x\t{date}\t62.10\tbusiness\t{MARLOW}")]].concat()).out;
    for date in ["2024-02-29", "2000-02-29", "2024-12-31", "2024-04-30", "1900-01-01", "2999-01-01"] {
        assert!(with(date).starts_with("charges 51\nskipped lines 0\n"), "{date}");
    }
    let bad = [
        "2023-02-29", "1900-02-29", "2024-04-31", "2024-12-32", "2024-13-01", "2024-00-01", "2024-01-00", "2024-1-01", "24-01-01",
        "2024/01/01", "2024-01-01 ", "2024-01-011", "+024-01-01", "2024-01-+1", "0204-01-01", "3000-01-01", "", "2024-01-é",
    ];
    for date in bad {
        assert!(with(date).starts_with("charges 50\nskipped lines 1\n"), "{date}");
    }
}

/// Four charges of one day. In the file's order he answers twice, then the wrong one files; in the order of
/// the ids his second answer would be the business one, and nothing would file.
#[test]
fn charges_of_one_day_keep_the_files_order() {
    let line = |id: &str, label: &str| format!("{id}\t2024-01-01\t62.10\t{label}\t{CORNER}");
    let day = vec![line("1", "personal"), line("3", "personal"), line("2", "business"), line("4", "personal")];
    for lines in [[day.clone(), first_year()].concat(), [first_year(), day].concat()] {
        let got = check(&lines);
        assert_eq!(got.replay(2024, "mistakes-left"), [(0, 0), (2, 1)]);
        assert_eq!(got.replay(2024, "mistakes-corrected"), [(0, 0), (1, 1)]);
    }
}

/// Three charges at a shop that is new that year: each stands at 1/2 and is called business. Learning in
/// between would put the later two near 0.
#[test]
fn scoring_learns_nothing_within_the_year() {
    let got = check(&[first_year(), year(2024, &[(PIXEL, PERSONAL, 3)])].concat());
    let block = got.year(2024);
    assert!(block.contains("all accuracy 0.000000 correct 0\n"), "{block}");
    assert!(block.contains("all band 50-70 rows 3 average-chance 0.500000 business-share 0.000000\n"), "{block}");
    assert_eq!(got.number(2024, "all mean-squared-error "), 0.25);
}

/// PIXEL was answered one way in the first year and the other way in the second. It is left out only from
/// the third year on: both ways means in the earlier years.
#[test]
fn both_ways_means_in_the_earlier_years() {
    let shops = |y, pixel| year(y, &[(MARLOW, BUSINESS, 25), (CORNER, PERSONAL, 25), (PIXEL, pixel, 3)]);
    let got = check(&[shops(2023, BUSINESS), shops(2024, PERSONAL), shops(2025, BUSINESS)].concat());
    assert_eq!((got.number(2024, "all rows "), got.number(2024, "without-both-ways rows ")), (53.0, 53.0));
    assert_eq!((got.number(2025, "all rows "), got.number(2025, "without-both-ways rows ")), (53.0, 50.0));
}

/// With nothing left to score there is no average, and no division by zero.
#[test]
fn a_part_without_charges_has_no_figures() {
    let second = year(2024, &[(MARLOW, PERSONAL, 1)]);
    let got = check(&[first_year(), second, year(2025, &[(MARLOW, BUSINESS, 2)])].concat());
    let block = got.year(2025);
    assert!(block.contains("without-both-ways rows 0\nwithout-both-ways mean-squared-error none\n"), "{block}");
    assert!(block.contains("without-both-ways band 0-10 rows 0 average-chance none business-share none\n"), "{block}");
    assert!(got.log.contains(r#""without_both_ways":{"rows":0,"mean_squared_error":null"#), "{}", got.log);
    assert!(!got.out.contains("NaN") && !got.log.contains("NaN"));
}

/// He answered twice at MARLOW and at NOODLE in the second year, so both file from the first charge of the
/// third. CORNER has changed sides, so it never files again, also where the mistake was left in place.
#[test]
fn his_answers_are_carried_to_the_next_year() {
    let first = year(2023, &[(MARLOW, BUSINESS, 25), (CORNER, PERSONAL, 25), (NOODLE, PERSONAL, 25)]);
    let second = year(2024, &[(MARLOW, BUSINESS, 2), (NOODLE, PERSONAL, 2), (CORNER, PERSONAL, 2), (CORNER, BUSINESS, 1)]);
    let third = year(2025, &[(MARLOW, BUSINESS, 1), (NOODLE, PERSONAL, 2), (MARLOW, PERSONAL, 1), (CORNER, PERSONAL, 3)]);
    let got = check(&[first, second, third].concat());
    for version in ["mistakes-left", "mistakes-corrected"] {
        assert_eq!(got.replay(2024, version), [(0, 0), (1, 1)], "{version}");
        assert_eq!(got.replay(2025, version), [(2, 1), (2, 0)], "{version}");
    }
}

#[test]
fn arguments_that_make_no_sense_print_the_usage() {
    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("invented-charges.tsv");
    std::fs::write(&input, first_year().join("\n")).unwrap();
    let log = folder.path().join("run.jsonl");
    let args: [&[&std::ffi::OsStr]; 5] = [
        &[],
        &[input.as_os_str()],
        &[input.as_os_str(), "--log".as_ref()],
        &[input.as_os_str(), "--lag".as_ref(), log.as_os_str()],
        &[input.as_os_str(), "--log".as_ref(), log.as_os_str(), "MARLOW".as_ref()],
    ];
    for args in args {
        let got = command(args);
        assert_eq!((got.status.code(), got.stdout.len()), (Some(2), 0));
        assert_eq!(String::from_utf8(got.stderr).unwrap().trim_end(), "usage: harvest-cli suggest-check <file.tsv> --log <file.jsonl>");
    }
    assert!(!log.exists());
}

#[test]
fn a_file_that_cannot_be_read_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    // One that is not there, and a folder.
    for (i, input) in [folder.path().join("invented-charges.tsv"), folder.path().to_owned()].iter().enumerate() {
        let got = checked(input, &folder.path().join(format!("{i}-run.jsonl")));
        assert_eq!((got.code, got.out.as_str(), got.err.trim_end()), (Some(2), "", "the file cannot be read"));
        got.log_is_whole();
        assert!(got.log.contains(r#""bytes":null,"lines":null"#), "{}", got.log);
        assert!(got.events("error")[0].contains(r#""reason":"file-unreadable""#), "{}", got.log);
        says_nothing_private(&got);
    }
}

/// Opening a pipe nobody writes to never returns.
#[cfg(unix)]
#[test]
fn a_pipe_is_never_opened() {
    let folder = tempfile::tempdir().unwrap();
    let pipe = folder.path().join("pipe.tsv");
    assert!(Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    let mut child = Command::new(BIN)
        .args(["suggest-check".as_ref(), pipe.as_os_str(), "--log".as_ref(), folder.path().join("run.jsonl").as_os_str()])
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed().as_secs() >= 30 {
            child.kill().unwrap();
            panic!("the command waits on the pipe");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    assert_eq!(status.code(), Some(2));
}

/// The log comes first: nothing is read when it cannot be written.
#[test]
fn a_log_that_cannot_be_written_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("invented-charges.tsv");
    let got = checked(&missing, &folder.path().join("nowhere").join("run.jsonl"));
    assert_eq!((got.code, got.out.as_str(), got.err.trim_end()), (Some(2), "", "the log cannot be written, or it exists already"));

    // Nor is any file written over, least of all his charges.
    let text = first_year().join("\n");
    std::fs::write(&missing, &text).unwrap();
    let got = checked(&missing, &missing);
    assert_eq!((got.code, got.log), (Some(2), text));
}
