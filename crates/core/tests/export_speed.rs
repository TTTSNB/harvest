//! W3-export task A11: how long he waits for the export of one year, and how much memory it takes
//! on top of what the open app has. 12,000 invented payments in one year, filed nine in ten, and 600
//! papers of 600 MB together (one of them 20 MB). Every value is invented. Run in release:
//! `cargo test --release -p harvest-core --test export_speed -- --ignored --nocapture --test-threads=1`
//!
//! At this stage the test measures and reports; from task B7 on a missed budget stops the work, and
//! the lines say `OVER` for it. The budgets are those of the plan's section on speed, for the hosted
//! Windows runner; a figure of another machine is not recorded in `docs/measurements/export.md`.
//! What is not here: `export_look` of the app also asks the disk for the earlier exports' files, and
//! the first step of a click commits the numbers of new papers; both are the app's and the records'.
mod common;
use common::*;
use harvest_core::{
    docs::DocError,
    export::{
        open::open_items,
        packet::write,
        seen, workbook, Asked, ExportError, Layout, Mark, Papers,
    },
    file::ledger::Books,
    model::{ids::*, *},
    read::Reading,
};
use sha2::{Digest, Sha256};
use std::{
    alloc::{GlobalAlloc, Layout as MemLayout, System},
    cell::Cell,
    collections::BTreeSet,
    io::{Read, Seek, SeekFrom, Write},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    time::{Duration, Instant},
};

// ---- the heap, counted only while a figure of memory is taken, so that no time is spent on it ----

struct Counting;
static COUNTING: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grow(n: usize) {
    let now = LIVE.fetch_add(n, Ordering::Relaxed) + n;
    PEAK.fetch_max(now, Ordering::Relaxed);
}
fn shrink(n: usize) {
    // A block that was made before the counting began may be given back during it.
    let _ = LIVE.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |live| Some(live.saturating_sub(n)));
}

