//! Task 4 of `docs/specs/W3-screens.md`: the picture and the rows, through intake.
use super::{
    engine::{self, Intake},
    engine_tests::{self, engine, open, open_with, put, statement, work},
    fixture::{Held, Home},
    pictures::{cut, picture_answer, rows_answer, No, Rows},
    read::{Pages, Pdfium},
    Books, Desk, Job, Shared,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use harvest_core::pdf::{Page, PdfError};
use serde_json::{json, Value};
use std::{fs, path::Path, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex}, thread::ThreadId, time::Duration};
use tauri::ipc::{InvokeResponseBody, IpcResponse};

/// The id of the stored file of this name, as `documents` gives it.
fn id(intake: &Intake, name: &str) -> String {
    intake.documents().into_iter().find(|d| d.name == name).expect("listed").id
}

/// A home with one statement and one table taken in and read.
fn taken() -> (Home, Arc<Intake>, String, String) {
    let home = Home::new();
    let intake = open(&home);
    put(&home.inbox(), "card.pdf", &statement(1, 3, 5).pdf);
    put(&home.inbox(), "rows.csv", table().as_bytes());
    work(&home, &intake);
    let (pdf, csv) = (id(&intake, "card.pdf"), id(&intake, "rows.csv"));
    (home, intake, pdf, csv)
}

/// Twenty invented rows under their headings, with long numbers here and there.
fn table() -> String {
    let mut out = "Day,Account 123456789012,Amount\n".to_owned();
    for n in 2..=21 {
        out += &format!("2025-03-{n:02},card 1111 2222 3333 4444 ref 98765432,{n}.00\n");
    }
    out
}

fn sealed(home: &Home) -> Vec<std::path::PathBuf> {
    fs::read_dir(engine_tests::records(home).join("documents")).expect("lists").map(|e| e.expect("entry").path()).collect()
}

#[test]
fn a_stored_page_is_drawn_and_what_is_not_there_is_not() {
    let (_home, intake, pdf, csv) = taken();
    let picture = intake.page_image(&pdf, 1, 306).expect("draws");
    assert_eq!(picture[..8], [306u32.to_le_bytes(), 396u32.to_le_bytes()].concat());
    assert_eq!(picture.len(), 16 + 306 * 396 * 4);
    let unnamed = "urn:harvest:document/00";
    let absent = harvest_core::model::ids::DocumentId::of(&[7; 32]);
    for (document, page) in [(pdf.as_str(), 0), (&pdf, 99), (&csv, 1), (unnamed, 1), (absent.as_str(), 1), ("", 1)] {
        assert_eq!(intake.page_image(document, page, 300), Err(No::NotThere), "{page}");
    }
    assert_eq!(intake.table_rows(&pdf, 2), Err(No::NotThere));
    assert_eq!(intake.table_rows(unnamed, 2), Err(No::NotThere));
}

#[test]
fn long_numbers_are_cut() {
    let (_home, intake, _, csv) = taken();
    let rows = intake.table_rows(&csv, 12).expect("rows");
    assert_eq!(rows.head, ["Day", "Account \u{2026}9012", "Amount"]);
    assert_eq!((rows.first, rows.rows.len()), (6, 13));
    assert_eq!(rows.rows[6], ["2025-03-12", "card \u{2026}4444 ref \u{2026}5432", "12.00"]);
    let all = serde_json::to_string(&rows).expect("serialises");
    assert!(!all.contains("3333") && !all.contains("98765432") && !all.contains("12345"), "{all}");
    // At the ends there is less around it; the headings and what is past the end are no rows.
    let first = intake.table_rows(&csv, 2).expect("rows");
    assert_eq!((first.first, first.rows.len()), (2, 7));
    let last = intake.table_rows(&csv, 21).expect("rows");
    assert_eq!((last.first, last.rows.len()), (15, 7));
    for row in [0, 1, 22, u32::MAX] {
        assert_eq!(intake.table_rows(&csv, row), Err(No::NotThere), "{row}");
    }
}

