#![allow(dead_code)]
#[path = "../src/score.rs"]
mod score;

use score::{decide, disqualified, outcome, scores, Candidate, Outcome, Read, Scores, Tally};
use Outcome::{None as No, Right, Wrong};

fn read(receipt: u32, turn: u16, total: Outcome, date: Outcome) -> Read {
    let found = |o| (o != No).then(|| format!("{receipt}-{o:?}"));
    Read { receipt, turn, total_found: found(total), date_found: found(date), total, date, seen: total == Right }
}

/// 120 receipts at four turns; `total` and `date` say what happens on each receipt.
fn reads(total: impl Fn(u32) -> Outcome, date: impl Fn(u32) -> Outcome) -> Vec<Read> {
    (0..120).flat_map(|r| [0, 90, 180, 270].map(|turn| (r, turn))).map(|(r, turn)| read(r, turn, total(r), date(r))).collect()
}

fn candidate(key: &str, reads: Vec<Read>) -> Candidate {
    Candidate { key: key.into(), reads, qualifies: true, effort: 1, size: 100, seconds: 1.0 }
}

#[test]
fn counts_made_up_answers() {
    assert_eq!(outcome(&1, Some(&1)), Right);
    assert_eq!(outcome(&1, Some(&2)), Wrong);
    assert_eq!(outcome(&1, Option::None), No);
    let r = vec![read(0, 0, Right, Wrong), read(1, 0, Right, No), read(2, 0, Wrong, Right), read(3, 90, No, Right)];
    let all = Scores { total: Tally { right: 2, wrong: 1, none: 1 }, date: Tally { right: 2, wrong: 1, none: 1 }, seen: 2 };
    assert_eq!(scores(&r, Option::None), all);
    assert_eq!(scores(&r, Some(90)), Scores { total: Tally { right: 0, wrong: 0, none: 1 }, date: Tally { right: 1, wrong: 0, none: 0 }, seen: 0 });
}

#[test]
fn swapping_two_engines_swaps_the_scores() {
    let good = reads(|r| if r % 10 == 0 { No } else { Right }, |_| Right);
    let bad = reads(|r| if r % 2 == 0 { Wrong } else { Right }, |_| No);
    let first = decide(&[candidate("T1", good.clone()), candidate("P1", bad.clone())], 1);
    let second = decide(&[candidate("T1", bad.clone()), candidate("P1", good.clone())], 1);
    assert_eq!(first.winner.as_deref(), Some("T1"));
    assert_eq!(second.winner.as_deref(), Some("P1"));
    assert_eq!(scores(&good, Option::None).total.right, 432);
    assert_eq!(scores(&bad, Option::None).total.right, 240);
}

#[test]
fn a_tie_on_totals_is_settled_by_wrong_totals() {
    // A and B miss the same number of different receipts; C misses far more.
    let a = reads(|r| if r % 20 == 0 { No } else { Right }, |_| Right);
    let b = reads(|r| if r % 20 == 1 { Wrong } else { Right }, |_| Right);
    let c = reads(|r| if r % 3 == 0 { No } else { Right }, |_| Right);
    let v = decide(&[candidate("B", b), candidate("C", c), candidate("A", a)], 7);
    assert_eq!(v.tie_group, ["A", "B"]);
    assert_eq!(v.winner.as_deref(), Some("A"));
}

#[test]
fn a_tie_on_totals_and_wrong_totals_is_settled_by_dates() {
    let total = |r: u32| if r % 20 == 0 { No } else { Right };
    let v = decide(
        &[
            candidate("A", reads(total, |r| if r % 4 == 0 { No } else { Right })),
            candidate("B", reads(total, |_| Right)),
            candidate("C", reads(total, |r| if r % 3 == 0 { No } else { Right })),
        ],
        7,
    );
    assert_eq!(v.tie_group, ["A", "B", "C"]);
    assert_eq!(v.winner.as_deref(), Some("B"));
}

#[test]
fn a_full_tie_goes_to_least_effort_then_size_then_speed() {
    let r = reads(|_| Right, |_| Right);
    let mut three = [candidate("A", r.clone()), candidate("B", r.clone()), candidate("C", r)];
    three[0].effort = 2;
    three[1].size = 50;
    three[2].size = 50;
    three[2].seconds = 0.5;
    assert_eq!(decide(&three, 3).winner.as_deref(), Some("C"));
    three[2].size = 60;
    assert_eq!(decide(&three, 3).winner.as_deref(), Some("B"));
    three[0].effort = 0;
    assert_eq!(decide(&three, 3).winner.as_deref(), Some("A"));
}

#[test]
fn an_engine_that_does_not_qualify_cannot_win() {
    let mut best = candidate("A", reads(|_| Right, |_| Right));
    best.qualifies = false;
    let other = candidate("B", reads(|r| if r % 20 == 0 { No } else { Right }, |_| Right));
    assert_eq!(decide(&[best.clone(), other], 1).winner.as_deref(), Some("B"));
    assert_eq!(decide(&[best], 1).winner, Option::None);
}

#[test]
fn qualification_checks_every_turn_wrong_totals_and_the_two_machines() {
    let good = reads(|_| Right, |_| Right);
    assert_eq!(disqualified(&good, &good), Vec::<String>::new());
    let mut one_turn_weak = good.clone();
    for r in one_turn_weak.iter_mut().filter(|r| r.turn == 180 && r.receipt < 13) {
        r.total = No;
    }
    assert_eq!(disqualified(&one_turn_weak, &one_turn_weak).len(), 1);
    let wrong = reads(|r| if r < 3 { Wrong } else { Right }, |_| Right);
    assert_eq!(disqualified(&wrong, &wrong).len(), 1);
    let mut windows = good.clone();
    for r in windows.iter_mut().take(5) {
        r.date_found = Some("another".into());
    }
    assert_eq!(disqualified(&good, &windows).len(), 1);
    assert_eq!(disqualified(&good, &[]).len(), 1, "no Windows readings");
}