// SAFETY: every call goes to the system allocator unchanged; only counters move.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: MemLayout) -> *mut u8 {
        let p = System.alloc(l);
        if !p.is_null() && COUNTING.load(Ordering::Relaxed) {
            grow(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: MemLayout) -> *mut u8 {
        let p = System.alloc_zeroed(l);
        if !p.is_null() && COUNTING.load(Ordering::Relaxed) {
            grow(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: MemLayout) {
        System.dealloc(p, l);
        if COUNTING.load(Ordering::Relaxed) {
            shrink(l.size());
        }
    }
    unsafe fn realloc(&self, p: *mut u8, l: MemLayout, new: usize) -> *mut u8 {
        let q = System.realloc(p, l, new);
        if !q.is_null() && COUNTING.load(Ordering::Relaxed) {
            shrink(l.size());
            grow(new);
        }
        q
    }
}
#[global_allocator]
static ALLOC: Counting = Counting;

/// The most the heap held above what it held when `call` began.
fn above<T>(call: impl FnOnce() -> T) -> (T, usize) {
    LIVE.store(0, Ordering::Relaxed);
    PEAK.store(0, Ordering::Relaxed);
    COUNTING.store(true, Ordering::SeqCst);
    let out = call();
    COUNTING.store(false, Ordering::SeqCst);
    (out, PEAK.load(Ordering::Relaxed))
}

// ---- the papers: 600, one of 20 MB, the rest of 0.968 MB, 599.8 MB together ----

const PAPERS: usize = 600;
const BIG: usize = 20_000_000;
const SMALL: usize = 968_000;
const CARDS: usize = 8;
const MONTHS: usize = 12;
/// 8 cards, 12 statements each, 125 lines on each: 12,000 payments of 2025.
const LINES: usize = 125;
const YEAR: i32 = 2025;
const TODAY: Day = (2026, 3, 1);

fn size_of(n: usize) -> usize {
    if n == 0 {
        BIG
    } else {
        SMALL
    }
}

/// The bytes of paper `n`: the same ones every time, and none that compress.
fn bytes_of(n: usize) -> Vec<u8> {
    let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ ((n as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
    let mut out = Vec::with_capacity(size_of(n));
    while out.len() < size_of(n) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.extend_from_slice(&x.to_le_bytes());
    }
    out.truncate(size_of(n));
    out
}

fn sha_of(n: usize) -> [u8; 32] {
    Sha256::digest(bytes_of(n)).into()
}

struct Shelf(Vec<(DocumentId, usize)>);

impl Papers for Shelf {
    fn get(&self, d: &DocumentId) -> Result<Vec<u8>, DocError> {
        self.0.iter().find(|(id, _)| id == d).map(|(_, n)| bytes_of(*n)).ok_or(DocError::Missing)
    }
}

// ---- the house ----

fn lines(card: usize, month: usize) -> Vec<Ln> {
    (0..LINES)
        .map(|i| {
            let cents = if i % 10 == 0 { [999, 1_599, 4_900][i / 10 % 3] } else { 100 + ((card * 977 + month * 131 + i * 37) % 4_000) as i64 };
            let mut line = on(cents, (YEAR, 1 + month as u8, 1 + (i % 19) as u8));
            line.description = vec![format!("INVENTED MERCHANT {i}"), "SPRINGFIELD".into()];
            line.reference = (i % 2 == 1).then(|| format!("{card:02}{month:05}{i:05}"));
            line
        })
        .collect()
}

fn statement(card: usize, month: usize) -> Reading {
    let m = month as u8 + 1;
    let opening = if m == 1 { (YEAR - 1, 12, 20) } else { (YEAR, m - 1, 20) };
    common::card(&format!("{}", 1111 * (card + 1)), Some(opening), (YEAR, m, 20), &lines(card, month))
}

fn add_file(w: &mut World, n: usize, reading: Option<&Reading>, account: Account) {
    let name = if reading.is_some() { format!("statement-{n}.pdf") } else { format!("scan-{n}.jpg") };
    let file = File { sha256: sha_of(n), name: &name, bytes: size_of(n) as u64, media_type: if reading.is_some() { "application/pdf" } else { "image/jpeg" }, pages: reading.map(|_| 3) };
    let built = match reading {
        Some(reading) => {
            let intake = Intake { file, reading, account, pairs: &[], accepted: None, click: None };
            statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new")
        }
        None => store_change(&w.model, &file, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new"),
    };
    w.commit(built);
}

struct House {
    books: Books,
    shelf: Shelf,
    asked: Asked,
    _dir: tempfile::TempDir,
}

fn house() -> House {
    let mut w = World::new();
    let started = Instant::now();
    let categories: Vec<CategoryId> = (0..12).map(|i| w.category(&format!("Category {i}"), CategoryKind::Expense)).collect();
    let mut docs = Vec::new();
    for card in 0..CARDS {
        for month in 0..MONTHS {
            let n = card * MONTHS + month;
            add_file(&mut w, n, Some(&statement(card, month)), if month == 0 { Account::New } else { Account::ByRule });
            docs.push(n);
        }
    }
    for n in CARDS * MONTHS..PAPERS {
        add_file(&mut w, n, None, Account::ByRule);
        docs.push(n);
    }
    // Both his words about each card, as he gives them, so that no payment waits for them.
    let accounts: BTreeSet<_> = w.rows(YEAR).into_iter().map(|r| r.account).collect();
    for account in accounts {
        w.answer(Decision::Owner(account, Owner { whose: Whose::Own(UsedFor::Both), card: None, since: None }));
    }
    // Nine in ten filed, a third of those personal, every 120th split in two.
    let rows = w.rows(YEAR);
    assert_eq!(rows.len(), CARDS * MONTHS * LINES, "12,000 payments");
    let answers: Vec<Answer> = rows
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 10 != 9)
        .map(|(i, r)| {
            let business = Use::Business(categories[i % categories.len()].clone());
            let cents = r.amount.cents();
            let filing = if i % 120 == 0 {
                Filing::Split(vec![(business, money(cents - cents / 2)), (Use::Personal, money(cents / 2))])
            } else if i % 3 == 0 {
                Filing::Whole(Use::Personal)
            } else {
                Filing::Whole(business)
            };
            let reason = matches!(filing, Filing::Split(_)).then(|| "half was for the house".to_owned());
            Answer { decision: Decision::File(r.id.clone(), filing), reason }
        })
        .collect();
    for click in answers.chunks(60) {
        w.answers(click);
    }
    let ids: Vec<DocumentId> = docs.iter().map(|n| DocumentId::of(&sha_of(*n))).collect();
    let numbers = numbers_change(&w.model, &ids, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new numbers");
    w.commit(numbers);
    let World { dir, model, .. } = w;
    let books = Books::open(model, date(TODAY)).expect("opens");
    println!("built: {} payments, {PAPERS} papers, in {:.0} s", rows.len(), started.elapsed().as_secs_f64());
    let shelf = Shelf(ids.into_iter().zip(docs).collect());
    let asked = Asked { year: YEAR, now: NOW, today: date(TODAY), only_sums: false, mark: Mark { year: YEAR, number: 1, check: 0x9f3a_21c7 }, gone: BTreeSet::new() };
    House { books, shelf, asked, _dir: dir }
}

// ---- the figures ----

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1_000.0
}

/// Runs `call` once to warm, then `runs` times; the 95th percentile (the slowest of ten or fewer).
fn timed(what: &str, runs: usize, mut call: impl FnMut()) -> Duration {
    call();
    let mut times: Vec<Duration> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            call();
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    let p95 = times[(runs * 95).div_ceil(100) - 1];
    println!("{what}: {runs} runs, median {:.1} ms, p95 {:.1} ms, slowest {:.1} ms", ms(times[runs / 2]), ms(p95), ms(times[runs - 1]));
    p95
}

/// One line for the table of `docs/measurements/export.md`.
fn verdict(what: &str, took: Duration, budget: Duration) {
    let word = if took <= budget { "within" } else { "OVER" };
    println!("budget {what}: {:.0} ms of {:.0} ms: {word}", ms(took), ms(budget));
}

fn megabytes(bytes: usize) -> f64 {
    bytes as f64 / 1_048_576.0
}

fn memory_verdict(what: &str, bytes: usize, budget: usize) {
    let word = if bytes <= budget { "within" } else { "OVER" };
    println!("budget {what}: {:.1} MB of {:.1} MB: {word}", megabytes(bytes), megabytes(budget));
}

#[test]
#[ignore = "release only: builds 12,000 payments and writes a packet of 600 MB"]
fn the_export_of_a_year_within_budget() {
    let h = house();
    let books = &h.books;

    // What the screen waits for before it draws: the rows, and what is made of them.
    let rows = books.export_rows(YEAR).expect("rows");
    let in_packet = rows.papers.iter().filter(|p| p.left_out.is_none()).count();
    assert!(in_packet >= PAPERS - 10, "{in_packet} of {PAPERS} papers go into the packet");
    // 100 payments are split in two: a piece for each part.
    assert_eq!(rows.pieces.len(), CARDS * MONTHS * LINES + CARDS * MONTHS * LINES / 120, "a piece for each payment, two for each split");
    let rows_took = timed("export_rows, 12,000 payments", 7, || drop(books.export_rows(YEAR).expect("rows")));
    let look = timed("export_look without the disk: rows, open items, seen, changed", 7, || {
        let rows = books.export_rows(YEAR).expect("rows");
        let _ = (open_items(&rows).len(), seen(&rows).len(), harvest_core::export::changed_since(&rows).expect("changed").len());
    });
    verdict("export_look (records' part)", look, Duration::from_millis(1_500));

    // What the click waits for on the records' thread: the token, the rows again, the plan.
    let plan_alone = timed("plan", 7, || drop(harvest_core::export::plan(&rows, &Layout::Own, &h.asked).expect("a plan")));
    let click = timed("the click's job: rows, seen, rows, plan", 7, || {
        let first = books.export_rows(YEAR).expect("rows");
        let _ = seen(&first);
        let second = books.export_rows(YEAR).expect("rows");
        drop(harvest_core::export::plan(&second, &Layout::Own, &h.asked).expect("a plan"));
    });
    println!("(rows alone {:.1} ms, the plan alone {:.1} ms)", ms(rows_took), ms(plan_alone));
    verdict("the plan on the records' thread", click, Duration::from_millis(1_000));
    let plan = harvest_core::export::plan(&rows, &Layout::Own, &h.asked).expect("a plan");

    // The workbook written, then read back from the disk and proved against the plan.
    let dir = tempfile::tempdir().expect("a folder");
    let book = dir.path().join("book.xlsx");
    let written = timed("workbook written (bytes, file, flushed)", 5, || {
        let bytes = workbook(&plan).expect("a workbook");
        let mut file = std::fs::File::create(&book).expect("a file");
        file.write_all(&bytes).expect("written");
        file.sync_all().expect("flushed");
    });
    verdict("workbook written", written, Duration::from_secs(3));
    let size = std::fs::metadata(&book).expect("there").len();
    let read = timed("workbook read back and proved", 5, || {
        let mut bytes = Vec::new();
        std::fs::File::open(&book).and_then(|mut f| f.read_to_end(&mut bytes)).expect("read");
        harvest_core::export::prove(&plan, &bytes).expect("the workbook is the plan");
    });
    verdict("workbook read back", read, Duration::from_secs(3));
    println!("the workbook is {:.1} MB", size as f64 / 1_048_576.0);

    // The packet: 600 papers, written, flushed and read again by `write` itself.
    let all = BTreeSet::new();
    let (made, took) = {
        let file = tempfile::tempfile().expect("a file");
        let start = Instant::now();
        let made = write(&plan, &all, &h.shelf, file, &|_, _| true).expect("a packet");
        (made, start.elapsed())
    };
    println!("packet written and read back: {} entries, {:.1} MB, {:.1} s", made.entries, made.bytes as f64 / 1_048_576.0, took.as_secs_f64());
    assert!(made.missing.is_empty(), "every paper could be opened");
    assert!(made.bytes > 500_000_000, "the packet holds the papers, {} bytes", made.bytes);
    verdict("packet written and checked", took, Duration::from_secs(60));

    // Stop: from the first "no" to the error, with the file emptied.
    let file = tempfile::tempfile().expect("a file");
    let mut spare = file.try_clone().expect("another handle");
    let said_no: Cell<Option<Instant>> = Cell::new(None);
    let calls = Cell::new(0u32);
    let outcome = write(&plan, &all, &h.shelf, file, &|done, _| {
        calls.set(calls.get() + 1);
        // After a third of the papers.
        if done >= 200 && said_no.get().is_none() {
            said_no.set(Some(Instant::now()));
        }
        said_no.get().is_none()
    });
    let stopped = said_no.get().expect("the packet was long enough to be stopped").elapsed();
    assert_eq!(outcome.expect_err("it was stopped"), ExportError::Stopped);
    assert_eq!(spare.seek(SeekFrom::End(0)).expect("a length"), 0, "a stopped packet leaves no byte");
    println!("stop until stopped: {:.1} ms, said after {} calls", ms(stopped), calls.get());
    verdict("Stop until stopped", stopped, Duration::from_secs(1));

    // Memory above what the open app has: one figure for each of the two parts.
    let (_, book_peak) = above(|| drop(workbook(&plan).expect("a workbook")));
    let bytes = workbook(&plan).expect("a workbook");
    let (_, back_peak) = above(|| harvest_core::export::prove(&plan, &bytes).expect("proved"));
    memory_verdict("memory, workbook written", book_peak, 250 * 1_048_576);
    memory_verdict("memory, workbook read back", back_peak, 250 * 1_048_576);
    let file = tempfile::tempfile().expect("a file");
    let (made, packet_peak) = above(|| write(&plan, &all, &h.shelf, file, &|_, _| true).expect("a packet"));
    assert!(made.missing.is_empty());
    memory_verdict("memory, packet", packet_peak, BIG + 60 * 1_048_576);
}
