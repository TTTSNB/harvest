//! `state.json`: written by one version and read by another.
use crate::signed::{plain_version, unhex};
use semver::Version;
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub format: u32,
    pub newest: Option<Version>,
    pub taken_back: Option<Version>,
    pub failed: Option<(Version, u32)>,
    /// The version that was seen to work. Written, never inferred: without it nothing is
    /// deleted or hidden.
    pub proved: Option<Version>,
    pub checked: Option<i64>,
    pub check_failed: Option<i64>,
    pub own: Option<Kept>,
    pub pending: Option<Pending>,
    pub note: Option<Note>,
    /// Fields this version does not know.
    pub other: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub version: Version,
    pub size: u64,
    pub sha256: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub version: Version,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub from: Version,
    pub to: Version,
    pub back: Kept,
    pub screen: String,
    pub starts: u32,
    pub going_back: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            format: 1,
            newest: None,
            taken_back: None,
            failed: None,
            proved: None,
            checked: None,
            check_failed: None,
            own: None,
            pending: None,
            note: None,
            other: Map::new(),
        }
    }
}

/// More than this is not a state file.
pub(crate) const STATE_LIMIT: u64 = 1024 * 1024;
const KNOWN: [&str; 10] = [
    "format",
    "newest",
    "taken_back",
    "failed",
    "proved",
    "checked",
    "check_failed",
    "own",
    "pending",
    "note",
];

impl State {
    /// Never fails: each field is read on its own, and a damaged one becomes its default.
    pub fn from_bytes(bytes: &[u8]) -> State {
        let mut map: Map<String, Value> = serde_json::from_slice(bytes).unwrap_or_default();
        let mut take = |name: &str| map.remove(name).unwrap_or(Value::Null);
        let format = u32::try_from(take("format").as_u64().unwrap_or(1)).unwrap_or(1);
        State {
            format: format.max(1),
            newest: version(&take("newest")),
            taken_back: version(&take("taken_back")),
            failed: failed(&take("failed")),
            proved: version(&take("proved")),
            checked: take("checked").as_i64(),
            check_failed: take("check_failed").as_i64(),
            own: kept(&take("own")),
            pending: pending(&take("pending")),
            note: note(&take("note")),
            other: map,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut map = self.other.clone();
        map.retain(|name, _| !KNOWN.contains(&name.as_str()));
        let text = |v: &Version| Value::from(v.to_string());
        let fields = [
            ("format", Some(Value::from(self.format))),
            ("newest", self.newest.as_ref().map(text)),
            ("taken_back", self.taken_back.as_ref().map(text)),
            (
                "failed",
                self.failed
                    .as_ref()
                    .map(|(v, n)| json!({ "version": v.to_string(), "count": n })),
            ),
            ("proved", self.proved.as_ref().map(text)),
            ("checked", self.checked.map(Value::from)),
            ("check_failed", self.check_failed.map(Value::from)),
            ("own", self.own.as_ref().map(kept_value)),
            (
                "pending",
                self.pending.as_ref().map(|p| {
                    json!({
                        "from": p.from.to_string(),
                        "to": p.to.to_string(),
                        "back": kept_value(&p.back),
                        "screen": p.screen,
                        "starts": p.starts,
                        "going_back": p.going_back,
                    })
                }),
            ),
            (
                "note",
                self.note
                    .as_ref()
                    .map(|n| json!({ "version": n.version.to_string(), "notes": n.notes })),
            ),
        ];
        for (name, value) in fields {
            if let Some(value) = value {
                map.insert(name.to_owned(), value);
            }
        }
        Value::Object(map).to_string().into_bytes()
    }
}

fn version(value: &Value) -> Option<Version> {
    value.as_str().and_then(plain_version)
}

fn count(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|n| u32::try_from(n).ok())
}

fn failed(value: &Value) -> Option<(Version, u32)> {
    Some((version(&value["version"])?, count(&value["count"])?))
}

fn kept(value: &Value) -> Option<Kept> {
    Some(Kept {
        version: version(&value["version"])?,
        size: value["size"].as_u64()?,
        sha256: unhex(value["sha256"].as_str()?)?,
    })
}

fn kept_value(kept: &Kept) -> Value {
    let hex: String = kept.sha256.iter().map(|b| format!("{b:02x}")).collect();
    json!({ "version": kept.version.to_string(), "size": kept.size, "sha256": hex })
}

/// Without the version or the installer to go back to there is no pending update; the other
/// fields each have a default.
fn pending(value: &Value) -> Option<Pending> {
    let back = kept(&value["back"])?;
    Some(Pending {
        from: version(&value["from"]).unwrap_or_else(|| back.version.clone()),
        to: version(&value["to"])?,
        back,
        screen: value["screen"].as_str().unwrap_or_default().to_owned(),
        starts: count(&value["starts"]).unwrap_or(0),
        going_back: value["going_back"].as_bool().unwrap_or(false),
    })
}

fn note(value: &Value) -> Option<Note> {
    let notes = value["notes"].as_array()?;
    Some(Note {
        version: version(&value["version"])?,
        notes: notes
            .iter()
            .map(|n| n.as_str().map(str::to_owned))
            .collect::<Option<_>>()?,
    })
}
