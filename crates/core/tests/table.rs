//! The table reader: bytes in, cells exactly as in the file, or a named refusal.
use harvest_core::{
    read::Refusal,
    rows::Region,
    table::{looks_like_text, rows},
};

/// The cells and numbers of a table that reads.
fn cells(text: &str) -> Vec<(u32, Vec<String>)> {
    match rows(text.as_bytes()) {
        Ok(records) => records.into_iter().map(|r| (r.number, r.cells)).collect(),
        Err(why) => panic!("refused: {why:?}"),
    }
}

fn row(number: u32, cells: &[&str]) -> (u32, Vec<String>) {
    (number, cells.iter().map(|c| (*c).to_owned()).collect())
}

fn at(column: i32, number: i32) -> Region {
    Region { page: 1, left: column, top: number, right: column + 1, bottom: number + 1 }
}

#[test]
fn the_table_reader_by_hand() {
    // The mark at the start, both line ends, and a last row without one.
    assert_eq!(cells("\u{FEFF}a,b\r\nc,d\ne,f"), [row(1, &["a", "b"]), row(2, &["c", "d"]), row(3, &["e", "f"])]);
    // Nothing is trimmed or evaluated.
    assert_eq!(cells(" a , =1+1 ,\n"), [row(1, &[" a ", " =1+1 ", ""])]);
    assert_eq!(cells("\"a \"\"b\"\" c\",\"x,y\"\r\n\"\",z\r\n"), [row(1, &["a \"b\" c", "x,y"]), row(2, &["", "z"])]);
    // A break in quotes is text and does not count; a title and a blank line do.
    assert_eq!(
        cells("title\n\nh,i\n\"1\r\n2\",\"3\r4\"\n5,6\n"),
        [row(1, &["title"]), row(2, &[""]), row(3, &["h", "i"]), row(4, &["1\r\n2", "3\r4"]), row(5, &["5", "6"])]
    );
    assert_eq!(cells(""), []);
    assert_eq!(cells("a,\n\n"), [row(1, &["a", ""]), row(2, &[""])]);

    let refused = |text: &str| rows(text.as_bytes()).err();
    assert_eq!(refused("a,\"b\nc"), Some(Refusal::CutShort));
    assert_eq!(refused("a,\"b\"\""), Some(Refusal::CutShort));
    assert_eq!(refused("a\rb\n"), Some(Refusal::BadTable(at(1, 1))));
    assert_eq!(refused("a\nb,c\r"), Some(Refusal::BadTable(at(2, 2))));
    assert_eq!(refused("\"x\"y\n"), Some(Refusal::BadTable(at(1, 1))));
    assert_eq!(refused("a,\"x\"\r"), Some(Refusal::BadTable(at(2, 1))));
    assert_eq!(refused("h\nq,5\" pipe\n"), Some(Refusal::BadTable(at(2, 2))));
    // Not UTF-8: a spreadsheet program saved it.
    assert_eq!(rows(b"a,\x92\n").err(), Some(Refusal::Resaved));
    assert_eq!(rows(&[0xFF, 0xFE, b'a', 0]).err(), Some(Refusal::Resaved));
}

#[test]
fn a_table_too_large_is_refused() {
    let wide = vec![b'a'; 20_000_000];
    assert_eq!(rows(&wide).map(|r| r.len()), Ok(1));
    assert_eq!(rows(&[wide, vec![b'a']].concat()).err(), Some(Refusal::TooLarge));
    let long = "a\n".repeat(200_000);
    assert_eq!(rows(long.as_bytes()).map(|r| r.len()), Ok(200_000));
    assert_eq!(rows((long + "a").as_bytes()).err(), Some(Refusal::TooLarge));
}

#[test]
fn text_is_no_zero_byte_and_not_a_pdf() {
    assert!(looks_like_text(b"a,b\n") && looks_like_text(b""));
    assert!(!looks_like_text(b"a\0b") && !looks_like_text(b"junk\n%PDF-1.4\n"));
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (self.0 >> 33) % n
    }
}

#[test]
fn any_table_comes_back() {
    const ODD: [&str; 14] = ["", "a", " ", ",", "\"", "\n", "\r\n", "\r", ";", "\t", "=1+1", "🏠", "\u{FEFF}", "é"];
    let mut rng = Rng(7);
    for seed in 0..2_000 {
        let table: Vec<Vec<String>> = (0..1 + rng.below(5))
            .map(|_| {
                (0..1 + rng.below(5)).map(|_| (0..rng.below(4)).map(|_| ODD[rng.below(14) as usize]).collect()).collect()
            })
            .collect();
        let quoted = |cell: &String, first: bool, rng: &mut Rng| {
            // A mark at the very start of the file would be taken off.
            let needed = cell.contains([',', '"', '\n', '\r']) || (first && cell.starts_with('\u{FEFF}'));
            if needed || rng.below(4) == 0 {
                format!("\"{}\"", cell.replace('"', "\"\""))
            } else {
                cell.clone()
            }
        };
        let mut text = String::new();
        for (n, row) in table.iter().enumerate() {
            let line: Vec<String> =
                row.iter().enumerate().map(|(i, c)| quoted(c, n == 0 && i == 0, &mut rng)).collect();
            text += &line.join(",");
            text += if rng.below(2) == 0 { "\n" } else { "\r\n" };
        }
        let got: Vec<Vec<String>> = cells(&text).into_iter().map(|r| r.1).collect();
        assert_eq!(got, table, "seed {seed}");
    }
}

#[test]
fn no_bytes_make_it_panic() {
    let mut rng = Rng(11);
    let odd = [b'"', b',', b'\r', b'\n', b'a', 0, 0xC3, 0xA9, 0xEF, 0xBB, 0xBF, b';'];
    for _ in 0..20_000 {
        let bytes: Vec<u8> = (0..rng.below(24)).map(|_| odd[rng.below(12) as usize]).collect();
        if let Ok(records) = rows(&bytes) {
            assert!(records.iter().enumerate().all(|(i, r)| r.number as usize == i + 1 && !r.cells.is_empty()));
        }
    }
}

/// F3: each cell costs memory, however empty.
#[test]
fn a_table_of_too_many_cells_is_refused() {
    let commas = |n: usize| ",".repeat(n);
    assert_eq!(rows(commas(249_999).as_bytes()).map(|r| r[0].cells.len()), Ok(250_000));
    assert_eq!(rows(commas(250_000).as_bytes()).err(), Some(Refusal::TooLarge));
    let many = (commas(999) + "\n").repeat(251);
    assert_eq!(rows(many.as_bytes()).err(), Some(Refusal::TooLarge));
}
