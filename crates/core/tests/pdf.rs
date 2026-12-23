//! The PDF engine against the real pinned library. Every PDF here is built from invented bytes.
use harvest_core::pdf::{Engine, EngineError, PdfError};
use std::path::{Path, PathBuf};

const FETCH: &str = "tools/fetch_pdfium.py";

fn library() -> PathBuf {
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from).unwrap_or_else(|| {
        let (target, name) = if cfg!(windows) {
            ("x86_64-pc-windows-msvc", "pdfium.dll")
        } else {
            ("aarch64-apple-darwin", "libpdfium.dylib")
        };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    });
    assert!(path.is_file(), "PDFium is missing; run: python3 {FETCH}");
    path
}

fn engine() -> Engine {
    let loaded = Engine::load(&library());
    assert!(loaded.is_ok(), "load: {loaded:?}");
    loaded.unwrap()
}

/// A PDF with this many empty pages; `trailer` adds entries to the trailer dictionary.
fn pdf(pages: usize, trailer: &str) -> Vec<u8> {
    let kids: String = (0..pages).map(|n| format!("{} 0 R ", n + 3)).collect();
    let mut objects = vec![
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        format!("<</Type/Pages/Kids[{kids}]/Count {pages}>>"),
    ];
    objects.extend((0..pages).map(|_| "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]>>".to_owned()));
    let mut out = "%PDF-1.4\n".to_owned();
    let mut offsets = String::new();
    for (n, object) in objects.iter().enumerate() {
        offsets += &format!("{:010} 00000 n \n", out.len());
        out += &format!("{} 0 obj\n{object}\nendobj\n", n + 1);
    }
    let start = out.len();
    let size = objects.len() + 1;
    out += &format!("xref\n0 {size}\n0000000000 65535 f \n{offsets}");
    out += &format!("trailer\n<</Size {size}/Root 1 0 R{trailer}>>\nstartxref\n{start}\n%%EOF\n");
    out.into_bytes()
}

fn locked() -> Vec<u8> {
    let key = "A".repeat(32);
    pdf(1, &format!("/Encrypt <</Filter/Standard/V 1/R 2/Length 40/P -4/O({key})/U({key})>>"))
}

#[test]
fn opens_a_tiny_pdf() {
    assert_eq!(engine().page_count(&pdf(1, "")), Ok(1));
}

#[test]
fn altered_library_is_never_loaded() {
    // The good library first: a handle that already exists must not excuse a bad file.
    let loaded = Engine::load(&library()).map(|_| ());
    let folder = tempfile::tempdir().unwrap();
    let copy = folder.path().join("altered");
    let mut bytes = std::fs::read(library()).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(&copy, bytes).unwrap();
    let altered = Engine::load(&copy).map(|_| ());
    assert_eq!(altered, Err(EngineError::WrongHash));
    assert_eq!(loaded, Ok(()));
    assert_eq!(EngineError::WrongHash.to_string(), "the PDF library does not match the pinned hash");
}

#[test]
fn missing_library_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let missing = Engine::load(&folder.path().join("nothing-here")).map(|_| ());
    assert_eq!(missing, Err(EngineError::Missing));
    assert!(EngineError::Missing.to_string().contains(FETCH), "{}", EngineError::Missing);
    assert_eq!(Engine::load(Path::new("")).map(|_| ()), Err(EngineError::Missing));
}

#[test]
fn relative_path_loads_the_file_that_was_hashed() {
    const CHILD: &str = "HARVEST_RELATIVE_CHILD";
    // The child is a fresh process, so this is the first load there and the loader really runs.
    if let Some(name) = std::env::var_os(CHILD) {
        let loaded = Engine::load(Path::new(&name));
        assert!(loaded.is_ok(), "load: {loaded:?}");
        assert_eq!(loaded.unwrap().page_count(&pdf(1, "")), Ok(1));
        return;
    }
    let library = std::path::absolute(library()).unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "relative_path_loads_the_file_that_was_hashed", "--nocapture"])
        .current_dir(library.parent().unwrap())
        .env(CHILD, library.file_name().unwrap())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&child.stdout);
    assert!(child.status.success() && said.contains("1 passed"), "{said}{}", String::from_utf8_lossy(&child.stderr));
}

#[test]
fn two_threads_read_at_once() {
    let files = [pdf(1, ""), pdf(3, ""), locked(), b"not a pdf".to_vec()];
    let expected = [Ok(1), Ok(3), Err(PdfError::Locked), Err(PdfError::Damaged)];
    let engine = engine();
    let alone: Vec<_> = files.iter().map(|f| engine.page_count(f)).collect();
    assert_eq!(alone, expected);
    let together = |()| {
        let engine = self::engine();
        for _ in 0..50 {
            for (file, one) in files.iter().zip(&alone) {
                assert_eq!(engine.page_count(file), *one);
            }
        }
    };
    std::thread::scope(|s| {
        s.spawn(|| together(()));
        s.spawn(|| together(()));
    });
}

