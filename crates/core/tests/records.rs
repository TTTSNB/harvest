//! What must hold for the records file: nothing lost, nothing readable, nothing altered unnoticed.
use harvest_core::{graph::{Change, Records}, journal::{DataKey, Error, Journal}};
use oxigraph::model::{GraphName, Literal, NamedNode, Quad};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

fn key(b: u8) -> DataKey { DataKey::from_bytes([b; 32]) }
fn file() -> (tempfile::TempDir, PathBuf) { let d = tempfile::tempdir().unwrap(); let p = d.path().join("records.harvest"); (d, p) }
fn filled(n: usize) -> (tempfile::TempDir, PathBuf) {
    let (d, p) = file();
    let mut j = Journal::open(&p, &key(1)).unwrap();
    for i in 0..n { j.append(format!("change {i}").as_bytes()).unwrap(); }
    (d, p)
}
fn sql(p: &Path, s: &str) { Connection::open(p).unwrap().execute_batch(s).unwrap(); }
fn reopen(p: &Path) -> Result<Vec<String>, Error> {
    let j = Journal::open(p, &key(1))?;
    let mut v = vec![];
    j.replay(|_, b| v.push(String::from_utf8(b.to_vec()).unwrap()))?;
    Ok(v)
}
fn quad(s: &str, v: &str) -> Quad { Quad::new(NamedNode::new(format!("urn:h:{s}")).unwrap(), NamedNode::new("urn:h:amount").unwrap(), Literal::from(v), GraphName::DefaultGraph) }

#[test]
fn keeps_every_change_in_order_after_reopening() { let (_d, p) = filled(5); assert_eq!(reopen(&p).unwrap(), (0..5).map(|i| format!("change {i}")).collect::<Vec<_>>()); }
#[test]
fn wrong_key_opens_nothing() { let (_d, p) = filled(1); assert!(matches!(Journal::open(&p, &key(2)), Err(Error::Sealed(_)))); }
#[test]
fn file_holds_no_readable_text() {
    let (_d, p) = filled(3);
    for f in std::fs::read_dir(p.parent().unwrap()).unwrap() { let b = std::fs::read(f.unwrap().path()).unwrap(); assert!(!b.windows(6).any(|w| w == b"change")); }
}
#[test]
fn notices_an_edited_row() { let (_d, p) = filled(3); sql(&p, "UPDATE journal SET sealed=zeroblob(length(sealed)) WHERE seq=2"); assert!(matches!(reopen(&p), Err(Error::Sealed(2)))); }
#[test]
fn notices_a_row_missing_from_the_middle() { let (_d, p) = filled(3); sql(&p, "DELETE FROM journal WHERE seq=2"); assert!(matches!(reopen(&p), Err(Error::Order(2)))); }
#[test]
fn notices_rows_cut_from_the_end() { let (_d, p) = filled(3); sql(&p, "DELETE FROM journal WHERE seq=3"); assert!(matches!(reopen(&p), Err(Error::Order(_)))); }
#[test]
fn notices_two_rows_swapped() {
    let (_d, p) = filled(3);
    sql(&p, "UPDATE journal SET seq=-1 WHERE seq=1; UPDATE journal SET seq=1 WHERE seq=2; UPDATE journal SET seq=2 WHERE seq=-1");
    assert!(matches!(reopen(&p), Err(Error::Sealed(1))));
}
#[test]
fn notices_a_removed_end_marker() { let (_d, p) = filled(2); sql(&p, "DELETE FROM head"); assert!(matches!(reopen(&p), Err(Error::Order(_)))); }
#[test]
fn will_not_touch_records_from_a_newer_version() { let (_d, p) = filled(1); sql(&p, "PRAGMA user_version=99"); assert!(matches!(reopen(&p), Err(Error::Newer(99)))); }
#[test]
fn a_second_writer_cannot_overwrite_the_first() {
    let (_d, p) = filled(1);
    let (mut a, mut b) = (Journal::open(&p, &key(1)).unwrap(), Journal::open(&p, &key(1)).unwrap());
    a.append(b"from a").unwrap();
    assert!(b.append(b"from b").is_err());
    assert_eq!(reopen(&p).unwrap(), ["change 0", "from a"]);
}
#[test]
fn graph_is_the_same_after_restart_and_a_correction_replaces_the_value() {
    let (_d, p) = file();
    let mut r = Records::load(Journal::open(&p, &key(1)).unwrap()).unwrap();
    r.commit(&Change { add: vec![quad("t1", "91.37"), quad("t2", "8.96")], ..Default::default() }).unwrap();
    r.commit(&Change { remove: vec![quad("t1", "91.37")], add: vec![quad("t1", "19.37")] }).unwrap();
    let before = r.export().unwrap();
    assert!(before.contains("19.37") && !before.contains("91.37"));
    assert_eq!(r.store().len().unwrap(), 2);
    drop(r);
    assert_eq!(Records::load(Journal::open(&p, &key(1)).unwrap()).unwrap().export().unwrap(), before);
}
#[test]
fn a_damaged_change_is_reported_not_skipped() {
    let (_d, p) = file();
    Journal::open(&p, &key(1)).unwrap().append(b"short").unwrap();
    assert!(matches!(Records::load(Journal::open(&p, &key(1)).unwrap()), Err(harvest_core::graph::Error::Change(1))));
}
#[test]
fn random_keys_differ() {
    let (_d, p) = file();
    Journal::open(&p, &DataKey::random().unwrap()).unwrap().append(b"x").unwrap();
    assert!(Journal::open(&p, &DataKey::random().unwrap()).is_err());
}