#[test]
fn a_card_number_is_cut_however_it_is_set_apart() {
    let marks = [
        "", " ", "-", "  ", "   ", " - ", ".", "/", "_", "*", "\t", "\u{a0}", "\u{2009}", "\u{202f}", "\u{2010}", "\u{2011}",
        "\u{2013}", "\u{2014}", " \u{2013} ",
    ];
    for mark in marks {
        let number = ["1111", "2222", "3333", "4444"].join(mark);
        assert_eq!(cut(&format!("card {number} paid")), "card \u{2026}4444 paid", "{mark:?}");
    }
    // A tax number is cut as the core cuts it everywhere.
    assert_eq!(cut("W-9 000-12-3456"), "W-9 \u{2026}3456");
    // And here twelve digits in groups of any length, which a name or a text elsewhere keeps.
    assert_eq!(cut("123 456 789 012"), "\u{2026}9012");
    // Digits of another script are digits too.
    let wide: String = "1111222233334444".chars().map(|c| char::from_u32(c as u32 - 0x30 + 0xff10).unwrap()).collect();
    assert_eq!(cut(&wide), format!("\u{2026}{}", &wide[wide.len() - 12..]));
    // Words between numbers, and more than three marks, keep them apart.
    for kept in ["12 of 1234 on 03/20/2025", "2025-03-20 14:05:59", "1234    5678    9012", "1,234,567.89", "03/20/2025"] {
        assert_eq!(cut(kept), kept);
    }
}

#[test]
fn a_cell_keeps_dates_and_amounts_and_is_bounded() {
    let home = Home::new();
    let intake = open(&home);
    let cells = [
        "2025-03-20 14:05:59 UTC", "1234567.89", "123456", "1234567", "12-34-56", "1111-2222-3333-4444 x", "000123456789 9",
        "a 1 2 3 ", "Acct XXXX1234567",
    ];
    let wide = vec!["w"; 100].join(",");
    let text = format!("{}\n{}\n{},{wide}\n", ["h"; 9].join(","), cells.join(","), "y".repeat(5_000));
    put(&home.inbox(), "odd.csv", text.as_bytes());
    work(&home, &intake);
    let odd = id(&intake, "odd.csv");
    let rows = intake.table_rows(&odd, 2).expect("rows").rows;
    assert_eq!(rows[0], [
        "2025-03-20 14:05:59 UTC", "\u{2026}4567.89", "123456", "\u{2026}4567", "12-34-56", "\u{2026}4444 x", "\u{2026}7899",
        "a 1 2 3 ", "Acct XXXX\u{2026}4567",
    ]);
    assert_eq!((rows[1].len(), rows[1][0].len()), (64, 200));
}

#[test]
fn a_file_that_cannot_be_shown_says_why() {
    let (home, intake, pdf, csv) = taken();
    // Stored, but not a PDF inside.
    put(&home.inbox(), "broken.pdf", b"%PDF-1.4 invented and cut short");
    put(&home.inbox(), "bad.csv", b"a,b\n\"never closed\n");
    work(&home, &intake);
    assert_eq!(intake.page_image(&id(&intake, "broken.pdf"), 1, 300), Err(No::DamagedFile));
    assert_eq!(intake.table_rows(&id(&intake, "bad.csv"), 2), Err(No::DamagedFile));
    for file in sealed(&home) {
        let mut bytes = fs::read(&file).expect("reads");
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        fs::write(&file, bytes).expect("writes");
    }
    assert_eq!(intake.page_image(&pdf, 1, 300), Err(No::DamagedFile));
    for file in sealed(&home) {
        fs::remove_file(file).expect("removes");
    }
    assert_eq!(intake.page_image(&pdf, 1, 300), Err(No::DocumentMissing));
    assert_eq!(intake.table_rows(&csv, 2), Err(No::DocumentMissing));
}

/// Draws as told.
struct Draws(Result<Option<Vec<u8>>, PdfError>, bool);
impl Pages for Draws {
    fn pages(&self, _: &[u8]) -> Result<Vec<Page>, PdfError> { Err(PdfError::Damaged) }
    fn picture(&self, _: &[u8], _: u32, _: u32) -> Result<Option<Vec<u8>>, PdfError> {
        assert!(!self.1, "invented");
        self.0.clone()
    }
}

