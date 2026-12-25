//! `synth --family`: the same call gives the same bytes, another seed another household, and the command line
//! says what it wants. Whether the reader proves every paper is held in `crates/core/tests/family.rs`.
use harvest_synth::family::{family, Via, CARD_ENDING, CHECKING_ENDING};
use std::{path::Path, process::Command};

fn synth(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_synth")).args(args).output().expect("the command runs")
}

fn names(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(folder).expect("a folder").map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
    all.sort();
    all
}

#[test]
fn the_same_call_gives_the_same_bytes_and_another_seed_another_household() {
    let (a, b, c) = (family(2025, 2025), family(2025, 2025), family(2026, 2025));
    assert_eq!(a, b);
    assert!((25..=40).contains(&a.shops()));
    assert_eq!((a.payments.len(), a.shops()), (181, 29));
    assert_ne!(a.files, c.files);
    // The guide's pictures need these, whatever the seed.
    assert_eq!(c.payments.iter().filter(|p| p.shop == "FIELDWAY MARKET").count(), 3);
    assert_eq!((CARD_ENDING, CHECKING_ENDING), (8820, "4417"));
    assert_eq!((a.split.via, a.split.shop, a.split.cents), (Via::App, "PIERCE ROOFING", 74_500));
    assert_eq!(a.payments.iter().filter(|p| p.shop == a.split.shop).count(), 1);
    assert!(a.payments.contains(&a.split) && a.payments.contains(&a.twice));
    let names: Vec<&str> = a.files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(&names[..3], ["card january.pdf", "card february.pdf", "card march.pdf"]);
    assert!(names.contains(&"checking 2025.csv") && names.contains(&"costs 2024.xlsx") && names.contains(&"receipt lamp.jpg"));
}

#[test]
fn the_command_writes_the_family_and_names_what_is_wrong() {
    let home = std::env::temp_dir().join(format!("harvest-family-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let (one, two) = (home.join("one"), home.join("two"));
    for folder in [&one, &two] {
        assert!(synth(&["--family", folder.to_str().expect("text"), "--seed", "9", "--year", "2024"]).status.success());
    }
    assert_eq!(names(&one).len(), 17);
    for name in names(&one) {
        assert_eq!(std::fs::read(one.join(&name)).expect("one"), std::fs::read(two.join(&name)).expect("two"), "{name}");
    }
    // The defaults are a seed and the year 2025.
    let plain = home.join("plain");
    assert!(synth(&["--family", plain.to_str().expect("text")]).status.success());
    assert!(names(&plain).contains(&"checking 2025.csv".to_owned()));
    // No folder, a year outside what the calendar here is made for, a folder that cannot be made.
    assert_eq!(synth(&["--family"]).status.code(), Some(2));
    assert_eq!(synth(&["--family", plain.to_str().expect("text"), "--year", "x"]).status.code(), Some(2));
    assert_eq!(synth(&[]).status.code(), Some(2));
    assert_eq!(synth(&["--family", plain.join("checking 2025.csv").join("inside").to_str().expect("text")]).status.code(), Some(1));
    // The old call still writes the committed set.
    let committed = home.join("committed");
    assert!(synth(&[committed.to_str().expect("text")]).status.success());
    assert!(names(&committed).contains(&"one-date-card-ordinary.pdf".to_owned()));
    std::fs::remove_dir_all(&home).expect("cleaned up");
}
