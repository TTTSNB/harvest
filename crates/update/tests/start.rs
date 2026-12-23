//! T1 and T2 of W1-updater section 8.
mod common;
use common::*;
use harvest_update::{
    decide::{decide, Verdict},
    signed::Release,
    start::{hand_over, judge, on_start, try_again, Started},
    state::{Note, Pending, State},
};
use semver::Version;

fn notes() -> Vec<String> {
    vec!["A change.".into()]
}

/// A state as it is on a PC that runs `version` and has proved it.
fn settled(version: &str) -> State {
    State {
        own: Some(kept(version)),
        newest: Some(v(version)),
        proved: Some(v(version)),
        ..State::default()
    }
}

fn update(state: &mut State, from: &str, to: &str) -> String {
    let back = hand_over(state, &v(from), kept(to), kept(from), "open", &notes());
    back.version.to_string()
}

fn pending(from: &str, to: &str, back: &str, starts: u32, going_back: bool) -> Option<Pending> {
    Some(Pending {
        from: v(from),
        to: v(to),
        back: kept(back),
        screen: "open".into(),
        starts,
        going_back,
    })
}

#[test]
fn t1_update_first_start_proved() {
    let mut s = settled("0.1.0");
    assert_eq!(update(&mut s, "0.1.0", "0.1.1"), "0.1.0");
    assert_eq!(s.pending, pending("0.1.0", "0.1.1", "0.1.0", 0, false));
    assert_eq!(s.own, Some(kept("0.1.1")));
    assert_eq!(s.newest, Some(v("0.1.1")));
    assert_eq!(
        s.note,
        Some(Note {
            version: v("0.1.1"),
            notes: notes()
        })
    );
    assert_eq!(on_start(&v("0.1.1"), &mut s), Started::First);
    assert_eq!(s.pending, pending("0.1.0", "0.1.1", "0.1.0", 1, false));
    // A screen that is neither `open` nor the one before proves nothing.
    assert!(!judge(&v("0.1.1"), "problem", &mut s));
    assert!(!judge(&v("0.1.0"), "open", &mut s));
    assert_eq!(s.proved, Some(v("0.1.0")));
    assert!(judge(&v("0.1.1"), "open", &mut s));
    assert_eq!(s.pending, None);
    assert_eq!(s.proved, Some(v("0.1.1")));
    assert_eq!(
        s.note,
        Some(Note {
            version: v("0.1.1"),
            notes: notes()
        })
    );
    assert!(!judge(&v("0.1.1"), "open", &mut s));
    assert_eq!(on_start(&v("0.1.1"), &mut s), Started::Normal);
}

#[test]
fn t1_the_screen_it_had_before_proves_it_too() {
    let mut s = settled("0.1.0");
    hand_over(
        &mut s,
        &v("0.1.0"),
        kept("0.1.1"),
        kept("0.1.0"),
        "needs_code",
        &notes(),
    );
    on_start(&v("0.1.1"), &mut s);
    assert!(judge(&v("0.1.1"), "needs_code", &mut s));
}

#[test]
fn t1_two_unproved_starts_then_go_back() {
    let mut s = settled("0.1.0");
    update(&mut s, "0.1.0", "0.1.1");
    assert_eq!(on_start(&v("0.1.1"), &mut s), Started::First);
    assert_eq!(
        on_start(&v("0.1.1"), &mut s),
        Started::Again {
            back: kept("0.1.0")
        }
    );
    assert_eq!(s.pending, pending("0.1.0", "0.1.1", "0.1.0", 2, false));
    s.pending.as_mut().unwrap().going_back = true;
    assert_eq!(on_start(&v("0.1.0"), &mut s), Started::WentBack);
    assert_eq!(s.pending, None);
    assert_eq!(s.taken_back, Some(v("0.1.1")));
    assert_eq!(s.own, Some(kept("0.1.0")));
    assert_eq!(s.note, None);
    assert_eq!(s.failed, None);
    assert_eq!(on_start(&v("0.1.0"), &mut s), Started::Normal);
}

#[test]
fn t1_going_back_that_fails_stays_unproved() {
    let mut s = settled("0.1.0");
    update(&mut s, "0.1.0", "0.1.1");
    on_start(&v("0.1.1"), &mut s);
    s.pending.as_mut().unwrap().going_back = true;
    assert!(!judge(&v("0.1.1"), "open", &mut s), "he asked to go back");
    assert_eq!(
        on_start(&v("0.1.1"), &mut s),
        Started::Again {
            back: kept("0.1.0")
        }
    );
    assert_eq!(s.pending, pending("0.1.0", "0.1.1", "0.1.0", 2, true));
    assert_eq!(s.taken_back, None);
}

