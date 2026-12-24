//! PDF reading through PDFium. The library is loaded only after its hash matches the pin, and only
//! from the path that was hashed; system folders are never searched.
use crate::rows::Region;
use pdfium_render::prelude::{
    Pixels, PdfBitmap, PdfBitmapFormat, PdfColor, PdfDocument, PdfMatrix, PdfPage, PdfPageObject, PdfPageObjectCommon,
    PdfPageObjectsCommon, PdfPageRenderRotation, PdfPageText, PdfPageTextChar, PdfPageTextRenderMode, PdfPoints,
    PdfRenderConfig, Pdfium, PdfiumError, PdfiumInternalError,
};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    path::Path,
    sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError},
};

const LOCK: &str = include_str!("../pdfium.lock");
const TARGET: &str = if cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")) {
    "x86_64-pc-windows-msvc"
} else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    "aarch64-apple-darwin"
} else {
    "unsupported"
};
const MAX_PAGES: i32 = 500;
const MAX_CHARACTERS: usize = 2_000_000;
/// Forms inside forms beyond this are not walked.
const MAX_DEPTH: usize = 32;
/// Every character of a page is tried against every image on it.
const MAX_COVER_TESTS: usize = 50_000_000;
/// Hundredths of a point. PDF's own largest page is under a fiftieth of this.
const MAX_COORDINATE: f32 = 10_000_000.0;
/// The widest and the tallest picture of a page, in pixels: at most 32 MB of them.
const MAX_WIDTH: u32 = 2_000;
const MAX_HEIGHT: u32 = 4_000;
/// What stands before the pixels of a picture: four numbers.
const PICTURE_HEAD: usize = 16;

/// PDFium binds once per process, so the first library loaded serves every later engine.
static PDFIUM: OnceLock<Pdfium> = OnceLock::new();
/// PDFium is not safe for two threads at once, so every call into it is made while holding this:
/// loading, opening a document together with reading why that failed (PDFium keeps one "last
/// error" for the process), each page, drawing a picture, and closing. Two documents may be open
/// at once, never two calls under way.
static GATE: Gate = Gate::new();

/// Who asks for a step: a picture he is waiting for, or anything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum For {
    Reader,
    Picture,
}

#[derive(Default)]
struct Turns {
    held: bool,
    readers: usize,
    pictures: usize,
    /// A picture has just had its step while a reader waited: the reader is next.
    reader_next: bool,
}

/// Why this cannot deadlock: a step never takes another one, so nobody waits while holding it, and
/// dropping the step lets go of it, after a panic too. Whenever it is free somebody waiting may
/// take it: `reader_next` is set only while a reader waits, and then readers may; else waiting
/// pictures may, and readers once there are none. `pdfium-render` locks around each single call by
/// itself, only ever inside a step here, so the two locks are always taken in the same order.
///
/// Why nobody starves: a waiting picture goes before the reader's next step, but a picture that
/// ends while a reader waits hands the next step to the reader. So while both wait they take
/// turns: a picture waits for the step in hand, never for a file (with other pictures ahead of it,
/// for one reader's step between each), and the reader for one picture between its steps.
struct Gate {
    turns: Mutex<Turns>,
    free: Condvar,
}

impl Gate {
    const fn new() -> Gate {
        Gate { turns: Mutex::new(Turns { held: false, readers: 0, pictures: 0, reader_next: false }), free: Condvar::new() }
    }

    fn turns(&self) -> MutexGuard<'_, Turns> {
        self.turns.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take(&self, who: For) -> Step<'_> {
        let mut turns = self.turns();
        match who {
            For::Reader => turns.readers += 1,
            For::Picture => turns.pictures += 1,
        }
        while turns.held
            || match who {
                For::Reader => turns.pictures > 0 && !turns.reader_next,
                For::Picture => turns.reader_next,
            }
        {
            turns = self.free.wait(turns).unwrap_or_else(PoisonError::into_inner);
        }
        match who {
            For::Reader => {
                turns.readers -= 1;
                turns.reader_next = false;
            }
            For::Picture => turns.pictures -= 1,
        }
        turns.held = true;
        Step { gate: self, who }
    }
}

/// The gate is held for as long as this lives.
struct Step<'a> {
    gate: &'a Gate,
    who: For,
}

impl Drop for Step<'_> {
    fn drop(&mut self) {
        let mut turns = self.gate.turns();
        turns.held = false;
        if self.who == For::Picture && turns.readers > 0 {
            turns.reader_next = true;
        }
        self.gate.free.notify_all();
    }
}

