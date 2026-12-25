//! The complete packet of papers, proved by opening the zip again with the reader (`docs/specs/W3-export.md`
//! section 5, task A7). Every name and byte is invented. Names are judged by what Windows does with them,
//! not by what this Mac would.
use harvest_core::{
    docs::DocError,
    export::{
        packet::{write, write_to, Sink},
        Entry, ExportError, LeftOut, Mark, Packet, Papers, Plan, PlanPaper,
    },
    model::{ids::DocumentId, lit::Time},
};
use sha2::{Digest, Sha256};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, HashSet},
    io::{self, Cursor, Read, Seek, SeekFrom, Write},
    panic::{catch_unwind, AssertUnwindSafe},
};
use zip::ZipArchive;

const MARK: Mark = Mark { year: 2025, number: 3, check: 0x9f3a_21c7 };
/// 2026-02-20 11:14:00 UTC.
const MADE: Time = Time(1_771_586_040);

// ---- what one thread holds, to prove "one paper at a time" ----

struct Counting;
thread_local! {
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}
// SAFETY: every call goes to the system allocator unchanged; only a counter of this thread moves.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = System.alloc(l);
        if !p.is_null() {
            grow(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = System.alloc_zeroed(l);
        if !p.is_null() {
            grow(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l);
        LIVE.with(|c| c.set(c.get().saturating_sub(l.size())));
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = System.realloc(p, l, new);
        if !q.is_null() {
            LIVE.with(|c| c.set(c.get().saturating_sub(l.size())));
            grow(new);
        }
        q
    }
}
fn grow(n: usize) {
    LIVE.with(|c| {
        c.set(c.get() + n);
        PEAK.with(|p| p.set(p.get().max(c.get())));
    });
}
#[global_allocator]
static ALLOC: Counting = Counting;

// ---- the shelf the papers come from ----

fn sha(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}
fn hex(h: &[u8; 32]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}
fn doc(bytes: &[u8]) -> DocumentId {
    DocumentId::of(&sha(bytes))
}

#[derive(Default)]
struct Shelf {
    files: BTreeMap<DocumentId, Vec<u8>>,
    /// What `get` answers instead of the bytes.
    refuse: BTreeMap<DocumentId, DocError>,
    /// Bytes that are not the ones the id says.
    swapped: BTreeMap<DocumentId, Vec<u8>>,
}
impl Papers for Shelf {
    fn get(&self, d: &DocumentId) -> Result<Vec<u8>, DocError> {
        if let Some(e) = self.refuse.get(d) {
            return Err(*e);
        }
        if let Some(b) = self.swapped.get(d) {
            return Ok(b.clone());
        }
        self.files.get(d).cloned().ok_or(DocError::Missing)
    }
}
impl Shelf {
    fn add(&mut self, n: u32, name: &str, folder: &str, media: &str, bytes: &[u8]) -> PlanPaper {
        self.files.insert(doc(bytes), bytes.to_vec());
        paper(doc(bytes), Entry::In(n), name, folder, media)
    }
}

fn paper(document: DocumentId, entry: Entry, name: &str, folder: &str, media: &str) -> PlanPaper {
    PlanPaper {
        document,
        entry,
        name: name.to_owned(),
        named_in_workbook: true,
        media: media.to_owned(),
        what: "Statement".to_owned(),
        account: None,
        first: None,
        last: None,
        payments: 0,
        folder: folder.to_owned(),
    }
}

fn plan(papers: Vec<PlanPaper>) -> Plan {
    Plan { year: 2025, made: MADE, sheets: Vec::new(), papers, open: Vec::new(), figures: Vec::new(), mark: MARK }
}

fn go(plan: &Plan, shelf: &Shelf) -> (Result<Packet, ExportError>, Vec<u8>) {
    go_without(plan, &BTreeSet::new(), shelf)
}
fn go_without(plan: &Plan, leave: &BTreeSet<DocumentId>, shelf: &Shelf) -> (Result<Packet, ExportError>, Vec<u8>) {
    let mut out = Cursor::new(Vec::new());
    let r = write_to(plan, leave, shelf, &mut out, &|_, _| true);
    (r, out.into_inner())
}

/// One paper by one name, written, and the names that came out.
fn names_of(folder: &str, name: &str, media: &str) -> Vec<String> {
    let mut shelf = Shelf::default();
    let p = shelf.add(1, name, folder, media, b"invented bytes");
    paper_names(&plan(vec![p]), &shelf)
}
fn paper_names(plan: &Plan, shelf: &Shelf) -> Vec<String> {
    let (r, bytes) = go(plan, shelf);
    r.unwrap();
    let all = entries(&bytes);
    assert_safe(&all.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>());
    // Between the mark and the index.
    all[1..all.len() - 1].iter().map(|(n, _)| n.clone()).collect()
}

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = ZipArchive::new(Cursor::new(bytes)).expect("the packet opens as a zip");
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut body = Vec::new();
            f.read_to_end(&mut body).unwrap();
            (f.name().unwrap().into_owned(), body)
        })
        .collect()
}
fn opens(bytes: &[u8]) -> bool {
    ZipArchive::new(Cursor::new(bytes)).is_ok()
}
fn index_of(bytes: &[u8]) -> String {
    String::from_utf8(entries(bytes).pop().unwrap().1).unwrap()
}

fn fold(s: &str) -> String {
    s.to_uppercase().to_lowercase()
}
fn units(s: &str) -> usize {
    s.encode_utf16().count()
}
/// The names of devices, as Windows lists them.
fn devices() -> Vec<String> {
    let mut all: Vec<String> = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "CLOCK$"].map(String::from).to_vec();
    for d in ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "\u{b9}", "\u{b2}", "\u{b3}"] {
        all.push(format!("COM{d}"));
        all.push(format!("LPT{d}"));
    }
    all
}
fn device(component: &str) -> bool {
    let base = component.split('.').next().unwrap().trim_end().to_uppercase();
    devices().contains(&base)
}
/// Endings that Windows runs or hides, from its own lists and not from the code.
const RUNS: &[&str] = &[
    "exe", "js", "vbs", "bat", "cmd", "ps1", "hta", "scr", "lnk", "msi", "com", "pif", "jar", "vbe", "jse", "wsf", "wsh", "ws", "reg", "url", "scf", "inf", "cpl",
    "msc", "chm", "hlp", "xll", "iso", "img", "vhd", "vhdx", "gadget", "application", "appref-ms", "settingcontent-ms", "library-ms", "search-ms",
    "searchconnector-ms", "psm1", "psd1", "ps1xml", "psc1", "msix", "msixbundle", "appx", "appxbundle", "appinstaller", "msp", "mst", "sct", "wsc", "shb", "shs",
    "job", "jnlp", "py", "pyw", "diagcab", "website", "ade", "adp", "mde", "accde",
];
/// Office files that can hold a macro: his papers, so they stay as they are.
const MACROS: &[&str] = &["docm", "dotm", "xlsm", "xltm", "xlam", "pptm"];
/// What Windows needs of every name in the packet, whatever it was given.
fn assert_safe(names: &[String]) {
    let mut seen = HashSet::new();
    for n in names {
        assert!(!n.is_empty() && !n.starts_with('/') && !n.contains('\\') && !n.contains(':'), "{n:?}");
        assert!(units(n) <= 120, "{n:?} is longer than 120");
        for c in n.chars() {
            assert!(!c.is_control() && !"<>\"|?*".contains(c), "{n:?} has {c:?}");
            assert!(!matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{061C}' | '\u{feff}' | '\u{ad}' | '\u{2028}' | '\u{2029}'), "{n:?}");
        }
        for part in n.split('/') {
            assert!(!part.is_empty() && part != "." && part != "..", "{n:?}");
            assert!(!part.ends_with(' ') && !part.ends_with('.'), "{n:?} ends badly");
            assert!(!device(part), "{n:?} holds a device name");
        }
        let last = n.rsplit('/').next().unwrap();
        let ending = last.rsplit('.').next().unwrap().to_lowercase();
        assert!(!RUNS.contains(&ending.as_str()), "{n:?} ends in a program");
        assert!(!last.ends_with(['\u{a0}', '\u{3000}']), "{n:?}");
        assert!(seen.insert(fold(n)), "{n:?} is another name's twin when case is the same");
    }
}

// ---- what the packet holds ----

fn some(shelf: &mut Shelf) -> Vec<PlanPaper> {
    vec![
        shelf.add(3, "march.pdf", "Statements/Checking 4417", "application/pdf", b"%PDF invented march"),
        shelf.add(9, "card.pdf", "Statements/Personal only/Card 8820", "application/pdf", b"%PDF invented card"),
        shelf.add(12, "scan0007.jpg", "Not read by HARVEST", "image/jpeg", b"\xff\xd8\xff invented picture"),
    ]
}

#[test]
fn the_bytes_are_his() {
    let mut shelf = Shelf::default();
    let mut papers = Vec::new();
    for i in 0..200u32 {
        let body: Vec<u8> = (0..(50 + i * 13)).map(|k| (k.wrapping_mul(i + 7) % 251) as u8).collect();
        let media = ["application/pdf", "image/jpeg", "text/plain", "text/csv"][(i % 4) as usize];
        papers.push(shelf.add(i + 1, &format!("paper {i}.dat"), &format!("Folder {}", i % 5), media, &body));
    }
    let (r, bytes) = go(&plan(papers.clone()), &shelf);
    let packet = r.unwrap();
    let all = entries(&bytes);
    assert_eq!(packet.entries as usize, all.len());
    assert_eq!(all.len(), 202, "the mark, 200 papers, the index");
    for p in &papers {
        let Entry::In(n) = p.entry else { unreachable!() };
        let tag = format!("/P{n} ");
        let (_, body) = all.iter().find(|(name, _)| name.contains(&tag)).unwrap_or_else(|| panic!("P{n} is not in the packet"));
        assert_eq!(doc(body), p.document, "P{n} came out as other bytes");
    }
}

#[test]
fn the_packet_says_what_it_is() {
    let mut shelf = Shelf::default();
    let papers = some(&mut shelf);
    let (r, bytes) = go(&plan(papers), &shelf);
    let packet = r.unwrap();
    let all = entries(&bytes);
    assert_eq!(all[0].0, "harvest-export.txt");
    assert_eq!(String::from_utf8(all[0].1.clone()).unwrap(), MARK.text());
    assert_eq!(all.last().unwrap().0, "Index of papers.txt");
    assert_eq!(packet.entries, 5);
    assert_eq!(packet.bytes, bytes.len() as u64);
    assert_eq!(packet.hash, sha(&bytes));
    assert!(packet.missing.is_empty());
    let names: Vec<_> = all.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "harvest-export.txt",
            "Statements/Checking 4417/P3 march.pdf",
            "Statements/Personal only/Card 8820/P9 card.pdf",
            "Not read by HARVEST/P12 scan0007.jpg",
            "Index of papers.txt"
        ]
    );
}

