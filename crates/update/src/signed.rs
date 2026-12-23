//! The signed list. Nothing from it is used before the signature stands.
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde_json::Value;

/// The most that `update.json` may hold.
pub const LIST_LIMIT: u64 = 64 * 1024;
/// The most that an installer may hold.
pub const INSTALLER_LIMIT: u64 = 300_000_000;
const APP: &str = "io.github.tttsnb.harvest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub from: Version,
    pub made: String,
    pub commit: String,
    pub size: u64,
    pub sha256: [u8; 32],
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListError {
    TooBig,
    Unreadable,
    NotSigned,
    WrongName,
    WrongApp,
    ByHand,
    Limits,
}

/// Reads `update.json`. `keys` are public key files as `tauri signer` writes them.
pub fn read(update_json: &[u8], keys: &[&str]) -> Result<Release, ListError> {
    if update_json.len() as u64 > LIST_LIMIT {
        return Err(ListError::TooBig);
    }
    let outer: Value = serde_json::from_slice(update_json).map_err(|_| ListError::Unreadable)?;
    let part = |name: &str| {
        let text = outer.get(name).and_then(Value::as_str)?;
        BASE64.decode(text.trim()).ok()
    };
    let (Some(release), Some(signature)) = (part("release"), part("signature")) else {
        return Err(ListError::Unreadable);
    };
    let comment = signed_comment(&release, &signature, keys).ok_or(ListError::NotSigned)?;

    // Only from here on is anything inside looked at.
    let inside: Value = serde_json::from_slice(&release).map_err(|_| ListError::Unreadable)?;
    let version = inside
        .get("version")
        .and_then(Value::as_str)
        .ok_or(ListError::Unreadable)?;
    // Exactly one `file:` and one `version:`, so that the comment can mean only one thing.
    let only = |prefix: &str, wanted: &str| {
        let mut found = comment.split('\t').filter_map(|f| f.strip_prefix(prefix));
        found.next() == Some(wanted) && found.next().is_none()
    };
    if !only("file:", "release.json") || !only("version:", version) {
        return Err(ListError::WrongName);
    }
    if inside.get("app").and_then(Value::as_str) != Some(APP) {
        return Err(ListError::WrongApp);
    }
    match inside.get("format").and_then(Value::as_u64) {
        Some(1) => {}
        Some(2..) => return Err(ListError::ByHand),
        _ => return Err(ListError::Limits),
    }
    fields(&inside).ok_or(ListError::Limits)
}

/// The signed comment, if one of `keys` signed `release` in the pre-hashed style.
fn signed_comment(release: &[u8], signature: &[u8], keys: &[&str]) -> Option<String> {
    let signature = Signature::decode(std::str::from_utf8(signature).ok()?).ok()?;
    keys.iter().find_map(|key| {
        let file = String::from_utf8(BASE64.decode(key.trim()).ok()?).ok()?;
        let key = PublicKey::decode(&file).ok()?;
        key.verify(release, &signature, false).ok()?;
        Some(signature.trusted_comment().to_owned())
    })
}

fn fields(inside: &Value) -> Option<Release> {
    let text = |name: &str| inside.get(name).and_then(Value::as_str);
    let made = text("made").filter(|d| is_date(d))?;
    let commit = text("commit").filter(|c| unhex::<20>(c).is_some())?;
    let size = inside.get("size").and_then(Value::as_u64)?;
    let notes = inside.get("notes").and_then(Value::as_array)?;
    let notes: Vec<String> = notes
        .iter()
        .map(|n| n.as_str().filter(|n| is_note(n)).map(str::to_owned))
        .collect::<Option<_>>()?;
    if !(1..=INSTALLER_LIMIT).contains(&size) || !(1..=8).contains(&notes.len()) {
        return None;
    }
    Some(Release {
        version: plain_version(text("version")?)?,
        from: plain_version(text("from")?)?,
        made: made.to_owned(),
        commit: commit.to_owned(),
        size,
        sha256: unhex(text("sha256")?)?,
        notes,
    })
}

fn is_note(note: &str) -> bool {
    !note.is_empty() && note.chars().count() <= 200 && !note.chars().any(char::is_control)
}

/// `x.y.z` and nothing more.
pub(crate) fn plain_version(text: &str) -> Option<Version> {
    let version = Version::parse(text).ok()?;
    (version.pre.is_empty() && version.build.is_empty()).then_some(version)
}

/// Exactly `2 * N` hex digits.
pub(crate) fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != 2 * N || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(out)
}

/// `YYYY-MM-DD`, a day that exists.
fn is_date(text: &str) -> bool {
    let shaped = text.len() == 10
        && text.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    let number = |range| text.get(range).and_then(|t: &str| t.parse::<u32>().ok());
    let (true, Some(year), Some(month), Some(day)) =
        (shaped, number(0..4), number(5..7), number(8..10))
    else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        _ => 0,
    };
    (1..=days).contains(&day)
}
