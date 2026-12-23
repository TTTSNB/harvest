//! Compressed rows and an empty log (docs/specs/W1-intake.md section 4): J1 to J5.
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};
use harvest_core::{graph::{Change, Records}, journal::{DataKey, Error, Journal}};
use oxigraph::{io::{RdfFormat, RdfParser}, model::Quad, store::Store};
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::{io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};

const LIMIT: usize = 64 << 20;
const DECIMAL: &str = "^^<http://www.w3.org/2001/XMLSchema#decimal>";
const INTEGER: &str = "^^<http://www.w3.org/2001/XMLSchema#integer>";

fn key() -> DataKey { DataKey::from_bytes([1; 32]) }
fn file() -> (tempfile::TempDir, PathBuf) { let d = tempfile::tempdir().unwrap(); let p = d.path().join("records.harvest"); (d, p) }
fn quads(s: &str) -> Vec<Quad> { RdfParser::from_format(RdfFormat::NQuads).for_slice(s.as_bytes()).map(|q| q.unwrap()).collect() }
fn records(p: &Path) -> Records { Records::load(Journal::open(p, &key()).unwrap()).unwrap() }
fn rows(p: &Path) -> Vec<Vec<u8>> {
    let mut v = vec![];
    Journal::open(p, &key()).unwrap().replay(|_, b| v.push(b.to_vec())).unwrap();
    v
}
/// The plain payload of a change, as every version writes it.
fn plain(remove: &str, add: &str) -> Vec<u8> { [&(remove.len() as u64).to_be_bytes()[..], remove.as_bytes(), add.as_bytes()].concat() }
fn packed(plain: &[u8], stated: u32) -> Vec<u8> { [&[1u8][..], &stated.to_be_bytes(), &zstd::bulk::compress(plain, 3).unwrap()].concat() }
fn small(plain: &[u8]) -> Vec<u8> { packed(plain, plain.len() as u32) }
/// Writes a journal whose rows are correctly sealed and chained and hold exactly these bytes.
fn forge(p: &Path, payloads: &[Vec<u8>]) {
    drop(Journal::open(p, &key()).unwrap());
    let cipher = XChaCha20Poly1305::new((&[1u8; 32]).into());
    let db = Connection::open(p).unwrap();
    db.execute_batch("PRAGMA synchronous=OFF; BEGIN; DELETE FROM journal; DELETE FROM head").unwrap();
    let seal = |n: u8, aad: &[u8], msg: &[u8]| cipher.encrypt(XNonce::from_slice(&[n; 24]), Payload { msg, aad }).unwrap();
    let mut head = [0u8; 32];
    for (i, payload) in payloads.iter().enumerate() {
        let seq = i as i64 + 1;
        let aad = [&b"harvest-journal-1"[..], &seq.to_be_bytes(), &head].concat();
        let sealed = seal(1, &aad, payload);
        db.execute("INSERT INTO journal(seq,nonce,sealed) VALUES(?,?,?)", params![seq, [1u8; 24], sealed]).unwrap();
        head = Sha256::new().chain_update(&aad).chain_update([1u8; 24]).chain_update(&sealed).finalize().into();
    }
    let seq = payloads.len() as i64;
    if seq > 0 {
        let sealed = seal(2, b"harvest-head-1", &[&seq.to_be_bytes()[..], &head].concat());
        db.execute("INSERT INTO head(one,seq,nonce,sealed) VALUES(1,?,?,?)", params![seq, [2u8; 24], sealed]).unwrap();
    }
    db.execute_batch("COMMIT").unwrap();
}
struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 % n }
}