#[test]
fn the_index_for_three_papers() {
    let mut shelf = Shelf::default();
    let papers = some(&mut shelf);
    let (r, bytes) = go(&plan(papers.clone()), &shelf);
    r.unwrap();
    let h = |p: &PlanPaper| hex(&sha(&shelf.files[&p.document]));
    let expected = format!(
        "HARVEST export 2025-3, 9f3a21c7\r\n\r\nIndex of papers for 2025\r\n\r\n\
         3 papers are in this packet. Each one is the stored file, byte for byte.\r\n\r\n\
         In this packet:\r\n\
         P3: Statements/Checking 4417/P3 march.pdf, 19 bytes\r\n\
         P9: Statements/Personal only/Card 8820/P9 card.pdf, 18 bytes\r\n\
         P12: Not read by HARVEST/P12 scan0007.jpg, 20 bytes\r\n\r\n\
         For checking, if you ever need it:\r\n\
         SHA-256 of each file, by number.\r\n\
         P3: {}\r\nP9: {}\r\nP12: {}\r\n",
        h(&papers[0]),
        h(&papers[1]),
        h(&papers[2]),
    );
    assert_eq!(index_of(&bytes), expected);
}

#[test]
fn a_lost_paper_is_named_not_fatal() {
    let mut shelf = Shelf::default();
    let mut papers = some(&mut shelf);
    papers.push(shelf.add(13, "gone.pdf", "Statements", "application/pdf", b"%PDF gone"));
    papers.push(shelf.add(14, "broken.pdf", "Statements", "application/pdf", b"%PDF broken"));
    papers.push(shelf.add(15, "wrong.pdf", "Statements", "application/pdf", b"%PDF wrong"));
    papers.push(shelf.add(16, "huge.pdf", "Statements", "application/pdf", b"%PDF huge"));
    papers.push(shelf.add(17, "busy.pdf", "Statements", "application/pdf", b"%PDF busy"));
    shelf.files.remove(&papers[3].document);
    shelf.refuse.insert(papers[4].document.clone(), DocError::Damaged);
    shelf.swapped.insert(papers[5].document.clone(), b"%PDF other bytes".to_vec());
    shelf.refuse.insert(papers[6].document.clone(), DocError::TooBig);
    shelf.refuse.insert(papers[7].document.clone(), DocError::Io);
    let (r, bytes) = go(&plan(papers.clone()), &shelf);
    let packet = r.unwrap();
    assert_eq!(packet.missing, papers[3..].to_vec().iter().map(|p| p.document.clone()).collect::<Vec<_>>());
    let all = entries(&bytes);
    assert_eq!(all.len(), 5, "mark, the three good papers, the index");
    assert!(all.iter().all(|(n, _)| !n.contains("gone") && !n.contains("wrong")), "a paper that does not match is never written");
    let index = index_of(&bytes);
    assert!(index.contains("3 papers are in this packet."), "{index}");
    assert!(index.contains("5 files are not in this packet; the reasons are below."), "{index}");
    for (line, why) in [
        ("P13: \"gone.pdf\". The stored copy could not be opened: it is not there.", ""),
        ("P14: \"broken.pdf\". The stored copy could not be opened: it is damaged.", ""),
        ("P15: \"wrong.pdf\". The stored copy could not be opened: it is not the file that was stored.", ""),
        ("P16: \"huge.pdf\". The stored copy could not be opened: it is too large.", ""),
        ("P17: \"busy.pdf\". The stored copy could not be opened: it could not be read.", ""),
    ] {
        assert!(index.lines().any(|l| l == line), "no line {line:?} in\n{index}{why}");
    }
}

#[test]
fn papers_that_never_go_in_are_listed_with_the_reason() {
    let mut shelf = Shelf::default();
    let mut papers = some(&mut shelf);
    let reasons = [
        (LeftOut::PastWorkbook, "an earlier workbook of yours"),
        (LeftOut::OwnExport, "a file HARVEST made itself"),
        (LeftOut::TakenOut, "You took this paper out."),
        (LeftOut::Replaced, "You replaced this paper"),
        (LeftOut::Gone, "The stored copy could not be found."),
    ];
    for (i, (why, _)) in reasons.iter().enumerate() {
        let n = 20 + i as u32;
        let bytes = format!("never {n}");
        papers.push(paper(doc(bytes.as_bytes()), Entry::Out { why: *why, number: (i % 2 == 0).then_some(n) }, &format!("out {n}.pdf"), "x", "application/pdf"));
    }
    let (r, bytes) = go(&plan(papers), &shelf);
    r.unwrap();
    let index = index_of(&bytes);
    assert_eq!(entries(&bytes).len(), 5, "nothing of them is written");
    assert!(index.contains("5 files are not in this packet; the reasons are below."), "{index}");
    for (i, (_, words)) in reasons.iter().enumerate() {
        let n = 20 + i as u32;
        let who = if i % 2 == 0 { format!("P{n}: ") } else { "A paper without a number: ".to_owned() };
        let line = index.lines().find(|l| l.starts_with(&who) && l.contains(&format!("\"out {n}.pdf\""))).unwrap_or_else(|| panic!("{index}"));
        assert!(line.contains(words), "{line}");
    }
}

#[test]
fn leave_out_is_named_by_number_alone() {
    let mut shelf = Shelf::default();
    let papers = some(&mut shelf);
    let leave: BTreeSet<_> = [papers[1].document.clone()].into();
    let (r, bytes) = go_without(&plan(papers), &leave, &shelf);
    r.unwrap();
    let all = entries(&bytes);
    assert_eq!(all.len(), 4);
    assert!(all.iter().all(|(n, _)| !n.contains("card")));
    let index = index_of(&bytes);
    assert!(index.contains("2 papers are in this packet."), "{index}");
    assert!(index.contains("1 file is not in this packet; the reason is below."), "{index}");
    assert!(index.lines().any(|l| l == "P9: left out, as you chose."), "{index}");
    assert!(!index.contains("card") && !index.contains("Personal only") && !index.contains("8820"), "no name of a left-out paper: {index}");
}

#[test]
fn an_empty_packet_still_has_its_mark_and_index() {
    let (r, bytes) = go(&plan(Vec::new()), &Shelf::default());
    assert_eq!(r.unwrap().entries, 2);
    let all = entries(&bytes);
    assert_eq!(all[0].0, "harvest-export.txt");
    assert!(index_of(&bytes).contains("No paper is in this packet."));
}

#[test]
fn the_index_prints_no_control_character_of_his() {
    let mut shelf = Shelf::default();
    let p = shelf.add(1, "a\u{7}b\nc\u{202E}d.pdf", "x", "application/pdf", b"%PDF");
    let gone = paper(doc(b"gone"), Entry::Out { why: LeftOut::Gone, number: None }, "x\ty\r\nz", "", "text/plain");
    let (r, bytes) = go(&plan(vec![p, gone]), &shelf);
    r.unwrap();
    let index = index_of(&bytes);
    for c in index.chars().filter(|c| c.is_control()) {
        assert!(c == '\r' || c == '\n', "{c:?} in {index}");
    }
    assert_eq!(index.matches("\r\n").count(), index.matches('\n').count(), "line ends are all CRLF");
    assert!(index.contains("\"x_y__z\""), "{index}");
}