#[test]
fn every_way_a_drawing_ends_has_its_word() {
    let (home, intake, pdf, _) = taken();
    intake.close();
    let with = |pages: Box<dyn Pages + Send + Sync>| open_with(&home, home.shared(), engine::on_disk(), pages);
    for (drawn, said) in [
        (Err(PdfError::Locked), No::Locked),
        (Err(PdfError::TooLarge), No::TooBig),
        (Err(PdfError::Damaged), No::DamagedFile),
        (Ok(None), No::NotThere),
    ] {
        assert_eq!(with(Box::new(Draws(drawn, false))).page_image(&pdf, 1, 300), Err(said));
    }
    assert_eq!(with(Box::new(Draws(Ok(None), true))).page_image(&pdf, 1, 300), Err(No::Fault));
    let none = Pdfium::load(Path::new("nowhere"));
    assert_eq!(none.picture(b"", 1, 1), Err(PdfError::Damaged));
    assert_eq!(with(Box::new(none)).page_image(&pdf, 1, 300), Err(No::PartStopped));
    // A stand-in that only reads draws nothing.
    struct Reads;
    impl Pages for Reads {
        fn pages(&self, _: &[u8]) -> Result<Vec<Page>, PdfError> { Err(PdfError::Damaged) }
    }
    assert_eq!(with(Box::new(Reads)).page_image(&pdf, 1, 300), Err(No::NotThere));
}

#[test]
fn the_file_that_stopped_the_reader_is_not_opened_again() {
    let home = Home::new();
    /// The reader falls over on every file.
    struct Falls;
    impl Pages for Falls {
        fn pages(&self, _: &[u8]) -> Result<Vec<Page>, PdfError> { panic!("invented") }
        fn picture(&self, _: &[u8], _: u32, _: u32) -> Result<Option<Vec<u8>>, PdfError> { panic!("it is not asked") }
    }
    let intake = open_with(&home, home.shared(), engine::on_disk(), Box::new(Falls));
    put(&home.inbox(), "card.pdf", &statement(1, 3, 5).pdf);
    work(&home, &intake);
    assert_eq!(intake.page_image(&id(&intake, "card.pdf"), 1, 300), Err(No::ReaderStopped));
}

/// Records that are closed for an update, or whose thread drops what it is given.
struct Closed(Held, Arc<AtomicBool>, Arc<AtomicBool>);
impl Books for Closed {
    fn run(&self, job: Job) -> bool { !self.2.load(Ordering::SeqCst) && self.0.run(job) }
    fn shut(&self) -> bool { self.1.load(Ordering::SeqCst) }
}

#[test]
fn a_look_while_an_update_has_the_records_is_no_fault() {
    let (home, intake, pdf, csv) = taken();
    intake.close();
    let (shut, gone) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let books = Closed(home.held.clone(), Arc::clone(&shut), Arc::clone(&gone));
    let shared = Shared::new(Arc::clone(&home.docs), Desk::new(Box::new(books)), Box::new(|| 1_900_000_000));
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(engine()));
    gone.store(true, Ordering::SeqCst);
    assert_eq!(intake.page_image(&pdf, 1, 300), Err(No::Fault));
    shut.store(true, Ordering::SeqCst);
    assert_eq!(intake.page_image(&pdf, 1, 300), Err(No::WrongState));
    assert_eq!(intake.table_rows(&csv, 2), Err(No::WrongState));
}

/// The records on a thread of their own, which is held after each job until it is let go.
struct Slow {
    jobs: mpsc::Sender<Job>,
}
impl Books for Slow {
    fn run(&self, job: Job) -> bool { self.jobs.send(job).is_ok() }
}
/// Says which thread drew.
struct Where(harvest_core::pdf::Engine, Arc<Mutex<Option<ThreadId>>>);
impl Pages for Where {
    fn pages(&self, pdf: &[u8]) -> Result<Vec<Page>, PdfError> { self.0.pages(pdf) }
    fn picture(&self, pdf: &[u8], page: u32, width: u32) -> Result<Option<Vec<u8>>, PdfError> {
        *self.1.lock().expect("free") = Some(std::thread::current().id());
        self.0.picture(pdf, page, width)
    }
}

