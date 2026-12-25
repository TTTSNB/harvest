//! `harvest-cli export` and `harvest-cli book-totals` (W3-export section 12, task A6): what they make,
//! that the same papers give the same bytes, what they refuse, and that nothing private reaches either
//! stream. Every shop, amount and account is invented. Nothing here is of one system only, but the
//! mode of a folder, which only a system with file modes has.
use harvest_cli::export::{self, file_name, mark, parse, refuse_out, totals, totals_of, write, Counted, Made, Refused};
use harvest_core::{
    export::{workbook, Area, At, Cell, Mark, Plan, PlanCell, PlanSheet},
    model::{lit::Time, Mint},
    money::Money,
};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const NOW: &str = "1771586040";
const LIST: &str = "Transaction Date,Transaction Description,Amount\n";

fn library() -> PathBuf {
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from).unwrap_or_else(|| {
        let (target, name) = if cfg!(windows) { ("x86_64-pc-windows-msvc", "pdfium.dll") } else { ("aarch64-apple-darwin", "libpdfium.dylib") };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    });
    assert!(path.is_file(), "PDFium is missing; run: python3 tools/fetch_pdfium.py");
    std::path::absolute(path).unwrap()
}

/// A folder only its owner can use, where the system has modes.
fn private(path: &Path) -> PathBuf {
    let mut folder = std::fs::DirBuilder::new();
    folder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
    folder.create(path).unwrap();
    path.to_owned()
}

/// A folder of papers: each given as a place below it and what it holds.
fn papers(dir: &Path, files: &[(&str, &str)]) -> PathBuf {
    let folder = dir.join("papers");
    std::fs::create_dir_all(&folder).unwrap();
    for (name, rows) in files {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("{LIST}{rows}")).unwrap();
    }
    folder
}

const ONE: &str = "2025-03-01,SHOP ALDER,- $50.00\n2025-03-09,SHOP BIRCH,- $30.00\n2025-04-02,SHOP ALDER,- $12.50\n";
const OTHER: &str = "2025-03-05,SHOP CEDAR,- $20.00\n2025-03-20,SHOP MAPLE,- $10.00\n";

fn export_with(args: &[&std::ffi::OsStr], home: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_harvest-cli"));
    command.arg("export").args(args).env_remove("HOME").env_remove("USERPROFILE");
    if let Some(home) = home {
        command.env("HOME", home).env("USERPROFILE", home);
    }
    command.output().unwrap()
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap().replace("\r\n", "\n")
}

/// The command on `papers`, into `out`, with the time given and the home folder `home`.
fn export(papers: &Path, out: &Path, home: &Path, now: &str) -> (Option<i32>, String, String) {
    let library = library();
    let args = [
        "--year".as_ref(), "2025".as_ref(), "--papers".as_ref(), papers.as_os_str(), "--out".as_ref(), out.as_os_str(), "--now".as_ref(), now.as_ref(),
        "--pdfium".as_ref(), library.as_os_str(),
    ];
    let output = export_with(&args, Some(home));
    (output.status.code(), text(output.stdout), text(output.stderr))
}

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

#[test]
fn a_year_is_exported_proved_and_told_in_counts() {
    let dir = tempfile::tempdir().unwrap();
    let home = private(&dir.path().join("home"));
    let out = private(&dir.path().join("out"));
    let (code, said, err) = export(&papers(dir.path(), &[("a.csv", ONE)]), &out, &home, NOW);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{err}");
    let counted: Vec<(&str, &str)> = said.lines().map(|l| l.rsplit_once(' ').unwrap()).collect();
    let names: Vec<&str> = counted.iter().map(|c| c.0).collect();
    assert_eq!(names, ["sheets", "cells", "payments", "papers", "open-items", "workbook-bytes", "proved"]);
    assert_eq!((counted[0].1, counted[2].1, counted[3].1, counted[6].1), ("3", "3", "1", "yes"));
    // Counts only: no shop, amount, file name, or place.
    for private in ["ALDER", "BIRCH", "50.00", "12.50", "a.csv", "export-2025", dir.path().to_str().unwrap()] {
        assert!(!said.contains(private), "{private} is on the screen");
    }
    for line in said.lines() {
        let (name, number) = line.rsplit_once(' ').unwrap();
        assert!(name.chars().all(|c| c.is_ascii_lowercase() || c == '-') && (number.parse::<u64>().is_ok() || number == "yes"), "{line}");
    }
    // One file in the folder, and its totals are told by the other command.
    let files: Vec<_> = std::fs::read_dir(&out).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(files, vec![OsString::from(file_name(2025))]);
    let told = totals_of(&out.join(file_name(2025))).unwrap();
    assert!(told.lines().all(|l| l.starts_with("sheet ")), "{told}");
    let output = Command::new(env!("CARGO_BIN_EXE_harvest-cli")).arg("book-totals").arg(out.join(file_name(2025))).output().unwrap();
    assert_eq!((output.status.code(), text(output.stdout), output.stderr), (Some(0), told, vec![]));
}