// ---- names ----

#[test]
fn a_name_cannot_climb_out() {
    assert_eq!(names_of("../../Windows", "..\\..\\evil.pdf", "application/pdf"), ["_/_/Windows/P1 .._.._evil.pdf"]);
    assert_eq!(names_of("a/../../b", "x.pdf", "application/pdf"), ["a/_/_/b/P1 x.pdf"]);
    assert_eq!(names_of("..", "x.pdf", "application/pdf"), ["_/P1 x.pdf"]);
    assert_eq!(names_of(".", "x.pdf", "application/pdf"), ["_/P1 x.pdf"]);
}

#[test]
fn a_drive_letter_is_no_drive() {
    assert_eq!(names_of("C:\\Users\\x", "D:evil.pdf", "application/pdf"), ["C__Users_x/P1 D_evil.pdf"]);
    assert_eq!(names_of("", "C:", "application/pdf"), ["P1 C_.pdf"]);
    assert_eq!(names_of("c:", "x.pdf", "application/pdf"), ["c_/P1 x.pdf"]);
}

#[test]
fn a_slash_of_either_kind_is_gone() {
    assert_eq!(names_of("", "a/b\\c.pdf", "application/pdf"), ["P1 a_b_c.pdf"]);
    assert_eq!(names_of("a\\b", "x.pdf", "application/pdf"), ["a_b/P1 x.pdf"]);
}

#[test]
fn an_absolute_path_is_made_relative() {
    assert_eq!(names_of("/etc", "/etc/passwd", "application/pdf"), ["etc/P1 _etc_passwd.pdf"]);
    assert_eq!(names_of("\\\\server\\share", "\\\\server\\share\\x.pdf", "application/pdf"), ["__server_share/P1 __server_share_x.pdf"]);
    assert_eq!(names_of("//a///b/", "x.pdf", "application/pdf"), ["a/b/P1 x.pdf"]);
}

#[test]
fn a_device_name_is_made_harmless() {
    assert_eq!(
        names_of("CON/nul.txt/Com1/LPT9 /aux./PRN", "CON", "application/pdf"),
        ["_CON/_nul.txt/_Com1/_LPT9/_aux/_PRN/P1 CON.pdf"]
    );
    assert_eq!(names_of("COM\u{b9}/lpt\u{b2}/CONIN$/conout$/Clock$", "x.pdf", "application/pdf"), ["_COM\u{b9}/_lpt\u{b2}/_CONIN$/_conout$/_Clock$/P1 x.pdf"]);
    // Only the whole word is a device.
    assert_eq!(names_of("CONSOLE/COM0/COM10/LPT/Communal", "x.pdf", "application/pdf"), ["CONSOLE/_COM0/COM10/LPT/Communal/P1 x.pdf"]);
}

#[test]
fn nothing_ends_in_a_dot_or_a_space() {
    assert_eq!(names_of("Old stuff. . /x ", "report. . ", "application/pdf"), ["Old stuff/x/P1 report.pdf"]);
    assert_eq!(names_of("", "scan.pdf. ", "application/pdf"), ["P1 scan.pdf"]);
    assert_eq!(names_of("", "scan.pdf....", "application/pdf"), ["P1 scan.pdf"]);
    assert_eq!(names_of(" . ", "x.pdf", "application/pdf"), ["_/P1 x.pdf"]);
}

#[test]
fn a_program_ending_is_not_hidden_and_not_run() {
    for (name, want) in [
        ("invoice.pdf.exe", "P1 invoice.pdf.exe.txt"),
        ("RUN.EXE", "P1 RUN.EXE.txt"),
        ("x.exe. ", "P1 x.exe.txt"),
        ("x.exe\u{a0}", "P1 x.exe.txt"),
        ("x.exe\u{3000}", "P1 x.exe.txt"),
        ("a.Com", "P1 a.Com.txt"),
        (".exe", "P1 .exe.txt"),
        ("invoice\u{202E}fdp.exe", "P1 invoice_fdp.exe.txt"),
        ("statement.pdf.url", "P1 statement.pdf.url.txt"),
        ("setup.application", "P1 setup.application.txt"),
    ] {
        for media in ["application/pdf", "application/x-unheard-of"] {
            assert_eq!(names_of("", name, media), [want], "{name:?} of {media}");
        }
    }
    // A name that has no ending of a paper gets the one of its type, also when it is made of marks.
    assert_eq!(names_of("", "invoice.pdf \u{202E}", "application/pdf"), ["P1 invoice.pdf _.pdf"]);
    // Every ending of the list, in each case of letters, behind a name that looks like a paper.
    for run in RUNS {
        for ending in [run.to_string(), run.to_uppercase()] {
            assert_eq!(names_of("", &format!("statement.pdf.{ending}"), "application/pdf"), [format!("P1 statement.pdf.{ending}.txt")], "{ending}");
            assert_eq!(names_of("", &format!("x.{ending}"), "application/x-unheard-of"), [format!("P1 x.{ending}.txt")], "{ending}");
        }
    }
    // An ordinary ending stays as it is.
    assert_eq!(names_of("", "notes.TXT", "application/pdf"), ["P1 notes.TXT"]);
}

#[test]
fn a_file_that_can_hold_a_macro_keeps_its_name_and_says_so() {
    for m in MACROS {
        let mut shelf = Shelf::default();
        let p = shelf.add(2, &format!("book.{m}"), "x", "application/octet-stream", b"PK invented book");
        let (r, bytes) = go(&plan(vec![p]), &shelf);
        r.unwrap();
        assert_eq!(entries(&bytes)[1].0, format!("x/P2 book.{m}"));
        let index = index_of(&bytes);
        assert!(index.lines().any(|l| l == format!("P2: x/P2 book.{m}, 16 bytes, can hold a macro")), "{index}");
        assert!(!index.contains("was added"));
    }
}

#[test]
fn the_index_says_when_a_txt_was_added() {
    let mut shelf = Shelf::default();
    let p = shelf.add(1, "run.exe", "x", "application/octet-stream", b"MZ invented");
    let q = shelf.add(2, "plain.pdf", "x", "application/pdf", b"%PDF");
    let (r, bytes) = go(&plan(vec![p, q]), &shelf);
    r.unwrap();
    let index = index_of(&bytes);
    let lines: Vec<_> = index.lines().collect();
    let at = lines.iter().position(|l| *l == "P1: x/P1 run.exe.txt, 11 bytes").unwrap_or_else(|| panic!("{index}"));
    assert_eq!(lines[at + 1], "  \".txt\" was added to the name of this file: Windows would run it as a program. Inside it is unchanged.");
    assert_eq!(lines[at + 2], "P2: x/P2 plain.pdf, 4 bytes", "no line under a paper that kept its name");
}