#[test]
fn a_picture_is_not_made_on_the_records_thread() {
    let (home, intake, pdf, _) = taken();
    intake.close();
    let (jobs, queue) = mpsc::channel::<Job>();
    let (release, released) = mpsc::channel::<()>();
    let held = home.held.clone();
    let records = std::thread::spawn(move || {
        for job in queue {
            held.run(job);
            // Busy with something long: what needs this thread waits.
            let _ = released.recv_timeout(Duration::from_secs(120));
        }
    });
    let drew = Arc::new(Mutex::new(None));
    let shared = Shared::new(Arc::clone(&home.docs), Desk::new(Box::new(Slow { jobs })), Box::new(|| 1_900_000_000));
    let pages = Box::new(Where(engine(), Arc::clone(&drew)));
    let intake = Intake::open(Arc::new(shared), &engine_tests::records(&home), home.id, Some(&home.inbox()), pages, engine::on_disk());
    let before = std::time::Instant::now();
    assert!(intake.page_image(&pdf, 1, 300).is_ok());
    assert!(before.elapsed() < Duration::from_secs(60), "the records' thread is still held");
    assert!(drew.lock().expect("free").is_some_and(|t| t != records.thread().id()));
    release.send(()).expect("held");
    drop(intake);
    records.join().expect("ends");
}

