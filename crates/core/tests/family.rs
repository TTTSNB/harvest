//! The invented household of a whole year (`synth --family`): every paper in it is proven by the reader, line
//! by line, against what the generator drew. Every name and amount is invented.
use harvest_core::{
    kind::{self, Class},
    pdf::{Engine, PdfError},
    read::{book, read, read_table, Proof, Reading},
};
use harvest_synth::family::{family, Family, Via};
use std::path::{Path, PathBuf};

fn engine() -> Engine {
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from).unwrap_or_else(|| {
        let (target, name) = if cfg!(windows) {
            ("x86_64-pc-windows-msvc", "pdfium.dll")
        } else {
            ("aarch64-apple-darwin", "libpdfium.dylib")
        };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    });
    assert!(path.is_file(), "PDFium is missing; run: python3 tools/fetch_pdfium.py");
    Engine::load(&path).expect("the pinned library loads")
}

fn said(reading: &Reading) -> Vec<((i32, u8, u8), i64)> {
    reading.lines().iter().map(|l| (l.made.as_ref().map(|d| (d.value.year, d.value.month, d.value.day)).expect("a day"), l.amount.value.cents())).collect()
}

fn proven(family: &Family) {
    let pdfium = engine();
    for (name, bytes) in &family.files {
        let truth = family.lines.iter().find(|(file, _)| file == name).map(|(_, lines)| lines);
        let reading = match name.rsplit('.').next() {
            // The download that stopped halfway is refused, by name, and the reader says why.
            Some("pdf") if name.contains(" (1)") => {
                assert_eq!(pdfium.pages(bytes).err(), Some(PdfError::Damaged), "{name}");
                continue;
            }
            Some("pdf") => {
                let pages = pdfium.pages(bytes).expect("the pages open");
                Some(read(&pages).unwrap_or_else(|why| panic!("{name} was refused: {why:?}")))
            }
            Some("csv") => Some(read_table(bytes).unwrap_or_else(|why| panic!("{name} was refused: {why:?}"))),
            _ => None,
        };
        match (reading, truth) {
            (Some(reading), Some(truth)) => {
                assert_eq!(said(&reading), *truth, "{name}: the lines the reader found are not the ones drawn");
                assert!(reading.proof() <= Proof::Listed);
                if name.ends_with(".pdf") {
                    assert_eq!((reading.layout(), reading.proof()), ("one-date-card", Proof::Balanced), "{name}");
                    assert_eq!(reading.account().map(|a| a.value.as_str()), Some("8820"), "{name}");
                }
            }
            (None, None) if name.ends_with(".xlsx") => {
                let past = book::read(bytes).unwrap_or_else(|why| panic!("{name} was refused: {why:?}"));
                assert_eq!(past.outcome, book::Outcome::Past, "{name}");
            }
            (None, None) => assert_eq!(kind::of(bytes).class, Class::Later, "{name} waits for its reader"),
            _ => panic!("{name}: a file with lines has a truth and one without has none"),
        }
    }
}

#[test]
fn every_paper_of_a_year_is_proven_by_the_reader() {
    for (seed, year) in [(2025, 2025), (7, 2024), (31_337, 2026)] {
        let family = family(seed, year);
        assert_eq!(family.files.len(), 17, "twelve statements, two lists, one workbook, one photo, one cut short");
        proven(&family);
    }
}

#[test]
fn the_year_holds_what_the_pictures_need() {
    let family = family(2025, 2025);
    let on = |via| family.payments.iter().filter(|p| p.via == via).count();
    assert!((150..=300).contains(&family.payments.len()), "{} payments", family.payments.len());
    assert!((25..=40).contains(&family.shops()), "{} shops", family.shops());
    assert!(on(Via::Card) > 80 && on(Via::Bank) > 40 && on(Via::App) > 20);
    // The same shops come back month by month.
    let months = |shop: &str| family.payments.iter().filter(|p| p.shop == shop).map(|p| p.day.1).collect::<std::collections::BTreeSet<_>>().len();
    assert_eq!((months("PRAIRIE GAS"), months("GREENFIELD POWER AND LIGHT")), (12, 12));
    // Money comes in.
    assert!(family.payments.iter().filter(|p| p.cents < 0).count() > 20);
    // The payment on two lists: June's top-up of the app is on the bank's list and on the app's.
    let there = |name: &str| family.lines.iter().find(|(file, _)| file == name).expect("the file").1.iter().any(|(day, cents)| *day == family.twice.day && cents.abs() == family.twice.cents);
    assert!(there("checking 2025.csv") && there("payapp 2025.csv"));
    assert_eq!(family.twice.day, (2025, 6, 3));
    // The guide's names, with its amounts.
    for (shop, day, cents) in [("FIELDWAY MARKET", (2025, 12, 5), 9_137), ("COTTAGE LINENS", (2025, 11, 18), 8_620), ("RIVER HARDWARE", (2025, 9, 3), 18_840)] {
        assert!(family.payments.iter().any(|p| p.shop == shop && p.day == day && p.cents == cents), "{shop}");
    }
    assert_eq!(family.payments.iter().filter(|p| p.shop == "FIELDWAY MARKET").count(), 3);
}