#[test]
fn the_same_papers_give_the_same_bytes_in_any_order_of_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let home = private(&dir.path().join("home"));
    let mut made = Vec::new();
    // The same two lists, under other names and in other places; where two may be one account, the one
    // that is filed does not depend on which comes first in the folder.
    for (i, files) in [[("a.csv", ONE), ("b.csv", OTHER)], [("z/later.csv", OTHER), ("m.csv", ONE)], [("b.csv", OTHER), ("a.csv", ONE)]].into_iter().enumerate() {
        let root = private(&dir.path().join(format!("run{i}")));
        let out = private(&root.join("out"));
        let (code, _, _) = export(&papers(&root, &files), &out, &home, NOW);
        assert_eq!(code, Some(0));
        made.push(std::fs::read(out.join(file_name(2025))).unwrap());
    }
    assert!(made[0] == made[1] && made[1] == made[2], "the bytes differ");
    // Twice from the same folder, and another time gives another file.
    let root = private(&dir.path().join("again"));
    let (folder, out) = (papers(&root, &[("a.csv", ONE)]), private(&root.join("out")));
    export(&folder, &out, &home, NOW);
    let first = std::fs::read(out.join(file_name(2025))).unwrap();
    let again = private(&root.join("again"));
    export(&folder, &again, &home, NOW);
    assert!(first == std::fs::read(again.join(file_name(2025))).unwrap());
    let later = private(&root.join("later"));
    export(&folder, &later, &home, "1771672440");
    assert!(first != std::fs::read(later.join(file_name(2025))).unwrap(), "the time of the click is in the file");
}

#[test]
fn what_cannot_be_exported_is_told_in_fixed_words() {
    let dir = tempfile::tempdir().unwrap();
    let home = private(&dir.path().join("home"));
    let out = private(&dir.path().join("out"));
    let folder = papers(dir.path(), &[("a.csv", ONE)]);
    let refused = |out: &Path, home: &Path, now: &str| export(&folder, out, home, now);
    // Nothing is written, nothing is said but the words.
    let said = |(code, out, err): (Option<i32>, String, String), words: &str| assert_eq!((code, out.as_str(), err.as_str()), (Some(2), "", words));
    said(refused(&dir.path().join("none"), &home, NOW), "the output folder cannot be used\n");
    // A folder that has something in it.
    let full = private(&dir.path().join("full"));
    std::fs::write(full.join("x"), "x").unwrap();
    said(refused(&full, &home, NOW), "the output folder is not empty\n");
    // A folder of a repository, or one above it.
    let repo = private(&dir.path().join("repo"));
    std::fs::create_dir(repo.join(".git")).unwrap();
    said(refused(&private(&repo.join("out")), &home, NOW), "the output folder is in a repository\n");
    // A folder that is copied to other places.
    said(refused(&private(&home.join("Documents/out")), &home, NOW), "the output folder is in a folder that is copied to other places\n");
    // No home folder, so that nothing can be said of where it is.
    let library = library();
    let args = ["--year".as_ref(), "2025".as_ref(), "--papers".as_ref(), folder.as_os_str(), "--out".as_ref(), out.as_os_str(), "--now".as_ref(), NOW.as_ref(), "--pdfium".as_ref(), library.as_os_str()];
    let output = export_with(&args, None);
    said((output.status.code(), text(output.stdout), text(output.stderr)), "the output folder cannot be checked without a home folder\n");
    // Papers that cannot be filed, and a folder with none.
    let empty = private(&dir.path().join("empty"));
    said(export(&empty, &out, &home, NOW), "no paper could be filed\n");
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0, "nothing was written");
    // The usage, for what cannot be read.
    for bad in [&["--year", "2025"][..], &["--year", "2025", "--year", "2025", "--papers", "p", "--out", "o", "--now", "1"], &["--now", "-1", "--year", "2025", "--papers", "p", "--out", "o"], &["--year", "x", "--papers", "p", "--out", "o", "--now", "1"], &["--what", "1"], &["--year"]] {
        let args: Vec<&std::ffi::OsStr> = bad.iter().map(std::ffi::OsStr::new).collect();
        let output = export_with(&args, Some(&home));
        assert_eq!((output.status.code(), output.stdout.is_empty()), (Some(2), true), "{bad:?}");
        assert!(text(output.stderr).starts_with("usage: harvest-cli export"), "{bad:?}");
    }
    // The library cannot be loaded.
    let args = ["--year".as_ref(), "2025".as_ref(), "--papers".as_ref(), folder.as_os_str(), "--out".as_ref(), out.as_os_str(), "--now".as_ref(), NOW.as_ref(), "--pdfium".as_ref(), dir.path().as_os_str()];
    let output = export_with(&args, Some(&home));
    assert_eq!((output.status.code(), text(output.stderr).as_str()), (Some(2), "PDFium could not be loaded\n"));
}

