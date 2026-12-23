//! Section 7 of docs/specs/W0-spikes.md.
#![allow(dead_code)]
#[path = "../src/check.rs"]
mod check;
#[path = "../src/make.rs"]
mod make;
#[path = "../src/measure.rs"]
mod measure;
#[path = "../src/open.rs"]
mod open;

use check::{change_sets, Pairs, Validator, BREAKABLE, SHAPES};
use open::{export, load, Layout};
use oxigraph::{io::{RdfFormat, RdfParser}, model::Quad, store::Store};
use rusqlite::{params, Connection};
use std::{fs, path::{Path, PathBuf}, process::Command, sync::OnceLock};

const BIN: &str = env!("CARGO_BIN_EXE_store");
const H: &str = "https://example.org/harvest/spike#";
const SEALED: [Layout; 5] = [Layout::J0, Layout::J1, Layout::S, Layout::STail, Layout::Y];

/// Loads and then opens whatever the layout leaves for later.
fn everything(dir: &Path, layout: Layout) -> Result<open::Loaded, String> {
    let mut l = load(dir, layout)?;
    open::open_all(&mut l)?;
    Ok(l)
}

fn small() -> &'static (tempfile::TempDir, make::Meta) {
    static D: OnceLock<(tempfile::TempDir, make::Meta)> = OnceLock::new();
    D.get_or_init(|| {
        let d = tempfile::tempdir().unwrap();
        let m = make::make(1, 20_000, d.path()).unwrap();
        (d, m)
    })
}
fn quads(text: &str) -> Vec<Quad> {
    RdfParser::from_format(RdfFormat::NQuads).for_slice(text.as_bytes()).collect::<Result<_, _>>().unwrap()
}
fn store_of(q: &[Quad]) -> Store {
    let s = Store::new().unwrap();
    for x in q {
        s.insert(x).unwrap();
    }
    s
}

// ---- data ----

#[test]
fn same_seed_gives_same_sets_and_totals_and_another_differs() {
    let (d, m) = small();
    let again = tempfile::tempdir().unwrap();
    let m2 = make::make(1, 20_000, again.path()).unwrap();
    let other = tempfile::tempdir().unwrap();
    let m3 = make::make(2, 20_000, other.path()).unwrap();
    assert!(m.live.abs_diff(20_000) <= 200, "live triples {} not within 1% of 20000", m.live);
    assert_eq!(m.expected.len(), 5, "five tax years");
    assert_eq!(m.expected, m2.expected);
    assert_ne!(m.expected, m3.expected);
    let a = change_sets(d.path(), 7, 20, 4, 1).unwrap();
    let b = change_sets(again.path(), 7, 20, 4, 1).unwrap();
    let c = change_sets(other.path(), 7, 20, 4, 1).unwrap();
    assert_eq!(a.len(), 25);
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn journal_open_accepts_the_fast_written_files() {
    let (d, m) = small();
    for f in ["j0.sqlite", "j1.sqlite"] {
        let copy = tempfile::tempdir().unwrap();
        let p = copy.path().join(f);
        let _ = fs::copy(d.path().join(f), &p);
        let j = harvest_core::journal::Journal::open(&p, &harvest_core::journal::DataKey::from_bytes(make::TEST_KEY)).unwrap();
        assert!(m.journal_rows > 100, "journal rows {}", m.journal_rows);
        assert_eq!(j.len(), m.journal_rows, "{f}");
    }
}

#[test]
fn every_layout_gives_the_same_graph() {
    let (d, m) = small();
    assert!(m.removed > 0 && m.readded > 0, "removed {} re-added {}", m.removed, m.readded);
    assert!(m.snapshot_row > 0 && m.snapshot_row < m.journal_rows);
    let reference = export(&load(d.path(), Layout::J0).unwrap().store);
    assert_eq!(reference.len() as u64, m.live);
    // The writer's own live lines, byte for byte: removals are matched by line, so lines must be canonical.
    let mut written: Vec<String> = fs::read_to_string(d.path().join("live.nq")).unwrap_or_default().lines().map(str::to_owned).collect();
    written.sort();
    assert!(reference == written, "J0 export differs from the live lines");
    for l in [Layout::Graph, Layout::J1, Layout::S, Layout::STail, Layout::Y] {
        let got = export(&everything(d.path(), l).unwrap().store);
        assert!(got == reference, "{l:?} differs: {} against {}", got.len(), reference.len());
    }
    for l in SEALED {
        let t = open::totals(&load(d.path(), l).unwrap().store, m.newest).unwrap();
        assert_eq!(t, m.expected[&m.newest], "{l:?}");
    }
}

// ---- tampering ----

fn copy_of(d: &Path) -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    for f in ["j0.sqlite", "j1.sqlite", "meta.json", "live.nq"] {
        let _ = fs::copy(d.join(f), t.path().join(f));
    }
    t
}
fn sql(dir: &Path, statement: &str, row: i64) {
    for f in ["j0.sqlite", "j1.sqlite"] {
        let db = Connection::open(dir.join(f)).unwrap();
        let _ = db.execute(statement, params![row]);
    }
}
fn flip(dir: &Path, table: &str, key: &str, row: i64, column: &str) {
    for f in ["j0.sqlite", "j1.sqlite"] {
        let db = Connection::open(dir.join(f)).unwrap();
        let Ok(mut b) = db.query_row(&format!("SELECT {column} FROM {table} WHERE {key}=?"), [row], |r| r.get::<_, Vec<u8>>(0)) else { continue };
        b[3] ^= 1;
        db.execute(&format!("UPDATE {table} SET {column}=? WHERE {key}=?"), params![b, row]).unwrap();
    }
}
fn assert_refused(dir: &Path, layouts: &[Layout], what: &str) {
    for &l in layouts {
        assert!(everything(dir, l).is_err(), "{l:?} used a file with {what}");
    }
}