/// A document the reader holds open from one step to the next: it is closed in a step of its own,
/// however it is let go.
struct Held<'a>(Option<PdfDocument<'a>>);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let _step = GATE.take(For::Reader);
        self.0 = None;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Engine {
    pdfium: &'static Pdfium,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("the PDF library is missing; run: python3 tools/fetch_pdfium.py")]
    Missing,
    #[error("the PDF library does not match the pinned hash")]
    WrongHash,
    #[error("no PDF library is pinned for this system")]
    UnsupportedSystem,
    #[error("the PDF library could not be loaded")]
    Load,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PdfError {
    #[error("the PDF is damaged or not a PDF")]
    Damaged,
    #[error("the PDF is locked with a password")]
    Locked,
    #[error("the PDF has too many pages or characters")]
    TooLarge,
    #[error("the PDF has no text")]
    NoText,
    #[error("a page of the PDF has only hidden text")]
    HiddenText,
}

/// One page's characters. Its `Debug` output never shows them.
pub struct Page {
    pub number: u32,
    pub width: i32,
    pub height: i32,
    pub glyphs: Vec<Glyph>,
}

impl std::fmt::Debug for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Page({}, {} characters)", self.number, self.glyphs.len())
    }
}

#[derive(Clone, Copy)]
pub struct Glyph {
    pub ch: char,
    pub region: Region,
    pub baseline: i32,
    pub upright: bool,
}

impl Engine {
    pub fn load(library: &Path) -> Result<Engine, EngineError> {
        load_pinned(library, LOCK, TARGET)
    }

    /// The characters on each page, placed as the page is shown. Hidden characters are left out.
    ///
    /// # Errors
    /// See [`PdfError`]. A page whose only text is hidden refuses the whole file.
    pub fn pages(&self, pdf: &[u8]) -> Result<Vec<Page>, PdfError> {
        self.pages_between(pdf, |_| ())
    }

    /// `pages`, calling `between` before each page, while PDFium is free for others. The number is
    /// that of the pages read so far. For tests.
    ///
    /// # Errors
    /// See [`Engine::pages`].
    #[doc(hidden)]
    pub fn pages_between(&self, pdf: &[u8], mut between: impl FnMut(usize)) -> Result<Vec<Page>, PdfError> {
        let (document, count) = {
            let _step = GATE.take(For::Reader);
            let document = self.open(pdf)?;
            let count = document.pages().len();
            (Held(Some(document)), count)
        };
        let mut characters = 0;
        let mut pages = Vec::new();
        for index in 0..count {
            between(pages.len());
            let _step = GATE.take(For::Reader);
            // A page that will not load ends the file there.
            let Some(Ok(page)) = document.0.as_ref().map(|d| d.pages().get(index)) else { break };
            let shown = Shown::of(&page)?;
            let text = page.text().map_err(damaged)?;
            characters += text.chars().len();
            if characters > MAX_CHARACTERS {
                return Err(PdfError::TooLarge);
            }
            let number = u32::try_from(index + 1).map_err(damaged)?;
            pages.push(read_page(&page, &text, &shown, number)?);
        }
        if pages.iter().all(|p| p.glyphs.iter().all(|g| g.ch.is_whitespace())) {
            return Err(PdfError::NoText);
        }
        Ok(pages)
    }