/// J1: `data/journal-plain.harvest` was written by the code before compressed rows.
#[test]
fn j1_an_old_file_reads_the_same_and_takes_new_rows() {
    let (_d, p) = file();
    std::fs::write(&p, include_bytes!("data/journal-plain.harvest")).unwrap();
    let t = |s: &str, p: &str, o: &str| format!("<urn:h:{s}> <urn:h:{p}> {o} <urn:h:g> .\n");
    let money = |v: &str| format!("\"{v}\"{DECIMAL}");
    let memo = t("t2", "memo", "\"invented garden shop\"");
    // The store keeps one form of a number, so row 2 takes away the amount that row 1 wrote as 91.30.
    let old = vec![
        plain("", &[t("t1", "amount", &money("91.30")), t("t2", "amount", &money("8.96")), memo.clone()].concat()),
        plain(&t("t1", "amount", &money("91.3")), &t("t1", "amount", &money("19.37"))),
        plain(&memo, ""),
        plain("", &memo),
    ];
    assert_eq!(rows(&p), old);
    let graph = [t("t1", "amount", &money("19.37")), t("t2", "amount", &money("8.96")), memo].concat();
    let mut r = records(&p);
    assert_eq!(r.export().unwrap(), graph.trim_end());
    let many: String = (0..100).map(|i| t(&format!("n{i}"), "memo", "\"invented new line\"")).collect();
    assert_eq!(r.commit(&Change { add: quads(&many), ..Default::default() }).unwrap(), 5);
    let after = r.export().unwrap();
    drop(r);
    assert_eq!(records(&p).export().unwrap(), after);
    assert_eq!(rows(&p)[..4], old[..]);
    assert_eq!(rows(&p)[4], plain("", &many));
    let stored: i64 = Connection::open(&p).unwrap().query_row("SELECT length(sealed) FROM journal WHERE seq=5", [], |r| r.get(0)).unwrap();
    assert!((stored as usize) < many.len() / 4, "the new row takes {stored} bytes for {}", many.len());
}

/// J2: loading gives what applying row by row gives.
#[test]
fn j2_the_loaded_graph_equals_row_by_row_application() {
    let lines: Vec<String> = ["urn:h:a", "urn:h:b"].iter().map(|s| format!("<{s}>")).chain(["_:c".into()]).flat_map(|s| {
        // Several spellings of one value: the store keeps one of them.
        [format!("\"1.5\"{DECIMAL}"), format!("\"1.50\"{DECIMAL}"), format!("\"7\"{INTEGER}"), format!("\"007\"{INTEGER}"), "\"tea\"".into(), "<urn:h:o>".into()]
            .into_iter().flat_map(move |o| [format!("{s} <urn:h:p> {o} .\n"), format!("{s} <urn:h:p> {o} <urn:h:g> .\n")])
    }).collect();
    for seed in 1..=300u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let pick = |rng: &mut Rng, n: u64| (0..rng.below(n)).map(|_| lines[rng.below(lines.len() as u64) as usize].as_str()).collect::<String>();
        let oracle = Store::new().unwrap();
        let payloads: Vec<Vec<u8>> = (0..2 + rng.below(10)).map(|_| {
            let (remove, add) = (pick(&mut rng, 5), pick(&mut rng, 8));
            let mut t = oracle.start_transaction().unwrap();
            for q in quads(&remove) { t.remove(&q); }
            for q in quads(&add) { t.insert(&q); }
            t.commit().unwrap();
            let p = plain(&remove, &add);
            if rng.below(2) == 0 { p } else { small(&p) }
        }).collect();
        let (_d, p) = file();
        forge(&p, &payloads);
        let mut want: Vec<String> = oracle.iter().map(|q| format!("{} .", q.unwrap())).collect();
        want.sort();
        assert_eq!(records(&p).export().unwrap(), want.join("\n"), "seed {seed}");
    }
}

