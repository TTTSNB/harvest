//! S1 to S3 of W1-updater section 8.
mod common;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use blake2::{Blake2b512, Digest};
use common::*;
use harvest_update::signed::{read, ListError, Release};
use semver::Version;
use serde_json::{json, Value};

const INSTALLER: &[u8] = b"invented installer";

struct Keys {
    main: Key,
    spare: Key,
}

impl Keys {
    fn new() -> Self {
        Keys {
            main: Key::new(),
            spare: Key::new(),
        }
    }

    fn read(&self, update: &[u8]) -> Result<Release, ListError> {
        read(update, &[&self.main.public(), &self.spare.public()])
    }

    /// A list the main key really signed, with one field of `release.json` changed first.
    fn with(&self, field: &str, value: Value) -> Result<Release, ListError> {
        let mut release = release_value("0.1.2", INSTALLER);
        release[field] = value;
        self.read(&self.main.update(&bytes(&release), "0.1.2"))
    }
}

fn expected() -> Release {
    Release {
        version: Version::new(0, 1, 2),
        from: Version::new(0, 1, 0),
        made: "2031-03-09".into(),
        commit: "0123456789abcdef0123456789abcdef01234567".into(),
        size: INSTALLER.len() as u64,
        sha256: sha(INSTALLER),
        notes: vec!["Statements from a second bank layout are read.".into()],
    }
}

#[test]
fn s1_a_list_signed_by_main_and_one_by_spare_are_read() {
    let keys = Keys::new();
    let release = bytes(&release_value("0.1.2", INSTALLER));
    assert_eq!(
        keys.read(&keys.main.update(&release, "0.1.2")),
        Ok(expected())
    );
    assert_eq!(
        keys.read(&keys.spare.update(&release, "0.1.2")),
        Ok(expected())
    );
    // A key file copied with a line break at its end is the same key.
    let public = format!("{}\n", keys.main.public());
    assert_eq!(
        read(&keys.main.update(&release, "0.1.2"), &[&public]),
        Ok(expected())
    );
}

#[test]
fn s2_nothing_stands_without_a_built_in_key() {
    let keys = Keys::new();
    let release = bytes(&release_value("0.1.2", INSTALLER));
    let other = Key::new().update(&release, "0.1.2");
    assert_eq!(keys.read(&other), Err(ListError::NotSigned));
    let good = keys.main.update(&release, "0.1.2");
    assert_eq!(read(&good, &[]), Err(ListError::NotSigned));
    assert_eq!(
        read(&good, &["", "not base64 !", "aGVsbG8="]),
        Err(ListError::NotSigned)
    );
}

#[test]
fn s2_one_flipped_bit_in_any_field_is_not_signed() {
    let keys = Keys::new();
    let value = release_value("0.1.2", INSTALLER);
    let release = bytes(&value);
    let signature = keys.main.sign_text(&release, &comment("0.1.2"));
    for field in value.as_object().unwrap().keys() {
        let text = String::from_utf8(release.clone()).unwrap();
        let start = text.find(&format!("\"{field}\":")).unwrap() + field.len() + 3;
        let mut flipped = release.clone();
        // The first byte of the value that is not a quote or a bracket.
        let at = (start..flipped.len())
            .find(|&i| flipped[i].is_ascii_alphanumeric())
            .unwrap();
        flipped[at] ^= 1;
        assert_eq!(
            keys.read(&wrap(&flipped, &signature)),
            Err(ListError::NotSigned),
            "{field}"
        );
    }
    // The signature itself, and the signed comment.
    let lines: Vec<&str> = signature.lines().collect();
    for line in [1, 3] {
        let mut raw = B64.decode(lines[line]).unwrap();
        raw[20] ^= 1;
        let mut changed: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
        changed[line] = B64.encode(raw);
        let update = wrap(&release, &changed.join("\n"));
        assert_eq!(keys.read(&update), Err(ListError::NotSigned), "line {line}");
    }
    let altered = signature.replace("version:0.1.2", "version:0.1.3");
    assert_eq!(
        keys.read(&wrap(&release, &altered)),
        Err(ListError::NotSigned)
    );
}