#[test]
fn papers_that_are_not_filed_are_counted() {
    let dir = tempfile::tempdir().unwrap();
    let home = private(&dir.path().join("home"));
    let out = private(&dir.path().join("out"));
    let (code, said, err) = export(&papers(dir.path(), &[("a.csv", ONE), ("b.csv", OTHER)]), &out, &home, NOW);
    assert_eq!((code, err.as_str()), (Some(0), "papers-not-filed 1\n"));
    assert!(said.ends_with("proved yes\n"));
}

#[cfg(unix)]
#[test]
fn a_folder_others_can_read_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let home = private(&dir.path().join("home"));
    let open = dir.path().join("open");
    std::fs::create_dir(&open).unwrap();
    for mode in [0o755, 0o750, 0o705, 0o770] {
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(refuse_out(&open, Some(&home)), Err(Refused::Readable), "{mode:o}");
    }
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(refuse_out(&open, Some(&home)).is_ok());
}

#[cfg(unix)]
#[test]
fn a_link_into_a_synced_folder_is_followed() {
    let dir = tempfile::tempdir().unwrap();
    let home = private(&dir.path().join("home"));
    let synced = private(&home.join("OneDrive/deeper"));
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&synced, &link).unwrap();
    assert_eq!(refuse_out(&link, Some(&home)), Err(Refused::Synced));
}

#[test]
fn the_folder_rules_are_the_same_on_every_system() {
    let dir = tempfile::tempdir().unwrap();
    let home = private(&dir.path().join("home"));
    let good = private(&dir.path().join("good"));
    assert!(refuse_out(&good, Some(&home)).is_ok());
    assert_eq!(refuse_out(&dir.path().join("none"), Some(&home)), Err(Refused::Unusable));
    std::fs::write(dir.path().join("file"), "x").unwrap();
    assert_eq!(refuse_out(&dir.path().join("file"), Some(&home)), Err(Refused::Unusable), "a file is no folder");
    assert_eq!(refuse_out(&good, None), Err(Refused::Home));
    assert_eq!(refuse_out(&good, Some(&dir.path().join("no home"))), Err(Refused::Home));
    std::fs::write(good.join("x"), "x").unwrap();
    assert_eq!(refuse_out(&good, Some(&home)), Err(Refused::NotEmpty));
    let above = private(&dir.path().join("above"));
    std::fs::create_dir(above.join(".git")).unwrap();
    assert_eq!(refuse_out(&above, Some(&home)), Err(Refused::Git));
    assert_eq!(refuse_out(&private(&above.join("inside")), Some(&home)), Err(Refused::Git));
    for name in ["Desktop", "Documents", "Library/Mobile Documents", "Library/CloudStorage", "Dropbox", "Google Drive", "OneDrive"] {
        let synced = private(&home.join(name));
        assert_eq!(refuse_out(&synced, Some(&home)), Err(Refused::Synced), "{name}");
        assert_eq!(refuse_out(&private(&synced.join("deeper")), Some(&home)), Err(Refused::Synced), "{name}");
    }
    for why in [Refused::Unusable, Refused::NotEmpty, Refused::Readable, Refused::Git, Refused::Synced, Refused::Home] {
        let words = why.to_string();
        assert!(words.starts_with("the output folder") && !words.contains(dir.path().to_str().unwrap()), "{words}");
    }
}