/// The bulk loader is committed every 200,000 statements, to bound its memory: here after the
/// second of four rows, with rows and removals to come.
#[test]
fn j2_a_history_larger_than_one_bulk_commit_loads_whole() {
    let line = |r: usize, i: usize| format!("<urn:h:{r}-{i}> <urn:h:p> \"tea\" .\n");
    let rows: Vec<Vec<u8>> = (0..4).map(|r| {
        let add: String = (0..110_000).map(|i| line(r, i)).collect();
        small(&plain(&if r >= 2 { line(r - 2, 0) } else { String::new() }, &add))
    }).collect();
    let (_d, p) = file();
    forge(&p, &rows);
    let loaded = records(&p);
    assert_eq!(loaded.store().len().unwrap(), 4 * 110_000 - 2);
    for (r, i, there) in [(0, 0, false), (1, 0, false), (0, 1, true), (1, 109_999, true), (2, 0, true), (3, 109_999, true)] {
        assert_eq!(loaded.store().contains(&quads(&line(r, i))[0]).unwrap(), there, "{r}-{i}");
    }
}

/// A row that cannot be read back would close the whole file for good, so it is never written.
#[test]
fn a_change_that_cannot_be_read_back_is_refused() {
    use oxigraph::model::{GraphName, Literal, NamedNode};
    let good = NamedNode::new("urn:h:a").unwrap();
    let (_d, p) = file();
    let mut r = records(&p);
    r.commit(&Change { remove: vec![], add: quads("<urn:h:a> <urn:h:p> \"tea\" .") }).unwrap();
    let before = r.export().unwrap();
    for bad in ["urn:h:a b", "urn:h:a> <urn:h:p> <urn:h:x> .\n<urn:h:b", "no scheme", ""] {
        let quad = Quad::new(NamedNode::new_unchecked(bad), good.clone(), Literal::from(1), GraphName::DefaultGraph);
        assert!(r.commit(&Change { remove: vec![], add: vec![quad.clone()] }).is_err(), "added {bad:?}");
        assert!(r.commit(&Change { remove: vec![quad], add: vec![] }).is_err(), "removed {bad:?}");
    }
    assert_eq!((r.export().unwrap(), rows(&p).len()), (before.clone(), 1));
    drop(r);
    assert_eq!(records(&p).export().unwrap(), before);
}

/// The file itself says to drop new rows: a change is not called saved.
#[test]
fn a_row_the_file_drops_is_not_called_saved() {
    let (_d, p) = file();
    Journal::open(&p, &key()).unwrap().append(b"\0one").unwrap();
    Connection::open(&p).unwrap().execute_batch("CREATE TRIGGER t BEFORE INSERT ON journal BEGIN SELECT RAISE(IGNORE); END").unwrap();
    let mut j = Journal::open(&p, &key()).unwrap();
    assert!(j.append(b"\0two").is_err());
    assert_eq!((j.len(), rows(&p).len()), (1, 1));
}

