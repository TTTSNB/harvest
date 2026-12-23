#![allow(dead_code)]
#[path = "../src/find.rs"]
mod find;
#[path = "../src/make.rs"]
mod make;

use make::{Kind, Set, Truth};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn cache() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../cache")
}

fn truths(set: Set, seed: u64) -> Vec<Truth> {
    make::truths(&cache(), set, seed).unwrap()
}

fn count(all: &[Truth], kind: Kind, photo: bool) -> usize {
    all.iter().filter(|t| t.kind == kind && t.photo == photo).count()
}

#[test]
fn same_seed_gives_the_same_pictures_and_truth_and_another_differs() {
    // One clean scan, one phone photo and one faded receipt.
    for index in [0, 10, 30] {
        let (a, ta) = make::picture(&cache(), Set::Tune, 1, index).unwrap();
        let (b, tb) = make::picture(&cache(), Set::Tune, 1, index).unwrap();
        let (c, tc) = make::picture(&cache(), Set::Tune, 3, index).unwrap();
        assert!(a.len() > 10_000, "a picture was drawn ({} bytes)", a.len());
        assert!(a == b && ta == tb, "seed 1 repeats at {index}");
        assert!(a != c && ta != tc, "seed 3 differs at {index}");
    }
}

#[test]
fn the_sets_have_the_specified_mix() {
    let (tune, test) = (truths(Set::Tune, 1), truths(Set::Test, 2));
    assert_eq!((tune.len(), test.len()), (40, 120));
    for (all, n) in [(&tune, 1), (&test, 3)] {
        assert_eq!(count(all, Kind::Clean, false), 10 * n);
        assert_eq!(count(all, Kind::Photo, true), 20 * n);
        assert_eq!(count(all, Kind::Faded, false), 5 * n);
        assert_eq!(count(all, Kind::Faded, true), 5 * n);
    }
}

#[test]
fn test_set_adds_two_fonts_and_two_layouts_tune_never_sees() {
    let (tune, test) = (truths(Set::Tune, 1), truths(Set::Test, 2));
    let fonts = |a: &[Truth]| a.iter().map(|t| t.font).collect::<BTreeSet<_>>();
    let layouts = |a: &[Truth]| a.iter().map(|t| t.layout).collect::<BTreeSet<_>>();
    assert_eq!(fonts(&test).difference(&fonts(&tune)).count(), 2);
    assert_eq!(layouts(&test).difference(&layouts(&tune)).count(), 2);
}

#[test]
fn every_receipt_has_its_parts_and_its_truth() {
    let all = truths(Set::Test, 2);
    assert_eq!(all.len(), 120);
    let has = |t: &Truth, needle: &str| t.pieces.iter().any(|p| p.text.to_lowercase().contains(needle));
    for t in &all {
        for word in ["subtotal", "tax"] {
            assert!(has(t, word), "receipt {} has {word}", t.id);
        }
        assert!(t.pieces.iter().any(|p| p.text.trim_start_matches('$') == t.total), "receipt {} prints {}", t.id, t.total);
    }
    for word in ["cash", "change", "saved", "tip", "visa", "return by"] {
        assert!(all.iter().any(|t| has(t, word)) && all.iter().any(|t| !has(t, word)), "only some receipts have {word}");
    }
}