#[test]
fn the_arguments_are_each_given_once() {
    let ok = os(&["--year", "2025", "--papers", "p", "--out", "o", "--now", "1771586040"]);
    let args = parse(&ok).unwrap();
    assert_eq!((args.year, args.papers, args.out, args.now), (2025, "p".into(), "o".into(), 1_771_586_040));
    assert!(args.pdfium.is_none());
    let with = os(&["--year", "2025", "--papers", "p", "--out", "o", "--now", "0", "--pdfium", "lib"]);
    assert_eq!(parse(&with).unwrap().pdfium, Some(OsString::from("lib")));
    for bad in [
        vec!["--year", "2025", "--papers", "p", "--out", "o"],
        vec!["--year", "2025", "--year", "2026", "--papers", "p", "--out", "o", "--now", "1"],
        vec!["--year", "20x5", "--papers", "p", "--out", "o", "--now", "1"],
        vec!["--year", "99999999999", "--papers", "p", "--out", "o", "--now", "1"],
        vec!["--year", "2025", "--papers", "p", "--out", "o", "--now", "-5"],
        vec!["--year", "2025", "--papers", "p", "--out", "o", "--now", "later"],
        vec!["--year", "2025", "--papers", "p", "--now", "1"],
        vec!["--year", "2025", "--papers", "p", "--out", "o", "--now", "1", "--extra", "x"],
        vec!["--year", "2025", "--papers"],
    ] {
        assert_eq!(parse(&os(&bad)).unwrap_err(), export::USAGE, "{bad:?}");
    }
}

#[test]
fn the_mark_is_the_same_for_the_same_export_and_another_for_another() {
    assert_eq!(mark(2025, 1), mark(2025, 1));
    assert_ne!(mark(2025, 1).check, mark(2025, 2).check);
    assert_ne!(mark(2025, 1).check, mark(2024, 1).check);
    assert_eq!(Mark::parse(&mark(2025, 1).text()), Some(mark(2025, 1)));
}

#[test]
fn a_refusal_is_told_by_its_code_only() {
    use harvest_core::export::ExportError;
    assert_eq!(export::said(ExportError::Check("a text")), "the export was refused: export_check");
    assert_eq!(export::said(ExportError::TooLarge), "the export was refused: export_too_large");
}

#[test]
fn ids_are_counted() {
    let mut mint = Counted::default();
    let first = mint.id().unwrap();
    let second = mint.id().unwrap();
    assert_ne!(first, second);
    assert_eq!(first, 1u128.to_be_bytes());
}

#[test]
fn the_counts_are_told_in_a_fixed_order() {
    let made = Made { bytes: vec![0; 12], sheets: 3, cells: 40, pieces: 9, papers: 2, open: 5 };
    assert_eq!(made.report(), "sheets 3\ncells 40\npayments 9\npapers 2\nopen-items 5\nworkbook-bytes 12\nproved yes\n");
}

#[test]
fn a_workbook_is_never_written_over_another_file() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), 2025, b"first").unwrap();
    assert_eq!(write(dir.path(), 2025, b"second").unwrap_err(), "the workbook could not be written");
    assert_eq!(std::fs::read(dir.path().join(file_name(2025))).unwrap(), b"first");
    assert_eq!(write(&dir.path().join("none"), 2025, b"x").unwrap_err(), "the workbook could not be written");
}

// ---- book-totals ----

const MARK: Mark = Mark { year: 2025, number: 1, check: 0x1234_5678 };

fn put(row: u32, column: u32, cell: Cell) -> PlanCell {
    PlanCell { at: At { row, column }, cell, from: None }
}

fn text_cell(row: u32, column: u32, t: &str) -> PlanCell {
    put(row, column, Cell::Text(t.to_owned()))
}

fn sheet(name: &str, cells: Vec<PlanCell>) -> PlanSheet {
    PlanSheet { name: name.to_owned(), cells, headings: 0, widths: Vec::new(), ..Default::default() }
}