#[test]
fn t1_no_try_again_drops_a_going_back_that_failed() {
    let mut s = settled("0.1.0");
    update(&mut s, "0.1.0", "0.1.1");
    on_start(&v("0.1.1"), &mut s);
    s.pending.as_mut().unwrap().going_back = true;
    assert_eq!(
        on_start(&v("0.1.1"), &mut s),
        Started::Again {
            back: kept("0.1.0")
        }
    );
    assert!(!judge(&v("0.1.1"), "open", &mut s));
    try_again(&mut s);
    assert_eq!(s.pending, pending("0.1.0", "0.1.1", "0.1.0", 2, false));
    assert!(judge(&v("0.1.1"), "open", &mut s));
    assert_eq!(s.proved, Some(v("0.1.1")));
    // Without a pending update there is nothing to drop.
    try_again(&mut s);
    assert_eq!(s.pending, None);
}

#[test]
fn t1_proved_is_written_only_for_a_screen_that_was_seen() {
    // The record of the update is gone; the version that runs is not taken to be proved.
    let mut s = settled("0.1.0");
    update(&mut s, "0.1.0", "0.1.1");
    s.pending = None;
    assert_eq!(on_start(&v("0.1.1"), &mut s), Started::Normal);
    assert_eq!(s.proved, Some(v("0.1.0")));
    assert!(!judge(&v("0.1.1"), "needs_code", &mut s));
    assert_eq!(s.proved, Some(v("0.1.0")));
    assert!(judge(&v("0.1.1"), "open", &mut s));
    assert_eq!(s.proved, Some(v("0.1.1")));
    assert!(!judge(&v("0.1.1"), "open", &mut s));
}

#[test]
fn t1_installing_a_version_that_was_proved_before_starts_it_unproved() {
    let mut s = settled("0.1.0");
    s.proved = Some(v("0.1.1"));
    update(&mut s, "0.1.0", "0.1.1");
    assert_eq!(s.proved, None);
}

#[test]
fn t1_on_start_forgets_another_versions_installer_and_note() {
    let mut s = settled("0.1.0");
    update(&mut s, "0.1.0", "0.1.1");
    s.pending = None;
    assert_eq!(on_start(&v("0.1.0"), &mut s), Started::Normal);
    assert_eq!((s.own, s.note), (None, None));
}

#[test]
fn t1_not_installed_counts_twice() {
    let mut s = settled("0.1.0");
    for count in 1..=2 {
        update(&mut s, "0.1.0", "0.1.1");
        assert_eq!(
            on_start(&v("0.1.0"), &mut s),
            Started::NotInstalled { wanted: v("0.1.1") }
        );
        assert_eq!(s.failed, Some((v("0.1.1"), count)));
        assert_eq!(s.pending, None);
        assert_eq!(s.own, Some(kept("0.1.0")));
        assert_eq!(s.note, None);
    }
    // Another version that fails starts its own count.
    update(&mut s, "0.1.0", "0.1.2");
    on_start(&v("0.1.0"), &mut s);
    assert_eq!(s.failed, Some((v("0.1.2"), 1)));
}

#[test]
fn t1_an_update_on_top_of_an_unproved_one() {
    let mut s = settled("0.1.0");
    update(&mut s, "0.1.0", "0.1.1");
    on_start(&v("0.1.1"), &mut s);
    let back = hand_over(
        &mut s,
        &v("0.1.1"),
        kept("0.1.2"),
        kept("0.1.1"),
        "problem",
        &notes(),
    );
    assert_eq!(
        back,
        kept("0.1.0"),
        "the way back is to the last that worked"
    );
    // The screen to reach is still the one the version that worked had.
    assert_eq!(s.pending, pending("0.1.1", "0.1.2", "0.1.0", 0, false));

    // Installed.
    let mut installed = s.clone();
    assert_eq!(on_start(&v("0.1.2"), &mut installed), Started::First);
    assert_eq!(
        on_start(&v("0.1.2"), &mut installed),
        Started::Again {
            back: kept("0.1.0")
        }
    );
    assert!(!judge(&v("0.1.2"), "problem", &mut installed));

    // Not installed: the version that runs is still unproved, with the same way back.
    assert_eq!(
        on_start(&v("0.1.1"), &mut s),
        Started::NotInstalled { wanted: v("0.1.2") }
    );
    assert_eq!(s.pending, pending("0.1.0", "0.1.1", "0.1.0", 1, false));
    assert_eq!(s.failed, Some((v("0.1.2"), 1)));
    assert_eq!(
        s.own, None,
        "the installer of 0.1.1 is no longer known by its hash"
    );
    assert_eq!(s.note, None);
    assert_eq!(
        on_start(&v("0.1.1"), &mut s),
        Started::Again {
            back: kept("0.1.0")
        }
    );
}