fn refused_as_damaged(payload: Vec<u8>, what: &str) {
    let (_d, p) = file();
    forge(&p, &[payload]);
    match Journal::open(&p, &key()) {
        Err(Error::Damaged(1)) => {}
        other => panic!("{what}: {:?}", other.map(|j| j.len())),
    }
}
#[test]
fn j3_a_wrong_frame_is_damaged() {
    let good = plain("", "<urn:h:a> <urn:h:p> \"invented invented invented invented\" .\n");
    let n = good.len() as u32;
    let whole = small(&good);
    let (_d, p) = file();
    forge(&p, std::slice::from_ref(&whole));
    assert_eq!(rows(&p), std::slice::from_ref(&good));
    for cut in 0..whole.len() { refused_as_damaged(whole[..cut].to_vec(), &format!("cut at {cut}")); }
    for stated in [n + 1, LIMIT as u32, LIMIT as u32 + 1, u32::MAX, n - 1, 0] { refused_as_damaged(packed(&good, stated), &format!("length {stated}")); }
    for first in [2, 255] { refused_as_damaged([&[first][..], &whole[1..]].concat(), &format!("first byte {first}")); }
    refused_as_damaged([&whole[..], b"x"].concat(), "a byte after the frame");
    refused_as_damaged([&whole[..], &whole[5..]].concat(), "a second frame");
    // A frame that holds more than the limit and says so.
    refused_as_damaged(small(&vec![0; LIMIT + 1]), "too long");
}
#[test]
fn j3_no_bytes_make_it_panic() {
    let mut rng = Rng(5);
    for _ in 0..300 {
        let (_d, p) = file();
        let mut payload: Vec<u8> = (0..rng.below(60)).map(|_| rng.below(256) as u8).collect();
        if let Some(first) = payload.first_mut() { *first = rng.below(2) as u8; }
        forge(&p, &[payload]);
        let _ = Journal::open(&p, &key()).map(Records::load);
    }
    let (_d, p) = file();
    forge(&p, &[small(&plain("", "<urn:h:a> <urn:h:p> \"tea\" .\n")), plain("<urn:h:a> <urn:h:p> \"tea\" .\n", "")]);
    let sound = std::fs::read(&p).unwrap();
    for _ in 0..300 {
        let (_d, q) = file();
        let mut bytes = sound.clone();
        for _ in 0..1 + rng.below(4) { let at = rng.below(bytes.len() as u64) as usize; bytes[at] ^= 1 << rng.below(8); }
        if rng.below(4) == 0 { bytes.truncate(rng.below(bytes.len() as u64) as usize); }
        std::fs::write(&q, bytes).unwrap();
        let _ = Journal::open(&q, &key()).map(Records::load);
    }
}
#[test]
fn j3_a_change_over_the_limit_is_refused_and_nothing_is_written() {
    let (_d, p) = file();
    let mut j = Journal::open(&p, &key()).unwrap();
    assert_eq!(j.append(&vec![0; LIMIT]).unwrap(), 1);
    let before = std::fs::read(&p).unwrap();
    assert!(matches!(j.append(&vec![0; LIMIT + 1]), Err(Error::TooBig)));
    assert_eq!((j.len(), std::fs::read(&p).unwrap() == before), (1, true));
    assert_eq!(j.append(b"next").unwrap(), 2);
    drop(j);
    assert_eq!(rows(&p).iter().map(Vec::len).collect::<Vec<_>>(), [LIMIT, 4]);
}
/// Any bytes come back as they went in, whichever form is kept.
#[test]
fn every_payload_comes_back_as_it_went_in() {
    let mut rng = Rng(9);
    let noise: Vec<u8> = (0..4000).map(|i| if i == 0 { 0 } else { rng.below(256) as u8 }).collect();
    let all = [vec![], vec![0], vec![1], vec![2, 3], noise, plain("", ""), vec![7; 4000]];
    let (_d, p) = file();
    let mut j = Journal::open(&p, &key()).unwrap();
    for b in &all { j.append(b).unwrap(); }
    drop(j);
    assert_eq!(rows(&p), all);
    let stored: i64 = Connection::open(&p).unwrap().query_row("SELECT length(sealed) FROM journal WHERE seq=5", [], |r| r.get(0)).unwrap();
    assert_eq!(stored, 4000 + 16, "noise is kept plain");
}

