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
fn device(component: &str) -> bool {
    let base = component.split('.').next().unwrap().trim_end().to_uppercase();
    let numbered = |p: &str| base.strip_prefix(p).is_some_and(|d| d.chars().count() == 1 && "0123456789¹²³".contains(d));
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$") || numbered("COM") || numbered("LPT")
}
/// What Windows needs of every name in the packet, whatever it was given.
fn assert_safe(names: &[String]) {
    let mut seen = HashSet::new();
    for n in names {
        assert!(!n.is_empty() && !n.starts_with('/') && !n.contains('\\') && !n.contains(':'), "{n:?}");
        assert!(units(n) <= 160, "{n:?} is longer than 160");
        for c in n.chars() {
            assert!(!c.is_control() && !"<>\"|?*".contains(c), "{n:?} has {c:?}");
            assert!(!matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{061C}'), "{n:?}");
        }
        for part in n.split('/') {
            assert!(!part.is_empty() && part != "." && part != "..", "{n:?}");
            assert!(!part.ends_with(' ') && !part.ends_with('.'), "{n:?} ends badly");
            assert!(!device(part), "{n:?} holds a device name");
        }
        let last = n.rsplit('/').next().unwrap();
        for run in ["exe", "js", "vbs", "bat", "cmd", "ps1", "hta", "scr", "lnk", "msi"] {
            assert!(!last.to_lowercase().ends_with(&format!(".{run}")), "{n:?} ends in a program");
        }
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
    let line = |p: &PlanPaper, path: &str| {
        let body = &shelf.files[&p.document];
        format!("{path}, {} bytes, SHA-256 {}", body.len(), hex(&sha(body)))
    };
    let expected = format!(
        "HARVEST export 2025-3, 9f3a21c7\r\n\r\nIndex of papers for 2025\r\n\r\n\
         3 papers are in this packet. Each one is the stored file, byte for byte.\r\n\r\nIn this packet:\r\n\
         P3: {}\r\nP9: {}\r\nP12: {}\r\n",
        line(&papers[0], "Statements/Checking 4417/P3 march.pdf"),
        line(&papers[1], "Statements/Personal only/Card 8820/P9 card.pdf"),
        line(&papers[2], "Not read by HARVEST/P12 scan0007.jpg"),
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
    assert!(index.contains("5 papers are not in this packet; the reasons are below."), "{index}");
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
    assert!(index.contains("5 papers are not in this packet; the reasons are below."), "{index}");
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
    assert!(index.contains("1 paper is not in this packet; the reason is below."), "{index}");
    assert!(index.lines().any(|l| l == "A paper left out, P9."), "{index}");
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
        ("a.vbs", "P1 a.vbs.txt"),
        ("a.js", "P1 a.js.txt"),
        ("a.bat", "P1 a.bat.txt"),
        ("a.cmd", "P1 a.cmd.txt"),
        ("a.ps1", "P1 a.ps1.txt"),
        ("a.hta", "P1 a.hta.txt"),
        ("a.scr", "P1 a.scr.txt"),
        ("a.lnk", "P1 a.lnk.txt"),
        ("a.msi", "P1 a.msi.txt"),
        ("a.Com", "P1 a.Com.txt"),
        (".exe", "P1 .exe.txt"),
        ("invoice\u{202E}fdp.exe", "P1 invoice_fdp.exe.txt"),
        ("invoice.pdf \u{202E}", "P1 invoice.pdf _.pdf"),
    ] {
        assert_eq!(names_of("", name, "application/pdf"), [want], "{name:?}");
    }
    // An ordinary ending stays as it is.
    assert_eq!(names_of("", "notes.TXT", "application/pdf"), ["P1 notes.TXT"]);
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
    // A date is not an ending.
    assert_eq!(names_of("", "Statement 3.14.2025", "application/pdf"), ["P1 Statement 3.14.2025.pdf"]);
    assert_eq!(names_of("", "v1.2", "application/pdf"), ["P1 v1.2.pdf"]);
    assert_eq!(names_of("", "x.toolongending", "application/pdf"), ["P1 x.toolongending.pdf"]);
    assert_eq!(names_of("", "x.", "application/pdf"), ["P1 x.pdf"]);
}

#[test]
fn what_windows_refuses_in_a_name_becomes_an_underscore() {
    assert_eq!(names_of("", "a<b>c:d\"e|f?g*h\u{7}\n.pdf", "application/pdf"), ["P1 a_b_c_d_e_f_g_h__.pdf"]);
    for c in ['\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}', '\u{61C}', '\u{2028}', '\u{85}', '\u{7f}'] {
        assert_eq!(names_of("", &format!("a{c}b.pdf"), "application/pdf"), ["P1 a_b.pdf"], "{c:?}");
    }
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
    // Letters of 4 bytes, 300 of them.
    let name = format!("{}.pdf", "\u{1F600}".repeat(300));
    let folder = format!("{}/{}", "é".repeat(100), "Ö".repeat(100));
    let got = names_of(&folder, &name, "application/pdf");
    let path = &got[0];
    assert!(units(path) <= 160, "{} units", units(path));
    let parts: Vec<_> = path.split('/').collect();
    assert_eq!(parts.len(), 3);
    assert!(parts[0].chars().count() <= 40 && parts[1].chars().count() <= 40, "{path}");
    assert!(parts[0].starts_with("éé") && parts[1].starts_with("ÖÖ"));
    assert!(parts[2].starts_with("P1 \u{1F600}") && parts[2].ends_with(".pdf"));
    let stem = parts[2].strip_suffix(".pdf").unwrap();
    assert!(stem.chars().count() <= 80);
    assert!(stem[3..].chars().all(|c| c == '\u{1F600}'), "cut inside no character: {stem:?}");
    // Plain letters: the part before the ending is 80 characters, the folder 40.
    let got = names_of(&"f".repeat(60), &format!("{}.pdf", "x".repeat(300)), "application/pdf");
    assert_eq!(got, [format!("{}/P1 {}.pdf", "f".repeat(40), "x".repeat(77))]);
    // Cut at a dot or a space, the stem does not end in one.
    let got = names_of("", &format!("{} {}", "a".repeat(76), "b".repeat(50)), "application/pdf");
    assert_eq!(got, [format!("P1 {}.pdf", "a".repeat(76))]);
    // Deep folders still leave the paper a name.
    let deep = (0..8).map(|i| format!("{i}{}", "d".repeat(39))).collect::<Vec<_>>().join("/");
    let got = names_of(&deep, "statement.pdf", "application/pdf");
    assert!(units(&got[0]) <= 160 && got[0].ends_with("P1 statement.pdf"), "{}", got[0]);
    // A folder so deep that nothing fits: the paper goes to the top, still with its number.
    let deeper = (0..30).map(|i| format!("folder{i:02}")).collect::<Vec<_>>().join("/");
    assert_eq!(names_of(&deeper, "statement.pdf", "application/pdf"), ["P1 statement.pdf"]);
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
}
impl Disk {
    fn of(size: usize) -> Disk {
        Disk { inner: Cursor::new(Vec::new()), size, kind: io::ErrorKind::StorageFull, wiped: false }
    }
}
impl Read for Disk {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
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
        let at = self.inner.position() as usize;
        if at >= self.size {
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
        self.wiped = true;
        self.inner = Cursor::new(Vec::new());
        Ok(())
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
    // Before every piece (2.5 MB: 3, 1 MB: 1, 700 KB: 1, 1 byte: 1) and once more at the end.
    assert!(asked.get() > 6,"asked {} times", asked.get());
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
fn a_packet_of_over_4_gb_is_zip64() {
    let (p, from) = zeros(45, |i| 100_000_000 - i);
    let mut out = Sparse::default();
    let packet = write_to(&p, &BTreeSet::new(), &from, &mut out, &|_, _| true).unwrap();
    assert!(packet.bytes > u64::from(u32::MAX), "{} bytes", packet.bytes);
    assert_eq!(packet.bytes, out.len);
    assert_eq!(packet.entries, 47);
    // The end of the central directory of the zip64 form: its record and its locator.
    let tail_from = out.len - 4096;
    out.seek(SeekFrom::Start(tail_from)).unwrap();
    let mut tail = vec![0; 4096];
    out.read_exact(&mut tail).unwrap();
    let has = |sig: [u8; 4]| tail.windows(4).any(|w| w == sig);
    assert!(has(*b"PK\x06\x06") && has(*b"PK\x06\x07"), "no zip64 end record");
    // Every paper is still there, also those that start beyond 4 GB.
    out.seek(SeekFrom::Start(0)).unwrap();
    let mut z = ZipArchive::new(&mut out).unwrap();
    assert_eq!(z.len(), 47);
    let mut late = 0;
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        if f.header_start() > u64::from(u32::MAX) {
            late += 1;
        }
        let mut n = 0u64;
        let mut buf = vec![0; 1 << 20];
        loop {
            let k = f.read(&mut buf).unwrap();
            if k == 0 {
                break;
            }
            n += k as u64;
        }
        assert_eq!(n, f.size());
    }
    assert!(late >= 3, "papers that start beyond 4 GB: {late}");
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
const GOLDEN: &str = "b9d2f4bbbc17f4dab34bc19c269185efc0b6b03d019aa75c24c0132f955f5adf";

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
