//! W3-export task A10: what HARVEST made comes back into the inbox, and is kept for what it is. Nothing in
//! it is counted or learned, nothing is stored of a packet, and an export read before this change is
//! read again. Every shop, amount and name is invented.
use super::{
    book_tests::{codes, document_in, figures, free, odd, start, stored, two_books, waiting, KILN},
    engine_tests::{put, states, work},
    fixture::Home,
    places::{Look, OnDisk, Open},
    read::Reader,
    settings::{Folder, Outcome, Seen, SeenFile},
    take::{self, Taken, Waits},
    Code,
};
use crate::filing::{BookChoice, Call, Code as FilingCode, Done};
use harvest_core::{
    docs::DocError,
    export::{packet, workbook, Area, At, Cell, Mark, Papers, Plan, PlanCell, PlanSheet},
    model::{ids::DocumentId, lit::Time},
    money::Money,
    read::book::mark::HEAD,
    sweep::{Item, Stamp},
};
use std::{
    collections::BTreeSet,
    io::{self, Read, Seek},
    sync::{atomic::{AtomicU64, Ordering}, Arc},
};

const MARK: Mark = Mark { year: 2025, number: 3, check: 0x9f3a_21c7 };
/// An export that LibreOffice saved again (`fixtures/synthetic/export-resaved-by-libreoffice.md`).
const RESAVED: &[u8] = include_bytes!("../../../../fixtures/synthetic/export-resaved-by-libreoffice.xlsx");

fn put_cell(row: u32, column: u32, cell: Cell) -> PlanCell {
    PlanCell { at: At { row, column }, cell, from: None }
}

fn plan(sheets: Vec<PlanSheet>) -> Plan {
    Plan { year: 2025, made: Time(1_771_586_040), sheets, papers: Vec::new(), open: Vec::new(), figures: Vec::new(), mark: MARK }
}

/// A category sheet of the shop of the workbooks of the other tests, its payment, its total and the mark:
/// the shape that a past workbook would be read from, if it did not have the mark.
fn export_workbook(mark: Mark) -> Vec<u8> {
    let text = |row, column, t: &str| put_cell(row, column, Cell::Text(t.to_owned()));
    let total = Cell::Sum { areas: vec![Area { from: At { row: 3, column: 2 }, to: At { row: 3, column: 2 } }], is: Money::from_cents(KILN.2) };
    let cells = vec![
        text(2, 1, "Shop"),
        text(2, 2, "Paid out"),
        text(2, 3, &mark.text()),
        text(3, 1, KILN.0),
        put_cell(3, 2, Cell::Money(Money::from_cents(KILN.2))),
        put_cell(1, 2, total),
    ];
    workbook(&Plan { mark, ..plan(vec![PlanSheet { name: "Clay".into(), cells, headings: 2, ..Default::default() }]) }).expect("writes")
}

struct NoPapers;
impl Papers for NoPapers {
    fn get(&self, _: &DocumentId) -> Result<Vec<u8>, DocError> {
        Err(DocError::Missing)
    }
}

/// A packet as HARVEST writes it, without any paper in it.
fn made_packet() -> Vec<u8> {
    let mut file = tempfile::tempfile().expect("a file");
    packet::write(&plan(Vec::new()), &BTreeSet::new(), &NoPapers, file.try_clone().expect("clones"), &|_, _| true).expect("writes");
    let mut bytes = Vec::new();
    file.rewind().expect("rewinds");
    file.read_to_end(&mut bytes).expect("reads");
    bytes
}