#[test]
fn damaged_locked_and_oversized_files_are_refused() {
    let engine = engine();
    assert_eq!(engine.page_count(&pdf(1, "")[..100]), Err(PdfError::Damaged));
    assert_eq!(engine.page_count(&[]), Err(PdfError::Damaged));
    assert_eq!(engine.page_count(&locked()), Err(PdfError::Locked));
    assert_eq!(engine.page_count(&pdf(500, "")), Ok(500));
    assert_eq!(engine.page_count(&pdf(501, "")), Err(PdfError::TooLarge));
    assert_eq!(PdfError::Damaged.to_string(), "the PDF is damaged or not a PDF");
    assert_eq!(PdfError::Locked.to_string(), "the PDF is locked with a password");
    assert_eq!(PdfError::TooLarge.to_string(), "the PDF has too many pages or characters");
}

/// One 612 by 792 page holding `content`, with `/F` as Helvetica and `/X` as a form holding `form`.
fn page_with(content: &str, form: &str, matrix: &str) -> Vec<u8> {
    let resources = "/Resources<</Font<</F 5 0 R>>/XObject<</X 6 0 R>>>>";
    let objects = [
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_owned(),
        format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]{resources}/Contents 4 0 R>>"),
        format!("<</Length {}>>\nstream\n{content}\nendstream", content.len()),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".to_owned(),
        format!(
            "<</Type/XObject/Subtype/Form/BBox[0 0 612 792]/Matrix[{matrix}]/Resources<</Font<</F 5 0 R>>>>\
             /Length {}>>\nstream\n{form}\nendstream",
            form.len()
        ),
    ];
    let mut out = "%PDF-1.4\n".to_owned();
    let mut offsets = String::new();
    for (n, object) in objects.iter().enumerate() {
        offsets += &format!("{:010} 00000 n \n", out.len());
        out += &format!("{} 0 obj\n{object}\nendobj\n", n + 1);
    }
    let start = out.len();
    out += &format!("xref\n0 7\n0000000000 65535 f \n{offsets}trailer\n<</Size 7/Root 1 0 R>>\nstartxref\n{start}\n%%EOF\n");
    out.into_bytes()
}

fn text(x: i32, y: i32, said: &str) -> String {
    format!("BT /F 10 Tf {x} {y} Td ({said}) Tj ET\n")
}

fn visible(pdf: &[u8]) -> Result<String, PdfError> {
    let pages = engine().pages(pdf)?;
    Ok(pages.iter().flat_map(|p| &p.glyphs).map(|g| g.ch).filter(|c| !c.is_whitespace()).collect())
}

/// Paints an image `w` by `h` with its lower left corner at `x y`.
fn image(x: i32, y: i32, w: i32, h: i32) -> String {
    format!("q {w} 0 0 {h} {x} {y} cm BI /W 1 /H 1 /CS /G /BPC 8 ID Z EI Q\n")
}

#[test]
fn characters_have_boxes_on_the_page_as_shown() {
    let pages = engine().pages(&page_with(&text(100, 700, "A"), "", "1 0 0 1 0 0")).unwrap();
    assert_eq!((pages.len(), pages[0].number, pages[0].width, pages[0].height), (1, 1, 61_200, 79_200));
    let a = pages[0].glyphs[0];
    assert!(a.ch == 'A' && a.upright && a.region.page == 1);
    assert!((a.region.left - 10_000).abs() < 100 && (a.baseline - 9_200).abs() < 100);
    assert!(a.region.top < a.baseline && a.region.bottom >= a.baseline);
}

#[test]
fn text_under_an_image_is_hidden_even_inside_a_form() {
    let under = |content: String, form: &str, matrix: &str| visible(&page_with(&content, form, matrix));
    let (a, b) = (text(100, 700, "A"), text(100, 100, "B"));
    // Painted after the text: hidden. Painted before it: not.
    assert_eq!(under(format!("{a}{b}{}", image(90, 690, 40, 30)), "", "1 0 0 1 0 0"), Ok("B".into()));
    assert_eq!(under(format!("{}{a}{b}", image(90, 690, 40, 30)), "", "1 0 0 1 0 0"), Ok("AB".into()));
    // Text in a form, then an image over it.
    assert_eq!(under(format!("/X Do {b}{}", image(90, 690, 40, 30)), &a, "1 0 0 1 0 0"), Ok("B".into()));
    // An image in a form, moved over the text by the form's matrix.
    assert_eq!(under(format!("{a}{b}/X Do"), &image(0, 0, 40, 30), "1 0 0 1 90 690"), Ok("B".into()));
    assert_eq!(under(format!("{a}{b}/X Do"), &image(90, 690, 40, 30), "1 0 0 1 200 0"), Ok("AB".into()));
    // Nothing left to see. Words without a number are an empty page; a number is another program's OCR.
    let all = image(0, 0, 612, 792);
    assert_eq!(under(format!("{a}{all}"), "", "1 0 0 1 0 0"), Err(PdfError::NoText));
    let digit = text(100, 500, "7");
    assert_eq!(under(format!("{a}{digit}{all}"), "", "1 0 0 1 0 0"), Err(PdfError::HiddenText));
    // With something else to see, the hidden number is only dropped.
    assert_eq!(under(format!("{digit}{all}{b}"), "", "1 0 0 1 0 0"), Ok("B".into()));
}