#[test]
fn a_name_without_an_ending_gets_that_of_its_type() {
    for (media, want) in [
        ("application/pdf", "P1 scan.pdf"),
        ("image/jpeg", "P1 scan.jpg"),
        ("image/png", "P1 scan.png"),
        ("image/gif", "P1 scan.gif"),
        ("image/tiff", "P1 scan.tif"),
        ("image/webp", "P1 scan.webp"),
        ("image/heic", "P1 scan.heic"),
        ("text/plain", "P1 scan.txt"),
        ("text/csv", "P1 scan.csv"),
        ("application/zip", "P1 scan.zip"),
        ("application/msword", "P1 scan.doc"),
        ("application/vnd.ms-excel", "P1 scan.xls"),
        ("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "P1 scan.xlsx"),
        ("application/vnd.openxmlformats-officedocument.wordprocessingml.document", "P1 scan.docx"),
        ("application/x-unheard-of", "P1 scan"),
    ] {
        assert_eq!(names_of("", "scan", media), [want], "{media}");
    }
    // A dot in a name is not an ending: only those of papers are.
    for name in ["Dr.Smith", "Invoice No.A123", "statement.march", "Q1.2025.final"] {
        assert_eq!(names_of("", name, "application/pdf"), [format!("P1 {name}.pdf")], "{name}");
    }
    assert_eq!(names_of("", "x.dat", "application/x-unheard-of"), ["P1 x.dat"]);
    for ending in ["pdf", "jpg", "jpeg", "png", "gif", "tif", "tiff", "webp", "heic", "txt", "csv", "zip", "doc", "docx", "xls", "xlsx", "xlsm", "ppt", "pptx", "rtf", "odt", "ods", "xml", "json", "htm", "html", "eml", "msg", "ofx", "qfx", "qbo"] {
        assert_eq!(names_of("", &format!("x.{ending}"), "image/png"), [format!("P1 x.{ending}")], "{ending}");
    }
    // A date is not an ending.
    assert_eq!(names_of("", "Statement 3.14.2025", "application/pdf"), ["P1 Statement 3.14.2025.pdf"]);
    assert_eq!(names_of("", "v1.2", "application/pdf"), ["P1 v1.2.pdf"]);
    assert_eq!(names_of("", "x.toolongending", "application/pdf"), ["P1 x.toolongending.pdf"]);
    assert_eq!(names_of("", "x.", "application/pdf"), ["P1 x.pdf"]);
}

#[test]
fn what_windows_refuses_in_a_name_becomes_an_underscore() {
    assert_eq!(names_of("", "a<b>c:d\"e|f?g*h\u{7}\n.pdf", "application/pdf"), ["P1 a_b_c_d_e_f_g_h__.pdf"]);
    for c in ['\u{200B}', '\u{200C}', '\u{200D}', '\u{2060}', '\u{feff}', '\u{ad}', '\u{2029}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}', '\u{61C}', '\u{2028}', '\u{85}', '\u{7f}'] {
        assert_eq!(names_of("", &format!("a{c}b.pdf"), "application/pdf"), ["P1 a_b.pdf"], "{c:?}");
    }
}

#[test]
fn a_no_break_space_at_the_end_goes_like_a_space() {
    assert_eq!(names_of("", "scan.pdf\u{a0}", "application/pdf"), ["P1 scan.pdf"]);
    assert_eq!(names_of("", "scan.pdf\u{3000}\u{a0} .", "application/pdf"), ["P1 scan.pdf"]);
    assert_eq!(names_of("folder\u{a0}", "x.pdf", "application/pdf"), ["folder/P1 x.pdf"]);
    // In the middle they are his.
    assert_eq!(names_of("", "a\u{a0}b.pdf", "application/pdf"), ["P1 a\u{a0}b.pdf"]);
}

#[test]
fn con_with_a_space_before_the_dot_is_still_a_device() {
    assert_eq!(names_of("CON .txt/nul .a/COM1  .x", "x.pdf", "application/pdf"), ["_CON .txt/_nul .a/_COM1  .x/P1 x.pdf"]);
    for d in devices() {
        assert_eq!(names_of(&d, "x.pdf", "application/pdf"), [format!("_{d}/P1 x.pdf")], "{d}");
        assert_eq!(names_of(&d.to_lowercase(), "x.pdf", "application/pdf"), [format!("_{}/P1 x.pdf", d.to_lowercase())], "{d}");
    }
}

#[test]
fn letters_of_other_cases_are_one_folder_as_windows_holds_them() {
    let mut shelf = Shelf::default();
    let a = shelf.add(1, "a.pdf", "Straße", "application/pdf", b"%PDF 1");
    let b = shelf.add(2, "b.pdf", "STRASSE", "application/pdf", b"%PDF 2");
    let c = shelf.add(3, "c.pdf", "ΟΔΟΣ", "application/pdf", b"%PDF 3");
    let d = shelf.add(4, "d.pdf", "οδος", "application/pdf", b"%PDF 4");
    let e = shelf.add(5, "e.pdf", "οδοσ", "application/pdf", b"%PDF 5");
    let f = shelf.add(6, "f.pdf", "Übersicht", "application/pdf", b"%PDF 6");
    let g = shelf.add(7, "g.pdf", "ÜBERSICHT", "application/pdf", b"%PDF 7");
    assert_eq!(
        paper_names(&plan(vec![a, b, c, d, e, f, g]), &shelf),
        ["Straße/P1 a.pdf", "Straße/P2 b.pdf", "ΟΔΟΣ/P3 c.pdf", "ΟΔΟΣ/P4 d.pdf", "ΟΔΟΣ/P5 e.pdf", "Übersicht/P6 f.pdf", "Übersicht/P7 g.pdf"]
    );
}

#[test]
fn his_name_stays_as_it_is_otherwise() {
    assert_eq!(names_of("", "stmt 4417-8820 3.pdf", "application/pdf"), ["P1 stmt 4417-8820 3.pdf"]);
    assert_eq!(names_of("Übersicht", "März Übersicht.pdf", "application/pdf"), ["Übersicht/P1 März Übersicht.pdf"]);
    assert_eq!(names_of("", "名前 一覧.pdf", "application/pdf"), ["P1 名前 一覧.pdf"]);
}

#[test]
fn two_files_of_one_name_are_two_files() {
    let mut shelf = Shelf::default();
    let a = shelf.add(1, "statement.pdf", "Statements", "application/pdf", b"%PDF one");
    let b = shelf.add(2, "statement.pdf", "Statements", "application/pdf", b"%PDF two");
    assert_eq!(paper_names(&plan(vec![a, b]), &shelf), ["Statements/P1 statement.pdf", "Statements/P2 statement.pdf"]);
}

#[test]
fn names_that_differ_only_in_case_are_told_apart() {
    let mut shelf = Shelf::default();
    // One number twice cannot happen in a real plan; it is the only way to make a file name twice.
    let a = shelf.add(20, "a.pdf", "Checking", "application/pdf", b"%PDF 1");
    let b = shelf.add(20, "A.PDF", "checking", "application/pdf", b"%PDF 2");
    let c = shelf.add(20, "a.pdf", "CHECKING", "application/pdf", b"%PDF 3");
    let d = shelf.add(20, "a.pdf", "Checking", "application/pdf", b"%PDF 4");
    assert_eq!(
        paper_names(&plan(vec![a, b, c, d]), &shelf),
        [
            "Checking/P20 a.pdf",
            // Windows would put all four into one folder; so does the packet, in the spelling it met first.
            "Checking/P20 A (2).PDF",
            "Checking/P20 a (3).pdf",
            "Checking/P20 a (4).pdf"
        ]
    );
}

#[test]
fn a_folder_cannot_be_the_twin_of_a_file_or_of_the_mark() {
    let mut shelf = Shelf::default();
    let a = shelf.add(21, "x.pdf", "", "application/pdf", b"%PDF 1");
    let b = shelf.add(22, "y.pdf", "p21 x.pdf", "application/pdf", b"%PDF 2");
    let c = shelf.add(23, "z.pdf", "Harvest-Export.TXT/Index of papers.txt", "application/pdf", b"%PDF 3");
    let d = shelf.add(24, "w.pdf", "index OF PAPERS.TXT", "application/pdf", b"%PDF 4");
    assert_eq!(
        paper_names(&plan(vec![a, b, c, d]), &shelf),
        ["P21 x.pdf", "p21 x.pdf (2)/P22 y.pdf", "Harvest-Export.TXT (2)/Index of papers.txt/P23 z.pdf", "index OF PAPERS.TXT (2)/P24 w.pdf"]
    );
}

#[test]
fn a_long_name_is_cut_where_windows_can_unpack_it() {
    // Letters of 4 bytes, 300 of them: the folders are shortened first, his name keeps what is left.
    let name = format!("{}.pdf", "\u{1F600}".repeat(300));
    let folder = format!("{}/{}", "é".repeat(100), "Ö".repeat(100));
    assert_eq!(names_of(&folder, &name, "application/pdf"), [format!("éééé/ÖÖÖÖ/P1 {}.pdf", "\u{1F600}".repeat(51))]);
    // Plain letters: the part before the ending is 80 characters; the folder, to make room, 20.
    let got = names_of(&"f".repeat(60), &format!("{}.pdf", "x".repeat(300)), "application/pdf");
    assert_eq!(got, [format!("{}/P1 {}.pdf", "f".repeat(20), "x".repeat(77))]);
    // Where a folder of 40 leaves room, it stays 40.
    let got = names_of(&"f".repeat(60), "short.pdf", "application/pdf");
    assert_eq!(got, [format!("{}/P1 short.pdf", "f".repeat(40))]);
    // Cut at a dot or a space, the stem does not end in one.
    let got = names_of("", &format!("{} {}", "a".repeat(76), "b".repeat(50)), "application/pdf");
    assert_eq!(got, [format!("P1 {}.pdf", "a".repeat(76))]);
    // Deep folders: shortened to 4 characters each before his name loses one.
    let deep = (0..8).map(|i| format!("{i}{}", "d".repeat(39))).collect::<Vec<_>>().join("/");
    let got = names_of(&deep, "statement.pdf", "application/pdf");
    let short = (0..8).map(|i| format!("{i}ddd")).collect::<Vec<_>>().join("/");
    assert_eq!(got, [format!("{short}/P1 statement.pdf")]);
    // A folder so deep that nothing fits: the paper goes to the top, still with its number.
    let deeper = (0..30).map(|i| format!("folder{i:02}")).collect::<Vec<_>>().join("/");
    assert_eq!(names_of(&deeper, "statement.pdf", "application/pdf"), ["P1 statement.pdf"]);
}

/// 9 (`C:\Users\`) + a user name of 20 + 32 (`\Documents\HARVEST Exports\2025\`) + the folder of the zip
/// (a business name of 20, 48 and 4 for " (2)") + 1 + the path inside the zip: Windows takes 259 (spec 6.1).
fn explorer_path(inner: &str) -> usize {
    9 + 20 + 32 + (20 + 48 + 4) + 1 + units(inner)
}

#[test]
fn the_longest_path_unpacks_into_the_longest_folder_of_the_spec() {
    let mut shelf = Shelf::default();
    let mut papers = Vec::new();
    let folders = [
        "Statements/Checking 4417".to_owned(),
        "S".repeat(100),
        format!("{}/{}/{}", "ß".repeat(60), "\u{1F600}".repeat(60), "x".repeat(60)),
        (0..6).map(|i| format!("{i}{}", "é".repeat(50))).collect::<Vec<_>>().join("/"),
    ];
    for (i, f) in folders.iter().enumerate() {
        for name in ["x.pdf", "\u{1F600}".repeat(200).as_str(), "n".repeat(200).as_str()] {
            papers.push(shelf.add(papers.len() as u32 + 1, name, f, "application/pdf", format!("{i}{name}").as_bytes()));
        }
    }
    for n in paper_names(&plan(papers), &shelf) {
        assert!(explorer_path(&n) <= 259, "{} units for {n:?}", explorer_path(&n));
    }
    // The inner path itself reaches its limit when his name is long: it is the limit that is kept.
    let got = names_of("Statements/Checking 4417", &"n".repeat(200), "application/pdf");
    // His name is the last to go: the folders are cut first, to 8 characters, and he keeps his 80.
    assert_eq!(got, [format!("Statemen/Checking/P1 {}.pdf", "n".repeat(77))]);
    assert!(explorer_path(&got[0]) <= 259);
}

#[test]
fn a_folder_spelt_longer_than_asked_leaves_his_name_its_room() {
    // A "ß" is "SS" to Windows: the second paper asks for short folders, and gets the first one's longer spelling.
    let mut shelf = Shelf::default();
    let long = |c: &str, n: usize| (0..3).map(|i| format!("{}{i}", c.repeat(n))).collect::<Vec<_>>().join("/");
    let first = shelf.add(1, "a.pdf", &long("SS", 14), "application/pdf", b"%PDF 1");
    let second = shelf.add(2, "x.settingcontent-ms", &long("ß", 14), "application/pdf", b"%PDF 2");
    let got = paper_names(&plan(vec![first, second]), &shelf);
    assert_eq!(got[0], format!("{}/P1 a.pdf", long("SS", 14)));
    // The folder as spelt and his name with its long ending do not fit together: he goes to the top, whole.
    assert_eq!(got[1], "P2 x.settingcontent-ms.txt");
}

#[test]
fn every_name_of_a_messy_house_is_safe() {
    let mut shelf = Shelf::default();
    let messy = [
        ("CON", "con.pdf"),
        ("..\\..\\x", "NUL"),
        ("a/b/", "x.pdf.exe"),
        ("C:\\x/", "y.pdf. "),
        ("\u{202E}evil", "gpj.\u{202E}exe"),
        ("Dup", "dup.pdf"),
        ("dup", "DUP.pdf"),
        ("aux.txt", "COM1.pdf"),
        ("", "                   .exe"),
    ];
    let mut papers = Vec::new();
    for (i, (f, n)) in messy.iter().enumerate() {
        papers.push(shelf.add(1 + (i as u32 % 3), n, f, "application/pdf", format!("body {i}").as_bytes()));
    }
    paper_names(&plan(papers), &shelf);
}

// ---- stop, a full disk, any error ----

/// A disk of a size: it writes up to its size, then says it is full.
struct Disk {
    inner: Cursor<Vec<u8>>,
    size: usize,
    kind: io::ErrorKind,
    wiped: bool,
    /// Writes asked for after the first one that failed.
    after_error: u32,
    errored: bool,
    wipe_fails: bool,
    settle_fails: Option<io::ErrorKind>,
    settled: bool,
    read_before_settle: bool,
}
impl Disk {
    fn of(size: usize) -> Disk {
        Disk {
            inner: Cursor::new(Vec::new()),
            size,
            kind: io::ErrorKind::StorageFull,
            wiped: false,
            after_error: 0,
            errored: false,
            wipe_fails: false,
            settle_fails: None,
            settled: false,
            read_before_settle: false,
        }
    }
}
impl Read for Disk {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.read_before_settle |= !self.settled;
        self.inner.read(b)
    }
}
impl Seek for Disk {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        self.inner.seek(p)
    }
}
impl Write for Disk {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.after_error += u32::from(self.errored);
        let at = self.inner.position() as usize;
        if at >= self.size {
            self.errored = true;
            return Err(self.kind.into());
        }
        let n = b.len().min(self.size - at);
        self.inner.write(&b[..n])
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Sink for Disk {
    fn wipe(&mut self) -> io::Result<()> {
        if self.wipe_fails {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.wiped = true;
        self.inner = Cursor::new(Vec::new());
        Ok(())
    }
    fn settle(&mut self) -> io::Result<()> {
        self.settled = true;
        self.settle_fails.map_or(Ok(()), |k| Err(k.into()))
    }
}

fn big_house(shelf: &mut Shelf) -> Vec<PlanPaper> {
    let mut papers = Vec::new();
    for (i, size) in [2_500_000usize, 1_048_576, 700_000, 1].into_iter().enumerate() {
        let body: Vec<u8> = (0..size).map(|k| (k * 31 + i * 7) as u8).collect();
        papers.push(shelf.add(i as u32 + 1, &format!("big{i}.pdf"), "Big", "application/pdf", &body));
    }
    papers
}

#[test]
fn a_full_disk_leaves_nothing_that_opens() {
    let mut shelf = Shelf::default();
    let p = plan(big_house(&mut shelf));
    let (r, whole) = go(&p, &shelf);
    r.unwrap();
    let total = whole.len();
    let mut sizes: Vec<usize> = (0..total).step_by(262_144).collect();
    // After each piece of 1 MB and in the last bytes, where the end of the zip is written.
    sizes.extend((0..4).map(|i| 1_048_576 * i + 400));
    sizes.extend((total - 300..total).step_by(7));
    sizes.push(total - 1);
    for size in sizes {
        let mut disk = Disk::of(size);
        let r = write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true);
        assert_eq!(r.unwrap_err(), ExportError::Full, "a disk of {size} bytes");
        assert!(disk.wiped && disk.inner.get_ref().is_empty() && !opens(disk.inner.get_ref()), "a disk of {size}");
        // Nothing is tried again on a disk that said it is full (the end of the zip is not written twice).
        assert_eq!(disk.after_error, 0, "a disk of {size}");
    }
    // A disk of exactly its size is enough.
    let mut disk = Disk::of(total);
    write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true).unwrap();
    assert_eq!(disk.inner.into_inner(), whole);
}

