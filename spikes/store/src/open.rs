//! The layouts: how each gets from a file to a graph, and how long that takes.
#![allow(dead_code)] // the tests include these modules one by one
use crate::{make, measure};
use chacha20poly1305::{aead::{Aead, Payload}, XChaCha20Poly1305, XNonce};
use harvest_core::{graph::Records, journal::{DataKey, Journal}};
use oxigraph::{io::{RdfFormat, RdfParser}, sparql::{QueryResults, SparqlEvaluator}, store::{BulkLoader, Store}};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value as Json};
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, HashMap}, fs::File, io::{BufRead, BufReader, Write}, path::Path, process::Command};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Graph,
    J0,
    J1,
    S,
    STail,
    Y,
}
impl Layout {
    pub const ALL: [Layout; 6] = [Layout::Graph, Layout::J0, Layout::J1, Layout::S, Layout::STail, Layout::Y];
    pub fn name(self) -> &'static str {
        match self {
            Layout::Graph => "graph",
            Layout::J0 => "j0",
            Layout::J1 => "j1",
            Layout::S => "s",
            Layout::STail => "s-tail",
            Layout::Y => "y",
        }
    }
    pub fn parse(n: &str) -> Result<Self, String> {
        Layout::ALL.into_iter().find(|l| l.name() == n).ok_or(format!("unknown layout {n}"))
    }
}
pub struct Loaded {
    pub store: Store,
    /// Bytes this layout reads from its file before the total can be shown.
    pub bytes: u64,
    /// Layout Y: the years not yet opened.
    years: Option<Years>,
}
fn s(e: impl std::fmt::Display) -> String {
    e.to_string()
}
const COMMIT_EVERY: usize = 200_000;

/// Bulk loading with a new loader and a commit about every 200,000 statements.
struct Loader<'a> {
    store: &'a Store,
    loader: Option<BulkLoader<'a>>,
    pending: usize,
}
impl<'a> Loader<'a> {
    fn new(store: &'a Store) -> Self {
        Loader { store, loader: None, pending: 0 }
    }
    /// Parses and loads; nothing parsed is kept here.
    fn feed(&mut self, nquads: &[u8]) -> Result<(), String> {
        let store = self.store;
        let loader = self.loader.get_or_insert_with(|| store.bulk_loader().with_num_threads(4).with_max_memory_size_in_megabytes(100));
        let (mut n, mut bad) = (0, None);
        let quads = RdfParser::from_format(RdfFormat::NQuads).for_slice(nquads).map_while(|q| match q {
            Ok(q) => {
                n += 1;
                Some(q)
            }
            Err(e) => {
                bad = Some(e.to_string());
                None
            }
        });
        loader.load_quads(quads).map_err(s)?;
        if let Some(e) = bad {
            return Err(e);
        }
        self.pending += n;
        if self.pending >= COMMIT_EVERY {
            self.commit()?;
        }
        Ok(())
    }
    fn commit(&mut self) -> Result<(), String> {
        if let Some(l) = self.loader.take() {
            l.commit().map_err(s)?;
        }
        self.pending = 0;
        Ok(())
    }
}

fn unseal(cipher: &XChaCha20Poly1305, aad: &[u8], nonce: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    if nonce.len() != 24 {
        return None;
    }
    cipher.decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad }).ok()
}

/// A place in the hash chain.
#[derive(Clone, Copy)]
struct Link {
    at: i64,
    head: [u8; 32],
}
const START: Link = Link { at: 0, head: [0; 32] };

