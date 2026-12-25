//! K21. The ignored test runs on the maintainer's computer over the real workbooks in the folder that
//! `HARVEST_PRIVATE_BOOKS` names, outside the repository. What it prints holds file numbers, names of
//! outcomes, shapes and sorts, and counts: never a name, an amount, a heading, a day or a path.
use harvest_core::read::book::{read, Book};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

fn counted<T: std::fmt::Debug>(of: impl Iterator<Item = T>) -> String {
    let mut all: BTreeMap<String, usize> = BTreeMap::new();
    for one in of {
        *all.entry(format!("{one:?}")).or_default() += 1;
    }
    all.iter().map(|(name, n)| format!("{name} {n}")).collect::<Vec<_>>().join(", ")
}

/// Counts only: nothing of a book is printed but the names of this crate's own kinds.
fn said(number: usize, book: &Book) -> String {
    let rows = || book.sheets.iter().flat_map(|s| &s.rows);
    let totals = || book.sheets.iter().flat_map(|s| &s.totals);
    let fit = totals().filter(|t| t.says == t.adds).count();
    format!(
        "file {number}: {}\n  sheets: {}\n  rows: {}; {}\n  rows with a name {}, a day {}, an account {}\n  \
         totals that fit {fit}, that do not {}; numbers outside the totals {}\n",
        book.outcome.name(),
        counted(book.sheets.iter().map(|s| s.shape)),
        rows().count(),
        counted(rows().map(|r| r.sort)),
        rows().filter(|r| r.name.is_some()).count(),
        rows().filter(|r| r.day.is_some()).count(),
        rows().filter(|r| !r.paid_with.is_empty()).count(),
        totals().count() - fit,
        book.sheets.iter().map(|s| s.outside.len()).sum::<usize>(),
    )
}

/// Every `.xlsx` of the folder, numbered in the order of their names; whether each one was read.
fn all_of(folder: &Path) -> (bool, String) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|x| x.eq_ignore_ascii_case("xlsx")))
        .collect();
    files.sort();
    let (mut passed, mut out) = (!files.is_empty(), String::new());
    for (number, path) in (1..).zip(&files) {
        match std::fs::read(path).ok().map(|bytes| read(&bytes)) {
            Some(Ok(book)) => out += &said(number, &book),
            Some(Err(why)) => (passed, out) = (false, out + &format!("file {number}: {why}\n")),
            None => (passed, out) = (false, out + &format!("file {number}: could not be opened\n")),
        }
    }
    (passed, out)
}

#[test]
#[ignore = "needs the maintainer's files"]
fn private_book() {
    let folder = std::env::var_os("HARVEST_PRIVATE_BOOKS").expect("HARVEST_PRIVATE_BOOKS names the folder");
    let (passed, out) = all_of(Path::new(&folder));
    print!("{out}");
    assert!(passed, "a file was not read");
}

#[test]
fn only_counts_are_said() {
    use harvest_synth::workbook::{make, BookPlan};
    let folder = tempfile::tempdir().unwrap();
    assert!(!all_of(folder.path()).0, "no files is no proof");
    let made = make(&BookPlan::seeded(3, 2024));
    std::fs::write(folder.path().join("a secret name.xlsx"), &made.bytes).unwrap();
    let (passed, out) = all_of(folder.path());
    let wanted: usize = made.sheets.iter().map(|s| s.rows.len()).sum();
    assert!(passed && out.contains("file 1: past-workbook") && out.contains(&format!("rows: {wanted};")), "{out}");
    let words = made.sheets.iter().flat_map(|s| &s.rows).flat_map(|r| r.name.iter().chain([&r.heading]));
    for word in words.map(String::as_str).chain(["secret", "2024"]) {
        assert!(!out.contains(word), "{out}");
    }
    std::fs::write(folder.path().join("b.xlsx"), b"not a workbook").unwrap();
    let (passed, out) = all_of(folder.path());
    assert!(!passed && out.contains("file 2: not a whole workbook"), "{out}");
}
