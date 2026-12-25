//! The picture of a page as it goes to the page (`page_image`): the bytes of `Engine::picture` (four little-endian
//! numbers, then RGBA row by row) with runs of equal pixels packed, as one base64 string. A statement is mostly white,
//! and a list of millions of numbers is what the web view would otherwise have to parse (`docs/measurements/network.md`).
//!
//! Layout, after the head of 16 bytes as the core makes it: tokens until every pixel is given. A token is a kind
//! (0 = pixels as they are, 1 = one pixel repeated), the number of pixels as an unsigned LEB128 number (1 to
//! `MAX_TOKEN`), and the pixels (4 bytes each; one for a run). The worst case is a picture with no two equal pixels:
//! 1 byte and up to 3 bytes of length for every `MAX_TOKEN` pixels more than the raw picture, then 4 characters for
//! every 3 bytes. The page unpacks it in `pageIpc.ts`; both read `app/src/contract/picture.json`.
/// The head of a picture: width, height, and the page's width and height in hundredths of a point.
const HEAD: usize = 16;
/// The most pixels one token holds. The page refuses a longer one.
pub const MAX_TOKEN: usize = 1 << 20;
/// Equal pixels in a row that are worth a token of their own (a run costs 6 bytes or more, a pixel 4).
const SHORTEST_RUN: usize = 4;

fn number(bytes: &[u8], at: usize) -> u64 {
    bytes.get(at * 4..at * 4 + 4).map_or(0, |b| u64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])))
}

/// How many pixels the head says, if it says a picture and the bytes after it are as many.
fn pixels_of(raw: &[u8]) -> Option<usize> {
    let (width, height) = (number(raw, 0), number(raw, 1));
    let count = width.checked_mul(height).filter(|&c| c > 0)?;
    let bytes = count.checked_mul(4)?.checked_add(HEAD as u64)?;
    (number(raw, 2) > 0 && number(raw, 3) > 0 && bytes == raw.len() as u64).then_some(usize::try_from(count).ok()?)
}

fn length(out: &mut Vec<u8>, mut n: usize) {
    while n >= 0x80 {
        out.push((n & 0x7f) as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

/// Pixels as they are, cut at the limit.
fn literal(out: &mut Vec<u8>, pixels: &[u8]) {
    for part in pixels.chunks(MAX_TOKEN * 4) {
        out.push(0);
        length(out, part.len() / 4);
        out.extend_from_slice(part);
    }
}

/// `raw` packed, or `None` when `raw` is no picture whose head fits its bytes.
#[must_use]
pub fn pack(raw: &[u8]) -> Option<Vec<u8>> {
    let count = pixels_of(raw)?;
    let pixels = &raw[HEAD..];
    let mut out = Vec::with_capacity(HEAD + 64 + pixels.len() / 64);
    out.extend_from_slice(&raw[..HEAD]);
    let (mut start, mut at) = (0, 0);
    while at < count {
        let first = &pixels[at * 4..at * 4 + 4];
        let mut end = at + 1;
        while end < count && pixels[end * 4..end * 4 + 4] == *first {
            end += 1;
        }
        if end - at >= SHORTEST_RUN {
            literal(&mut out, &pixels[start * 4..at * 4]);
            let mut left = end - at;
            while left > 0 {
                let n = left.min(MAX_TOKEN);
                out.push(1);
                length(&mut out, n);
                out.extend_from_slice(first);
                left -= n;
            }
            start = end;
        }
        at = end;
    }
    literal(&mut out, &pixels[start * 4..count * 4]);
    Some(out)
}

/// What goes to the page: `raw` packed as a JSON string (base64 has nothing to escape), or `None`.
#[must_use]
pub fn answer(raw: &[u8]) -> Option<String> {
    let packed = pack(raw)?;
    let mut text = String::with_capacity(packed.len().div_ceil(3) * 4 + 2);
    text.push('"');
    base64(&packed, &mut text);
    text.push('"');
    Some(text)
}

/// Standard base64 with padding (RFC 4648), written by hand: the app has no crate for it outside its tests.
pub(super) fn base64(bytes: &[u8], out: &mut String) {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for part in bytes.chunks(3) {
        let [a, b, c] = [part[0], part.get(1).copied().unwrap_or(0), part.get(2).copied().unwrap_or(0)];
        let group = u32::from(a) << 16 | u32::from(b) << 8 | u32::from(c);
        for (n, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            // A group of one byte has two digits, of two bytes three; the rest is "=".
            out.push(if n <= part.len() { char::from(DIGITS[(group >> shift & 63) as usize]) } else { '=' });
        }
    }
}

/// The reading of the page, for the tests: strict, and never past the ends.
#[cfg(test)]
#[must_use]
pub fn unpack(packed: &[u8]) -> Option<Vec<u8>> {
    let count = {
        let (w, h) = (number(packed, 0), number(packed, 1));
        let count = usize::try_from(w.checked_mul(h).filter(|&c| c > 0 && c <= 1 << 26)?).ok()?;
        (packed.len() >= HEAD && number(packed, 2) > 0 && number(packed, 3) > 0).then_some(count)?
    };
    let mut out = Vec::with_capacity(HEAD + count * 4);
    out.extend_from_slice(&packed[..HEAD]);
    let (mut at, mut done) = (HEAD, 0);
    while done < count {
        let kind = *packed.get(at)?;
        at += 1;
        let (mut n, mut shift) = (0_usize, 0);
        loop {
            let byte = *packed.get(at)?;
            at += 1;
            n += usize::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                break;
            }
            if shift > 28 {
                return None;
            }
        }
        if n == 0 || n > MAX_TOKEN || n > count - done {
            return None;
        }
        match kind {
            0 => {
                out.extend_from_slice(packed.get(at..at + n * 4)?);
                at += n * 4;
            }
            1 => {
                let pixel = packed.get(at..at + 4)?;
                for _ in 0..n {
                    out.extend_from_slice(pixel);
                }
                at += 4;
            }
            _ => return None,
        }
        done += n;
    }
    (at == packed.len()).then_some(out)
}