/// Reads rows `from.at+1 ..= to` once, checking each against the chain.
fn chain(db: &Connection, from: Link, to: i64, bytes: &mut u64, mut each: impl FnMut(i64, Vec<u8>, [u8; 32]) -> Result<(), String>) -> Result<Link, String> {
    let cipher = make::cipher();
    let mut q = db.prepare("SELECT seq,nonce,sealed FROM journal WHERE seq>? AND seq<=? ORDER BY seq").map_err(s)?;
    let mut rows = q.query([from.at, to]).map_err(s)?;
    let mut l = from;
    while let Some(r) = rows.next().map_err(s)? {
        let (seq, nonce, sealed): (i64, Vec<u8>, Vec<u8>) = (r.get(0).map_err(s)?, r.get(1).map_err(s)?, r.get(2).map_err(s)?);
        if seq != l.at + 1 {
            return Err(format!("record {} is missing or out of order", l.at + 1));
        }
        let aad = make::bound(seq, &l.head);
        let plain = unseal(&cipher, &aad, &nonce, &sealed).ok_or(format!("record {seq} does not open"))?;
        l = Link { at: seq, head: make::link(&aad, &nonce, &sealed) };
        *bytes += (nonce.len() + sealed.len()) as u64;
        each(seq, plain, l.head)?;
    }
    Ok(l)
}
fn check_head(db: &Connection, end: Link, bytes: &mut u64) -> Result<(), String> {
    let stored: Option<(Vec<u8>, Vec<u8>)> = db.query_row("SELECT nonce,sealed FROM head", [], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(s)?;
    let (n, sealed) = stored.ok_or("the head is missing")?;
    *bytes += (n.len() + sealed.len()) as u64;
    if unseal(&make::cipher(), b"harvest-head-1", &n, &sealed) != Some([&end.at.to_be_bytes()[..], &end.head].concat()) {
        return Err("the journal does not end where its head says".into());
    }
    Ok(())
}

type Hash16 = [u8; 16];
fn hash(line: &[u8]) -> Hash16 {
    let mut h = [0; 16];
    h.copy_from_slice(&Sha256::digest(line)[..16]);
    h
}
/// A payload is the length of what is removed, the removed lines, then the added lines.
fn sections(plain: &[u8]) -> Result<(&[u8], &[u8]), String> {
    let (n, rest) = plain.split_at_checked(8).ok_or("short change")?;
    let n = u64::from_be_bytes(n.try_into().map_err(s)?) as usize;
    rest.split_at_checked(n).ok_or_else(|| "short change".into())
}
fn lines(b: &[u8]) -> impl Iterator<Item = &[u8]> {
    b.split(|c| *c == b'\n').filter(|l| !l.is_empty())
}

/// Removals by line, with the last row that removes each; rows kept compressed.
#[derive(Default)]
struct Later {
    removed: HashMap<Hash16, i64>,
    rows: Vec<(i64, Vec<u8>)>,
}
impl Later {
    fn note(&mut self, seq: i64, packed: Vec<u8>) -> Result<(), String> {
        let plain = zstd::decode_all(&packed[..]).map_err(s)?;
        for l in lines(sections(&plain)?.0) {
            self.removed.insert(hash(l), seq);
        }
        self.rows.push((seq, packed));
        Ok(())
    }
    /// The lines added at `row` that no later row removes.
    fn keep(&self, row: i64, added: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(added.len());
        for l in lines(added) {
            if self.removed.is_empty() || self.removed.get(&hash(l)).is_none_or(|r| *r <= row) {
                out.extend_from_slice(l);
                out.push(b'\n');
            }
        }
        out
    }
    fn load(&mut self, loader: &mut Loader<'_>) -> Result<(), String> {
        for (seq, packed) in std::mem::take(&mut self.rows) {
            let plain = zstd::decode_all(&packed[..]).map_err(s)?;
            loader.feed(&self.keep(seq, sections(&plain)?.1))?;
        }
        Ok(())
    }
}

/// J1 up to a row, without the head check: the state the snapshot is written from.
pub fn replay_to(dir: &Path, to: i64) -> Result<Store, String> {
    let db = Connection::open(dir.join("j1.sqlite")).map_err(s)?;
    let store = Store::new().map_err(s)?;
    let mut later = Later::default();
    chain(&db, START, to, &mut 0, |seq, packed, _| later.note(seq, packed))?;
    let mut loader = Loader::new(&store);
    later.load(&mut loader)?;
    loader.commit()?;
    drop(loader);
    Ok(store)
}

struct Snapshot {
    count: u64,
    seq: i64,
    hash: [u8; 32],
}
fn snapshot(db: &Connection) -> Result<Snapshot, String> {
    let (total, seq, hash): (i64, i64, Vec<u8>) = db.query_row("SELECT total,seq,hash FROM snapshot WHERE block=0", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(|_| "there is no snapshot")?;
    let blocks: i64 = db.query_row("SELECT count(*) FROM snapshot", [], |r| r.get(0)).map_err(s)?;
    if blocks != total {
        return Err("a snapshot block is missing".into());
    }
    Ok(Snapshot { count: total as u64, seq, hash: hash.try_into().map_err(|_| "bad snapshot hash")? })
}
/// Each block is opened with the number, count, row and row hash bound in, then loaded.
fn load_snapshot(db: &Connection, snap: &Snapshot, later: &Later, loader: &mut Loader<'_>, bytes: &mut u64) -> Result<(), String> {
    let cipher = make::cipher();
    for block in 0..snap.count {
        let (nonce, sealed): (Vec<u8>, Vec<u8>) = db.query_row("SELECT nonce,sealed FROM snapshot WHERE block=?", [block as i64], |r| Ok((r.get(0)?, r.get(1)?))).map_err(s)?;
        *bytes += (nonce.len() + sealed.len()) as u64;
        let packed = unseal(&cipher, &make::snapshot_bound(block, snap.count, snap.seq, &snap.hash), &nonce, &sealed).ok_or(format!("snapshot block {block} does not open"))?;
        let plain = zstd::decode_all(&packed[..]).map_err(s)?;
        loader.feed(&later.keep(snap.seq, &plain))?;
    }
    Ok(())
}

/// Checks the rows the snapshot stands for, up to the hash it is bound to.
pub fn check_rest(dir: &Path) -> Result<(), String> {
    let db = Connection::open(dir.join("j1.sqlite")).map_err(s)?;
    let snap = snapshot(&db)?;
    let end = chain(&db, START, snap.seq, &mut 0, |_, _, _| Ok(()))?;
    if end.at != snap.seq || end.head != snap.hash {
        return Err("the older records do not match the snapshot".into());
    }
    Ok(())
}

/// What layout Y needs to open a year later: the checked snapshot header and the later rows' lines.
struct Years {
    db: Connection,
    seq: i64,
    hash: [u8; 32],
    /// Blocks in each part.
    blocks: [u64; make::PARTS],
    /// Lines of the later rows that are still live, per part, for the parts not yet open.
    tail: Vec<Vec<u8>>,
    later: Later,
}
impl Years {
    fn open(&self, part: usize, loader: &mut Loader<'_>, bytes: &mut u64) -> Result<(), String> {
        let cipher = make::cipher();
        let count = self.blocks[part];
        for block in 0..count {
            let (nonce, sealed): (Vec<u8>, Vec<u8>) = self.db.query_row("SELECT nonce,sealed FROM year_snapshot WHERE part=? AND block=?", [part as i64, block as i64], |r| Ok((r.get(0)?, r.get(1)?))).map_err(s)?;
            *bytes += (nonce.len() + sealed.len()) as u64;
            let packed = unseal(&cipher, &make::year_bound(part, block, count, self.seq, &self.hash), &nonce, &sealed).ok_or(format!("snapshot block {block} of part {part} does not open"))?;
            let plain = zstd::decode_all(&packed[..]).map_err(s)?;
            loader.feed(&self.later.keep(self.seq, &plain))?;
        }
        loader.feed(&self.tail[part])?;
        loader.commit()
    }
}

/// Every part is there, whole, and bound to the same row.
fn year_header(db: &Connection) -> Result<(i64, [u8; 32], [u64; make::PARTS]), String> {
    let mut q = db.prepare("SELECT part,total,seq,hash,count(*),min(total),min(seq),min(hash) FROM year_snapshot GROUP BY part ORDER BY part").map_err(s)?;
    let mut rows = q.query([]).map_err(s)?;
    let (mut at, mut blocks, mut bound) = (0, [0u64; make::PARTS], None::<(i64, Vec<u8>)>);
    while let Some(r) = rows.next().map_err(s)? {
        let (part, total, seq, hash, found): (i64, i64, i64, Vec<u8>, i64) = (r.get(0).map_err(s)?, r.get(1).map_err(s)?, r.get(2).map_err(s)?, r.get(3).map_err(s)?, r.get(4).map_err(s)?);
        if part != at as i64 || at >= make::PARTS || found != total {
            return Err("a year snapshot is missing blocks".into());
        }
        if bound.get_or_insert_with(|| (seq, hash.clone())) != &(seq, hash) {
            return Err("the year snapshots are not of one row".into());
        }
        blocks[at] = total as u64;
        at += 1;
    }
    let (seq, hash) = bound.ok_or("there are no year snapshots")?;
    if at != make::PARTS {
        return Err("a year snapshot is missing".into());
    }
    Ok((seq, hash.try_into().map_err(|_| "bad snapshot hash")?, blocks))
}

/// Checks the whole chain, then opens the shared graph and the newest year.
fn load_years(dir: &Path) -> Result<Loaded, String> {
    let db = Connection::open(dir.join("j1.sqlite")).map_err(s)?;
    let (seq, hash, blocks) = year_header(&db)?;
    let (mut bytes, mut later, mut at_snapshot) = (0, Later::default(), None);
    let end = chain(&db, START, i64::MAX, &mut bytes, |row, packed, head| {
        if row == seq {
            at_snapshot = Some(head);
        }
        if row > seq { later.note(row, packed) } else { Ok(()) }
    })?;
    check_head(&db, end, &mut bytes)?;
    if at_snapshot != Some(hash) {
        return Err("the snapshot does not match the records".into());
    }
    let ends: Vec<Vec<u8>> = (0..make::PARTS).map(|p| format!(" {} .", make::part_graph(p)).into_bytes()).collect();
    let mut tail = vec![Vec::new(); make::PARTS];
    for (row, packed) in std::mem::take(&mut later.rows) {
        let plain = zstd::decode_all(&packed[..]).map_err(s)?;
        for l in lines(&later.keep(row, sections(&plain)?.1)) {
            let part = ends.iter().position(|e| l.ends_with(e)).ok_or("a statement outside the known graphs")?;
            tail[part].extend_from_slice(l);
            tail[part].push(b'\n');
        }
    }
    let mut years = Years { db, seq, hash, blocks, tail, later };
    let store = Store::new().map_err(s)?;
    let mut loader = Loader::new(&store);
    for part in [0, make::PARTS - 1] {
        years.open(part, &mut loader, &mut bytes)?;
        years.tail[part] = Vec::new();
    }
    drop(loader);
    Ok(Loaded { store, bytes, years: Some(years) })
}

/// Opens the older years, if the layout left any.
pub fn open_all(loaded: &mut Loaded) -> Result<(), String> {
    if let Some(years) = loaded.years.take() {
        let mut loader = Loader::new(&loaded.store);
        for part in 1..make::PARTS - 1 {
            years.open(part, &mut loader, &mut 0)?;
        }
    }
    Ok(())
}

pub fn load(dir: &Path, layout: Layout) -> Result<Loaded, String> {
    let mut bytes = 0;
    if layout == Layout::Y {
        return load_years(dir);
    }
    if layout == Layout::J0 {
        let path = dir.join("j0.sqlite");
        let db = Connection::open(&path).map_err(s)?;
        bytes = db.query_row("SELECT (SELECT sum(length(nonce)+length(sealed)) FROM journal)+(SELECT sum(length(nonce)+length(sealed)) FROM head)", [], |r| r.get::<_, i64>(0)).map_err(s)? as u64;
        drop(db);
        let journal = Journal::open(&path, &DataKey::from_bytes(make::TEST_KEY)).map_err(s)?;
        let records = Records::load(journal).map_err(s)?;
        return Ok(Loaded { store: records.store().clone(), bytes, years: None });
    }
    let store = Store::new().map_err(s)?;
    let mut loader = Loader::new(&store);
    if layout == Layout::Graph {
        // The live statements alone, read a chunk at a time.
        let path = dir.join("live.nq");
        bytes = std::fs::metadata(&path).map_err(s)?.len();
        let mut reader = BufReader::new(File::open(&path).map_err(s)?);
        let mut chunk = Vec::new();
        loop {
            let more = reader.read_until(b'\n', &mut chunk).map_err(s)? > 0;
            if chunk.len() > 4_000_000 || (!more && !chunk.is_empty()) {
                loader.feed(&chunk)?;
                chunk.clear();
            }
            if !more {
                break;
            }
        }
        loader.commit()?;
        drop(loader);
        return Ok(Loaded { store, bytes, years: None });
    }
    let db = Connection::open(dir.join("j1.sqlite")).map_err(s)?;
    let mut later = Later::default();
    if layout == Layout::J1 {
        let end = chain(&db, START, i64::MAX, &mut bytes, |seq, packed, _| later.note(seq, packed))?;
        check_head(&db, end, &mut bytes)?;
    } else {
        let snap = snapshot(&db)?;
        // s checks the whole chain before use; s-tail starts from the hash the snapshot is bound to.
        let tail_only = layout == Layout::STail;
        let from = if tail_only { Link { at: snap.seq, head: snap.hash } } else { START };
        let mut at_snapshot = tail_only.then_some(snap.hash);
        let end = chain(&db, from, i64::MAX, &mut bytes, |seq, packed, head| {
            if seq == snap.seq {
                at_snapshot = Some(head);
            }
            if seq > snap.seq { later.note(seq, packed) } else { Ok(()) }
        })?;
        check_head(&db, end, &mut bytes)?;
        if at_snapshot != Some(snap.hash) {
            return Err("the snapshot does not match the records".into());
        }
        load_snapshot(&db, &snap, &later, &mut loader, &mut bytes)?;
    }
    later.load(&mut loader)?;
    loader.commit()?;
    drop(loader);
    Ok(Loaded { store, bytes, years: None })
}

/// Cents from an xsd:decimal as the store prints it.
fn cents(decimal: &str) -> Result<i64, String> {
    let (sign, d) = decimal.strip_prefix('-').map_or((1, decimal), |d| (-1, d));
    let (whole, part) = d.split_once('.').unwrap_or((d, ""));
    if part.len() > 2 {
        return Err(format!("not whole cents: {decimal}"));
    }
    Ok(sign * format!("{whole}{part:0<2}").parse::<i64>().map_err(s)?)
}

/// The year's total per category; a split charge counts by its parts.
pub fn totals(store: &Store, year: u32) -> Result<BTreeMap<String, i64>, String> {
    let q = format!("PREFIX h: <{}>
        SELECT ?c (SUM(?a) AS ?total) WHERE {{ GRAPH {} {{
          {{ ?t a h:Transaction ; h:amount ?a ; h:filing ?f . ?f h:category ?c . FILTER NOT EXISTS {{ ?s h:splitOf ?t }} }}
          UNION {{ ?s h:splitOf ?t . ?p h:partOf ?s ; h:amount ?a ; h:category ?c }}
        }} }} GROUP BY ?c", make::H, make::year_graph(year));
    let QueryResults::Solutions(solutions) = SparqlEvaluator::new().parse_query(&q).map_err(s)?.on_store(store).execute().map_err(s)? else {
        return Err("not a SELECT".into());
    };
    let mut out = BTreeMap::new();
    for row in solutions {
        let row = row.map_err(s)?;
        let (Some(c), Some(oxigraph::model::Term::Literal(total))) = (row.get("c"), row.get("total")) else {
            return Err("a total without a category".into());
        };
        out.insert(c.to_string(), cents(total.value())?);
    }
    Ok(out)
}

pub fn export(store: &Store) -> Vec<String> {
    let mut v: Vec<String> = store.iter().map(|q| q.map_or_else(|e| e.to_string(), |q| format!("{q} ."))).collect();
    v.sort();
    v
}

/// One timed run: load, total the newest year, say so, then report the peak.
pub fn child(dir: &Path, layout: Layout) -> Result<(), String> {
    let mut loaded = load(dir, layout)?;
    let total = totals(&loaded.store, make::YEARS[4])?;
    println!("TOTAL {}", json!({ "total": total, "bytes": loaded.bytes }));
    std::io::stdout().flush().map_err(s)?;
    if layout == Layout::STail {
        check_rest(dir)?;
    }
    println!("PEAK {}", measure::peak_bytes());
    if layout == Layout::Y {
        open_all(&mut loaded)?;
        println!("ALL_YEARS {}", measure::peak_bytes());
    }
    Ok(())
}

const DISK_BYTES_PER_MS: f64 = 150_000.0;

/// Runs every layout in fresh processes, in an order shuffled by the seed.
pub fn run(exe: &Path, dir: &Path, layouts: &[Layout], runs: usize, seed: u64, json_out: Option<&Path>) -> Result<(), String> {
    let meta = make::read_meta(dir)?;
    let expected = meta.expected.get(&meta.newest).ok_or("no expected totals")?;
    let once = |layout: Layout| -> Result<(f64, u64, u64, Option<u64>), String> {
        let t = measure::run_child(Command::new(exe).args(["child", "--layout", layout.name(), "--data"]).arg(dir))?;
        if !t.ok {
            return Err(format!("{}: the child failed", layout.name()));
        }
        let said: Json = serde_json::from_str(t.first.strip_prefix("TOTAL ").ok_or("no total")?).map_err(s)?;
        let total: BTreeMap<String, i64> = serde_json::from_value(said["total"].clone()).map_err(s)?;
        if &total != expected {
            return Err(format!("{}: wrong total", layout.name()));
        }
        let all_years = t.rest.iter().find_map(|l| l.strip_prefix("ALL_YEARS ")?.parse().ok());
        Ok((t.ms, measure::peak_of(&t), said["bytes"].as_u64().unwrap_or(0), all_years))
    };
    let load_at_start = measure::load_average();
    let mut order = Vec::new();
    for &l in layouts {
        once(l)?; // unmeasured: warms the file cache and the program
        order.extend((0..if l == Layout::J0 { runs.min(3) } else { runs }).map(|i| (l, i)));
    }
    measure::Rng(seed).shuffle(&mut order);
    let mut rows = Vec::new();
    for (position, &(l, i)) in order.iter().enumerate() {
        let load = measure::load_average();
        let (ms, peak, bytes, all_years) = once(l)?;
        eprintln!("run {}/{}: {} {:.0} ms, {:.0} MB, load {load:?}", position + 1, order.len(), l.name(), ms, peak as f64 / 1e6);
        rows.push(json!({ "layout": l.name(), "run": i + 1, "position": position + 1, "ms": ms.round(), "peak_bytes": peak, "peak_all_years_bytes": all_years, "bytes_read": bytes, "load_average": load }));
    }
    let mut summary = Vec::new();
    println!("| Layout | Runs | Median ms | Slowest ms | Under 5 s | Worst peak MB | MB read | Worst adjusted ms | Under 4 s adjusted | Result |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for &l in layouts {
        let mine: Vec<&Json> = rows.iter().filter(|r| r["layout"] == l.name()).collect();
        let n = mine.len();
        let ms: Vec<f64> = mine.iter().filter_map(|r| r["ms"].as_f64()).collect();
        let peak = mine.iter().filter_map(|r| r["peak_bytes"].as_u64()).max().unwrap_or(0);
        let bytes = mine.iter().filter_map(|r| r["bytes_read"].as_u64()).max().unwrap_or(0);
        let adjusted: Vec<f64> = ms.iter().map(|m| m + bytes as f64 / DISK_BYTES_PER_MS).collect();
        let need = (n * 8).div_ceil(9); // 8 of 9
        let under = ms.iter().filter(|m| **m < 5000.0).count();
        let margin = adjusted.iter().filter(|m| **m < 4000.0).count();
        let passes = under >= need && peak < 1_000_000_000;
        let verdict = match l {
            Layout::Graph if peak < 1_000_000_000 => "under the memory line",
            Layout::Graph => "OVER the memory line",
            _ if passes => "PASS",
            _ => "FAIL",
        };
        let slowest = ms.iter().copied().fold(0.0, f64::max);
        let worst_adjusted = adjusted.iter().copied().fold(0.0, f64::max);
        let median = measure::percentile(&ms, 50.0);
        println!("| {} | {n} | {median:.0} | {slowest:.0} | {under}/{n} | {:.0} | {:.1} | {worst_adjusted:.0} | {margin}/{n} | {verdict} |", l.name(), peak as f64 / 1e6, bytes as f64 / 1e6);
        let all_years = mine.iter().filter_map(|r| r["peak_all_years_bytes"].as_u64()).max();
        if let Some(p) = all_years {
            println!("| {} after all five years are open | {n} | | | | {:.0} | | | | recorded |", l.name(), p as f64 / 1e6);
        }
        summary.push(json!({ "layout": l.name(), "worst_peak_all_years_bytes": all_years, "runs": n, "median_ms": median, "slowest_ms": slowest, "under_5s": under, "worst_peak_bytes": peak, "bytes_read": bytes, "worst_adjusted_ms": worst_adjusted.round(), "under_4s_adjusted": margin, "passes": passes, "has_margin": passes && margin >= need }));
    }
    if let Some(path) = json_out {
        let mut data = serde_json::to_value(&meta).map_err(s)?;
        for k in ["expected", "accounts", "categories", "retired"] {
            data.as_object_mut().map(|o| o.remove(k));
        }
        let out = json!({ "spike": "S1", "system": measure::system(), "runner_image": runner_image(), "file_cache": "warm", "seed": seed,
            "load_average_at_start": load_at_start, "data": data, "summary": summary, "runs": rows });
        write_json(path, &out)?;
    }
    Ok(())
}

pub fn runner_image() -> Option<String> {
    Some(format!("{} {}", std::env::var("ImageOS").ok()?, std::env::var("ImageVersion").ok()?))
}
pub fn write_json(path: &Path, value: &Json) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(s)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(value).map_err(s)? + "\n").map_err(s)
}
