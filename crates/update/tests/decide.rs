//! D1 and D2 of W1-updater section 8.
mod common;
use common::*;
use harvest_update::{
    decide::{check_due, decide, Verdict},
    signed::Release,
    state::State,
};
use semver::Version;

fn release(version: Version, from: Version) -> Release {
    Release {
        version,
        from,
        made: "2031-03-09".into(),
        commit: "0".repeat(40),
        size: 1,
        sha256: [0; 32],
        notes: vec!["A change.".into()],
    }
}

fn offer(running: &str, state: &State, records_newer: bool, version: &str) -> Verdict {
    decide(
        &v(running),
        &mut state.clone(),
        records_newer,
        release(v(version), v("0.1.0")),
    )
}

#[test]
fn d1_each_row_of_the_table() {
    let blank = State::default();
    let ready = |version: &str| Verdict::Ready(release(v(version), v("0.1.0")));
    assert_eq!(offer("0.1.9", &blank, false, "0.1.10"), ready("0.1.10"));
    assert_eq!(offer("0.1.10", &blank, false, "0.1.9"), Verdict::UpToDate);
    assert_eq!(offer("0.1.2", &blank, false, "0.1.2"), Verdict::UpToDate);

    let seen = State {
        newest: Some(v("0.1.4")),
        ..State::default()
    };
    assert_eq!(offer("0.1.1", &seen, false, "0.1.3"), Verdict::Older);
    assert_eq!(offer("0.1.1", &seen, false, "0.1.4"), ready("0.1.4"));

    let back = State {
        taken_back: Some(v("0.1.2")),
        ..State::default()
    };
    assert_eq!(offer("0.1.1", &back, false, "0.1.2"), Verdict::UpToDate);
    assert_eq!(offer("0.1.1", &back, true, "0.1.2"), ready("0.1.2"));
    assert_eq!(offer("0.1.1", &back, false, "0.1.3"), ready("0.1.3"));

    let once = State {
        failed: Some((v("0.1.2"), 1)),
        ..State::default()
    };
    assert_eq!(offer("0.1.1", &once, false, "0.1.2"), ready("0.1.2"));
    let twice = State {
        failed: Some((v("0.1.2"), 2)),
        ..State::default()
    };
    let gave_up = Verdict::GaveUp(release(v("0.1.2"), v("0.1.0")));
    assert_eq!(offer("0.1.1", &twice, false, "0.1.2"), gave_up);
    assert_eq!(offer("0.1.1", &twice, true, "0.1.2"), gave_up);
    assert_eq!(offer("0.1.1", &twice, false, "0.1.3"), ready("0.1.3"));
}

#[test]
fn d1_ready_is_never_something_it_must_not_be() {
    let mut rng = Rng(0xd1);
    let mut ready = 0;
    for _ in 0..20_000 {
        let version = |rng: &mut Rng| Version::new(0, rng.below(3) as u64, rng.below(12) as u64);
        let maybe = |rng: &mut Rng| (rng.below(3) == 0).then(|| version(rng));
        let running = version(&mut rng);
        let found = release(version(&mut rng), version(&mut rng));
        let state = State {
            newest: maybe(&mut rng),
            taken_back: maybe(&mut rng),
            failed: maybe(&mut rng).map(|v| (v, rng.below(4) as u32)),
            ..State::default()
        };
        let records_newer = rng.below(4) == 0;
        let mut after = state.clone();
        let verdict = decide(&running, &mut after, records_newer, found.clone());
        // Whatever the answer, what was seen is written down and nothing else changes.
        let newest = state.newest.clone().max(Some(found.version.clone()));
        assert_eq!(
            after,
            State {
                newest,
                ..state.clone()
            }
        );
        if let Verdict::Ready(r) = verdict {
            ready += 1;
            assert_eq!(r, found);
            assert!(r.version > running);
            assert!(state.newest.as_ref().is_none_or(|n| r.version >= *n));
            assert!(state.taken_back.as_ref() != Some(&r.version) || records_newer);
            assert!(!matches!(&state.failed, Some((f, n)) if *f == r.version && *n >= 2));
            assert!(running >= r.from);
        }
    }
    assert!(ready > 1_000, "{ready}");
}

#[test]
fn d2_from_above_the_running_version_is_by_hand() {
    let found = release(v("0.3.0"), v("0.2.0"));
    let blank = State::default();
    assert_eq!(
        decide(&v("0.1.9"), &mut blank.clone(), false, found.clone()),
        Verdict::ByHand(found.clone())
    );
    assert_eq!(
        decide(&v("0.2.0"), &mut blank.clone(), false, found.clone()),
        Verdict::Ready(found)
    );
}

#[test]
fn d2_when_a_check_is_due() {
    const HOUR: i64 = 3600;
    let now = 1_930_000_000;
    let at = |checked: Option<i64>, check_failed: Option<i64>, when: i64| {
        check_due(
            &State {
                checked,
                check_failed,
                ..State::default()
            },
            when,
        )
    };
    assert!(at(None, None, now));
    assert!(!at(Some(now), None, now + 24 * HOUR - 1));
    assert!(at(Some(now), None, now + 24 * HOUR));
    // After a failure, an hour; a success after it counts again as 24.
    assert!(!at(None, Some(now), now + HOUR - 1));
    assert!(at(None, Some(now), now + HOUR));
    assert!(!at(Some(now - 100 * HOUR), Some(now), now + HOUR - 1));
    assert!(at(Some(now - 100 * HOUR), Some(now), now + HOUR));
    assert!(!at(Some(now), Some(now - HOUR), now + 2 * HOUR));
    // The clock set back.
    assert!(at(Some(now), None, now - 1));
    assert!(at(None, Some(now), now - 1));
    assert!(at(Some(i64::MAX), None, i64::MIN));
    assert!(at(Some(i64::MIN), None, i64::MAX));
}

#[test]
fn d1_a_list_that_was_only_seen_counts() {
    let mut state = State::default();
    let ask = |state: &mut State, version: &str| {
        decide(&v("0.1.1"), state, false, release(v(version), v("0.1.0")))
    };
    assert!(matches!(ask(&mut state, "0.1.3"), Verdict::Ready(_)));
    assert_eq!(ask(&mut state, "0.1.2"), Verdict::Older);
    assert_eq!(state.newest, Some(v("0.1.3")));
}