fn log_is_empty(p: &Path) -> bool { std::fs::metadata(p.with_file_name("records.harvest-wal")).map_or(true, |m| m.len() == 0) }
fn alone(p: &Path) -> usize {
    let (_d, copy) = file();
    std::fs::copy(p, &copy).unwrap();
    rows(&copy).len()
}
#[test]
fn j4_the_records_file_alone_holds_every_row() {
    let (_d, p) = file();
    let mut j = Journal::open(&p, &key()).unwrap();
    for i in 1..=50 {
        j.append(format!("change {i}").as_bytes()).unwrap();
        assert!(log_is_empty(&p), "after commit {i}");
        assert_eq!(alone(&p), i);
    }
}
#[test]
fn j4_a_reader_delays_nothing_and_the_log_empties_afterwards() {
    let (_d, p) = file();
    let mut j = Journal::open(&p, &key()).unwrap();
    j.append(b"first").unwrap();
    let reader = Connection::open(&p).unwrap();
    reader.execute_batch("BEGIN").unwrap();
    assert_eq!(reader.query_row("SELECT count(*) FROM journal", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    for i in 0..20 { j.append(format!("change {i}").as_bytes()).unwrap(); }
    assert!(!log_is_empty(&p), "the reader holds the log");
    reader.execute_batch("COMMIT").unwrap();
    j.append(b"last").unwrap();
    assert!(log_is_empty(&p));
    assert_eq!(alone(&p), 22);
}

const CHILD: &str = "HARVEST_J5_FILE";
/// Row `seq` of the killed writer: several sizes, so a kill can fall anywhere in a write.
fn row(seq: i64) -> Vec<u8> { format!("invented row {seq};").repeat(1 + (seq as usize * 37) % 400).into_bytes() }
/// The process that J5 kills. Without the variable it does nothing.
#[test]
fn j5_child() {
    let Some(p) = std::env::var_os(CHILD) else { return };
    let say = |s: String| { let mut out = std::io::stdout(); out.write_all(s.as_bytes()).unwrap(); out.flush().unwrap(); };
    say("\nstarted\n".into());
    let mut j = Journal::open(Path::new(&p), &key()).unwrap();
    say("open\n".into());
    for _ in 0..10_000 {
        let seq = j.append(&row(j.len() + 1)).unwrap();
        say(format!("done {seq}\n"));
    }
}
/// J5 (G6): 1,000 kills. Every row whose `append` returned is there.
#[test]
fn j5_a_killed_writer_loses_no_row_it_was_told_about() {
    let exe = std::env::current_exe().unwrap();
    let told: i64 = std::thread::scope(|scope| {
        (0..4u64).map(|worker| {
            let exe = &exe;
            scope.spawn(move || {
                let mut rng = Rng(0x2545_f491_4f6c_dd1d ^ std::process::id() as u64 ^ (worker << 32));
                let (mut d, mut p) = file();
                let (mut acked, mut told) = (0i64, 0);
                for run in 0..250 {
                    // A journal is used for some runs, then a new one, so that checking it stays short.
                    if run % 25 == 0 { (d, p) = file(); acked = 0; }
                    let mut child = Command::new(exe).args(["--exact", "j5_child", "--nocapture", "--test-threads=1"]).env(CHILD, &p).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
                    let mut out = BufReader::new(child.stdout.take().unwrap()).lines();
                    // One kill in ten falls while the journal is being opened. The others come after none or one
                    // accepted row and a random wait, so how fast the disk is does not decide what is tried.
                    let opening = run % 10 == 9;
                    let mark = if opening { "started" } else { "open" };
                    assert!(out.by_ref().any(|l| l.unwrap() == mark), "the writer did not start");
                    for _ in 0..if opening { 0 } else { rng.below(2) } {
                        let l = out.next().expect("the writer went on").unwrap();
                        acked = l.strip_prefix("done ").and_then(|n| n.parse().ok()).expect("a row number");
                        told += 1;
                    }
                    std::thread::sleep(Duration::from_micros(rng.below(10_000)));
                    let ended = child.try_wait().unwrap();
                    assert!(ended.is_none(), "the writer stopped by itself: {ended:?}");
                    child.kill().unwrap();
                    child.wait().unwrap();
                    for l in out.map(Result::unwrap) {
                        if let Some(n) = l.strip_prefix("done ").and_then(|n| n.parse().ok()) { acked = n; told += 1; }
                    }
                    let mut there = 0;
                    Journal::open(&p, &key()).unwrap_or_else(|e| panic!("run {run}: {e}")).replay(|seq, b| { assert_eq!(b, row(seq), "run {run}"); there = seq; }).unwrap();
                    assert!(there >= acked, "run {run}: row {acked} was accepted, {there} are there");
                }
                drop(d);
                told
            })
        }).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).sum()
    });
    println!("J5: {told} appends reported to the parent");
    assert!(told >= 300, "only {told} rows were reported: the kills came too early to show anything");
}