#[test]
fn s2_an_old_style_signature_is_refused() {
    let keys = Keys::new();
    // An old-style signature is over the bytes themselves. Signing `data` the new way signs its
    // hash, so calling that signature old-style makes it one over the 64 bytes of the hash.
    let data = b"invented";
    let message = Blake2b512::digest(data);
    let new = keys.main.sign_text(data, &comment("0.1.2"));
    let mut lines: Vec<String> = new.lines().map(String::from).collect();
    let mut raw = B64.decode(&lines[1]).unwrap();
    assert_eq!(&raw[..2], b"ED");
    raw[1] = b'd';
    lines[1] = B64.encode(raw);
    let old = lines.join("\n");
    // It is a sound signature of its kind...
    let public = String::from_utf8(B64.decode(keys.main.public()).unwrap()).unwrap();
    let public = minisign_verify::PublicKey::decode(&public).unwrap();
    let decoded = minisign_verify::Signature::decode(&old).unwrap();
    public.verify(&message, &decoded, true).unwrap();
    // ...and still refused.
    assert_eq!(keys.read(&wrap(&message, &old)), Err(ListError::NotSigned));
}

#[test]
fn s2_a_signature_made_for_something_else_is_refused() {
    let keys = Keys::new();
    let release = bytes(&release_value("0.1.2", INSTALLER));
    for comment in [
        "timestamp:1930000000\tfile:HARVEST-setup.exe\tversion:0.1.2",
        "timestamp:1930000000\tfile:release.json.old\tversion:0.1.2",
        "timestamp:1930000000\tversion:0.1.2",
        "timestamp:1930000000\tfile:release.json",
        "timestamp:1930000000\tfile:release.json\tversion:0.1.3",
        "timestamp:1930000000\tfile:release.json\tversion:0.1.20",
        "timestamp:1930000000\tfile:release.json\tversion:0.1.2\tversion:0.1.3",
        "timestamp:1930000000\tfile:release.json\tfile:other\tversion:0.1.2",
    ] {
        let update = keys.main.update_saying(&release, comment);
        assert_eq!(keys.read(&update), Err(ListError::WrongName), "{comment:?}");
    }
}

#[test]
fn s2_wrong_app_a_later_format_and_each_limit() {
    let keys = Keys::new();
    assert_eq!(
        keys.with("app", json!("io.github.tttsnb.other")),
        Err(ListError::WrongApp)
    );
    assert_eq!(keys.with("app", Value::Null), Err(ListError::WrongApp));
    assert_eq!(keys.with("format", json!(2)), Err(ListError::ByHand));
    // A later format may hold anything else.
    let later = json!({ "app": APP, "version": "0.1.2", "format": 3 });
    assert_eq!(
        keys.read(&keys.main.update(&bytes(&later), "0.1.2")),
        Err(ListError::ByHand)
    );

    let long = "n".repeat(201);
    let refused = [
        ("format", json!(0)),
        ("format", json!("1")),
        ("from", json!("0.1")),
        ("from", json!("0.1.0-rc1")),
        ("from", json!("0.1.0+build")),
        ("from", json!(1)),
        ("made", json!("2031-3-9")),
        ("made", json!("2031-13-01")),
        ("made", json!("2031-02-29")),
        ("made", json!("2031-03-00")),
        ("made", json!("+031-03-09")),
        ("commit", json!("0123456789abcdef0123456789abcdef0123456")),
        ("commit", json!("g123456789abcdef0123456789abcdef01234567")),
        ("size", json!(0)),
        ("size", json!(300_000_001u64)),
        ("size", json!(-1)),
        ("size", json!(1.5)),
        ("sha256", json!("00")),
        ("sha256", json!("zz".repeat(32))),
        ("sha256", json!("é".repeat(32))),
        ("notes", json!([])),
        (
            "notes",
            json!(["1", "2", "3", "4", "5", "6", "7", "8", "9"]),
        ),
        ("notes", json!([long])),
        ("notes", json!([""])),
        ("notes", json!(["two\nlines"])),
        ("notes", json!(["bell\u{7}"])),
        ("notes", json!([3])),
        ("notes", json!("one note")),
    ];
    for (field, value) in refused {
        assert_eq!(
            keys.with(field, value.clone()),
            Err(ListError::Limits),
            "{field} {value}"
        );
    }
    // The edges that are inside.
    assert_eq!(
        keys.with("size", json!(300_000_000u64)).map(|r| r.size),
        Ok(300_000_000)
    );
    assert_eq!(
        keys.with("made", json!("2032-02-29")).map(|r| r.made),
        Ok("2032-02-29".into())
    );
    let eight: Vec<String> = (0..8).map(|_| "é".repeat(200)).collect();
    assert_eq!(
        keys.with("notes", json!(eight.clone())).map(|r| r.notes),
        Ok(eight)
    );
    assert_eq!(
        keys.with("later field", json!(1)).map(|r| r.size),
        Ok(INSTALLER.len() as u64)
    );
}

