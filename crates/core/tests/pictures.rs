//! The picture of a page (`docs/specs/W3-screens.md` section 11), against the real pinned library.
//! Every PDF here is invented.
use harvest_core::pdf::{Engine, Page, PdfError};
use harvest_synth::{committed, make, Made, Plan, Shape, Trait};
use std::{path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};

fn engine() -> Engine {
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from).unwrap_or_else(|| {
        let (target, name) = if cfg!(windows) {
            ("x86_64-pc-windows-msvc", "pdfium.dll")
        } else {
            ("aarch64-apple-darwin", "libpdfium.dylib")
        };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    });
    Engine::load(&path).expect("PDFium is there: python3 tools/fetch_pdfium.py")
}

/// The committed fixtures, and each of their shapes turned and cropped.
fn fixtures() -> Vec<(String, Plan)> {
    let mut all: Vec<(String, Plan)> = committed().into_iter().map(|(name, plan)| (name.to_owned(), plan)).collect();
    for shape in [Shape::TwoDateCard, Shape::OneDateCard, Shape::CardYearReport] {
        for turn in [0, 90, 180, 270] {
            let mut traits = vec![Trait::CropBox];
            if turn > 0 {
                traits.push(Trait::Rotated(turn));
            }
            let plan = Plan { shape, seed: 11, closing: (2025, 6, 20), lines: 9, flaws: vec![], traits };
            all.push((format!("{shape:?} turned {turn}"), plan));
        }
    }
    all
}

struct Picture {
    width: u32,
    height: u32,
    page: (u32, u32),
    rgba: Vec<u8>,
}

impl Picture {
    fn of(answer: &[u8]) -> Picture {
        let number = |at: usize| u32::from_le_bytes(answer[at * 4..at * 4 + 4].try_into().unwrap());
        let picture = Picture { width: number(0), height: number(1), page: (number(2), number(3)), rgba: answer[16..].to_vec() };
        assert_eq!(picture.rgba.len(), picture.width as usize * picture.height as usize * 4);
        assert!(picture.rgba.chunks(4).all(|p| p[3] == 255), "not see-through");
        picture
    }

    /// Whether any pixel of this area, in hundredths of a point, is dark.
    fn dark(&self, [left, top, right, bottom]: [i32; 4]) -> bool {
        let at = |v: i32, pixels: u32, points: u32| (v.max(0) as u64 * u64::from(pixels) / u64::from(points)).min(u64::from(pixels)) as u32;
        let across = at(left, self.width, self.page.0)..at(right, self.width, self.page.0);
        (at(top, self.height, self.page.1)..at(bottom, self.height, self.page.1))
            .any(|y| across.clone().any(|x| self.rgba[(y * self.width + x) as usize * 4] < 128))
    }
}

fn picture(engine: &Engine, pdf: &[u8], page: u32, width: u32) -> Picture {
    Picture::of(&engine.picture(pdf, page, width).expect("draws").expect("a page"))
}

/// All that is read, so that two readings can be compared whole.
fn all_of(pages: &[Page]) -> Vec<String> {
    pages
        .iter()
        .map(|p| {
            let glyphs: Vec<String> =
                p.glyphs.iter().map(|g| format!("{}{:?}{}{}", g.ch, g.region, g.baseline, g.upright)).collect();
            format!("{} {} {} {}", p.number, p.width, p.height, glyphs.join(";"))
        })
        .collect()
}

#[test]
fn a_picture_is_the_page_as_shown() {
    let engine = engine();
    for (name, plan) in fixtures() {
        let Made { pdf, truth } = make(&plan);
        let pages = engine.pages(&pdf).expect("reads");
        for line in &truth.lines {
            let shown = picture(&engine, &pdf, line.cents.page, 612);
            let page = &pages[line.cents.page as usize - 1];
            assert_eq!(shown.page, (page.width as u32, page.height as u32), "{name}");
            let height = (612 * u64::from(shown.page.1) + u64::from(shown.page.0) / 2) / u64::from(shown.page.0);
            assert_eq!((shown.width, u64::from(shown.height)), (612, height), "{name}");
            assert!(shown.dark(line.cents.area), "{name}: nothing at {:?}", line.cents.area);
            let (w, h) = (page.width, page.height);
            for margin in [[0, 0, w, 1_000], [0, h - 1_000, w, h], [0, 0, 1_000, h], [w - 1_000, 0, w, h]] {
                assert!(!shown.dark(margin), "{name}: something in the margin {margin:?}");
            }
        }
    }
}

