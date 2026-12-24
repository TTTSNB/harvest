//! Temporary: run by the probe on the old and the new reader. Not to be committed.
use harvest_core::pdf::Engine;
use harvest_synth::{committed, fits, make, Flaw, Plan, Shape, Trait};
use sha2::{Digest, Sha256};
use std::path::Path;

#[test]
fn same() {
    let engine = Engine::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium/x86_64-pc-windows-msvc/pdfium.dll"))
        .or_else(|_| Engine::load(Path::new(&std::env::var("SAME_PDFIUM").unwrap())))
        .unwrap();
    let mut files: Vec<(String, Vec<u8>)> = committed().into_iter().map(|(n, p)| (n.to_owned(), make(&p).pdf)).collect();
    let traits = [
        Trait::Wrapped, Trait::WrapAcrossPages, Trait::UndatedFee, Trait::SplitRuns, Trait::Overprint, Trait::SideText,
        Trait::Rotated(90), Trait::Rotated(180), Trait::Rotated(270), Trait::CropBox, Trait::OutOfOrderText, Trait::MinusSign,
        Trait::LineEndHyphen, Trait::HiddenCopy, Trait::BackgroundImage, Trait::Tight, Trait::Tracked, Trait::NotesPage,
    ];
    let flaws = [Flaw::GuessedCharacter, Flaw::NoText, Flaw::Truncated, Flaw::HiddenNotes];
    for shape in [Shape::TwoDateCard, Shape::OneDateCard, Shape::CardYearReport] {
        let plan = |traits, flaws| make(&Plan { shape, seed: 3, closing: (2025, 6, 20), lines: 60, flaws, traits }).pdf;
        for t in traits {
            let made = std::panic::catch_unwind(|| plan(vec![t], vec![]));
            if let Ok(pdf) = made {
                files.push((format!("{shape:?} {t:?}"), pdf));
            }
        }
        for f in flaws {
            if fits(shape, &f) {
                files.push((format!("{shape:?} {f:?}"), plan(vec![], vec![f])));
            }
        }
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic");
    let mut kept: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    kept.sort();
    for path in kept.into_iter().filter(|p| p.extension().is_some_and(|e| e == "pdf")) {
        files.push((path.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read(path).unwrap()));
    }
    for (name, pdf) in files {
        let read = match engine.pages(&pdf) {
            Ok(pages) => pages
                .iter()
                .map(|p| {
                    let glyphs: String = p.glyphs.iter().map(|g| format!("{}{:?}{}{};", g.ch, g.region, g.baseline, g.upright)).collect();
                    format!("{} {} {} {glyphs}", p.number, p.width, p.height)
                })
                .collect::<String>(),
            Err(e) => format!("{e:?}"),
        };
        let hash: String = Sha256::digest(read.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        println!("SAME {name} {} {hash}", read.len());
    }
}
