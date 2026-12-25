//! K21. The ignored test runs on the maintainer's Mac over his real papers and workbooks, in the folder
//! that `HARVEST_PRIVATE_PAST` names, outside the repository. The folder holds `acceptance.txt`, which
//! he wrote before the run: `year 2025`, `reach-by-number 40` and `reach-by-money 40`, the floors the
//! reach must not fall under; `papers/`, `books.tsv`, and an empty `out/` that only he can use. What
//! the test prints is what the command prints: counts, and nothing else.
#![cfg(target_os = "macos")]
use std::{collections::BTreeMap, path::Path, process::Command};

/// The lines of the acceptance file: a name and a whole number each.
fn acceptance(text: &str) -> Option<BTreeMap<&str, u32>> {
    text.lines().filter(|l| !l.trim().is_empty()).map(|l| l.split_once(' ').and_then(|(k, v)| Some((k, v.trim().parse().ok()?)))).collect()
}

fn counts(out: &str) -> BTreeMap<&str, u32> {
    out.lines().filter_map(|l| l.rsplit_once(' ')).filter_map(|(k, v)| Some((k, v.parse().ok()?))).collect()
}

fn run(folder: &Path, year: u32) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_harvest-cli"))
        .args(["past-check", "--year", &year.to_string(), "--papers"])
        .arg(folder.join("papers"))
        .arg("--books")
        .arg(folder.join("books.tsv"))
        .arg("--out")
        .arg(folder.join("out"))
        .output()
        .unwrap();
    // Counts only, so they may be said; the error words hold nothing of his either.
    (output.status.success(), String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr))
}

#[test]
#[ignore = "needs the maintainer's files"]
fn private_past() {
    let folder = std::env::var_os("HARVEST_PRIVATE_PAST").expect("HARVEST_PRIVATE_PAST names the folder");
    let folder = Path::new(&folder);
    let text = std::fs::read_to_string(folder.join("acceptance.txt")).expect("the acceptance file, written before the run");
    let floors = acceptance(&text).expect("the acceptance file is name and number, a line each");
    let (ok, out) = run(folder, floors["year"]);
    print!("{out}");
    assert!(ok, "the check did not run");
    let got = counts(&out);
    for name in ["reach-by-number", "reach-by-money"] {
        assert!(got[name] >= floors[name], "{name} {} is under the floor {}", got[name], floors[name]);
    }
}

#[test]
fn the_acceptance_file_is_names_and_numbers() {
    let floors = acceptance("year 2025\nreach-by-number 40\n\nreach-by-money 35\n").unwrap();
    assert_eq!((floors["year"], floors["reach-by-number"], floors["reach-by-money"]), (2025, 40, 35));
    assert!(acceptance("year two\n").is_none() && acceptance("year\n").is_none());
    let got = counts("workbooks 3\nreach-by-money 46\nnot a count here\n");
    assert_eq!((got["workbooks"], got["reach-by-money"], got.len()), (3, 46, 2));
}