#[test]
fn s2_a_list_that_cannot_be_read() {
    let keys = Keys::new();
    // At most 64 KiB, whatever it holds.
    let release = bytes(&release_value("0.1.2", INSTALLER));
    let mut update = keys.main.update(&release, "0.1.2");
    update.resize(65_536, b' ');
    assert_eq!(keys.read(&update), Ok(expected()));
    update.push(b' ');
    assert_eq!(keys.read(&update), Err(ListError::TooBig));
    for broken in [
        &b""[..],
        b"null",
        b"[]",
        b"{}",
        br#"{"release":1,"signature":2}"#,
        br#"{"release":"!!","signature":"aGk="}"#,
        br#"{"release":"aGk=","signature":"!!"}"#,
    ] {
        assert_eq!(keys.read(broken), Err(ListError::Unreadable), "{broken:?}");
    }
    // Signed, but not a release.
    for inside in [&b"hello"[..], b"[1]", br#"{"version":1}"#, b"{}"] {
        let update = keys.main.update(inside, "0.1.2");
        assert_eq!(keys.read(&update), Err(ListError::Unreadable), "{inside:?}");
    }
    // A signature that is no signature.
    assert_eq!(
        keys.read(&wrap(&release, "nothing")),
        Err(ListError::NotSigned)
    );
}

fn fits(r: &Release) -> bool {
    let plain = |v: &Version| v.pre.is_empty() && v.build.is_empty();
    plain(&r.version)
        && plain(&r.from)
        && r.made.len() == 10
        && r.commit.len() == 40
        && (1..=300_000_000).contains(&r.size)
        && (1..=8).contains(&r.notes.len())
        && r.notes
            .iter()
            .all(|n| n.chars().count() <= 200 && !n.chars().any(char::is_control))
}

#[test]
fn s3_random_and_mutated_lists_give_an_error_or_a_release_within_the_limits() {
    let keys = Keys::new();
    let public = [keys.main.public(), keys.spare.public()];
    let public = [public[0].as_str(), public[1].as_str()];
    let release = bytes(&release_value("0.1.2", INSTALLER));
    let good = keys.main.update(&release, "0.1.2");
    let signature = keys.main.sign_text(&release, &comment("0.1.2"));
    let mut rng = Rng(0x5eed);
    let (mut read_ok, mut refused) = (0, 0);
    for case in 0..20_000 {
        let mut input = match case % 4 {
            0 => (0..rng.below(400)).map(|_| rng.next() as u8).collect(),
            1 | 2 => good.clone(),
            _ => wrap(&release, &signature),
        };
        match case % 4 {
            1 => {
                for _ in 0..1 + rng.below(4) {
                    let at = rng.below(input.len());
                    match rng.below(4) {
                        0 => input[at] = rng.next() as u8,
                        1 => input.truncate(at),
                        2 => input.insert(at, rng.next() as u8),
                        _ => input.extend_from_within(..at),
                    }
                    if input.is_empty() {
                        break;
                    }
                }
            }
            // Damage inside the two base64 texts: the parts the outer form hides.
            2 => {
                let mut text = signature.clone().into_bytes();
                let mut inside = release.clone();
                let target = if rng.below(2) == 0 {
                    &mut text
                } else {
                    &mut inside
                };
                let at = rng.below(target.len());
                match rng.below(3) {
                    0 => target[at] = rng.next() as u8,
                    1 => target.truncate(at),
                    _ => target.insert(at, rng.next() as u8),
                }
                input = wrap(&inside, &String::from_utf8_lossy(&text));
            }
            // Untouched or padded: these must still be read.
            3 => input.extend(std::iter::repeat_n(b'\n', rng.below(3))),
            _ => {}
        }
        match read(&input, &public) {
            Ok(r) => {
                assert!(fits(&r), "case {case}: {r:?}");
                assert_eq!(
                    r,
                    expected(),
                    "case {case}: only what was signed can be read"
                );
                read_ok += 1;
            }
            Err(_) => refused += 1,
        }
    }
    assert!(
        read_ok >= 5_000 && refused >= 9_000,
        "{read_ok} read, {refused} refused"
    );
}