#[test]
fn an_old_row_changed_or_missing_is_refused_or_reported() {
    let (d, m) = small();
    for (what, row) in [("a changed byte", 2), ("a missing row", 3)] {
        let t = copy_of(d.path());
        if row == 2 {
            flip(t.path(), "journal", "seq", row, "sealed");
        } else {
            sql(t.path(), "DELETE FROM journal WHERE seq=?", row);
        }
        assert!(row < m.snapshot_row);
        assert_refused(t.path(), &[Layout::J0, Layout::J1, Layout::S, Layout::Y], what);
        assert!(load(t.path(), Layout::Y).is_err(), "y showed a year before checking the whole chain");
        assert!(load(t.path(), Layout::STail).is_ok(), "s-tail opens before the full check");
        assert!(open::check_rest(t.path()).is_err(), "s-tail full check missed {what}");
    }
}

#[test]
fn a_later_row_or_snapshot_changed_is_refused_by_every_layout() {
    let (d, m) = small();
    let later = m.snapshot_row + 1;
    let t = copy_of(d.path());
    flip(t.path(), "journal", "seq", later, "sealed");
    assert_refused(t.path(), &SEALED, "a changed later row");
    let t = copy_of(d.path());
    sql(t.path(), "DELETE FROM journal WHERE seq=?", later);
    assert_refused(t.path(), &SEALED, "a missing later row");
    let t = copy_of(d.path());
    sql(t.path(), "DELETE FROM journal WHERE seq=?", m.journal_rows);
    assert_refused(t.path(), &SEALED, "the last row cut off");
    for (what, statement) in [
        ("a changed snapshot byte", None),
        ("a missing snapshot block", Some("DELETE FROM snapshot WHERE block=?")),
        ("a changed snapshot row number", Some("UPDATE snapshot SET seq=seq-1 WHERE block>=?")),
        ("a changed snapshot row hash", Some("UPDATE snapshot SET hash=zeroblob(32) WHERE block>=?")),
    ] {
        let t = copy_of(d.path());
        match statement {
            None => flip(t.path(), "snapshot", "block", 0, "sealed"),
            Some(s) => sql(t.path(), s, 0),
        }
        assert_refused(t.path(), &[Layout::S, Layout::STail], what);
    }
}