#[test]
fn any_other_error_of_the_disk_is_the_folder() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    for kind in [io::ErrorKind::PermissionDenied, io::ErrorKind::NotFound, io::ErrorKind::Other] {
        let mut disk = Disk::of(100);
        disk.kind = kind;
        let r = write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true);
        assert_eq!(r.unwrap_err(), ExportError::Place, "{kind:?}");
        assert!(disk.inner.get_ref().is_empty());
    }
    let mut disk = Disk::of(100);
    disk.kind = io::ErrorKind::QuotaExceeded;
    assert_eq!(write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true).unwrap_err(), ExportError::Full);
}

#[test]
fn stop_leaves_nothing() {
    let mut shelf = Shelf::default();
    let p = plan(big_house(&mut shelf));
    // How often it asks.
    let asked = Cell::new(0u32);
    let mut out = Cursor::new(Vec::new());
    write_to(&p, &BTreeSet::new(), &shelf, &mut out, &|_, _| {
        asked.set(asked.get() + 1);
        true
    })
    .unwrap();
    // Before every piece and paper while it is written, and again in both passes of the check: the zip is 4 MB.
    assert!(asked.get() > 25, "asked {} times", asked.get());
    for k in 0..asked.get() {
        let n = Cell::new(0u32);
        let mut disk = Disk::of(usize::MAX / 2);
        let r = write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| {
            n.set(n.get() + 1);
            n.get() != k + 1
        });
        assert_eq!(r.unwrap_err(), ExportError::Stopped, "stopped at the question {k}");
        assert!(disk.wiped && disk.inner.get_ref().is_empty() && !opens(disk.inner.get_ref()), "stopped at {k}");
    }
}

/// A disk that reads back something else than it was given: one byte of the first entry.
struct Liar(Cursor<Vec<u8>>);
impl Read for Liar {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let at = self.0.position() as usize;
        let n = self.0.read(b)?;
        if (at..at + n).contains(&50) {
            b[50 - at] ^= 0xff;
        }
        Ok(n)
    }
}
impl Write for Liar {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Seek for Liar {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        self.0.seek(p)
    }
}
impl Sink for Liar {
    fn wipe(&mut self) -> io::Result<()> {
        self.0.wipe()
    }
    fn settle(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_packet_that_does_not_read_back_is_not_handed_over() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let mut disk = Liar(Cursor::new(Vec::new()));
    let r = write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true);
    assert_eq!(r.unwrap_err(), ExportError::Check("an entry of the packet does not read to its end"));
    assert!(disk.0.get_ref().is_empty(), "and nothing is left");
}

