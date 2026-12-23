#![allow(dead_code)]
#[path = "../src/engines.rs"]
mod engines;
#[path = "../src/find.rs"]
mod find;

use engines::choose_shared;
use find::Piece;

fn piece(text: &str, x1: f32, y1: f32, h: f32) -> Piece {
    Piece { text: text.into(), x0: 0.0, y0: 0.0, x1, y1, h }
}

#[test]
fn shared_turning_takes_the_most_label_words() {
    let none = vec![piece("zzz", 90.0, 0.0, 30.0)];
    let one = vec![piece("TOTAL", 90.0, 0.0, 30.0)];
    assert_eq!(choose_shared(&[none.clone(), none.clone(), one, none]), 2);
}

#[test]
fn between_equal_readings_shared_turning_takes_the_level_one() {
    // A sideways reading has the same words on segments that run down the page.
    let sideways = vec![piece("TOTAL", 5.0, 90.0, 30.0), piece("Tax", 5.0, 60.0, 30.0), piece("Cash", 40.0, 70.0, 30.0)];
    let level = vec![piece("TOTAL", 90.0, 4.0, 30.0), piece("Tax", 60.0, 2.0, 30.0), piece("Cash", 10.0, 0.0, 30.0)];
    assert_eq!(choose_shared(&[level.clone(), sideways.clone()]), 0);
    assert_eq!(choose_shared(&[sideways, level]), 1);
}
