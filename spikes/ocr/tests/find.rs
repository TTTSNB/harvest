#![allow(dead_code)]
#[path = "../src/find.rs"]
mod find;
#[path = "../src/make.rs"]
mod make;

use find::{amounts, find as run, label_words, split_words, Piece};
use harvest_core::money::Money;
use make::{Set, Truth};
use std::path::PathBuf;

fn tune() -> Vec<Truth> {
    let cache = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../cache");
    make::truths(&cache, Set::Tune, 1).unwrap()
}

fn piece(text: &str, x: f32, y: f32) -> Piece {
    Piece { text: text.into(), x0: x, y0: y, x1: x + 18.0 * text.len() as f32, y1: y, h: 30.0 }
}

fn money(s: &str) -> Option<Money> {
    Some(s.parse().unwrap())
}

/// Join the pieces that sit on one row into one piece.
fn whole_lines(pieces: &[Piece]) -> Vec<Piece> {
    let mut sorted = pieces.to_vec();
    sorted.sort_by(|a, b| a.y0.total_cmp(&b.y0).then(a.x0.total_cmp(&b.x0)));
    let mut rows: Vec<Vec<Piece>> = Vec::new();
    for p in sorted {
        match rows.last_mut() {
            Some(row) if (row[0].y0 - p.y0).abs() < 0.3 * p.h => row.push(p),
            _ => rows.push(vec![p]),
        }
    }
    rows.into_iter()
        .map(|mut row| {
            row.sort_by(|a, b| a.x0.total_cmp(&b.x0));
            let text = row.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ");
            let (first, last) = (&row[0], &row[row.len() - 1]);
            Piece { text, x0: first.x0, y0: first.y0, x1: last.x1, y1: last.y1, h: first.h }
        })
        .collect()
}

fn check_all(cut: fn(&[Piece]) -> Vec<Piece>) {
    let all = tune();
    assert_eq!(all.len(), 40, "TUNE has 40 receipts");
    let mut bad = Vec::new();
    for t in &all {
        let found = run(&cut(&t.pieces));
        if found.total != money(&t.total) || found.date.as_deref() != Some(t.date.as_str()) {
            bad.push((t.id, t.layout, t.total.clone(), found, t.date.clone()));
        }
    }
    assert!(bad.is_empty(), "wrong or missing: {bad:?}");
}

#[test]
fn finds_every_tune_answer_from_label_and_amount_blocks() {
    check_all(|p| p.to_vec());
}

#[test]
fn finds_every_tune_answer_from_words() {
    check_all(split_words);
}

#[test]
fn finds_every_tune_answer_from_whole_lines() {
    check_all(whole_lines);
}

#[test]
fn gives_nothing_when_the_total_is_removed() {
    let all = tune();
    assert_eq!(all.len(), 40, "TUNE has 40 receipts");
    for t in &all {
        let rest: Vec<Piece> = t.pieces.iter().enumerate().filter(|(i, _)| !t.total_pieces.contains(i)).map(|(_, p)| p.clone()).collect();
        assert!(!t.total_pieces.is_empty(), "receipt {} marks its total", t.id);
        for cut in [rest.clone(), split_words(&rest), whole_lines(&rest)] {
            assert_eq!(run(&cut).total, None, "receipt {} layout {}", t.id, t.layout);
        }
    }
}

#[test]
fn split_words_shares_the_box_by_character_count() {
    let p = Piece { text: "AB CD".into(), x0: 0.0, y0: 0.0, x1: 100.0, y1: 50.0, h: 20.0 };
    let words = split_words(&[p]);
    let got: Vec<_> = words.iter().map(|w| (w.text.as_str(), w.x0, w.y0, w.x1, w.y1)).collect();
    assert_eq!(got, vec![("AB", 0.0, 0.0, 40.0, 20.0), ("CD", 60.0, 30.0, 100.0, 50.0)]);
}

#[test]
fn two_equally_good_totals_give_nothing_and_one_gives_it() {
    let one = [piece("TOTAL", 0.0, 0.0), piece("12.00", 600.0, 0.0)];
    assert_eq!(run(&one).total, money("12.00"));
    let two = [piece("TOTAL", 0.0, 0.0), piece("12.00", 600.0, 0.0), piece("TOTAL", 0.0, 80.0), piece("13.00", 600.0, 80.0)];
    assert_eq!(run(&two).total, None);
}

#[test]
fn skips_subtotal_tax_savings_cash_and_change() {
    let p = [
        piece("Subtotal", 0.0, 0.0), piece("10.00", 600.0, 0.0),
        piece("Total tax", 0.0, 40.0), piece("0.80", 600.0, 40.0),
        piece("Total savings", 0.0, 80.0), piece("2.00", 600.0, 80.0),
        piece("TOTAL", 0.0, 120.0), piece("$10.80", 600.0, 120.0),
        piece("CASH", 0.0, 160.0), piece("20.00", 600.0, 160.0),
        piece("CHANGE", 0.0, 200.0), piece("9.20", 600.0, 200.0),
    ];
    assert_eq!(run(&p).total, money("10.80"));
}

#[test]
fn reads_a_slanted_row() {
    // 8 degrees: across 900 pixels the row drops by 126, more than three line heights.
    let slope = 8.0_f32.to_radians().tan();
    let at = |text: &str, x: f32, y: f32| {
        let width = 18.0 * text.len() as f32;
        Piece { text: text.into(), x0: x, y0: y + x * slope, x1: x + width, y1: y + (x + width) * slope, h: 30.0 }
    };
    let p = [
        at("TOTAL", 0.0, 100.0),
        at("45.10", 900.0, 100.0),
        at("CASH", 0.0, 150.0),
        at("60.00", 900.0, 150.0),
        at("Coffee beans ground", 0.0, 20.0),
        at("45.10", 900.0, 20.0),
    ];
    assert_eq!(run(&p).total, money("45.10"));
}

#[test]
fn reads_us_dates_and_skips_the_other_date() {
    for (text, want) in [("03/14/2026", "2026-03-14"), ("3/4/26", "2026-03-04"), ("03-14-2026", "2026-03-14"), ("Mar 14, 2026", "2026-03-14"), ("September 4 2026", "2026-09-04")] {
        assert_eq!(run(&[piece(text, 0.0, 0.0)]).date.as_deref(), Some(want), "{text}");
    }
    let p = [piece("Return by 04/13/2026", 0.0, 0.0), piece("03/14/2026 14:22", 0.0, 80.0)];
    assert_eq!(run(&p).date.as_deref(), Some("2026-03-14"));
    let two = [piece("01/02/2026", 0.0, 0.0), piece("03/04/2026", 0.0, 80.0)];
    assert_eq!(run(&two).date, None);
    assert_eq!(run(&[piece("13/40/2026", 0.0, 0.0)]).date, None);
}

#[test]
fn counts_label_words_and_lists_amounts() {
    let p = [piece("Subtotal 10.00", 0.0, 0.0), piece("Amount due $11.00", 0.0, 40.0), piece("zzz qqq", 0.0, 80.0)];
    assert_eq!(label_words(&p), 3);
    assert_eq!(amounts(&p), vec![Money::from_cents(1000), Money::from_cents(1100)]);
}
