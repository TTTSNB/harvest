//! The packed picture (`pack.rs`): what goes to the page for `page_image`. Every case here is also read by the page
//! (`pageIpc.test.tsx`) from `app/src/contract/picture.json`, so that both sides hold to the same bytes.
use super::pack::{answer, pack, unpack, MAX_TOKEN};
use base64::{engine::general_purpose::STANDARD, Engine as _};

/// A picture as the core makes it: four little-endian numbers, then RGBA row by row.
pub fn raw(width: u32, height: u32, pixel: impl Fn(usize) -> [u8; 4]) -> Vec<u8> {
    let mut out = Vec::new();
    for number in [width, height, width * 100, height * 100] {
        out.extend(number.to_le_bytes());
    }
    for n in 0..width as usize * height as usize {
        out.extend(pixel(n));
    }
    out
}

fn noise(seed: u64) -> impl Fn(usize) -> [u8; 4] {
    move |n| {
        let mut x = seed ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let b = x.to_le_bytes();
        // Alpha is not drawn at random by a page, but the worst case does not know that.
        [b[0], b[1], b[2], b[3]]
    }
}

const WHITE: [u8; 4] = [255, 255, 255, 255];

/// The small pictures that both sides read (`picture.json`, "cases"): the page asserts the same bytes.
pub fn cases() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("one pixel", raw(1, 1, |_| [1, 2, 3, 255])),
        ("a white page", raw(50, 60, |_| WHITE)),
        ("text on white", raw(40, 30, |n| if n % 97 < 5 { [(n % 251) as u8, 7, 9, 255] } else { WHITE })),
        ("noise", raw(12, 9, noise(7))),
        ("runs of three are not runs", raw(9, 1, |n| [(n / 3) as u8, 0, 0, 255])),
        ("runs of four are", raw(8, 1, |n| [(n / 4) as u8, 0, 0, 255])),
    ]
}

#[test]
fn what_is_packed_is_unpacked_to_the_same_bytes() {
    for (name, bytes) in cases() {
        let packed = pack(&bytes).unwrap_or_else(|| panic!("{name}: not packed"));
        assert_eq!(unpack(&packed).as_deref(), Some(&bytes[..]), "{name}");
    }
}

#[test]
fn a_white_page_is_a_few_bytes_and_noise_is_barely_larger() {
    // 2,000 by 2,600: a page at the widest.
    let white = raw(2_000, 2_600, |_| WHITE);
    let packed = pack(&white).expect("packs");
    // Five tokens of 2^20 pixels or less (5.2 million pixels), 8 bytes each, after the head.
    assert_eq!(packed.len(), 16 + 5 * 8, "a white page of 2,000 by 2,600");
    // The worst case: no two pixels equal. One literal token per 2^20 pixels: 1 byte for its kind, up to 3 for its length.
    let random = raw(1_000, 300, noise(11));
    let packed = pack(&random).expect("packs");
    assert_eq!(packed.len(), random.len() + 1 + 3, "noise gets only the one token larger");
    let text = answer(&random).expect("answers");
    // As one JSON string: base64 is 4 characters for 3 bytes, and two quotes.
    assert!(text.len() <= (random.len() + 4).div_ceil(3) * 4 + 2, "{} for {}", text.len(), random.len());
    assert_eq!(serde_json::from_str::<String>(&text).expect("a JSON string"), STANDARD.encode(&packed));
}

#[test]
fn a_token_holds_at_most_the_limit_of_pixels() {
    // Exactly the limit: one run, 1 byte of kind, 3 of length (2^20 needs 21 bits), 4 of pixel.
    let one = raw(1, MAX_TOKEN as u32, |_| WHITE);
    assert_eq!(pack(&one).expect("packs").len(), 16 + 8);
    assert_eq!(unpack(&pack(&one).expect("packs")).as_deref(), Some(&one[..]));
    // One more: a second token of one pixel (1 + 1 + 4 bytes), which is not a run of four but is the whole of what is left.
    let more = raw(1, MAX_TOKEN as u32 + 1, |_| WHITE);
    let packed = pack(&more).expect("packs");
    assert_eq!(packed.len(), 16 + 8 + 6);
    assert_eq!(unpack(&packed).as_deref(), Some(&more[..]));
    // A literal is cut at the limit too: no run of four anywhere in it.
    let literal = raw(1, 2 * MAX_TOKEN as u32 + 1, |n| [n as u8, (n >> 8) as u8, (n >> 16) as u8, 255]);
    let packed = pack(&literal).expect("packs");
    assert_eq!(packed.len(), literal.len() + 4 + 4 + 2, "three tokens: two at the limit, 4 bytes each, and one of one pixel, 2");
    assert_eq!(unpack(&packed).as_deref(), Some(&literal[..]));
}

#[test]
fn the_base64_is_the_standard_one_at_every_length() {
    for length in 0..40_usize {
        let bytes: Vec<u8> = (0..length).map(|n| (n * 37 + 11) as u8).collect();
        let mut text = String::new();
        super::pack::base64(&bytes, &mut text);
        assert_eq!(text, STANDARD.encode(&bytes), "{length} bytes");
    }
}

#[test]
fn a_size_that_does_not_fit_is_not_packed() {
    let good = raw(4, 3, |_| WHITE);
    assert!(pack(&good).is_some());
    for bad in [vec![], good[..15].to_vec(), good[..good.len() - 1].to_vec(), [good.clone(), vec![0]].concat(), raw(0, 3, |_| WHITE), {
        let mut zero = good.clone();
        zero[4..8].copy_from_slice(&0_u32.to_le_bytes());
        zero
    }] {
        assert!(pack(&bad).is_none(), "{} bytes", bad.len());
        assert!(answer(&bad).is_none());
    }
    // A head that says more pixels than there are bytes, however large its numbers.
    let mut huge = good;
    huge[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
    huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(pack(&huge).is_none());
}

#[test]
fn a_damaged_answer_is_refused_and_reads_nothing_outside() {
    let good = pack(&raw(8, 1, |n| if n < 4 { WHITE } else { [1, 2, 3, 4] })).expect("packs");
    assert!(unpack(&good).is_some());
    let head = |tokens: &[u8]| [good[..16].to_vec(), tokens.to_vec()].concat();
    let cases: [(&str, Vec<u8>); 13] = [
        ("empty", vec![]),
        ("no tokens", good[..16].to_vec()),
        ("cut in a run", good[..good.len() - 7].to_vec()),
        ("cut in the last pixel", good[..good.len() - 1].to_vec()),
        ("a byte too many", [good.clone(), vec![0]].concat()),
        ("a kind that is none", head(&[2, 8, 1, 2, 3, 4])),
        ("a length of zero", head(&[1, 0, 1, 2, 3, 4])),
        ("more pixels than the picture has", head(&[1, 9, 1, 2, 3, 4])),
        ("more than the limit", head(&[1, 0x81, 0x80, 0x40, 1, 2, 3, 4])),
        ("a length at the limit that the picture does not have", head(&[1, 0x80, 0x80, 0x40, 1, 2, 3, 4])),
        ("a length that never ends", head(&[1, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 1, 2, 3, 4])),
        ("a literal longer than what is left", head(&[0, 8, 1, 2, 3, 4])),
        ("a run without its pixel", head(&[1, 8, 1, 2])),
    ];
    for (name, bytes) in cases {
        assert!(unpack(&bytes).is_none(), "{name}");
    }
}
