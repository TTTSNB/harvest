//! The recovery code and slot 2. Every value here is invented.
use harvest_core::journal::DataKey;
use harvest_core::recovery::{CodeError, RecoveryCode};
use harvest_core::slot::{self, SlotError, StoreId};
use sha2::{Digest, Sha256};

const E: [u8; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
const WORDS: [&str; 8] = ["abandon", "amount", "liar", "amount", "expire", "adjust", "cage", "coach"];
const LIST: &str = include_str!("../src/bip39-english.txt");

fn hex(s: &str) -> Vec<u8> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect() }
/// Slot 2 of the known answer, assembled from its fields.
fn vector_slot() -> Vec<u8> {
    let mut b = vec![1u8];
    b.extend([0x11; 16]);
    for n in [65536u32, 3, 4] { b.extend(n.to_be_bytes()); }
    b.extend([0x22; 16]);
    b.extend([0x33; 24]);
    b.extend(hex("c9061735163c449fa1aefc0009e7965f4918c624535cc552c5b3a917864cca8111d3a404e8b38843d0e2e575752315da"));
    b
}
fn parse_error(typed: &str) -> Option<CodeError> { RecoveryCode::parse(typed).err() }
fn parsed_words(typed: &str) -> Option<[&'static str; 8]> { RecoveryCode::parse(typed).ok().map(|c| c.words()) }
fn open_error(body: &[u8], code: &RecoveryCode) -> Option<SlotError> { slot::open(body, code).err() }

#[test]
fn r1_the_vector_gives_its_words_and_every_written_form_parses() {
    assert_eq!(RecoveryCode::from_entropy(E).words(), WORDS);
    for typed in [
        WORDS.join(" "),
        WORDS.join(" ").to_uppercase(),
        format!("  {}  ", WORDS.join("   ")),
        "1. ABANDON AMOUNT\n2. LIAR AMOUNT\n3. EXPIRE ADJUST\n4. CAGE COACH\n".to_string(),
        WORDS.join("-"),
        "aban amou liar amou expi adju cage coac".to_string(),
    ] {
        assert_eq!(parsed_words(&typed), Some(WORDS), "{typed:?}");
    }
    // The same words mean the same entropy: the parsed code opens the vector's slot.
    let code = RecoveryCode::parse("aban amou liar amou expi adju cage coac");
    assert!(code.is_ok_and(|c| slot::open(&vector_slot(), &c).is_ok()));
}

#[test]
fn r2_wrong_typing_is_named() {
    let seven = WORDS[..7].join(" ");
    let nine = format!("{} zoo", WORDS.join(" "));
    assert_eq!(parse_error(&seven), Some(CodeError::Count(7)));
    assert_eq!(parse_error(&nine), Some(CodeError::Count(9)));
    assert_eq!(parse_error(""), Some(CodeError::Count(0)));
    assert_eq!(parse_error("aban1don amount liar amount expire adjust cage coach"), Some(CodeError::Count(9)));
    assert_eq!(parse_error("abandon amount liar amount qqqq adjust cage coach"), Some(CodeError::Word(5)));
    // Longer than four letters but not the whole word, and shorter than four.
    assert_eq!(parse_error("aband amount liar amount expire adjust cage coach"), Some(CodeError::Word(1)));
    assert_eq!(parse_error("abandon amo liar amount expire adjust cage coach"), Some(CodeError::Word(2)));
    // The last word carries only checksum bits (and three bits of E), so changing its low bits breaks the sum.
    let other = LIST.lines().nth(LIST.lines().position(|w| w == "coach").unwrap() ^ 1).unwrap();
    assert_eq!(parse_error(&format!("abandon amount liar amount expire adjust cage {other}")), Some(CodeError::Checksum));
}

#[test]
fn r3_pairs_randomness_and_the_word_list() {
    let code = RecoveryCode::from_entropy(E);
    for (pair, typed) in [(1, "abandon amount"), (2, "LIAR AMOU"), (3, "expi adjust"), (4, "4. cage coach")] {
        assert!(code.pair_matches(pair, typed), "pair {pair}");
    }
    assert!(!code.pair_matches(2, "abandon amount"));
    assert!(!code.pair_matches(1, "amount abandon"));
    assert!(!code.pair_matches(1, "abandon"));
    assert!(!code.pair_matches(1, ""));
    assert!(!code.pair_matches(1, "abandon amount liar"));
    assert!(!code.pair_matches(0, "abandon amount"));
    assert!(!code.pair_matches(5, "abandon amount"));
    let (a, b) = (RecoveryCode::random(), RecoveryCode::random());
    assert!(a.is_ok() && b.is_ok());
    assert_ne!(a.unwrap().words(), b.unwrap().words());

    let words: Vec<&str> = LIST.lines().collect();
    assert_eq!(words.len(), 2048);
    let starts: std::collections::HashSet<&str> = words.iter().map(|w| &w[..w.len().min(4)]).collect();
    assert_eq!(starts.len(), 2048);
    assert_eq!(Sha256::digest(LIST.as_bytes()).to_vec(), hex("2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda"));
}

#[test]
fn s1_the_vector_opens_slot_2() {
    let code = RecoveryCode::from_entropy(E);
    let opened = slot::open(&vector_slot(), &code);
    assert!(opened.is_ok(), "{:?}", opened.err());
    let (id, key) = opened.ok().unwrap();
    assert_eq!(id, StoreId::from_bytes([0x11; 16]));
    assert_eq!(key.expose(), &[0x44; 32]);
    assert_eq!(id.sheet(), "1111-1111");
    assert_eq!(id.hex(), "11".repeat(16));
    let mut mixed = [0u8; 16];
    mixed[..4].copy_from_slice(&[0x3f, 0x9a, 0xc1, 0xb2]);
    assert_eq!(StoreId::from_bytes(mixed).sheet(), "3F9A-C1B2");
    assert_eq!(StoreId::from_bytes(mixed).hex(), format!("3f9ac1b2{}", "00".repeat(12)));
    assert_eq!(slot::inspect(&vector_slot()), Ok(StoreId::from_bytes([0x11; 16])));

    // A newly sealed slot has the same layout, a new salt and nonce, and opens with its code alone.
    let (a, b) = (slot::seal(&id, &key, &code).unwrap(), slot::seal(&id, &key, &code).unwrap());
    assert_eq!(a.len(), 117);
    assert_eq!(a[..29], vector_slot()[..29]);
    assert_ne!(a[29..45], b[29..45]);
    assert_ne!(a[45..69], b[45..69]);
    assert_eq!(slot::open(&a, &code).ok().map(|(i, k)| (i, *k.expose())), Some((id, [0x44; 32])));
    let (x, y) = (StoreId::random(), StoreId::random());
    assert!(x.is_ok() && x.ok() != y.ok());
}

#[test]
fn s2_nothing_else_opens_slot_2() {
    let code = RecoveryCode::from_entropy(E);
    let good = vector_slot();
    assert_eq!(open_error(&good, &RecoveryCode::from_entropy([7; 10])), Some(SlotError::WrongCode));
    // version, store id, m, t, p, salt, nonce, sealed text, tag
    for at in [0, 1, 17, 21, 25, 29, 45, 69, 116] {
        let mut b = good.clone();
        b[at] ^= 1;
        let expected = match at { 0 | 17 | 21 | 25 => SlotError::Damaged, _ => SlotError::WrongCode };
        assert_eq!(open_error(&b, &code), Some(expected), "byte {at}");
    }
    for b in [&good[..116], &[&good[..], &[0]].concat()[..], &[], &[1]] {
        assert_eq!(slot::inspect(b), Err(SlotError::Damaged));
        assert_eq!(open_error(b, &code), Some(SlotError::Damaged));
    }
    // Running Argon2 with this would not come back as Damaged: it would ask for four terabytes.
    let mut huge = good.clone();
    huge[17..21].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(slot::inspect(&huge), Err(SlotError::Damaged));
    assert_eq!(open_error(&huge, &code), Some(SlotError::Damaged));
    let mut newer = good.clone();
    newer[0] = 2;
    assert_eq!(slot::inspect(&newer), Err(SlotError::Newer(2)));
    assert_eq!(open_error(&newer, &code), Some(SlotError::Newer(2)));
    assert_eq!(slot::inspect(&newer[..50]), Err(SlotError::Newer(2)));
    let sealed_key = DataKey::from_bytes([0x44; 32]);
    assert!(slot::seal(&StoreId::from_bytes([1; 16]), &sealed_key, &code).is_ok_and(|b| b != good));
}