#[test]
fn y_opens_the_shared_graph_and_newest_year_first_and_the_rest_on_demand() {
    let (d, m) = small();
    let mut l = load(d.path(), Layout::Y).unwrap();
    let count = |s: &Store, g: String| s.quads_for_pattern(None, None, None, Some(oxigraph::model::NamedNodeRef::new(g.trim_matches(['<', '>'])).unwrap().into())).count();
    assert!(count(&l.store, make::year_graph(m.newest)) > 0, "newest year not open");
    assert!(count(&l.store, make::SHARED.into()) > 0, "shared graph not open");
    assert_eq!(count(&l.store, make::year_graph(2021)), 0, "an older year was opened early");
    assert_eq!(open::totals(&l.store, m.newest).unwrap(), m.expected[&m.newest]);
    open::open_all(&mut l).unwrap();
    for year in make::YEARS {
        assert_eq!(open::totals(&l.store, year).unwrap(), m.expected[&year], "{year}");
    }
}

#[test]
fn a_changed_year_snapshot_is_refused_before_that_year_is_used() {
    let (d, _) = small();
    for (what, statement) in [
        ("a changed byte in an older year", None),
        ("a missing year", Some("DELETE FROM year_snapshot WHERE part=1 AND block>=?")),
        ("a block of another year", Some("UPDATE year_snapshot SET (nonce,sealed)=(SELECT nonce,sealed FROM year_snapshot WHERE part=2 AND block=0) WHERE part=1 AND block=?")),
        ("a changed row number", Some("UPDATE year_snapshot SET seq=seq-1 WHERE block>=?")),
        ("a changed row hash", Some("UPDATE year_snapshot SET hash=zeroblob(32) WHERE block>=?")),
    ] {
        let t = copy_of(d.path());
        match statement {
            None => {
                let db = Connection::open(t.path().join("j1.sqlite")).unwrap();
                let Ok(mut b) = db.query_row("SELECT sealed FROM year_snapshot WHERE part=1 AND block=0", [], |r| r.get::<_, Vec<u8>>(0)) else { panic!("no year snapshot to change") };
                b[3] ^= 1;
                db.execute("UPDATE year_snapshot SET sealed=? WHERE part=1 AND block=0", params![b]).unwrap();
            }
            Some(s) => sql(t.path(), s, 0),
        }
        assert_refused(t.path(), &[Layout::Y], what);
    }
}

// ---- timing ----

#[test]
fn a_wrong_expected_total_makes_the_run_an_error() {
    let (d, m) = small();
    let t = copy_of(d.path());
    let good = Command::new(BIN).args(["open", "--layout", "j1", "--runs", "1", "--data"]).arg(t.path()).output().unwrap();
    assert!(good.status.success(), "a right total must pass: {}", String::from_utf8_lossy(&good.stderr));
    let text = fs::read_to_string(t.path().join("meta.json")).unwrap();
    let cents = m.expected[&m.newest].values().next().copied().unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&text).unwrap();
    for v in json["expected"][m.newest.to_string()].as_object_mut().unwrap().values_mut() {
        if v.as_i64() == Some(cents) {
            *v = (cents + 1).into();
        }
    }
    fs::write(t.path().join("meta.json"), json.to_string()).unwrap();
    let bad = Command::new(BIN).args(["open", "--layout", "j1", "--runs", "1", "--data"]).arg(t.path()).output().unwrap();
    assert_eq!(bad.status.code(), Some(1));
}

#[test]
fn the_parent_times_the_child_and_reads_its_peak() {
    let probe = |sleep: &str, mb: &str| {
        let mut c = Command::new(BIN);
        c.args(["probe", "--sleep-ms", sleep, "--mb", mb]);
        measure::run_child(&mut c).unwrap()
    };
    probe("300", "200");
    let big = probe("300", "200");
    probe("0", "20");
    let little = probe("0", "20");
    assert!(big.ms >= 300.0 && big.ms < 600.0, "took {} ms", big.ms);
    let mb = measure::peak_of(&big) as f64 / 1e6;
    assert!((200.0..260.0).contains(&mb), "peak {mb} MB");
    let mb = measure::peak_of(&little) as f64 / 1e6;
    assert!(mb > 1.0 && mb < 60.0, "peak {mb} MB");
}