/// Two category sheets with totals, one of them in a column that has two letters, and a start sheet.
fn made_by_harvest(marks: [Mark; 3]) -> Vec<u8> {
    let sum = |row: u32, column: u32, to: u32, is: i64| put(row, column, Cell::Sum { areas: vec![Area { from: At { row: 3, column }, to: At { row: to, column } }], is: Money::from_cents(is) });
    let supplies = vec![text_cell(2, 1, &marks[1].text()), put(3, 4, Cell::Money(Money::from_cents(12_550))), put(4, 4, Cell::Money(Money::from_cents(-2_000))), sum(1, 4, 4, 10_550)];
    let wide = vec![text_cell(2, 1, &marks[2].text()), put(3, 28, Cell::Money(Money::from_cents(7))), sum(1, 28, 3, 7)];
    let plan = Plan {
        year: 2025,
        made: Time(1_771_586_040),
        sheets: vec![sheet("Start here", vec![text_cell(1, 1, &marks[0].text())]), sheet("Supplies", supplies), sheet("Wide", wide)],
        papers: Vec::new(),
        open: Vec::new(),
        figures: Vec::new(),
        mark: marks[0],
    };
    workbook(&plan).unwrap()
}

#[test]
fn the_totals_of_a_workbook_of_harvest_are_told() {
    let told = totals(&made_by_harvest([MARK; 3])).unwrap();
    assert_eq!(told, "sheet 2 D1 105.50\nsheet 3 AB1 0.07\n");
}

#[test]
fn a_workbook_without_the_mark_is_refused_and_nothing_of_it_is_told() {
    let words = "this is not a workbook made by HARVEST";
    // The mark of another export on one sheet, none on one sheet, and a file that is no workbook.
    let other = Mark { number: 2, ..MARK };
    assert_eq!(totals(&made_by_harvest([MARK, MARK, other])).unwrap_err(), words);
    let without = {
        let plan = Plan {
            year: 2025,
            made: Time(1),
            sheets: vec![sheet("Supplies", vec![text_cell(1, 1, "words"), put(3, 4, Cell::Money(Money::from_cents(1))), put(1, 4, Cell::Sum { areas: vec![Area { from: At { row: 3, column: 4 }, to: At { row: 3, column: 4 } }], is: Money::from_cents(1) })])],
            papers: Vec::new(),
            open: Vec::new(),
            figures: Vec::new(),
            mark: MARK,
        };
        workbook(&plan).unwrap()
    };
    assert_eq!(totals(&without).unwrap_err(), words);
    assert_eq!(totals(b"PK nothing").unwrap_err(), words);
    assert_eq!(totals(b"").unwrap_err(), words);
}

#[test]
fn the_file_of_book_totals_is_read_with_fixed_words() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(totals_of(&dir.path().join("none")).unwrap_err(), "the file cannot be read");
    let large = dir.path().join("large");
    std::fs::File::create(&large).unwrap().set_len(51_000_001).unwrap();
    assert_eq!(totals_of(&large).unwrap_err(), "this is not a workbook made by HARVEST");
    let good = dir.path().join("good.xlsx");
    std::fs::write(&good, made_by_harvest([MARK; 3])).unwrap();
    assert_eq!(totals_of(&good).unwrap(), "sheet 2 D1 105.50\nsheet 3 AB1 0.07\n");
    // On the command line: the words on the one stream, nothing on the other.
    let run = |args: &[&std::ffi::OsStr]| Command::new(env!("CARGO_BIN_EXE_harvest-cli")).arg("book-totals").args(args).output().unwrap();
    let output = run(&[dir.path().join("none").as_os_str()]);
    assert_eq!((output.status.code(), output.stdout.is_empty(), text(output.stderr).as_str()), (Some(2), true, "the file cannot be read\n"));
    let output = run(&[]);
    assert!(text(output.stderr).starts_with("usage: harvest-cli book-totals"), "usage");
    let output = run(&[good.as_os_str(), good.as_os_str()]);
    assert_eq!(output.status.code(), Some(2));
    let path = dir.path().join("text.txt");
    std::fs::write(&path, "SHOP ALDER 50.00").unwrap();
    let output = run(&[path.as_os_str()]);
    assert_eq!((output.status.code(), output.stdout.is_empty(), text(output.stderr).as_str()), (Some(2), true, "this is not a workbook made by HARVEST\n"));
}
