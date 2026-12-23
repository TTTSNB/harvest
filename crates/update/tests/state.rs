//! W1 of W1-updater section 8. `fixtures/state-1.json` is never edited.
mod common;
use common::*;
use harvest_update::state::{Kept, Note, Pending, State};
use serde_json::{json, Value};

const FIRST: &[u8] = include_bytes!("../fixtures/state-1.json");

fn expected() -> State {
    let kept = |version: &str, data: &[u8]| Kept {
        version: v(version),
        size: data.len() as u64,
        sha256: sha(data),
    };
    State {
        format: 1,
        newest: Some(v("0.1.2")),
        taken_back: Some(v("0.1.1")),
        failed: Some((v("0.1.1"), 2)),
        proved: Some(v("0.1.0")),
        checked: Some(1_930_000_000),
        check_failed: Some(1_929_990_000),
        own: Some(kept("0.1.2", b"invented installer")),
        pending: Some(Pending {
            from: v("0.1.0"),
            to: v("0.1.2"),
            back: kept("0.1.0", b"another invented program"),
            screen: "open".into(),
            starts: 1,
            going_back: false,
        }),
        note: Some(Note {
            version: v("0.1.2"),
            notes: vec!["Statements from a second bank layout are read.".into()],
        }),
        ..State::default()
    }
}

fn value(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

#[test]
fn w1_the_first_release_file_is_read() {
    assert_eq!(State::from_bytes(FIRST), expected());
}

#[test]
fn w1_what_is_written_is_read_back() {
    let state = expected();
    assert_eq!(State::from_bytes(&state.to_bytes()), state);
    let blank = State::default();
    assert_eq!(State::from_bytes(&blank.to_bytes()), blank);
    assert_eq!(value(&blank.to_bytes()), json!({ "format": 1 }));
}

#[test]
fn w1_a_later_format_and_unknown_fields_are_kept() {
    let mut file = value(FIRST);
    file["format"] = json!(9);
    file["later"] = json!({ "a": [1, 2.5, "three", null] });
    file["another"] = json!(true);
    let state = State::from_bytes(&serde_json::to_vec(&file).unwrap());
    assert_eq!(state.format, 9);
    assert_eq!(
        State {
            format: 1,
            other: Default::default(),
            ..state.clone()
        },
        expected()
    );
    let written = value(&state.to_bytes());
    assert_eq!(written["later"], file["later"]);
    assert_eq!(written["another"], json!(true));
    assert_eq!(written["format"], json!(9));
    // A cleared field does not come back from the unknown ones.
    let cleared = State {
        pending: None,
        ..state
    };
    assert_eq!(value(&cleared.to_bytes()).get("pending"), None);
}

/// Damages one field and returns what is read.
fn damaged(path: &[&str], with: Value) -> State {
    let mut file = value(FIRST);
    let (last, parents) = path.split_last().unwrap();
    let mut at = &mut file;
    for name in parents {
        at = &mut at[*name];
    }
    at[*last] = with;
    State::from_bytes(&serde_json::to_vec(&file).unwrap())
}

#[test]
fn w1_one_damaged_field_loses_only_that_one() {
    let all = expected();
    let pending = all.pending.clone().unwrap();
    let cases: [(&str, State); 10] = [
        (
            "format",
            State {
                format: 1,
                ..all.clone()
            },
        ),
        (
            "newest",
            State {
                newest: None,
                ..all.clone()
            },
        ),
        (
            "taken_back",
            State {
                taken_back: None,
                ..all.clone()
            },
        ),
        (
            "failed",
            State {
                failed: None,
                ..all.clone()
            },
        ),
        (
            "proved",
            State {
                proved: None,
                ..all.clone()
            },
        ),
        (
            "checked",
            State {
                checked: None,
                ..all.clone()
            },
        ),
        (
            "check_failed",
            State {
                check_failed: None,
                ..all.clone()
            },
        ),
        (
            "own",
            State {
                own: None,
                ..all.clone()
            },
        ),
        (
            "pending",
            State {
                pending: None,
                ..all.clone()
            },
        ),
        (
            "note",
            State {
                note: None,
                ..all.clone()
            },
        ),
    ];
    for (name, state) in cases {
        for with in [json!("damaged"), json!([1]), json!(-1.5), Value::Null] {
            assert_eq!(damaged(&[name], with.clone()), state, "{name} {with}");
        }
    }
    // Inside `pending`, what the way back does not need has a default...
    let with = |p: Pending| State {
        pending: Some(p),
        ..all.clone()
    };
    assert_eq!(
        damaged(&["pending", "screen"], json!(7)),
        with(Pending {
            screen: String::new(),
            ..pending.clone()
        })
    );
    assert_eq!(
        damaged(&["pending", "starts"], json!("x")),
        with(Pending {
            starts: 0,
            ..pending.clone()
        })
    );
    assert_eq!(
        damaged(&["pending", "going_back"], json!("x")),
        with(pending.clone())
    );
    assert_eq!(
        damaged(&["pending", "from"], json!("x")),
        with(pending.clone())
    );
    // ...and without the version or the installer to go back to there is no pending update.
    for path in [
        &["pending", "to"][..],
        &["pending", "back"],
        &["pending", "back", "sha256"],
    ] {
        assert_eq!(damaged(path, json!("x")).pending, None, "{path:?}");
    }
    // Versions are plain: nothing that could be part of a file name gets in.
    assert_eq!(damaged(&["newest"], json!("0.1.2-rc.1")).newest, None);
    assert_eq!(damaged(&["own", "version"], json!("0.1.2+x")).own, None);
    assert_eq!(damaged(&["note", "notes"], json!([1])).note, None);
    assert_eq!(
        damaged(&["failed", "count"], json!(1u64 << 40)).failed,
        None
    );
}

#[test]
fn w1_no_bytes_make_it_fail() {
    for broken in [&b""[..], b"[]", b"7", b"{", b"\xff\xfe"] {
        assert_eq!(State::from_bytes(broken), State::default(), "{broken:?}");
    }
    let deep = [b"[".repeat(100_000), b"]".repeat(100_000)].concat();
    assert_eq!(State::from_bytes(&deep), State::default());
    let mut rng = Rng(0x57a7e);
    let mut kept_pending = 0;
    for _ in 0..5_000 {
        let mut bytes = FIRST.to_vec();
        for _ in 0..1 + rng.below(6) {
            let at = rng.below(bytes.len());
            bytes[at] = rng.next() as u8;
        }
        let state = State::from_bytes(&bytes);
        assert_eq!(State::from_bytes(&state.to_bytes()), state);
        kept_pending += u32::from(state.pending.is_some());
    }
    assert!(kept_pending > 100, "{kept_pending}");
}