// ---- shapes ----

fn cases() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("cases");
    let mut v: Vec<PathBuf> = fs::read_dir(root).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}
struct Case {
    name: String,
    before: Vec<Quad>,
    remove: Vec<Quad>,
    add: Vec<Quad>,
    expect: Pairs,
}
fn case(dir: &Path) -> Case {
    let read = |f: &str| fs::read_to_string(dir.join(f)).unwrap();
    let expected = read("expected.txt");
    let mut lines = expected.lines();
    let verdict = lines.next().unwrap();
    let expect: Pairs = lines.filter(|l| !l.is_empty()).map(|l| {
        let (n, s) = l.split_once(' ').unwrap();
        (n.to_owned(), s.to_owned())
    }).collect();
    assert_eq!(verdict == "pass", expect.is_empty(), "{dir:?}");
    Case { name: dir.file_name().unwrap().to_string_lossy().into(), before: quads(&read("before.nq")), remove: quads(&read("remove.nq")), add: quads(&read("add.nq")), expect }
}
fn wrong_cases(v: &Validator) -> Vec<String> {
    cases().iter().map(|d| case(d)).filter_map(|c| {
        let got = v.check(&store_of(&c.before), &c.remove, &c.add).unwrap();
        (got != c.expect).then(|| format!("{}: got {got:?}", c.name))
    }).collect()
}

#[test]
fn every_shape_has_a_breaking_and_a_passing_case_and_each_before_conforms() {
    let v = Validator::new(SHAPES).unwrap();
    let all: Vec<Case> = cases().iter().map(|d| case(d)).collect();
    for shape in BREAKABLE {
        let iri = format!("<https://example.org/harvest/spike/shape#{shape}>");
        assert!(all.iter().any(|c| c.expect.iter().any(|p| p.1 == iri)), "no breaking case for {shape}");
        assert!(all.iter().any(|c| c.name == format!("{}-ok", shape.to_lowercase())), "no passing case for {shape}");
    }
    for c in &all {
        assert_eq!(v.full(&store_of(&c.before)).unwrap(), Pairs::new(), "{} before", c.name);
        // Whole-graph validation of the changed graph agrees with the hand-written verdict.
        let after = store_of(&c.before);
        for q in &c.remove {
            after.remove(q).unwrap();
        }
        for q in &c.add {
            after.insert(q).unwrap();
        }
        assert_eq!(v.full(&after).unwrap(), c.expect, "{} whole graph", c.name);
    }
}

#[test]
fn the_check_gives_the_hand_written_verdicts() {
    let v = Validator::new(SHAPES).unwrap();
    assert_eq!(wrong_cases(&v), Vec::<String>::new());
}

#[test]
fn dropping_the_walk_back_makes_a_labelled_case_fail() {
    let mut v = Validator::new(SHAPES).unwrap();
    assert!(wrong_cases(&v).is_empty(), "cases must pass with the walk back");
    v.walk_back = false;
    assert!(wrong_cases(&v).iter().any(|c| c.starts_with("unchanged-split")), "walk back not needed?");
}

