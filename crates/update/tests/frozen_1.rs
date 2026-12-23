//! A copy of the first release's reader of `state.json`. Never edited: it stands for the version
//! that is already on a PC, and it must read what today's code writes.
use harvest_update::state::{Kept, Note, Pending, State};
use serde_json::Value;

type OldKept = (String, u64, String);

#[derive(Debug, PartialEq)]
struct Old {
    newest: Option<String>,
    taken_back: Option<String>,
    failed: Option<(String, u64)>,
    proved: Option<String>,
    checked: Option<i64>,
    check_failed: Option<i64>,
    own: Option<OldKept>,
    pending: Option<(String, String, OldKept, String, u64, bool)>,
    note: Option<(String, Vec<String>)>,
}

fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

fn kept(v: &Value) -> Option<OldKept> {
    Some((
        text(&v["version"])?,
        v["size"].as_u64()?,
        text(&v["sha256"])?,
    ))
}

fn read(bytes: &[u8]) -> Old {
    let v: Value = serde_json::from_slice(bytes).unwrap();
    assert!(v["format"].as_u64().is_some());
    let p = &v["pending"];
    Old {
        newest: text(&v["newest"]),
        taken_back: text(&v["taken_back"]),
        failed: text(&v["failed"]["version"]).zip(v["failed"]["count"].as_u64()),
        proved: text(&v["proved"]),
        checked: v["checked"].as_i64(),
        check_failed: v["check_failed"].as_i64(),
        own: kept(&v["own"]),
        pending: (|| {
            Some((
                text(&p["from"])?,
                text(&p["to"])?,
                kept(&p["back"])?,
                text(&p["screen"])?,
                p["starts"].as_u64()?,
                p["going_back"].as_bool()?,
            ))
        })(),
        note: text(&v["note"]["version"]).zip(
            v["note"]["notes"]
                .as_array()
                .map(|n| n.iter().filter_map(text).collect()),
        ),
    }
}

#[test]
fn w1_the_first_reader_reads_what_is_written_today() {
    let hex = |b: &str| b.repeat(32);
    let kept = |version: &str, byte: u8| Kept {
        version: version.parse().unwrap(),
        size: u64::from(byte),
        sha256: [byte; 32],
    };
    let state = State {
        newest: Some("0.4.0".parse().unwrap()),
        taken_back: Some("0.3.0".parse().unwrap()),
        failed: Some(("0.3.1".parse().unwrap(), 2)),
        proved: Some("0.1.0".parse().unwrap()),
        checked: Some(1_930_000_000),
        check_failed: Some(-5),
        own: Some(kept("0.4.0", 0xab)),
        pending: Some(Pending {
            from: "0.2.0".parse().unwrap(),
            to: "0.4.0".parse().unwrap(),
            back: kept("0.1.0", 0x0c),
            screen: "needs_code".into(),
            starts: 3,
            going_back: true,
        }),
        note: Some(Note {
            version: "0.4.0".parse().unwrap(),
            notes: vec!["A change.".into()],
        }),
        ..State::default()
    };
    let s = |v: &str| v.to_owned();
    assert_eq!(
        read(&state.to_bytes()),
        Old {
            newest: Some(s("0.4.0")),
            taken_back: Some(s("0.3.0")),
            failed: Some((s("0.3.1"), 2)),
            proved: Some(s("0.1.0")),
            checked: Some(1_930_000_000),
            check_failed: Some(-5),
            own: Some((s("0.4.0"), 0xab, hex("ab"))),
            pending: Some((
                s("0.2.0"),
                s("0.4.0"),
                (s("0.1.0"), 12, hex("0c")),
                s("needs_code"),
                3,
                true
            )),
            note: Some((s("0.4.0"), vec![s("A change.")])),
        }
    );
}