#[test]
fn an_empty_paper_goes_in_and_stop_is_asked_before_it() {
    let mut shelf = Shelf::default();
    let p = plan(vec![shelf.add(1, "empty.pdf", "x", "application/pdf", b""), shelf.add(2, "full.pdf", "x", "application/pdf", b"%PDF")]);
    let (r, bytes) = go(&p, &shelf);
    r.unwrap();
    assert_eq!(entries(&bytes)[1], ("x/P1 empty.pdf".to_owned(), Vec::new()));
    // Every question can stop it, the one before the empty paper too.
    let asked = Cell::new(0u32);
    let mut out = Cursor::new(Vec::new());
    write_to(&p, &BTreeSet::new(), &shelf, &mut out, &|_, _| {
        asked.set(asked.get() + 1);
        true
    })
    .unwrap();
    for k in 0..asked.get() {
        let n = Cell::new(0u32);
        let mut out = Cursor::new(Vec::new());
        let r = write_to(&p, &BTreeSet::new(), &shelf, &mut out, &|_, _| {
            n.set(n.get() + 1);
            n.get() != k + 1
        });
        assert_eq!(r.unwrap_err(), ExportError::Stopped, "question {k}");
        assert!(out.get_ref().is_empty());
    }
}

#[test]
fn a_file_is_emptied_when_it_fails() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let file = tempfile::tempfile().unwrap();
    let mine = file.try_clone().unwrap();
    assert_eq!(write(&p, &BTreeSet::new(), &shelf, file, &|_, _| false).unwrap_err(), ExportError::Stopped);
    assert_eq!(mine.metadata().unwrap().len(), 0);
    // Nothing to read back: the file was opened for writing only.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("w.zip");
    let only_write = std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&path).unwrap();
    assert_eq!(write(&p, &BTreeSet::new(), &shelf, only_write, &|_, _| true).unwrap_err(), ExportError::Place);
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
}

#[test]
fn a_file_is_a_packet() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let file = tempfile::tempfile().unwrap();
    let mut mine = file.try_clone().unwrap();
    let packet = write(&p, &BTreeSet::new(), &shelf, file, &|_, _| true).unwrap();
    let mut bytes = Vec::new();
    mine.seek(SeekFrom::Start(0)).unwrap();
    mine.read_to_end(&mut bytes).unwrap();
    assert_eq!((packet.bytes, packet.hash), (bytes.len() as u64, sha(&bytes)));
    assert_eq!(entries(&bytes).len(), 5);
    assert_eq!(bytes, go(&p, &shelf).1, "a file and a cursor write the same bytes");
}

#[test]
fn progress_never_goes_back() {
    let mut shelf = Shelf::default();
    let p = plan(big_house(&mut shelf));
    let seen = RefCell::new(Vec::new());
    let mut out = Cursor::new(Vec::new());
    write_to(&p, &BTreeSet::new(), &shelf, &mut out, &|done, of| {
        seen.borrow_mut().push((done, of));
        true
    })
    .unwrap();
    let seen = seen.into_inner();
    assert!(seen.iter().all(|(_, of)| *of == 4), "{seen:?}");
    assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0), "{seen:?}");
    assert_eq!(seen.first(), Some(&(0, 4)));
    assert_eq!(seen.last(), Some(&(4, 4)));
    assert!(seen.iter().filter(|s| s.0 == 0).count() >= 3, "asked before each piece of the first paper: {seen:?}");
    // A paper left out or lost is not counted.
    let leave: BTreeSet<_> = [p.papers[0].document.clone()].into();
    shelf.files.remove(&p.papers[1].document);
    let seen = RefCell::new(Vec::new());
    let mut out = Cursor::new(Vec::new());
    write_to(&p, &leave, &shelf, &mut out, &|done, of| {
        seen.borrow_mut().push((done, of));
        true
    })
    .unwrap();
    let seen = seen.into_inner();
    assert!(seen.iter().all(|(_, of)| *of == 3), "{seen:?}");
    assert_eq!(seen.last(), Some(&(3, 3)), "a lost paper is counted as done, so the bar reaches its end");
}

// ---- memory, and more than 4 GB ----

/// A disk that keeps what is not zero: a packet of zeros as long as it likes costs what its headers cost.
#[derive(Default)]
struct Sparse {
    len: u64,
    at: u64,
    kept: BTreeMap<u64, Vec<u8>>,
}
static ZEROS: [u8; 1 << 20] = [0; 1 << 20];
impl Sparse {
    /// Forgets what lies in `from..to`.
    fn cut(&mut self, from: u64, to: u64) {
        let hit: Vec<u64> = self.kept.range(..to).filter(|(s, d)| **s + d.len() as u64 > from).map(|(s, _)| *s).collect();
        for s in hit {
            let d = self.kept.remove(&s).unwrap();
            let end = s + d.len() as u64;
            if s < from {
                self.kept.insert(s, d[..(from - s) as usize].to_vec());
            }
            if end > to {
                self.kept.insert(to, d[(to - s) as usize..].to_vec());
            }
        }
    }
}
impl Write for Sparse {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let (from, to) = (self.at, self.at + b.len() as u64);
        self.cut(from, to);
        if !b.chunks(ZEROS.len()).all(|c| c == &ZEROS[..c.len()]) {
            self.kept.insert(from, b.to_vec());
        }
        self.at = to;
        self.len = self.len.max(to);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Read for Sparse {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = (b.len() as u64).min(self.len.saturating_sub(self.at)) as usize;
        b[..n].fill(0);
        let (from, to) = (self.at, self.at + n as u64);
        for (s, d) in self.kept.range(..to) {
            let (lo, hi) = ((*s).max(from), (*s + d.len() as u64).min(to));
            if lo < hi {
                b[(lo - from) as usize..(hi - from) as usize].copy_from_slice(&d[(lo - s) as usize..(hi - s) as usize]);
            }
        }
        self.at = to;
        Ok(n)
    }
}
impl Seek for Sparse {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        self.at = match p {
            SeekFrom::Start(n) => n,
            SeekFrom::End(d) => self.len.checked_add_signed(d).ok_or(io::ErrorKind::InvalidInput)?,
            SeekFrom::Current(d) => self.at.checked_add_signed(d).ok_or(io::ErrorKind::InvalidInput)?,
        };
        Ok(self.at)
    }
}
impl Sink for Sparse {
    fn wipe(&mut self) -> io::Result<()> {
        *self = Sparse::default();
        Ok(())
    }
    fn settle(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Papers made of zeros, each of a size of its own so that each has an id of its own.
struct Zeros(BTreeMap<DocumentId, usize>);
impl Papers for Zeros {
    fn get(&self, d: &DocumentId) -> Result<Vec<u8>, DocError> {
        Ok(vec![0; self.0[d]])
    }
}
fn zeros(count: usize, size: impl Fn(usize) -> usize) -> (Plan, Zeros) {
    let mut sizes = BTreeMap::new();
    let mut papers = Vec::new();
    for i in 0..count {
        let n = size(i);
        let mut h = Sha256::new();
        let mut left = n;
        while left > 0 {
            let k = left.min(ZEROS.len());
            h.update(&ZEROS[..k]);
            left -= k;
        }
        let d = DocumentId::of(&h.finalize().into());
        sizes.insert(d.clone(), n);
        papers.push(paper(d, Entry::In(i as u32 + 1), &format!("zeros {i}.pdf"), "Zeros", "application/pdf"));
    }
    (plan(papers), Zeros(sizes))
}

#[test]
fn one_paper_at_a_time() {
    // 40 papers of 3 MB: 120 MB all in all.
    let (p, from) = zeros(40, |i| 3_000_000 + i);
    let mut out = Sparse::default();
    let before = LIVE.with(Cell::get);
    PEAK.with(|c| c.set(before));
    write_to(&p, &BTreeSet::new(), &from, &mut out, &|_, _| true).unwrap();
    let peak = PEAK.with(Cell::get) - before;
    // The paper that is open, one piece, and what the zip and the index need.
    assert!(peak < 3_040_000 + 3_000_000, "{peak} bytes were held at once");
    assert!(peak >= 3_000_000, "the counter sees the paper: {peak}");
}

#[test]
fn a_small_packet_is_not_zip64() {
    let mut shelf = Shelf::default();
    let (_, bytes) = go(&plan(some(&mut shelf)), &shelf);
    assert!(opens(&bytes) && !bytes.windows(4).any(|w| w == *b"PK\x06\x06"));
}

// ---- the same plan, the same bytes ----

#[test]
fn the_same_plan_gives_the_same_bytes() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let (a, first) = go(&p, &shelf);
    let (b, second) = go(&p, &shelf);
    assert_eq!(first, second);
    assert_eq!(a.unwrap().hash, b.unwrap().hash);
    // Pinned: another PC, another system, another day of the run must give this hash.
    assert_eq!(hex(&sha(&first)), GOLDEN, "the three-paper packet changed");
}
const GOLDEN: &str = "9d51fbb34a6134f754937276c355efb7afbe107314b0ba2324fa01aae0339383";

#[test]
fn the_packet_holds_nothing_of_this_pc() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let (_, bytes) = go(&p, &shelf);
    let mut secrets: Vec<String> = ["HOME", "USER", "LOGNAME", "USERNAME", "PWD", "TMPDIR"].iter().filter_map(|k| std::env::var(k).ok()).collect();
    secrets.push(std::env::current_dir().unwrap().to_string_lossy().into_owned());
    secrets.push(std::env::temp_dir().to_string_lossy().into_owned());
    for s in secrets.iter().filter(|s| s.len() > 3) {
        assert!(!bytes.windows(s.len()).any(|w| w == s.as_bytes()), "{s} is in the packet");
    }
    // The time of every entry is the time of the plan, in UTC and not in this PC's zone.
    let mut z = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    for i in 0..z.len() {
        let f = z.by_index(i).unwrap();
        let t = f.last_modified().unwrap();
        assert_eq!((t.year(), t.month(), t.day(), t.hour(), t.minute(), t.second()), (2026, 2, 20, 11, 14, 0));
        assert!(f.extra_data().is_none_or(|e| e.is_empty()), "no extra field: it could carry a time or an owner");
        assert_eq!(f.unix_mode(), Some(0o100_644), "one mode for every system");
    }
}