fn iri(n: &str) -> String {
    format!("<urn:uuid:00000000-0000-4000-8000-{n:0>12}>")
}
/// Two charges in one category; the first is split.
fn two_charges() -> String {
    let g = "<urn:g>";
    let t = |s: &str, p: &str, o: &str| format!("{s} <{}> {o} {g} .\n", if p == "a" { "http://www.w3.org/1999/02/22-rdf-syntax-ns#type".to_owned() } else { format!("{H}{p}") });
    let class = |c: &str| format!("<{H}{c}>");
    let mut x = String::new();
    for (tx, f) in [("1", "3"), ("2", "4")] {
        x += &t(&iri(tx), "a", &class("Transaction"));
        x += &t(&iri(tx), "amount", "\"10\"^^<http://www.w3.org/2001/XMLSchema#decimal>");
        x += &t(&iri(tx), "filing", &iri(f));
        x += &t(&iri(f), "a", &class("Filing"));
        x += &t(&iri(f), "category", &iri("9"));
    }
    x += &t(&iri("9"), "a", &class("Category"));
    x += &t(&iri("5"), "a", &class("Split"));
    x += &t(&iri("5"), "splitOf", &iri("1"));
    for p in ["6", "7"] {
        x += &t(&iri(p), "a", &class("Part"));
        x += &t(&iri(p), "partOf", &iri("5"));
        x += &t(&iri(p), "amount", "\"5\"^^<http://www.w3.org/2001/XMLSchema#decimal>");
    }
    x
}

#[test]
fn the_affected_set_includes_the_split_when_only_a_part_changes() {
    let v = Validator::new(SHAPES).unwrap();
    let s = store_of(&quads(&two_charges()));
    let change = quads(&format!("{} <{H}amount> \"5\"^^<http://www.w3.org/2001/XMLSchema#decimal> <urn:g> .\n", iri("6")));
    let a = v.affected(&s, &change, &[]).unwrap();
    assert!(a.contains(&iri("5")), "{a:?}");
    assert!(a.contains(&iri("6")));
    assert!(!a.contains(&iri("2")) && !a.contains(&iri("1")), "{a:?}");
}

#[test]
fn filing_one_charge_affects_it_and_its_split_and_no_other_charge() {
    let v = Validator::new(SHAPES).unwrap();
    let s = store_of(&quads(&two_charges()));
    let change = quads(&format!("{} <{H}category> {} <urn:g> .\n", iri("3"), iri("9")));
    let a = v.affected(&s, &change, &change).unwrap();
    assert_eq!(a, [iri("1"), iri("3"), iri("5")].into_iter().collect());
}

#[test]
fn an_unknown_or_malformed_constraint_stops_at_start_up() {
    assert!(Validator::new(SHAPES).is_ok());
    let with = |extra: &str| format!("{SHAPES}\ns:TxDate {extra} .\n");
    let bad = [
        with("sh:maxLenght 3"),
        with("sh:uniqueLang true"),
        with("sh:pattern \"[\""),
        with("sh:pattern 5"),
        SHAPES.replace("sh:path h:date ; sh:minCount 1", "sh:path h:date ; sh:minCount \"one\""),
        SHAPES.replace("sh:path h:date ; sh:minCount 1", "sh:path h:date ; sh:minCount -1"),
        SHAPES.replace("h:reads ( h:splitOf h:amount ), ( [ sh:inversePath h:partOf ] h:amount ) .", "a sh:NodeShape ."),
    ];
    for (i, ttl) in bad.iter().enumerate() {
        assert!(Validator::new(ttl).is_err(), "bad shapes {i} accepted");
    }
}

#[test]
fn generated_change_sets_get_the_verdict_the_generator_names() {
    let (d, _) = small();
    let v = Validator::new(SHAPES).unwrap();
    let store = load(d.path(), Layout::J1).unwrap().store;
    assert_eq!(v.full(&store).unwrap(), Pairs::new(), "the data conforms");
    let sets = change_sets(d.path(), 3, 56, 56, 2).unwrap();
    assert_eq!(sets.len(), 114);
    let invalid: Vec<_> = sets.iter().filter(|s| !s.expect.is_empty()).collect();
    assert_eq!(invalid.len(), 28);
    for shape in BREAKABLE {
        assert!(invalid.iter().any(|s| s.expect.iter().any(|p| p.1.ends_with(&format!("#{shape}>")))), "{shape} never broken");
    }
    let before = export(&store);
    for (i, s) in sets.iter().enumerate() {
        assert_eq!(v.check(&store, &s.remove, &s.add).unwrap(), s.expect, "set {i} {}", s.kind);
    }
    assert!(export(&store) == before, "rolled back");
}