#[test]
fn unmapped_character_is_not_guessed() {
    let pdf = page_with(&text(100, 700, "A"), "", "1 0 0 1 0 0");
    let found = String::from_utf8(pdf).unwrap();
    // Same length, so no offset moves: code 65 is given a name with no Unicode mapping.
    let odd = found.replace(
        "/BaseFont/Helvetica>>",
        "/BaseFont/Helvetica/Encoding<</Differences[65/g45x]>>>>",
    );
    assert_eq!(visible(odd.as_bytes()), Ok("\u{FFFD}".into()));
}

#[test]
fn a_page_with_no_text_or_too_much_is_refused() {
    let engine = engine();
    assert_eq!(engine.pages(&pdf(1, "")).map(|_| ()), Err(PdfError::NoText));
    assert_eq!(engine.pages(&pdf(501, "")).map(|_| ()), Err(PdfError::TooLarge));
    assert_eq!(engine.pages(b"not a pdf").map(|_| ()), Err(PdfError::Damaged));
    assert_eq!(engine.pages(&locked()).map(|_| ()), Err(PdfError::Locked));
    // 2,000 characters drawn 1,001 times, each time a little lower.
    let line = text(10, 0, &"ab".repeat(1_000));
    let many: String = (0..1_001).map(|n| format!("q 1 0 0 1 0 {} cm /X Do Q\n", 780.0 - 0.7 * f64::from(n))).collect();
    assert_eq!(engine.pages(&page_with(&many, &line, "0.1 0 0 0.1 0 0")).map(|_| ()), Err(PdfError::TooLarge));
    for error in [PdfError::NoText, PdfError::HiddenText] {
        assert!(!error.to_string().is_empty());
    }
}

#[test]
fn a_character_box_out_of_range_is_damaged() {
    let engine = engine();
    for content in ["BT /F 30000000 Tf 10 10 Td (A) Tj ET\n", "BT /F 10 Tf 3000000 700 Td (A) Tj ET\n"] {
        let pdf = page_with(&format!("{content}{}", text(100, 700, "B")), "", "1 0 0 1 0 0");
        assert_eq!(engine.pages(&pdf).map(|_| ()), Err(PdfError::Damaged), "{content}");
    }
}

/// The painting order is found in one pass. Looking through the page once for each of its text
/// objects took minutes here.
#[test]
fn many_text_objects_beside_an_image_are_read_in_one_pass() {
    let engine = engine();
    let many: String = (0..30_000).map(|n| text(10 + (n % 190) * 3, 760 - (n / 190) * 4, "1")).collect();
    let pdf = page_with(&format!("{}{many}", image(580, 770, 10, 10)), "", "1 0 0 1 0 0");
    let started = std::time::Instant::now();
    let pages = engine.pages(&pdf).unwrap();
    assert!(!pages[0].glyphs.is_empty());
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
}

/// Each use of a form is painted at its own step, and an image between two covers only the first.
#[test]
fn a_form_used_twice_is_covered_only_where_the_image_is_painted_after_it() {
    // The same form at two places (at one place PDFium keeps only the first as text), one image over
    // both, painted between the two.
    let content = format!("/X Do\n{}q 1 0 0 1 200 0 cm /X Do Q", image(90, 690, 300, 30));
    let pages = engine().pages(&page_with(&content, &text(100, 700, "A"), "1 0 0 1 0 0")).unwrap();
    let left: Vec<i32> = pages[0].glyphs.iter().filter(|g| g.ch == 'A').map(|g| g.region.left / 1_000).collect();
    assert_eq!(left, [30]);
}

#[test]
fn too_many_images_for_the_characters_is_too_large() {
    let images = image(0, 0, 1, 1).repeat(1_700);
    let many: String = (0..30_000).map(|n| text(10 + (n % 190) * 3, 760 - (n / 190) * 4, "1")).collect();
    let got = engine().pages(&page_with(&format!("{many}{images}"), "", "1 0 0 1 0 0"));
    assert_eq!(got.map(|_| ()), Err(PdfError::TooLarge));
}