    /// Page `page`, counted from 1, as it is shown, `width` pixels wide: at most 2,000, and less
    /// where the page would be more than 4,000 high. The answer is the width and height in pixels
    /// and the width and height of the page in hundredths of a point, each a little-endian `u32`,
    /// then the pixels as RGBA, row by row. `None`: there is no such page.
    ///
    /// The document is opened afresh: the reader's copy has had its colours changed in memory. One
    /// step of the gate does it all, so this waits for one page of a file being read, not the file.
    ///
    /// # Errors
    /// See [`PdfError`].
    pub fn picture(&self, pdf: &[u8], page: u32, width: u32) -> Result<Option<Vec<u8>>, PdfError> {
        let _step = GATE.take(For::Picture);
        let document = self.open(pdf)?;
        let Some(index) = i32::try_from(page).ok().and_then(|p| p.checked_sub(1)) else { return Ok(None) };
        if !(0..document.pages().len()).contains(&index) {
            return Ok(None);
        }
        let page = document.pages().get(index).map_err(damaged)?;
        let size = Shown::of(&page)?.size();
        // Settled before anything is allocated.
        let (width, height) = pixels(size, width)?;
        let mut out = vec![0; PICTURE_HEAD + width as usize * height as usize * 4];
        let (head, body) = out.split_at_mut(PICTURE_HEAD);
        let numbers = [width, height, size.0.unsigned_abs(), size.1.unsigned_abs()];
        for (to, number) in head.chunks_mut(4).zip(numbers) {
            to.copy_from_slice(&number.to_le_bytes());
        }
        let (w, h) = (Pixels::try_from(width).map_err(damaged)?, Pixels::try_from(height).map_err(damaged)?);
        // On white, in the order RGBA, with no form field marked: PDFium draws into `out` itself.
        let mut bitmap = PdfBitmap::from_bytes(w, h, PdfBitmapFormat::BGRA, body).map_err(damaged)?;
        page.render_into_bitmap_with_config(&mut bitmap, &PdfRenderConfig::new().set_fixed_size(w, h))
            .map_err(damaged)?;
        drop(bitmap);
        Ok(Some(out))
    }

    /// # Errors
    /// See [`PdfError`].
    pub fn page_count(&self, pdf: &[u8]) -> Result<usize, PdfError> {
        let _step = GATE.take(For::Reader);
        let document = self.open(pdf)?;
        usize::try_from(document.pages().len()).map_err(damaged)
    }

    /// The caller holds a step of the gate.
    fn open<'a>(&self, pdf: &'a [u8]) -> Result<PdfDocument<'a>, PdfError> {
        held();
        let document = self.pdfium.load_pdf_from_byte_slice(pdf, None).map_err(|e| match e {
            PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => PdfError::Locked,
            _ => PdfError::Damaged,
        })?;
        if document.pages().len() > MAX_PAGES {
            return Err(PdfError::TooLarge);
        }
        Ok(document)
    }
}

/// Every call into PDFium is made while somebody holds a step: checked in tests.
fn held() {
    debug_assert!(GATE.turns().held, "PDFium is used outside the gate");
}

fn damaged<E>(_: E) -> PdfError {
    PdfError::Damaged
}

/// The pixels of a picture of a page of `size`, in hundredths of a point, asked `asked` wide.
fn pixels(size: (i32, i32), asked: u32) -> Result<(u32, u32), PdfError> {
    let (Ok(w @ 1..), Ok(h @ 1..)) = (u64::try_from(size.0), u64::try_from(size.1)) else {
        return Err(PdfError::Damaged);
    };
    // `a * b / c`, rounded, at least 1.
    let scaled = |a: u32, b: u64, c: u64| ((u64::from(a) * b + c / 2) / c).max(1);
    let width = asked.clamp(1, MAX_WIDTH);
    let height = scaled(width, h, w);
    let (width, height) = if height > u64::from(MAX_HEIGHT) {
        (scaled(MAX_HEIGHT, w, h), u64::from(MAX_HEIGHT))
    } else {
        (u64::from(width), height)
    };
    Ok((u32::try_from(width).map_err(damaged)?.min(MAX_WIDTH), u32::try_from(height).map_err(damaged)?))
}

/// How a point of PDFium's unrotated user space lands on the page as shown.
struct Shown {
    left: f32,
    bottom: f32,
    right: f32,
    top: f32,
    rotate: u16,
}

impl Shown {
    fn of(page: &PdfPage) -> Result<Shown, PdfError> {
        held();
        let bounds = page.boundaries().bounding().map_err(damaged)?.bounds;
        let rotate = match page.rotation().map_err(damaged)? {
            PdfPageRenderRotation::None => 0,
            PdfPageRenderRotation::Degrees90 => 90,
            PdfPageRenderRotation::Degrees180 => 180,
            PdfPageRenderRotation::Degrees270 => 270,
        };
        let [left, bottom, right, top] =
            [bounds.left().value, bounds.bottom().value, bounds.right().value, bounds.top().value];
        in_range([left, bottom, right, top])?;
        Ok(Shown { left, bottom, right, top, rotate })
    }

    fn point(&self, x: f32, y: f32) -> (i32, i32) {
        let (x, y) = match self.rotate {
            90 => (y - self.bottom, x - self.left),
            180 => (self.right - x, y - self.bottom),
            270 => (self.top - y, self.right - x),
            _ => (x - self.left, self.top - y),
        };
        ((x * 100.0).round() as i32, (y * 100.0).round() as i32)
    }

