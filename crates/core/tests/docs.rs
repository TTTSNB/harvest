//! What a file is, and a stored file that is not yet read. Every value here is invented.
mod common;
use common::*;
use harvest_core::kind::{self, Class, NotTaken};
use harvest_core::model::{check, lit::Time, *};

/// A zip with these names in its central directory and nothing in them.
fn zip(names: &[&str]) -> Vec<u8> {
    let (mut files, mut directory) = (Vec::new(), Vec::new());
    for name in names {
        let at = files.len() as u32;
        files.extend(b"PK\x03\x04");
        files.extend([0; 22]);
        files.extend((name.len() as u16).to_le_bytes());
        files.extend([0; 2]);
        files.extend(name.as_bytes());
        directory.extend(b"PK\x01\x02");
        directory.extend([0; 24]);
        directory.extend((name.len() as u16).to_le_bytes());
        directory.extend([0; 12]);
        directory.extend(at.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let (at, size) = (files.len() as u32, directory.len() as u32);
    let mut out = [files, directory].concat();
    out.extend(b"PK\x05\x06");
    out.extend([0; 4]);
    out.extend((names.len() as u16).to_le_bytes());
    out.extend((names.len() as u16).to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0; 2]);
    out
}

fn ftyp(brand: &[u8; 4]) -> Vec<u8> {
    [&[0, 0, 0, 24][..], b"ftyp", brand, &[0; 4], b"mif0", brand, &[0; 8]].concat()
}

fn samples() -> Vec<(&'static str, Vec<u8>, Class, &'static str)> {
    use Class::{Later, NotTaken as No, ReadNow, Unknown};
    let after = |start: &[u8]| [start, &[0, 1, 2, 3, 0, 0, 0, 9][..]].concat();
    let link = after(&[0x4c, 0, 0, 0, 1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
    vec![
        ("a.jpg", b"%PDF-1.4 invented".to_vec(), ReadNow, "application/pdf"),
        ("a.zip", [&[b' '; 1019][..], b"%PDF-"].concat(), ReadNow, "application/pdf"),
        ("a.pdf", after(&[0xff, 0xd8, 0xff, 0xe0]), Later, "image/jpeg"),
        ("b.pdf", after(b"\x89PNG\r\n\x1a\n"), Later, "image/png"),
        ("c.pdf", after(b"II*\0"), Later, "image/tiff"),
        ("d.pdf", after(b"MM\0*"), Later, "image/tiff"),
        ("e.pdf", after(b"RIFF\x10\0\0\0WEBPVP8 "), Later, "image/webp"),
        ("f.pdf", after(b"GIF87a"), Later, "image/gif"),
        ("g.pdf", after(b"GIF89a"), Later, "image/gif"),
        ("h.pdf", ftyp(b"heic"), Later, "image/heic"),
        ("i.pdf", ftyp(b"heix"), Later, "image/heic"),
        ("j.pdf", ftyp(b"hevc"), Later, "image/heic"),
        ("k.pdf", ftyp(b"mif1"), Later, "image/heic"),
        ("l.pdf", ftyp(b"msf1"), Later, "image/heic"),
        ("m.pdf", zip(&["[Content_Types].xml", "xl/workbook.xml"]), ReadNow, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        ("n.pdf", zip(&["[Content_Types].xml", "word/document.xml"]), Later, "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        ("o.pdf", after(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]), ReadNow, "application/x-ole-storage"),
        ("p.pdf", b"date,amount\r\n2025-01-02,9.00\r\n".to_vec(), Later, "text/plain"),
        ("q.pdf", vec![1, 2, 0, 3], Unknown, "application/octet-stream"),
        ("r.pdf", Vec::new(), No(NotTaken::Empty), "application/octet-stream"),
        ("s.pdf", zip(&["a/b.txt"]), No(NotTaken::Archive), "application/zip"),
        ("t.pdf", zip(&["[Content_Types].xml", "ppt/presentation.xml"]), No(NotTaken::Archive), "application/zip"),
        ("u.pdf", zip(&["xl/workbook.xml"]), No(NotTaken::Archive), "application/zip"),
        ("v.pdf", after(b"Rar!\x1a\x07\x01\0"), No(NotTaken::Archive), "application/vnd.rar"),
        ("w.pdf", after(b"7z\xbc\xaf\x27\x1c"), No(NotTaken::Archive), "application/x-7z-compressed"),
        ("x.pdf", after(b"MZ\x90\0"), No(NotTaken::Program), "application/x-msdownload"),
        ("y.pdf", link, No(NotTaken::Shortcut), "application/x-ms-shortcut"),
    ]
}

#[test]
fn k1_each_kind_is_known_by_its_start() {
    for (name, bytes, class, media_type) in samples() {
        let found = kind::of(&bytes);
        assert_eq!((found.class, found.media_type), (class, media_type), "{name}");
    }
    for ending in ["gsheet", "gdoc", "gslides", "gform", "gdraw", "GDoc"] {
        let found = kind::of_name(&format!("x.{ending}")).expect(ending);
        assert_eq!(found.class, Class::NotTaken(NotTaken::GoogleLink));
    }
    assert_eq!(kind::of_name("x.pdf"), None);
    assert_eq!(kind::of_name("gdoc"), None);
}

/// A small generator: the tests are the same every run.
struct Seeded(u64);
impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
}

#[test]
fn k1_no_input_makes_it_panic() {
    let samples = samples();
    let mut r = Seeded(1);
    for i in 0..20_000 {
        let mut bytes = if i % 4 == 0 {
            let n = r.below(3_000);
            r.bytes(n)
        } else {
            samples[r.below(samples.len())].1.clone()
        };
        for _ in 0..r.below(4) {
            if !bytes.is_empty() {
                let at = r.below(bytes.len());
                bytes[at] = if r.below(2) == 0 { 0xff } else { r.next() as u8 };
            }
        }
        if r.below(3) == 0 {
            bytes.truncate(r.below(bytes.len() + 1));
        }
        kind::of(&bytes);
    }
}

/// The export without the row numbers, the file's name and the time it was added.
fn comparable(export: &str) -> Vec<String> {
    let skip = ["ns#number>", "ns#fileName>", "ns#addedAt>"];
    let mut out: Vec<String> = export.lines().filter(|l| !skip.iter().any(|s| l.contains(s))).map(str::to_owned).collect();
    out.sort();
    out
}

fn june() -> harvest_core::read::Reading {
    card("1111", Some((2025, 5, 21)), (2025, 6, 20), &[on(1_250, (2025, 6, 2))])
}

fn store(w: &mut World, f: &File, now: Time) -> Option<i64> {
    let built = store_change(&w.model, f, &mut Context { now, mint: &mut w.mint }).expect("builds");
    built.map(|b| w.commit(b))
}

#[test]
fn m1_a_stored_file_is_read_later_and_keeps_its_first_name() {
    let later = Time(NOW.0 + 100);
    let reading = june();
    let mut w = World::new();
    let unread = File { pages: None, ..file(1, "first.pdf") };
    assert!(store(&mut w, &unread, NOW).is_some());
    assert!(w.model.document(&doc(1)).expect("state") == State::Waiting);
    assert!(store(&mut w, &unread, later).is_none(), "twice");
    let rows = w.model.documents();
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert!(row.id == doc(1) && row.name == "first.pdf" && row.added == NOW && row.bytes == 1_000 && row.media_type == "application/pdf");
    assert!(row.state == State::Waiting && row.period.is_none() && row.lines == 0 && row.account.is_none() && row.read_by.is_none());

    let renamed = file(1, "second.pdf");
    let intake = Intake { file: renamed, reading: &reading, account: Account::ByRule, pairs: &[], accepted: None, click: None };
    let built = statement_change(&w.model, &intake, &mut Context { now: later, mint: &mut w.mint }).expect("builds").expect("new");
    w.commit(built);
    let mut alone = World::new();
    let built = statement_change(&alone.model, &intake, &mut Context { now: later, mint: &mut alone.mint }).expect("builds").expect("new");
    alone.commit(built);
    assert_eq!(comparable(&w.export()), comparable(&alone.export()));
    let export = w.export();
    assert_eq!(export.matches("ns#addedAt>").count(), 1);
    assert_eq!(export.matches("ns#fileName>").count(), 1);
    assert_eq!(export.matches("ns#pageCount>").count(), 1, "added by the reading");
    assert!(matches!(w.model.document(&doc(1)).expect("state"), State::In(_)));
    let row = &w.model.documents()[0];
    assert!(row.name == "first.pdf" && row.added == NOW);
    assert!(row.lines == 1 && row.read_by == Some(harvest_core::read::VERSION) && row.account.is_some());
    assert!(row.period == Some([date((2025, 5, 21)), date((2025, 6, 20))]));
    assert_eq!(check::all(&w.model).expect("checks"), vec![]);
}

#[test]
fn m1_a_refusal_of_a_stored_file_and_the_order_of_the_list() {
    let mut w = World::new();
    store(&mut w, &file(2, "b.pdf"), NOW);
    store(&mut w, &file(3, "a.pdf"), NOW);
    store(&mut w, &file(4, "z.pdf"), Time(NOW.0 - 1));
    let names: Vec<String> = w.model.documents().into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["z.pdf", "a.pdf", "b.pdf"]);
    let renamed = file(2, "other.pdf");
    let built = refused_change(&w.model, &renamed, Refused::Stopped, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
    w.commit(built);
    assert!(w.model.document(&doc(2)).expect("state") == State::Refused { name: "reader-stopped".into(), against: None });
    let row = w.model.documents().into_iter().find(|r| r.id == doc(2)).expect("there");
    assert!(row.name == "b.pdf" && row.read_by == Some(harvest_core::read::VERSION) && row.period.is_none());
    assert_eq!(check::all(&w.model).expect("checks"), vec![]);
}

#[test]
fn m1_a_document_id_gives_its_hash_back() {
    let hash: [u8; 32] = std::array::from_fn(|i| (i * 7 + 3) as u8);
    assert_eq!(ids::DocumentId::of(&hash).sha256(), hash);
}