#[test]
fn t1_another_version_installed_by_hand_clears_pending() {
    let mut s = settled("0.1.0");
    update(&mut s, "0.1.0", "0.1.1");
    assert_eq!(on_start(&v("0.1.7"), &mut s), Started::Normal);
    assert_eq!(
        (
            s.pending.clone(),
            s.own.clone(),
            s.note.clone(),
            s.failed.clone()
        ),
        (None, None, None, None)
    );
    // The kept "Go back" installer run by hand, without choosing to go back in the app.
    let mut s = settled("0.1.0");
    update(&mut s, "0.1.0", "0.1.1");
    on_start(&v("0.1.1"), &mut s);
    update(&mut s, "0.1.1", "0.1.2");
    assert_eq!(on_start(&v("0.1.0"), &mut s), Started::Normal);
    assert_eq!(
        (s.pending.clone(), s.own.clone()),
        (None, Some(kept("0.1.0")))
    );
}

fn release(version: &Version) -> Release {
    Release {
        version: version.clone(),
        from: v("0.1.0"),
        made: "2031-03-09".into(),
        commit: "0".repeat(40),
        size: 1,
        sha256: [0; 32],
        notes: notes(),
    }
}

#[test]
fn t2_random_orders_of_starts_crashes_proofs_hand_installs_and_lost_state() {
    let number = |n: usize| format!("0.1.{n}");
    let (mut offered, mut gave_up) = (0, 0);
    for seed in 1..=3_000u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut running = number(0);
        let mut state = settled(&running);
        // What the model knows: the last version that worked while an update is unproved, and how
        // often each version did not install since the state was last lost.
        let mut worked: Option<String> = None;
        let mut failures = std::collections::HashMap::new();
        for _ in 0..40 {
            match rng.below(9) {
                // An update that is really offered.
                0 | 1 => {
                    let to = number(1 + rng.below(8));
                    let verdict = decide(&v(&running), &mut state, false, release(&v(&to)));
                    if matches!(verdict, Verdict::GaveUp(_)) {
                        gave_up += 1;
                    }
                    if let Verdict::Ready(_) = verdict {
                        assert!(
                            failures.get(&to).copied().unwrap_or(0) < 2,
                            "seed {seed}: {to}"
                        );
                        let back = update(&mut state, &running, &to);
                        let expected = worked.clone().unwrap_or_else(|| running.clone());
                        assert_eq!(back, expected, "seed {seed}");
                        worked = Some(expected);
                        // The installer may or may not do its work.
                        if rng.below(2) == 0 {
                            running = to;
                        }
                    }
                }
                // A start, after a crash or not.
                2..=4 => match on_start(&v(&running), &mut state) {
                    Started::Again { back } => {
                        offered += 1;
                        assert_eq!(Some(back.version.to_string()), worked, "seed {seed}");
                        assert!(back.version < v(&running), "seed {seed}");
                        assert_ne!(state.proved, Some(v(&running)), "seed {seed}");
                        if rng.below(6) == 0 {
                            try_again(&mut state);
                        } else if rng.below(3) == 0 {
                            state.pending.as_mut().unwrap().going_back = true;
                            if rng.below(3) != 0 {
                                running = back.version.to_string();
                            }
                        }
                    }
                    Started::NotInstalled { wanted } => {
                        *failures.entry(wanted.to_string()).or_insert(0) += 1;
                        if state.pending.is_none() {
                            worked = None;
                        }
                    }
                    _ => {
                        if state.pending.is_none() {
                            worked = None;
                        }
                    }
                },
                // The page drew itself.
                5 => {
                    if judge(&v(&running), "open", &mut state) {
                        worked = None;
                    }
                }
                6 => {
                    running = number(rng.below(9));
                    // By hand: nothing is known until the next start.
                    on_start(&v(&running), &mut state);
                    if state.pending.is_none() {
                        worked = None;
                    }
                }
                7 if rng.below(5) == 0 => {
                    state = State::default();
                    worked = None;
                    failures.clear();
                }
                _ => {}
            }
            assert_eq!(state.pending.is_some(), worked.is_some(), "seed {seed}");
        }
    }
    assert!(
        offered > 1_000 && gave_up > 20,
        "{offered} offers, {gave_up} given up"
    );
}