    /// The box holding both corners, as `[left, top, right, bottom]`.
    fn area(&self, a: (f32, f32), b: (f32, f32)) -> [i32; 4] {
        let (a, b) = (self.point(a.0, a.1), self.point(b.0, b.1));
        [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
    }

    fn size(&self) -> (i32, i32) {
        let [left, top, right, bottom] = self.area((self.left, self.bottom), (self.right, self.top));
        (right - left, bottom - top)
    }
}

/// Refuses a coordinate, in points, that whole hundredths could not hold without saturating or
/// wrapping in the sums made of them. Not a number is refused too.
fn in_range<const N: usize>(points: [f32; N]) -> Result<(), PdfError> {
    if points.iter().all(|p| (p * 100.0).abs() <= MAX_COORDINATE) {
        Ok(())
    } else {
        Err(PdfError::Damaged)
    }
}

/// Where each image is, and at which step of the painting order each character was drawn.
#[derive(Default)]
struct Painted {
    step: usize,
    images: Vec<(usize, [i32; 4])>,
    /// The steps that were text objects. Each such object is given its step as its fill colour, so
    /// that each character says which object drew it: PDFium's copy in memory only, never saved.
    text: HashSet<usize>,
}

impl Painted {
    /// Walks page objects in painting order, going into forms in place. `outer` holds the matrices of
    /// the forms around them, outermost first.
    fn walk<'a>(
        &mut self,
        objects: impl Iterator<Item = PdfPageObject<'a>>,
        outer: &mut Vec<PdfMatrix>,
        shown: &Shown,
    ) -> Result<(), PdfError> {
        for mut object in objects {
            self.step += 1;
            if object.as_text_object().is_some() {
                let [zero, r, g, b] = u32::try_from(self.step).map_err(damaged)?.to_be_bytes();
                if zero != 0 {
                    return Err(PdfError::TooLarge);
                }
                object.set_fill_color(PdfColor::new(r, g, b, 255)).map_err(damaged)?;
                self.text.insert(self.step);
            } else if object.as_image_object().is_some() {
                let bounds = object.bounds().map_err(damaged)?.to_rect();
                let corners = [
                    (bounds.left(), bounds.bottom()),
                    (bounds.right(), bounds.top()),
                    (bounds.left(), bounds.top()),
                    (bounds.right(), bounds.bottom()),
                ];
                let placed = corners.map(|corner| {
                    let (x, y): (PdfPoints, PdfPoints) =
                        outer.iter().rev().fold(corner, |(x, y), matrix| matrix.apply_to_points(x, y));
                    shown.point(x.value, y.value)
                });
                let (xs, ys) = (placed.map(|p| p.0), placed.map(|p| p.1));
                let low = |v: [i32; 4]| v.into_iter().min().unwrap_or(0);
                let high = |v: [i32; 4]| v.into_iter().max().unwrap_or(0);
                self.images.push((self.step, [low(xs), low(ys), high(xs), high(ys)]));
            } else if let Some(form) = object.as_x_object_form_object() {
                if outer.len() < MAX_DEPTH {
                    outer.push(form.matrix().map_err(damaged)?);
                    self.walk(form.iter(), outer, shown)?;
                    outer.pop();
                }
            }
        }
        Ok(())
    }

    /// Whether an image painted after the character covers this point.
    fn covers(&self, c: &PdfPageTextChar, x: i32, y: i32) -> Result<bool, PdfError> {
        if self.images.is_empty() {
            return Ok(false);
        }
        let colour = c.fill_color().map_err(damaged)?;
        let drawn = u32::from_be_bytes([0, colour.red(), colour.green(), colour.blue()]) as usize;
        // A character whose object the walk did not meet could be under any image.
        if !self.text.contains(&drawn) {
            return Err(PdfError::Damaged);
        }
        Ok(self.images.iter().any(|&(step, [l, t, r, b])| step > drawn && x >= l && x <= r && y >= t && y <= b))
    }
}

/// Only a page that holds an image, directly or in a form, needs the walk in painting order.
fn holds_image<'a>(mut objects: impl Iterator<Item = PdfPageObject<'a>>, depth: usize) -> bool {
    objects.any(|object| {
        object.as_image_object().is_some()
            || object
                .as_x_object_form_object()
                .is_some_and(|form| depth < MAX_DEPTH && holds_image(form.iter(), depth + 1))
    })
}

