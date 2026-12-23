//! PDF reading through PDFium. The library is loaded only after its hash matches the pin, and only
//! from the path that was hashed; system folders are never searched.
use pdfium_render::prelude::{Pdfium, PdfiumError, PdfiumInternalError};
use sha2::{Digest, Sha256};
use std::{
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
    #[error("the PDF has too many pages")]
    TooLarge,
}

impl Engine {
    pub fn load(library: &Path) -> Result<Engine, EngineError> {
        load_pinned(library, LOCK, TARGET)
    }

    pub fn page_count(&self, pdf: &[u8]) -> Result<usize, PdfError> {
        let _gate = gate();
        let document = self.pdfium.load_pdf_from_byte_slice(pdf, None).map_err(|e| match e {
            PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => PdfError::Locked,
            _ => PdfError::Damaged,
        })?;
        let pages = document.pages().len();
        if pages > MAX_PAGES {
            return Err(PdfError::TooLarge);
        }
        usize::try_from(pages).map_err(|_| PdfError::Damaged)
    }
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
