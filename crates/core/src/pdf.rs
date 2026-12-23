//! PDF reading through PDFium. The library is loaded only after its hash matches the pin, and only
//! from the path that was hashed; system folders are never searched.
use crate::rows::Region;
use pdfium_render::prelude::{
    PdfColor, PdfDocument, PdfMatrix, PdfPage, PdfPageObject, PdfPageObjectCommon, PdfPageObjectsCommon, PdfPageRenderRotation,
    PdfPageText, PdfPageTextChar, PdfPageTextRenderMode, PdfPoints, Pdfium, PdfiumError, PdfiumInternalError,
};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    path::Path,
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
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

/// PDFium binds once per process, so the first library loaded serves every later engine.
static PDFIUM: OnceLock<Pdfium> = OnceLock::new();
/// Held while loading and for each whole document: PDFium keeps one "last error" for the process,
/// so another thread must not get in between a failed open and reading why it failed.
static GATE: Mutex<()> = Mutex::new(());

fn gate() -> MutexGuard<'static, ()> {
    GATE.lock().unwrap_or_else(PoisonError::into_inner)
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
        let _gate = gate();
        let document = self.open(pdf)?;
        let mut characters = 0;
        let mut pages = Vec::new();
        for (index, page) in document.pages().iter().enumerate() {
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

    /// # Errors
    /// See [`PdfError`].
    pub fn page_count(&self, pdf: &[u8]) -> Result<usize, PdfError> {
        let _gate = gate();
        let document = self.open(pdf)?;
        usize::try_from(document.pages().len()).map_err(damaged)
    }

    /// The caller holds [`gate`].
    fn open<'a>(&self, pdf: &'a [u8]) -> Result<PdfDocument<'a>, PdfError> {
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

fn damaged<E>(_: E) -> PdfError {
    PdfError::Damaged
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
    let _gate = gate();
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

    #[test]
    fn the_real_lock_pins_both_systems() {
        for target in ["x86_64-pc-windows-msvc", "aarch64-apple-darwin"] {
            assert_eq!(pinned_hash(LOCK, target).map(str::len), Ok(64), "{target}");
        }
    }
}