/// The first entry of the packet, and what is in it.
fn unpacked() -> [(&'static str, Vec<u8>); 2] {
    [("harvest-export.txt", MARK.text().into_bytes()), ("Index of papers.txt", format!("{}\n\nIndex of papers for 2025\n", MARK.text()).into_bytes())]
}

#[test]
fn an_export_that_comes_back_is_kept_counts_for_nothing_and_teaches_nothing() {
    let (home, intake, _) = two_books();
    let before = (figures(&home), waiting(&home));
    assert_eq!(before.0 .1, 2, "the two workbooks teach");
    let line = MARK.text();
    let one_tab = format!("Shop,Paid out,\"{line}\"\n{},{}\n", KILN.0, KILN.2 / 100);
    let [(mark_name, mark_text), (index_name, index_text)] = unpacked();
    let files: Vec<(String, Vec<u8>)> = vec![
        ("export 2025.xlsx".into(), export_workbook(MARK)),
        // Renamed, as it is in any case a workbook by what is in it, and with the name of a past workbook.
        ("costs 2024.xlsx".into(), export_workbook(Mark { number: 4, ..MARK })),
        ("by libreoffice.xlsx".into(), RESAVED.to_vec()),
        ("one tab.csv".into(), one_tab.clone().into_bytes()),
        ("one tab, named as a text.txt".into(), one_tab.replace("2025-3", "2025-5").into_bytes()),
        (mark_name.into(), mark_text),
        (index_name.into(), index_text),
    ];
    for (name, bytes) in &files {
        put(&home.inbox(), name, bytes);
    }
    work(&home, &intake);
    let found = codes(&intake);
    for (name, _) in &files {
        assert_eq!(stored(&home, name), "own-export", "{name}: {:?}", states(&home));
        assert_eq!(found.iter().find(|c| &c.0 == name).map(|c| c.1), Some(Code::OwnExport), "{name}");
    }
    assert_eq!((figures(&home), waiting(&home)), before, "no figure moves, nothing is learned, no year is held open");
}

#[test]
fn a_packet_is_not_taken_in_and_says_why() {
    let home = Home::new();
    let intake = start(&home, free());
    let bytes = made_packet();
    put(&home.inbox(), "packet 2025.zip", &bytes);
    // A zip that is not his packet is told as before.
    let mut other = bytes.clone();
    other.splice(0..0, *b"PK\x03\x04junk");
    put(&home.inbox(), "other.zip", &other);
    work(&home, &intake);
    let left: Vec<_> = intake.status().not_taken.into_iter().map(|n| (n.name, n.code)).collect();
    assert_eq!(left, [("other.zip".to_owned(), Code::Archive), ("packet 2025.zip".to_owned(), Code::OwnPacket)]);
    assert!(states(&home).is_empty(), "nothing of either is stored");
}

/// A file that begins like a packet and has no end: more than a head of it is never asked for.
struct Endless {
    given: Arc<AtomicU64>,
    head: Vec<u8>,
}
impl Read for Endless {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let at = usize::try_from(self.given.load(Ordering::SeqCst)).expect("small");
        let n = into.len().min(1 << 20);
        for (i, b) in into[..n].iter_mut().enumerate() {
            *b = self.head.get(at + i).copied().unwrap_or(0);
        }
        self.given.fetch_add(n as u64, Ordering::SeqCst);
        Ok(n)
    }
}
impl Open for Endless {
    fn stamp(&self) -> io::Result<Stamp> {
        Ok(Stamp { size: 9 << 30, changed: 1 })
    }
}
struct Huge(Arc<AtomicU64>, Vec<u8>);
impl Look for Huge {
    fn list(&self, _: &str) -> io::Result<Vec<Item>> {
        Ok(Vec::new())
    }
    fn open(&self, _: &str) -> io::Result<Box<dyn Open>> {
        Ok(Box::new(Endless { given: Arc::clone(&self.0), head: self.1.clone() }))
    }
    fn writing(&self, _: &str) -> bool {
        false
    }
}

#[test]
fn a_packet_of_any_size_is_told_by_its_start_alone() {
    let given = Arc::new(AtomicU64::new(0));
    let packet = made_packet();
    // Nine gigabytes by its size, and not "too large": it is told for a packet by a head of it, and not a byte more is asked.
    assert_eq!(take::contents(&Huge(Arc::clone(&given), packet), "packet.zip", None, true), Err(Taken::Not(Code::OwnPacket)));
    assert_eq!(given.load(Ordering::SeqCst), HEAD as u64);
    // The same size of nothing is another file, and is "too large" as it was, after the same head.
    let given = Arc::new(AtomicU64::new(0));
    assert_eq!(take::contents(&Huge(Arc::clone(&given), b"PK\x03\x04".to_vec()), "nothing.zip", None, true), Err(Taken::Not(Code::TooBig)));
    assert_eq!(given.load(Ordering::SeqCst), HEAD as u64);
}

#[test]
fn the_name_of_a_part_in_an_export_folder_is_never_taken() {
    // Wall 2 is `sweep::passed_over`: a file being written by an export is not listed, so not taken.
    let home = Home::new();
    let intake = start(&home, free());
    put(&home.inbox(), "0123456789abcdef.harvest-part", &export_workbook(MARK));
    work(&home, &intake);
    assert!(states(&home).is_empty() && intake.status().not_taken.is_empty() && intake.status().found == 0);
}