fn character(c: &PdfPageTextChar) -> char {
    // pdfium-render 0.9.8 returns the OPPOSITE of the name: `Ok(false)` means there IS a mapping
    // error. PDFium then guesses, and a guess must never pass for a digit, a minus or a label.
    let guessed = !matches!(c.has_unicode_map_error(), Ok(true));
    match c.unicode_value() {
        _ if guessed => '\u{FFFD}',
        // A hyphen PDFium takes as a line break.
        2 => '-',
        value => char::from_u32(value).unwrap_or('\u{FFFD}'),
    }
}

fn read_page(page: &PdfPage, text: &PdfPageText, shown: &Shown, number: u32) -> Result<Page, PdfError> {
    held();
    let mut painted = Painted::default();
    if holds_image(page.objects().iter(), 0) {
        painted.walk(page.objects().iter(), &mut Vec::new(), shown)?;
    }
    if painted.images.len().saturating_mul(text.chars().len()) > MAX_COVER_TESTS {
        return Err(PdfError::TooLarge);
    }
    let (width, height) = shown.size();
    let mut glyphs = Vec::new();
    let mut hidden = false;
    for c in text.chars().iter() {
        if c.is_generated().map_err(damaged)? {
            continue;
        }
        let bounds = c.loose_bounds().map_err(damaged)?;
        let origin = c.origin().map_err(damaged)?;
        let [low, high] = [(bounds.left(), bounds.bottom()), (bounds.right(), bounds.top())];
        in_range([low.0.value, low.1.value, high.0.value, high.1.value, origin.0.value, origin.1.value])?;
        let [left, top, right, bottom] = shown.area((low.0.value, low.1.value), (high.0.value, high.1.value));
        let baseline = shown.point(origin.0.value, origin.1.value).1;
        let turned = c.angle_degrees().ok().map(|angle| (angle + f32::from(shown.rotate)).rem_euclid(360.0));
        let upright = turned.is_some_and(|angle| !(0.5..=359.5).contains(&angle));
        let ch = character(&c);
        let unpainted = matches!(
            c.render_mode(),
            Ok(PdfPageTextRenderMode::Invisible | PdfPageTextRenderMode::InvisibleClipping)
        );
        let off_page = right <= 0 || bottom <= 0 || left >= width || top >= height;
        if unpainted || off_page || painted.covers(&c, (left + right) / 2, (top + bottom) / 2)? {
            // Hidden words without a number cannot be a line or a total: some statements lay an image
            // over the notes on the back.
            hidden |= ch.is_ascii_digit() || ch == '\u{FFFD}';
            continue;
        }
        let region = Region { page: number, left, top, right, bottom };
        glyphs.push(Glyph { ch, region, baseline, upright });
    }
    if hidden && glyphs.iter().all(|g| g.ch.is_whitespace()) {
        return Err(PdfError::HiddenText);
    }
    Ok(Page { number, width, height, glyphs })
}

/// The library hash pinned for `target`. A lock line is: target, URL, archive hash, member, library hash.
fn pinned_hash<'a>(lock: &'a str, target: &str) -> Result<&'a str, EngineError> {
    lock.lines()
        .find_map(|line| match line.split(' ').collect::<Vec<_>>()[..] {
            [name, _, _, _, hash] if name == target => Some(hash),
            _ => None,
        })
        .ok_or(EngineError::UnsupportedSystem)
}