/// A PDF of these pages; each is its box and what it holds. `trailer` adds to the trailer.
fn pdf(pages: &[(&str, &str)], trailer: &str) -> Vec<u8> {
    let kids: String = (0..pages.len()).map(|n| format!("{} 0 R ", 3 + 2 * n)).collect();
    let mut objects =
        vec!["<</Type/Catalog/Pages 2 0 R>>".to_owned(), format!("<</Type/Pages/Kids[{kids}]/Count {}>>", pages.len())];
    for (n, (media, content)) in pages.iter().enumerate() {
        objects.push(format!("<</Type/Page/Parent 2 0 R/MediaBox[{media}]/Contents {} 0 R>>", 4 + 2 * n));
        objects.push(format!("<</Length {}>>\nstream\n{content}\nendstream", content.len()));
    }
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

#[test]
fn a_hostile_page_gets_a_picture_within_the_limits_or_none() {
    let engine = engine();
    let size = |media: &str, width| {
        let shown = picture(&engine, &pdf(&[(media, "")], ""), 1, width);
        (shown.width, shown.height)
    };
    assert_eq!(size("0 0 14400 14400", u32::MAX), (2_000, 2_000));
    // A tall page: the width goes down, the height stays at its limit.
    assert_eq!(size("0 0 100 800", 1_000), (500, 4_000));
    assert_eq!(size("0 0 3 14400", 2_000), (1, 4_000));
    assert_eq!(size("0 0 14400 3", 2_000), (2_000, 1));
    assert_eq!(size("0 0 612 792", 0), (1, 1));
    assert_eq!(engine.picture(&pdf(&[("0 0 1000000000 1000000000", "")], ""), 1, 100), Err(PdfError::Damaged));

    let one = pdf(&[("0 0 612 792", "")], "");
    for page in [0, 2, u32::MAX] {
        assert_eq!(engine.picture(&one, page, 100), Ok(None), "{page}");
    }
    assert_eq!(engine.picture(&one[..80], 1, 100), Err(PdfError::Damaged));
    assert_eq!(engine.picture(b"", 1, 100), Err(PdfError::Damaged));
    let key = "A".repeat(32);
    let locked = pdf(&[("0 0 612 792", "")], &format!("/Encrypt <</Filter/Standard/V 1/R 2/Length 40/P -4/O({key})/U({key})>>"));
    assert_eq!(engine.picture(&locked, 1, 100), Err(PdfError::Locked));
    assert_eq!(engine.picture(&pdf(&vec![("0 0 9 9", ""); 501], ""), 1, 100), Err(PdfError::TooLarge));
}

#[test]
fn drawing_between_the_pages_of_a_file_changes_nothing_that_is_read() {
    let engine = engine();
    let mut drawn = 0;
    for (name, plan) in fixtures() {
        let made = make(&plan);
        let alone = all_of(&engine.pages(&made.pdf).expect("reads"));
        // The same file and another one, drawn before each page and so also while this one is open.
        let other = pdf(&[("0 0 612 792", "0 0 0 rg 100 100 50 50 re f")], "");
        let between = engine.pages_between(&made.pdf, |read| {
            picture(&engine, &made.pdf, read as u32 + 1, 300);
            picture(&engine, &other, 1, 50);
            drawn += 1;
        });
        assert!(all_of(&between.expect("reads")) == alone, "{name}: the reading changed");
    }
    assert!(drawn > 20, "{drawn}");
}

/// A long statement: many full pages.
fn long() -> Vec<u8> {
    make(&Plan { shape: Shape::TwoDateCard, seed: 9, closing: (2025, 6, 20), lines: 400, flaws: vec![], traits: vec![] }).pdf
}

#[test]
fn a_picture_does_not_wait_for_a_file() {
    let engine = engine();
    let file = long();
    let alone = all_of(&engine.pages(&file).expect("reads"));
    assert!(alone.len() > 3, "{}", alone.len());
    let (held, is_held) = mpsc::channel();
    let (go, gone) = mpsc::channel();
    let (answer, answered) = mpsc::channel();
    std::thread::scope(|scope| {
        let bytes = &file;
        let reader = scope.spawn(move || {
            engine.pages_between(bytes, |read| {
                if read == 2 {
                    held.send(()).unwrap();
                    gone.recv().unwrap();
                }
            })
        });
        is_held.recv_timeout(Duration::from_secs(60)).expect("the reader is between two pages");
        scope.spawn(|| answer.send(engine.picture(&file, 1, 300).map(|p| p.is_some())).unwrap());
        let got = answered.recv_timeout(Duration::from_secs(60));
        go.send(()).unwrap();
        assert_eq!(got, Ok(Ok(true)), "answered before the reader goes on");
        assert!(all_of(&reader.join().unwrap().expect("reads")) == alone);
    });
}

/// Not a budget: what a picture and its wait take on the machine that runs this.
#[test]
fn how_long_a_picture_takes() {
    let engine = engine();
    let mut slowest = Duration::ZERO;
    for (_, plan) in fixtures() {
        let made = make(&plan);
        let pages = engine.page_count(&made.pdf).expect("opens");
        for page in 1..=pages as u32 {
            let before = Instant::now();
            picture(&engine, &made.pdf, page, 2_000);
            slowest = slowest.max(before.elapsed());
        }
    }
    let file = long();
    let (done, mut longest, mut asked) = (std::sync::atomic::AtomicBool::new(false), Duration::ZERO, 0);
    let before = Instant::now();
    engine.pages(&file).expect("reads");
    let reading = before.elapsed();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..3 {
                engine.pages(&file).expect("reads");
            }
            done.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        while !done.load(std::sync::atomic::Ordering::SeqCst) {
            let before = Instant::now();
            picture(&engine, &file, 1, 1_200);
            longest = longest.max(before.elapsed());
            asked += 1;
        }
    });
    let before = Instant::now();
    picture(&engine, &file, 1, 1_200);
    println!(
        "MEASURED slowest fixture page at 2000 wide {slowest:?}; long file read alone {reading:?}; \
         page 1 at 1200 alone {:?}, longest of {asked} while it was read {longest:?}",
        before.elapsed()
    );
}

#[test]
fn the_heading_row_of_an_export_is_found() {
    for (name, plan) in harvest_synth::table::committed_tables() {
        let made = harvest_synth::table::make_table(&plan);
        let rows = harvest_core::table::rows(&made.csv).expect("a table");
        assert!(harvest_core::read::heading_row(&rows).is_some_and(|at| at < 5), "{name}");
    }
    let other = harvest_core::table::rows(b"one,two\n1,2\n").expect("a table");
    assert_eq!(harvest_core::read::heading_row(&other), None);
}