#[test]
fn the_answers_are_bytes_or_a_code_and_the_contract_holds() {
    let body = |response: tauri::ipc::Response| response.body().expect("a body");
    // Bytes that are no picture are a fault, never sent as they are; a picture is one JSON string, packed.
    let InvokeResponseBody::Json(fault) = body(picture_answer(Ok(vec![1, 2, 3]))) else { panic!("a code") };
    assert_eq!(fault, r#"{"code":"fault"}"#);
    let one = [1_u32, 1, 100, 100].iter().flat_map(|n| n.to_le_bytes()).chain([9, 8, 7, 255]).collect::<Vec<u8>>();
    let InvokeResponseBody::Json(packed) = body(picture_answer(Ok(one.clone()))) else { panic!("a string") };
    assert_eq!(serde_json::from_str::<String>(&packed).map(|t| STANDARD.decode(t).expect("base64")).expect("one string"), super::pack::pack(&one).expect("packs"));
    let InvokeResponseBody::Json(text) = body(picture_answer(Err(No::DocumentMissing))) else { panic!("a code") };
    assert_eq!(text, r#"{"code":"document_missing"}"#);
    assert_eq!(rows_answer(Err(No::WrongState)), json!({ "code": "wrong_state" }));
    let rows = Rows { head: vec!["Day".to_owned()], first: 2, rows: vec![vec!["x".to_owned()]] };
    assert_eq!(rows_answer(Ok(rows)), json!({ "head": ["Day"], "first": 2, "rows": [["x"]] }));

    // A page of 4 by 3 points with its top left point red.
    let content = "1 0 0 rg 0 2 1 1 re f";
    let objects = [
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_owned(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 4 3]/Contents 4 0 R>>".to_owned(),
        format!("<</Length {}>>\nstream\n{content}\nendstream", content.len()),
    ];
    let mut pdf = "%PDF-1.4\n".to_owned();
    let mut offsets = String::new();
    for (n, object) in objects.iter().enumerate() {
        offsets += &format!("{:010} 00000 n \n", pdf.len());
        pdf += &format!("{} 0 obj\n{object}\nendobj\n", n + 1);
    }
    let start = pdf.len();
    pdf += &format!("xref\n0 5\n0000000000 65535 f \n{offsets}trailer\n<</Size 5/Root 1 0 R>>\nstartxref\n{start}\n%%EOF\n");
    let picture = engine().picture(pdf.as_bytes(), 1, 4).expect("draws").expect("a page");
    let packed_of = |raw: &[u8]| STANDARD.encode(super::pack::pack(raw).expect("packs"));
    let cases: Vec<Value> = super::pack_tests::cases().iter().map(|(name, raw)| json!({ "name": name, "raw": STANDARD.encode(raw), "packed": packed_of(raw) })).collect();
    let made = serde_json::to_string_pretty(&json!({ "base64": STANDARD.encode(&picture), "packed": packed_of(&picture), "cases": cases })).expect("serialises") + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract/picture.json");
    if std::env::var_os("HARVEST_WRITE_CONTRACT").is_some_and(|v| v == "1") {
        fs::write(&path, &made).expect("writes the contract");
    }
    assert_eq!(fs::read_to_string(&path).unwrap_or_default().replace('\r', ""), made, "picture.json differs from what is drawn");
}

/// Both the reading of a file and the drawing of a page go through one PDF library.
struct Together(Arc<harvest_core::pdf::Engine>);
impl Pages for Together {
    fn pages(&self, pdf: &[u8]) -> Result<Vec<Page>, PdfError> { self.0.pages(pdf) }
    fn picture(&self, pdf: &[u8], page: u32, width: u32) -> Result<Option<Vec<u8>>, PdfError> { self.0.picture(pdf, page, width) }
}

/// The picture of a page (W3 "Speed"): 700 ms, and 1.5 s while a file is being read. The width is
/// 1,500, a page 1,000 wide on a display at 150%; the core draws no more than 2,000, which is printed.
#[test]
#[ignore = "a timing: run in release"]
fn a_picture_within_budget() {
    let home = Home::new();
    let library = Arc::new(engine());
    let intake = open_with(&home, home.shared(), engine::on_disk(), Box::new(Together(Arc::clone(&library))));
    put(&home.inbox(), "card.pdf", &statement(1, 3, 40).pdf);
    work(&home, &intake);
    let pdf = id(&intake, "card.pdf");
    let sizes = std::cell::Cell::new(0);
    let p95 = |what: &str, width: u32| {
        let mut times: Vec<Duration> = (0..20)
            .map(|_| {
                let start = std::time::Instant::now();
                // The drawing and the packing, as `page_image` answers: one JSON string for the page, not a code.
                let answer = picture_answer(intake.page_image(&pdf, 1, width));
                let Some(InvokeResponseBody::Json(packed)) = answer.body().ok() else { panic!("a string") };
                assert!(packed.starts_with('"'), "an answer that is a code: {packed}");
                sizes.set(packed.len());
                start.elapsed()
            })
            .collect();
        times.sort_unstable();
        println!("speed: picture of a page, {what}, width {width}, {} characters packed: median {:?}, p95 {:?}, slowest {:?}", sizes.get(), times[10], times[18], times[19]);
        times[18]
    };
    let alone = p95("nothing else going on", 1_500);
    p95("nothing else going on", 2_000);
    // The packing alone, at the widest, and what it makes (the page's reading of the same text is timed by `HARVEST_DUMP_PICTURE`).
    let raw = intake.page_image(&pdf, 1, 2_000).expect("a picture");
    let start = std::time::Instant::now();
    let packed = super::pack::answer(&raw).expect("packs");
    println!("speed: packing a picture of {} bytes at width 2000 took {:?}, {} characters", raw.len(), start.elapsed(), packed.len());
    if let Some(path) = std::env::var_os("HARVEST_DUMP_PICTURE") {
        fs::write(path, &packed).expect("dumps");
    }
    // Another file is read the whole time: the longest statement of the committed set.
    let long = statement(2, 4, 80).pdf;
    let stop = Arc::new(AtomicBool::new(false));
    let reader = {
        let (library, stop) = (Arc::clone(&library), Arc::clone(&stop));
        std::thread::spawn(move || {
            let mut reads = 0u32;
            while !stop.load(Ordering::SeqCst) {
                assert!(library.pages(&long).is_ok());
                reads += 1;
            }
            reads
        })
    };
    let reading = p95("while a file is read", 1_500);
    stop.store(true, Ordering::SeqCst);
    let reads = reader.join().expect("the reader ends");
    println!("speed: {reads} reads of an 80-line statement happened meanwhile");
    assert!(reads > 0, "no file was read meanwhile");
    assert!(alone <= Duration::from_millis(700), "a picture took {alone:?}, budget 700 ms");
    assert!(reading <= Duration::from_millis(1_500), "a picture while reading took {reading:?}, budget 1.5 s");
}