#[test]
fn the_time_of_the_plan_is_kept_inside_what_a_zip_can_say() {
    let mut shelf = Shelf::default();
    for (made, want) in [(0, (1980, 1, 1, 0, 0, 0)), (-5_000_000_000, (1980, 1, 1, 0, 0, 0)), (9_000_000_000, (2107, 12, 31, 23, 59, 58)), (1_771_586_041, (2026, 2, 20, 11, 14, 0))] {
        let mut p = plan(some(&mut shelf));
        p.made = Time(made);
        let (r, bytes) = go(&p, &shelf);
        r.unwrap();
        let mut z = ZipArchive::new(Cursor::new(&bytes)).unwrap();
        let t = z.by_index(0).unwrap().last_modified().unwrap();
        assert_eq!((t.year(), t.month(), t.day(), t.hour(), t.minute(), t.second()), want, "{made}");
    }
}

#[test]
fn text_is_packed_and_the_rest_is_stored() {
    let mut shelf = Shelf::default();
    let big = "a line of invented text\n".repeat(500).into_bytes();
    let papers = vec![
        shelf.add(1, "list.csv", "x", "text/csv", &big),
        shelf.add(2, "notes.txt", "x", "text/plain", &big),
        shelf.add(3, "doc.pdf", "x", "application/pdf", &big),
        shelf.add(4, "pic.jpg", "x", "image/jpeg", &big),
        shelf.add(5, "book.xlsx", "x", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", &big),
        shelf.add(6, "data.json", "x", "application/json", &big),
        shelf.add(7, "page.xml", "x", "application/atom+xml", &big),
        shelf.add(8, "data.dat", "x", "application/octet-stream", &big),
    ];
    let (r, bytes) = go(&plan(papers), &shelf);
    r.unwrap();
    let mut z = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let packed: Vec<bool> = (1..=8).map(|i| z.by_index(i).unwrap().compressed_size() < big.len() as u64 / 4).collect();
    assert_eq!(packed, [true, true, false, false, false, true, true, false]);
}

// ---- after the review: failure paths, the check, the index ----

/// A `Papers` that panics, to see what is left of a packet then.
struct Panics;
impl Papers for Panics {
    fn get(&self, _: &DocumentId) -> Result<Vec<u8>, DocError> {
        panic!("a paper that panics")
    }
}

#[test]
fn a_panic_leaves_nothing_either() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let mut disk = Disk::of(usize::MAX / 2);
    let r = catch_unwind(AssertUnwindSafe(|| write_to(&p, &BTreeSet::new(), &Panics, &mut disk, &|_, _| true)));
    assert!(r.is_err());
    assert!(disk.wiped && disk.inner.get_ref().is_empty(), "the mark was written, and is taken back");
    // A question that panics, in the middle of the papers.
    let n = Cell::new(0);
    let mut disk = Disk::of(usize::MAX / 2);
    let r = catch_unwind(AssertUnwindSafe(|| {
        write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| {
            n.set(n.get() + 1);
            assert!(n.get() < 5, "a question that panics");
            true
        })
    }));
    assert!(r.is_err());
    assert!(disk.wiped && disk.inner.get_ref().is_empty());
}

/// A disk that is interrupted once, at one write, as a disk may be by a signal.
struct Flaky {
    inner: Cursor<Vec<u8>>,
    writes: usize,
    fail_at: usize,
}
impl Read for Flaky {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.inner.read(b)
    }
}
impl Seek for Flaky {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        self.inner.seek(p)
    }
}
impl Write for Flaky {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        if self.writes == self.fail_at {
            return Err(io::ErrorKind::Interrupted.into());
        }
        self.inner.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Sink for Flaky {
    fn wipe(&mut self) -> io::Result<()> {
        self.inner = Cursor::new(Vec::new());
        Ok(())
    }
    fn settle(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn an_interrupted_write_is_tried_again_and_changes_nothing() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let (r, plain) = go(&p, &shelf);
    r.unwrap();
    for fail_at in 1..=40 {
        let mut disk = Flaky { inner: Cursor::new(Vec::new()), writes: 0, fail_at };
        write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true).unwrap_or_else(|e| panic!("interrupted at write {fail_at}: {e}"));
        assert_eq!(disk.inner.into_inner(), plain, "interrupted at write {fail_at}");
    }
}

#[test]
fn a_wipe_that_fails_does_not_hide_the_error() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let mut disk = Disk::of(usize::MAX / 2);
    disk.wipe_fails = true;
    let n = Cell::new(0);
    let r = write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| {
        n.set(n.get() + 1);
        n.get() < 4
    });
    // What is promised: the error comes back. What is left is not promised: the caller removes the file.
    assert_eq!(r.unwrap_err(), ExportError::Stopped);
    assert!(!disk.wiped && !disk.inner.get_ref().is_empty());
}

#[test]
fn the_file_is_settled_before_it_is_read_back() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let mut disk = Disk::of(usize::MAX / 2);
    write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true).unwrap();
    assert!(disk.settled && !disk.read_before_settle, "read before it was on the disk");
    for (kind, want) in [(io::ErrorKind::StorageFull, ExportError::Full), (io::ErrorKind::PermissionDenied, ExportError::Place)] {
        let mut disk = Disk::of(usize::MAX / 2);
        disk.settle_fails = Some(kind);
        assert_eq!(write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true).unwrap_err(), want);
        assert!(disk.wiped && disk.inner.get_ref().is_empty() && !disk.read_before_settle);
    }
}

#[test]
fn stop_is_asked_in_both_passes_of_the_check() {
    let mut shelf = Shelf::default();
    let p = plan(big_house(&mut shelf));
    let seen = RefCell::new(Vec::new());
    let mut out = Cursor::new(Vec::new());
    let packet = write_to(&p, &BTreeSet::new(), &shelf, &mut out, &|done, of| {
        seen.borrow_mut().push((done, of));
        true
    })
    .unwrap();
    let seen = seen.into_inner();
    // The zip is 4.2 MB: its hash is read in 5 pieces, and every entry in pieces of its own.
    let after_the_last_paper = seen.iter().rposition(|s| *s == (0, 4)).unwrap();
    // The writing asks 13 times. The check asks once for each piece of the file and once more at its end (the first pass),
    // and at least twice for each of the 6 entries (the second).
    let first_pass = usize::try_from(packet.bytes.div_ceil(1 << 20)).unwrap() + 1;
    assert!(seen.len() >= 13 + first_pass + 12, "{} questions, {} of them in the writing", seen.len(), after_the_last_paper);
    assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0 && w[1].1 == 4), "the bar never goes back, and stays at 4 of 4");
    assert_eq!(seen.last(), Some(&(4, 4)));
    assert!(packet.bytes > 4_000_000);
    // Stopped at each of the questions of the check: nothing is left.
    for k in (seen.len() - 25)..seen.len() {
        let n = Cell::new(0);
        let mut disk = Disk::of(usize::MAX / 2);
        let r = write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| {
            n.set(n.get() + 1);
            n.get() != k + 1
        });
        assert_eq!(r.unwrap_err(), ExportError::Stopped, "question {k}");
        assert!(disk.wiped && disk.inner.get_ref().is_empty());
    }
}

#[test]
fn stop_is_asked_before_a_paper_that_will_be_lost() {
    let mut shelf = Shelf::default();
    let lost = shelf.add(1, "lost.pdf", "x", "application/pdf", b"%PDF");
    shelf.files.remove(&lost.document);
    let p = plan(vec![lost]);
    // The second time it is asked with nothing done: the mark was the first, the paper is the second.
    let zero = Cell::new(0);
    let mut out = Cursor::new(Vec::new());
    let r = write_to(&p, &BTreeSet::new(), &shelf, &mut out, &|done, _| {
        if done == 0 {
            zero.set(zero.get() + 1);
        }
        zero.get() != 2
    });
    assert_eq!(r.unwrap_err(), ExportError::Stopped);
    assert!(out.get_ref().is_empty());
}

