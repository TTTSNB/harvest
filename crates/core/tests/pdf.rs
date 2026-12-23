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
    assert_eq!(PdfError::TooLarge.to_string(), "the PDF has too many pages");
}