/// A workbook as a program that did not know the mark stored it: waiting, then read by the version before
/// this one as one that no layout is found for (`other-spreadsheet`), which is what every workbook was.
fn stored_as_before(home: &Home, name: &str, bytes: &[u8]) {
    let shared = home.shared();
    put(&home.inbox(), name, bytes);
    let (folder, mut waits) = (OnDisk { root: home.inbox(), inbox: true }, Waits::default());
    for _ in 0..2 {
        take::sweep(&shared, Folder::Inbox, &folder, &mut waits);
        home.pass(10);
    }
    assert_eq!(stored(home, name), "waiting");
    let before = harvest_core::read::VERSION - 1;
    home.look(|m| m.pretend_reader_version(before));
    let (pages, _release, _begun, other) = odd();
    other.store(true, Ordering::SeqCst);
    let mut reader = Reader::of(before);
    while reader.step(&shared, &pages) {}
    assert_eq!(stored(home, name), "other-spreadsheet");
}

#[test]
fn an_export_dropped_in_before_counts_as_what_it_is_now() {
    let home = Home::new();
    stored_as_before(&home, "export 2024.xlsx", &export_workbook(MARK));
    // The reader of today reads again what an older one read, as it does when the reader's version goes up.
    let shared = home.shared();
    home.look(|m| m.pretend_reader_version(harvest_core::read::VERSION));
    let mut now = Reader::of(harvest_core::read::VERSION);
    while now.step(&shared, &free()) {}
    assert_eq!(stored(&home, "export 2024.xlsx"), "own-export");
}

#[test]
fn an_export_cannot_be_said_to_be_a_past_workbook() {
    let (home, intake, _) = two_books();
    put(&home.inbox(), "export 2023.xlsx", &export_workbook(MARK));
    work(&home, &intake);
    let document = home.look(|b| document_in(b, "export 2023.xlsx").as_str().to_owned());
    let books = vec![BookChoice { document, year: Some(2023) }];
    let done = intake.call(Call::ChooseBooks { books, last: vec![] });
    assert!(matches!(done, Done::Refused { code: FilingCode::NotThere, .. }), "{done:?}");
    assert_eq!(stored(&home, "export 2023.xlsx"), "own-export");
    assert_eq!(figures(&home).1, 2, "it teaches nothing");
}

#[test]
fn a_list_made_before_looks_again_at_each_zip_once_and_keeps_what_he_dismissed() {
    let stamp = Stamp { size: 4, changed: 9 };
    let mut seen = Seen::default();
    let mut zip = SeenFile::new(stamp, Outcome::NotTaken(Code::Archive));
    zip.dismissed = true;
    seen.folder_mut(Folder::Watched).insert("a.zip".into(), zip);
    seen.folder_mut(Folder::Watched).insert("b.exe".into(), SeenFile::new(stamp, Outcome::NotTaken(Code::Program)));
    let renewed = seen.renewed();
    assert!(renewed.folder(Folder::Watched)["a.zip"].recheck, "a zip is looked at again");
    assert!(!renewed.folder(Folder::Watched)["b.exe"].recheck, "nothing else is");
    assert_eq!(renewed.clone().renewed(), renewed, "once only");
}

#[test]
fn a_packet_he_dropped_in_before_is_told_for_what_it_is_and_another_zip_stays_dismissed() {
    let home = Home::new();
    let shared = home.shared();
    put(&home.inbox(), "packet.zip", &made_packet());
    put(&home.inbox(), "plain.zip", b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
    let (folder, mut waits) = (OnDisk { root: home.inbox(), inbox: true }, Waits::default());
    let sweep = |waits: &mut Waits| {
        for _ in 0..2 {
            take::sweep(&shared, Folder::Inbox, &folder, waits);
            home.pass(10);
        }
    };
    sweep(&mut waits);
    let outcome = |name: &str| super::locked(&shared.seen).folder(Folder::Inbox)[name].outcome.clone();
    assert_eq!((outcome("packet.zip"), outcome("plain.zip")), (Outcome::NotTaken(Code::OwnPacket), Outcome::NotTaken(Code::Archive)));
    // What the list of a program that had not heard of packets said: both were "a zip file", one dismissed.
    {
        let mut seen = super::locked(&shared.seen);
        for file in seen.folder_mut(Folder::Inbox).values_mut() {
            file.outcome = Outcome::NotTaken(Code::Archive);
        }
        seen.folder_mut(Folder::Inbox).get_mut("plain.zip").expect("seen").dismissed = true;
        seen.looked = 0;
        *seen = std::mem::take(&mut *seen).renewed();
    }
    sweep(&mut waits);
    assert_eq!((outcome("packet.zip"), outcome("plain.zip")), (Outcome::NotTaken(Code::OwnPacket), Outcome::NotTaken(Code::Archive)));
    let seen = super::locked(&shared.seen);
    let held = seen.folder(Folder::Inbox);
    assert!(!held["packet.zip"].dismissed && held["plain.zip"].dismissed, "he is not told again of what he dismissed");
    assert!(!held["packet.zip"].recheck && !held["plain.zip"].recheck, "each is looked at once");
}