/// A disk that, once the packet is written, gives back another one when it is read.
struct Swap {
    inner: Cursor<Vec<u8>>,
    other: Option<Vec<u8>>,
}
impl Read for Swap {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if let Some(o) = self.other.take() {
            self.inner = Cursor::new(o);
        }
        self.inner.read(b)
    }
}
impl Write for Swap {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.inner.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Seek for Swap {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        self.inner.seek(p)
    }
}
impl Sink for Swap {
    fn wipe(&mut self) -> io::Result<()> {
        self.inner = Cursor::new(Vec::new());
        Ok(())
    }
    fn settle(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_check_refuses_a_packet_that_is_another_one() {
    // Two papers; what the disk gives back is a good zip, but not this one.
    let packet_of = |papers: &[(&str, &[u8])]| {
        let mut shelf = Shelf::default();
        let ps: Vec<_> = papers.iter().enumerate().map(|(i, (n, b))| shelf.add(i as u32 + 1, n, "x", "application/pdf", b)).collect();
        (plan(ps), shelf)
    };
    let (p, shelf) = packet_of(&[("a.pdf", b"aaaa"), ("b.pdf", b"bbbb")]);
    for (other, why) in [
        (&[("a.pdf", b"aaaa" as &[u8])] as &[(&str, &[u8])], "the packet has other entries than planned"),
        (&[("c.pdf", b"aaaa"), ("b.pdf", b"bbbb")], "an entry of the packet has another name than planned"),
        (&[("a.pdf", b"aaaaa"), ("b.pdf", b"bbbb")], "an entry of the packet has another length than planned"),
        // The length and the checksum of the zip are right: only the paper is not the one that was written.
        (&[("a.pdf", b"aaab"), ("b.pdf", b"bbbb")], "an entry of the packet is not the paper that was written"),
    ] {
        let (op, oshelf) = packet_of(other);
        let (r, bytes) = go(&op, &oshelf);
        r.unwrap();
        let mut disk = Swap { inner: Cursor::new(Vec::new()), other: Some(bytes) };
        let r = write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true);
        assert_eq!(r.unwrap_err(), ExportError::Check(why));
        assert!(disk.inner.get_ref().is_empty(), "{why}");
    }
}

#[test]
fn the_index_of_one_paper_and_one_file_that_is_not_in() {
    let mut shelf = Shelf::default();
    let one = shelf.add(7, "one.pdf", "x", "application/pdf", b"1");
    let out = paper(doc(b"old"), Entry::Out { why: LeftOut::TakenOut, number: Some(8) }, "old.pdf", "", "application/pdf");
    let (r, bytes) = go(&plan(vec![one, out]), &shelf);
    r.unwrap();
    let h = hex(&sha(b"1"));
    assert_eq!(
        index_of(&bytes),
        format!(
            "HARVEST export 2025-3, 9f3a21c7\r\n\r\nIndex of papers for 2025\r\n\r\n\
             1 paper is in this packet. It is the stored file, byte for byte.\r\n\
             1 file is not in this packet; the reason is below.\r\n\r\n\
             In this packet:\r\nP7: x/P7 one.pdf, 1 byte\r\n\r\n\
             Not in this packet:\r\nP8: \"old.pdf\". You took this paper out.\r\n\r\n\
             For checking, if you ever need it:\r\nSHA-256 of each file, by number.\r\nP7: {h}\r\n"
        )
    );
}

#[test]
fn the_name_of_a_lost_paper_is_cleaned_in_the_index() {
    let mut shelf = Shelf::default();
    let lost = shelf.add(5, "x\ny\u{202E}z.pdf", "x", "application/pdf", b"%PDF");
    shelf.files.remove(&lost.document);
    let (r, bytes) = go(&plan(vec![lost]), &shelf);
    r.unwrap();
    let index = index_of(&bytes);
    assert!(index.lines().any(|l| l == "P5: \"x_y_z.pdf\". The stored copy could not be opened: it is not there."), "{index}");
}

// ---- a packet that starts beyond 4 GB, without the 4 GB ----

/// A file that begins `shift` bytes in: a packet behind 4 GB of papers, which the zip writer decides
/// by its position alone (`stream_position`), without the 4 GB.
struct Shifted {
    inner: Cursor<Vec<u8>>,
    shift: u64,
}
impl Seek for Shifted {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        let at = match p {
            SeekFrom::Start(n) => self.inner.seek(SeekFrom::Start(n.saturating_sub(self.shift)))?,
            other => self.inner.seek(other)?,
        };
        Ok(at + self.shift)
    }
}
impl Read for Shifted {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.inner.read(b)
    }
}
impl Write for Shifted {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.inner.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Sink for Shifted {
    fn wipe(&mut self) -> io::Result<()> {
        self.inner = Cursor::new(Vec::new());
        Ok(())
    }
    fn settle(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// One entry of the central directory of a zip: its name, the offset field, and its extra field.
struct Central {
    name: String,
    offset: u32,
    extra: Vec<u8>,
}
fn central(bytes: &[u8]) -> Vec<Central> {
    let le16 = |at: usize| usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
    let (mut out, mut from) = (Vec::new(), 0);
    while let Some(i) = bytes[from..].windows(4).position(|w| w == b"PK\x01\x02") {
        let at = from + i;
        let (name, extra, comment) = (le16(at + 28), le16(at + 30), le16(at + 32));
        out.push(Central {
            name: String::from_utf8(bytes[at + 46..at + 46 + name].to_vec()).unwrap(),
            offset: u32::from_le_bytes(bytes[at + 42..at + 46].try_into().unwrap()),
            extra: bytes[at + 46 + name..at + 46 + name + extra].to_vec(),
        });
        from = at + 46 + name + extra + comment;
    }
    out
}

#[test]
fn a_packet_that_starts_beyond_4_gb_is_zip64_and_reads_back_whole() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let shift = (1u64 << 32) - 40;
    let mut disk = Shifted { inner: Cursor::new(Vec::new()), shift };
    // `write_to` opens it again itself and reads every entry to its end.
    let packet = write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true).unwrap();
    assert_eq!(packet.entries, 5);
    let bytes = disk.inner.get_ref().clone();
    let dir = central(&bytes);
    assert_eq!(dir.len(), 5);
    // The first entry starts below 4 GB: no zip64 field, though the packet goes over.
    assert_eq!((dir[0].offset, dir[0].extra.len()), (u32::MAX - 39, 0), "{}", dir[0].name);
    // The others start beyond it: 0xFFFFFFFF, and a zip64 field of 8 bytes with the offset alone.
    for c in &dir[1..] {
        assert_eq!(c.offset, u32::MAX, "{}", c.name);
        assert_eq!(c.extra.len(), 12, "{}", c.name);
        assert_eq!(c.extra[..4], [1, 0, 8, 0], "{}: the zip64 field, 8 bytes", c.name);
        assert!(u64::from_le_bytes(c.extra[4..].try_into().unwrap()) > u64::from(u32::MAX));
    }
    // The directory starts beyond 4 GB too: the zip64 end record and its locator.
    assert!(bytes.windows(4).any(|w| w == *b"PK\x06\x06") && bytes.windows(4).any(|w| w == *b"PK\x06\x07"));
    // And a reader gets every paper, from before and from behind 4 GB.
    let mut z = ZipArchive::new(&mut disk).unwrap();
    let mut behind = 0;
    for (i, (name, want)) in [("harvest-export.txt", MARK.text().into_bytes())].into_iter().chain(some_bodies()).enumerate() {
        let mut f = z.by_index(i).unwrap();
        behind += usize::from(f.header_start() > u64::from(u32::MAX));
        let mut got = Vec::new();
        f.read_to_end(&mut got).unwrap();
        assert_eq!((f.name().unwrap().rsplit('/').next().unwrap().to_owned(), got), (name.to_owned(), want));
    }
    assert!(behind >= 3, "{behind} entries behind 4 GB");
}

fn some_bodies() -> Vec<(&'static str, Vec<u8>)> {
    vec![("P3 march.pdf", b"%PDF invented march".to_vec()), ("P9 card.pdf", b"%PDF invented card".to_vec()), ("P12 scan0007.jpg", b"\xff\xd8\xff invented picture".to_vec())]
}

#[test]
fn a_packet_that_starts_at_the_top_has_no_zip64_in_it() {
    let mut shelf = Shelf::default();
    let p = plan(some(&mut shelf));
    let mut disk = Shifted { inner: Cursor::new(Vec::new()), shift: 0 };
    write_to(&p, &BTreeSet::new(), &shelf, &mut disk, &|_, _| true).unwrap();
    let bytes = disk.inner.into_inner();
    assert!(central(&bytes).iter().all(|c| c.extra.is_empty() && c.offset < u32::MAX));
    assert!(!bytes.windows(4).any(|w| w == *b"PK\x06\x06" || w == *b"PK\x06\x07"));
}