fn load_pinned(library: &Path, lock: &str, target: &str) -> Result<Engine, EngineError> {
    let expected = pinned_hash(lock, target)?;
    let path = std::path::absolute(library).map_err(|_| EngineError::Missing)?;
    let bytes = std::fs::read(&path).map_err(|_| EngineError::Missing)?;
    let found: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if found != expected {
        return Err(EngineError::WrongHash);
    }
    // Windows adds ".dll" to a name without an extension, and would load a file nobody hashed.
    if path.extension().is_none() {
        return Err(EngineError::Load);
    }
    let _step = GATE.take(For::Reader);
    let pdfium = match PDFIUM.get() {
        Some(pdfium) => pdfium,
        None => {
            let bindings = Pdfium::bind_to_library(&path).map_err(|_| EngineError::Load)?;
            PDFIUM.get_or_init(|| Pdfium::new(bindings))
        }
    };
    Ok(Engine { pdfium })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    // No test here may load the real library: the handle is shared by the whole process.
    #[test]
    fn unknown_system_is_refused() {
        let lock = "invented-system url aa member bb\r\n";
        assert_eq!(pinned_hash(lock, "invented-system"), Ok("bb"));
        assert_eq!(pinned_hash(lock, "other-system"), Err(EngineError::UnsupportedSystem));
        assert_eq!(pinned_hash("invented-system too few\n", "invented-system"), Err(EngineError::UnsupportedSystem));
        let refused = load_pinned(Path::new("nowhere"), lock, "other-system").map(|_| ());
        assert_eq!(refused, Err(EngineError::UnsupportedSystem));
    }

    #[test]
    fn file_that_cannot_load_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("not-a-library.dll");
        let bare = folder.path().join("not-a-library");
        std::fs::write(&file, b"just some text").unwrap();
        std::fs::write(&bare, b"just some text").unwrap();
        let hash: String = Sha256::digest(b"just some text").iter().map(|b| format!("{b:02x}")).collect();
        let lock = format!("invented-system url aa member {hash}\n");
        assert_eq!(load_pinned(&file, &lock, "invented-system").map(|_| ()), Err(EngineError::Load));
        assert_eq!(load_pinned(&bare, &lock, "invented-system").map(|_| ()), Err(EngineError::Load));
    }

    /// Waits until this many of each are waiting for the gate.
    fn queued(gate: &Gate, readers: usize, pictures: usize) {
        for _ in 0..10_000 {
            let turns = gate.turns();
            if (turns.readers, turns.pictures) == (readers, pictures) {
                return;
            }
            drop(turns);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("they never queued");
    }

    /// Who got the gate, in order, after `first` had it while the others queued one after another.
    fn order(first: For, others: &[For]) -> Vec<For> {
        let (gate, got) = (Gate::new(), Mutex::new(Vec::new()));
        std::thread::scope(|scope| {
            let step = gate.take(first);
            let (mut readers, mut pictures) = (0, 0);
            for &who in others {
                let (gate, got) = (&gate, &got);
                scope.spawn(move || {
                    let _step = gate.take(who);
                    got.lock().unwrap().push(who);
                });
                match who {
                    For::Reader => readers += 1,
                    For::Picture => pictures += 1,
                }
                queued(gate, readers, pictures);
            }
            drop(step);
        });
        got.into_inner().unwrap()
    }

    #[test]
    fn a_waiting_picture_goes_before_the_reader() {
        use For::{Picture, Reader};
        assert_eq!(order(Reader, &[Reader, Picture]), [Picture, Reader]);
    }

    #[test]
    fn pictures_cannot_starve_the_reader() {
        use For::{Picture, Reader};
        assert_eq!(order(Picture, &[Picture, Picture, Reader]), [Reader, Picture, Picture]);
        assert_eq!(order(Reader, &[Reader, Picture, Picture]), [Picture, Reader, Picture]);
    }

    #[test]
    fn a_step_that_panics_lets_go() {
        let gate = Gate::new();
        let panicked = std::thread::scope(|scope| {
            scope.spawn(|| {
                let _step = gate.take(For::Picture);
                panic!("invented");
            })
            .join()
        });
        assert!(panicked.is_err() && !gate.turns().held);
        drop(gate.take(For::Reader));
    }

    #[test]
    fn a_picture_is_never_larger_than_its_limits() {
        assert_eq!(pixels((61_200, 79_200), 612), Ok((612, 792)));
        assert_eq!(pixels((61_200, 79_200), 0), Ok((1, 1)));
        assert_eq!(pixels((61_200, 79_200), u32::MAX), Ok((2_000, 2_588)));
        // Too tall: the width is lowered.
        assert_eq!(pixels((10_000, 80_000), 1_000), Ok((500, 4_000)));
        assert_eq!(pixels((1, 20_000_000), 2_000), Ok((1, 4_000)));
        assert_eq!(pixels((20_000_000, 1), 2_000), Ok((2_000, 1)));
        for none in [(0, 100), (100, 0), (-1, 100), (100, -1)] {
            assert_eq!(pixels(none, 100), Err(PdfError::Damaged), "{none:?}");
        }
    }

    #[test]
    fn the_real_lock_pins_both_systems() {
        for target in ["x86_64-pc-windows-msvc", "aarch64-apple-darwin"] {
            assert_eq!(pinned_hash(LOCK, target).map(str::len), Ok(64), "{target}");
        }
    }
}
