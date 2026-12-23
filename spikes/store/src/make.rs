//! Invented records from a seed: the model, its N-Quads lines, the sealed journal and snapshot.
//! Lines are written in the store's canonical form, because removals are matched line by line.
#![allow(dead_code)] // the tests include these modules one by one
use crate::{measure::Rng, open};
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, HashSet}, fs, io::Write, path::Path, time::Instant};

pub const TEST_KEY: [u8; 32] = [0x5a; 32];
pub const H: &str = "https://example.org/harvest/spike#";
pub const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
pub const SHARED: &str = "<https://example.org/harvest/spike/shared>";
pub const YEARS: [u32; 5] = [2021, 2022, 2023, 2024, 2025];
pub const SNAPSHOT_BLOCK: usize = 10_000;
/// Cumulative share of the triples by the end of each year; the newest holds 30%.
const YEAR_END: [f64; 5] = [0.175, 0.35, 0.525, 0.70, 1.0];
const PER_TX: f64 = 42.6;

pub fn year_graph(year: u32) -> String {
    format!("<https://example.org/harvest/spike/year/{year}>")
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Meta {
    pub seed: u64,
    pub triples_target: u64,
    pub live: u64,
    pub newest: u32,
    pub transactions: u64,
    pub splits: u64,
    pub imports: u64,
    pub answers: u64,
    pub journal_rows: i64,
    pub removed: u64,
    pub readded: u64,
    pub avg_line_bytes: f64,
    pub triples_per_transaction: f64,
    pub snapshot_row: i64,
    pub tail_triples_added: u64,
    pub snapshot_ms: f64,
    pub snapshot_bytes: u64,
    pub y_snapshot_ms: f64,
    pub y_snapshot_bytes: u64,
    pub j0_file_bytes: u64,
    pub j1_file_bytes: u64,
    pub live_file_bytes: u64,
    pub triples_by_year: BTreeMap<u32, u64>,
    pub expected: BTreeMap<u32, BTreeMap<String, i64>>,
    pub accounts: Vec<String>,
    pub categories: Vec<String>,
    pub retired: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Value {
    pub id: String,
    pub field: String,
    pub text: String,
    pub page: u64,
    pub region: String,
    pub method: String,
    pub at: String,
    pub confidence: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Filing {
    pub id: String,
    pub category: String,
    pub method: String,
    pub at: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Part {
    pub id: String,
    pub cents: i64,
    pub category: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Split {
    pub id: String,
    pub parts: Vec<Part>,
}
/// One charge and everything said about it. Ids are bare UUIDs; an empty field is not written.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tx {
    pub year: u32,
    pub id: String,
    pub account: String,
    pub date: String,
    pub cents: i64,
    pub description: String,
    pub reference: String,
    pub direction: String,
    pub import: String,
    pub row: u64,
    pub values: Vec<Value>,
    pub filing: Filing,
    pub filing_linked: bool,
    pub split: Option<Split>,
    /// (subject id, predicate, object term) written as given, for breaking shapes.
    pub extra: Vec<(String, String, String)>,
}

pub fn iri(id: &str) -> String {
    format!("<urn:uuid:{id}>")
}
fn class(name: &str) -> String {
    format!("<{H}{name}>")
}
pub fn text(v: &str) -> String {
    format!("\"{v}\"")
}
pub fn typed(v: &str, datatype: &str) -> String {
    format!("\"{v}\"^^<{XSD}{datatype}>")
}
/// Canonical xsd:decimal for a number of cents.
pub fn decimal(cents: i64) -> String {
    let a = cents.unsigned_abs();
    let s = format!("{}{}.{:02}", if cents < 0 { "-" } else { "" }, a / 100, a % 100);
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}
pub fn line(id: &str, predicate: &str, object: &str, graph: &str) -> String {
    if predicate == "a" {
        format!("<urn:uuid:{id}> <{RDF_TYPE}> {object} {graph} .")
    } else {
        format!("<urn:uuid:{id}> <{H}{predicate}> {object} {graph} .")
    }
}

impl Tx {
    pub fn lines(&self) -> Vec<String> {
        let g = year_graph(self.year);
        let mut out = Vec::with_capacity(48);
        let mut put = |s: &str, p: &str, o: String| out.push(line(s, p, &o, &g));
        let t = &self.id;
        put(t, "a", class("Transaction"));
        put(t, "account", iri(&self.account));
        if !self.date.is_empty() {
            put(t, "date", typed(&self.date, "date"));
        }
        put(t, "amount", typed(&decimal(self.cents), "decimal"));
        put(t, "description", text(&self.description));
        put(t, "bankReference", text(&self.reference));
        put(t, "direction", text(&self.direction));
        put(t, "import", iri(&self.import));
        put(t, "row", typed(&self.row.to_string(), "integer"));
        for v in &self.values {
            put(t, "extracted", iri(&v.id));
            put(&v.id, "a", class("Value"));
            put(&v.id, "field", text(&v.field));
            put(&v.id, "text", text(&v.text));
            put(&v.id, "page", typed(&v.page.to_string(), "integer"));
            put(&v.id, "region", text(&v.region));
            put(&v.id, "method", text(&v.method));
            put(&v.id, "at", if v.at.contains('T') { typed(&v.at, "dateTime") } else { text(&v.at) });
            put(&v.id, "confidence", typed(&v.confidence, "decimal"));
        }
        let f = &self.filing;
        if self.filing_linked {
            put(t, "filing", iri(&f.id));
        }
        put(&f.id, "a", class("Filing"));
        if !f.category.is_empty() {
            put(&f.id, "category", iri(&f.category));
        }
        put(&f.id, "method", text(&f.method));
        put(&f.id, "at", typed(&f.at, "dateTime"));
        if let Some(s) = &self.split {
            put(&s.id, "a", class("Split"));
            put(&s.id, "splitOf", iri(t));
            for p in &s.parts {
                put(&p.id, "a", class("Part"));
                put(&p.id, "partOf", iri(&s.id));
                put(&p.id, "amount", typed(&decimal(p.cents), "decimal"));
                put(&p.id, "category", iri(&p.category));
            }
        }
        for (s, p, o) in &self.extra {
            put(s, p, o.clone());
        }
        out
    }
}

/// Lines only in `before`, then lines only in `after`.
pub fn diff(before: &[String], after: &[String]) -> (Vec<String>, Vec<String>) {
    let b: HashSet<&String> = before.iter().collect();
    let a: HashSet<&String> = after.iter().collect();
    (before.iter().filter(|l| !a.contains(l)).cloned().collect(), after.iter().filter(|l| !b.contains(l)).cloned().collect())
}

pub struct Gen {
    pub rng: Rng,
    pub accounts: Vec<String>,
    pub categories: Vec<String>,
}

const SYLLABLES: [&str; 24] = ["bar", "cor", "del", "fen", "gal", "hol", "jun", "kel", "lim", "mar", "nor", "pel", "quin", "ros", "sil", "tam", "ul", "ver", "wil", "yor", "zan", "bro", "cli", "dru"];

impl Gen {
    /// A 36-character identifier.
    pub fn id(&mut self) -> String {
        let (a, b) = (self.rng.next(), self.rng.next());
        format!("{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xfff, 0x8000 | ((b >> 48) & 0x3fff), b & 0xffff_ffff_ffff)
    }
    fn word(&mut self) -> String {
        (0..self.rng.between(2, 4)).map(|_| SYLLABLES[self.rng.below(24) as usize]).collect::<String>().to_uppercase()
    }
    pub fn pick(&mut self, from: &[String]) -> String {
        from[self.rng.below(from.len() as u64) as usize].clone()
    }
    pub fn category(&mut self) -> String {
        let i = self.rng.below(self.categories.len() as u64) as usize;
        self.categories[i].clone()
    }
    pub fn category_other_than(&mut self, old: &str) -> String {
        loop {
            let c = self.category();
            if c != old {
                return c;
            }
        }
    }
    pub fn moment(&mut self, year: u32) -> String {
        format!("{year}-{:02}-{:02}T{:02}:{:02}:{:02}Z", self.rng.between(1, 12), self.rng.between(1, 28), self.rng.below(24), self.rng.below(60), self.rng.below(60))
    }
    pub fn tx(&mut self, year: u32, month: u64, account: &str, import: &str, row: u64, split: bool) -> Tx {
        let day = self.rng.between(1, 28);
        let size = 10u64.pow(self.rng.between(2, 5) as u32);
        let cents = self.rng.between(50, size) as i64 * if self.rng.below(20) == 0 { -1 } else { 1 };
        let prefix = ["SQ *", "TST* ", "POS ", "ACH ", "", ""][self.rng.below(6) as usize];
        let mut description = format!("{prefix}{} {}", self.word(), self.word());
        if self.rng.below(3) > 0 {
            description += &format!(" #{:04}", self.rng.below(10_000));
        }
        if self.rng.below(3) == 0 {
            description += &format!(" {} ST", self.word());
        }
        let reference: String = (0..12).map(|_| b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789"[self.rng.below(32) as usize] as char).collect();
        let at = self.moment(year);
        let date = format!("{year}-{month:02}-{day:02}");
        let page = 1 + row / 30;
        let method = ["pdf-text", "pdf-text", "pdf-text", "ocr"][self.rng.below(4) as usize];
        let mut fields = vec![("amount", format!("${}", decimal(cents))), ("date", format!("{month:02}/{day:02}/{}", year % 100)), ("description", description.clone())];
        if self.rng.below(10) == 0 {
            fields.push(("reference", reference.clone()));
        }
        let values = fields.into_iter().enumerate().map(|(i, (field, raw))| Value {
            id: self.id(),
            field: field.into(),
            text: raw,
            page,
            region: format!("0.{:03},0.{:03},0.{:03},0.012", 50 + i as u64 * 230 + self.rng.below(30), self.rng.between(100, 899), self.rng.between(80, 300)),
            method: method.into(),
            at: at.clone(),
            confidence: decimal(self.rng.between(60, 99) as i64),
        }).collect();
        let category = self.category();
        let split = (split && cents.abs() >= 100).then(|| {
            let id = self.id();
            let n = self.rng.between(2, 3) as i64;
            let parts = (0..n).map(|i| Part { id: self.id(), cents: if i == 0 { cents - (cents / n) * (n - 1) } else { cents / n }, category: self.category() }).collect();
            Split { id, parts }
        });
        Tx {
            year, id: self.id(), account: account.into(), date, cents, description, reference,
            direction: if cents < 0 { "credit" } else { "debit" }.into(), import: import.into(), row,
            values,
            filing: Filing { id: self.id(), category, method: if self.rng.below(3) == 0 { "suggested" } else { "rule" }.into(), at },
            filing_linked: true, split, extra: vec![],
        }
    }
    /// One statement import: its own lines and its charges.
    pub fn import(&mut self, year: u32, rows: u64) -> (Vec<String>, Vec<Tx>) {
        let id = self.id();
        let i = self.rng.below(self.accounts.len() as u64) as usize;
        let account = self.accounts[i].clone();
        let month = self.rng.between(1, 12);
        let g = year_graph(year);
        let lines = vec![
            line(&id, "a", &class("Import"), &g),
            line(&id, "account", &iri(&account), &g),
            line(&id, "rowCount", &typed(&rows.to_string(), "integer"), &g),
            line(&id, "fileName", &text(&format!("statement-{year}-{month:02}-{}.pdf", &id[..8])), &g),
        ];
        let txs = (1..=rows).map(|row| {
            let split = self.rng.below(100) < 6;
            self.tx(year, month, &account, &id, row, split)
        }).collect();
        (lines, txs)
    }
}

fn s(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn cipher() -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new((&TEST_KEY).into())
}
/// The associated data and chain link of `harvest_core::journal`, copied: they are private there.
pub fn bound(seq: i64, previous: &[u8; 32]) -> Vec<u8> {
    let mut a = b"harvest-journal-1".to_vec();
    a.extend(seq.to_be_bytes());
    a.extend(previous);
    a
}
pub fn link(aad: &[u8], nonce: &[u8], sealed: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(aad);
    h.update(nonce);
    h.update(sealed);
    h.finalize().into()
}
pub fn snapshot_bound(block: u64, count: u64, seq: i64, hash: &[u8]) -> Vec<u8> {
    let mut a = b"harvest-snapshot-1".to_vec();
    a.extend(block.to_be_bytes());
    a.extend(count.to_be_bytes());
    a.extend(seq.to_be_bytes());
    a.extend(hash);
    a
}
/// Layout Y's parts: the shared graph, then one per tax year.
pub fn part_graph(part: usize) -> String {
    part.checked_sub(1).map_or_else(|| SHARED.to_owned(), |i| year_graph(YEARS[i]))
}
pub const PARTS: usize = 6;
/// As `snapshot_bound`, with the part bound in too.
pub fn year_bound(part: usize, block: u64, count: u64, seq: i64, hash: &[u8]) -> Vec<u8> {
    let mut a = b"harvest-year-1".to_vec();
    a.extend((part as u64).to_be_bytes());
    a.extend(snapshot_bound(block, count, seq, hash));
    a
}
fn seal(cipher: &XChaCha20Poly1305, aad: &[u8], plain: &[u8]) -> Result<([u8; 24], Vec<u8>), String> {
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut nonce).map_err(s)?;
    let sealed = cipher.encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad }).map_err(s)?;
    Ok((nonce, sealed))
}
fn section(lines: &[String]) -> Vec<u8> {
    let mut out = Vec::new();
    for l in lines {
        out.extend_from_slice(l.as_bytes());
        out.push(b'\n');
    }
    out
}

/// The same sealed row format as `harvest_core::journal`, written in one transaction.
struct Writer {
    db: Connection,
    cipher: XChaCha20Poly1305,
    compress: bool,
    seq: i64,
    head: [u8; 32],
    heads: Vec<[u8; 32]>,
}
impl Writer {
    fn create(path: &Path, compress: bool) -> Result<Self, String> {
        let db = Connection::open(path).map_err(s)?;
        db.execute_batch("CREATE TABLE journal(seq INTEGER PRIMARY KEY, nonce BLOB NOT NULL, sealed BLOB NOT NULL) STRICT;
            CREATE TABLE head(one INTEGER PRIMARY KEY CHECK(one=1), seq INTEGER NOT NULL, nonce BLOB NOT NULL, sealed BLOB NOT NULL) STRICT;
            PRAGMA user_version=1; BEGIN;").map_err(s)?;
        Ok(Writer { db, cipher: cipher(), compress, seq: 0, head: [0; 32], heads: vec![] })
    }
    fn append(&mut self, plain: &[u8]) -> Result<(), String> {
        let packed;
        let payload = if self.compress {
            packed = zstd::bulk::compress(plain, 3).map_err(s)?;
            &packed[..]
        } else {
            plain
        };
        self.seq += 1;
        let aad = bound(self.seq, &self.head);
        let (nonce, sealed) = seal(&self.cipher, &aad, payload)?;
        self.head = link(&aad, &nonce, &sealed);
        self.heads.push(self.head);
        self.db.prepare_cached("INSERT INTO journal(seq,nonce,sealed) VALUES(?,?,?)").map_err(s)?.execute(params![self.seq, &nonce[..], sealed]).map_err(s)?;
        Ok(())
    }
    fn finish(&mut self) -> Result<(), String> {
        let (nonce, sealed) = seal(&self.cipher, b"harvest-head-1", &[&self.seq.to_be_bytes()[..], &self.head].concat())?;
        self.db.execute("INSERT INTO head(one,seq,nonce,sealed) VALUES(1,?,?,?)", params![self.seq, &nonce[..], sealed]).map_err(s)?;
        self.db.execute_batch("COMMIT;").map_err(s)
    }
}

struct Journals {
    j0: Writer,
    j1: Writer,
    added: Vec<u64>,
    removed_lines: HashSet<String>,
    live: u64,
    removed: u64,
    readded: u64,
}
impl Journals {
    fn append(&mut self, remove: &[String], add: &[String]) -> Result<(), String> {
        let (r, a) = (section(remove), section(add));
        let plain = [&(r.len() as u64).to_be_bytes()[..], &r, &a].concat();
        self.j0.append(&plain)?;
        self.j1.append(&plain)?;
        self.added.push(add.len() as u64);
        self.live += add.len() as u64;
        self.live -= remove.len() as u64;
        self.removed += remove.len() as u64;
        self.readded += add.iter().filter(|l| self.removed_lines.contains(*l)).count() as u64;
        self.removed_lines.extend(remove.iter().cloned());
        Ok(())
    }
}

/// One answer: change one charge, remembering how to take a filing back.
fn answer(g: &mut Gen, txs: &mut [Tx], history: &mut Vec<(usize, Filing)>) -> (Vec<String>, Vec<String>) {
    let kind = g.rng.below(100);
    if kind < 12 {
        if let Some((i, old)) = history.pop() {
            let before = txs[i].lines();
            txs[i].filing = old;
            return diff(&before, &txs[i].lines());
        }
    }
    let n = txs.len() as u64;
    let i = if g.rng.below(10) < 7 { n - 1 - g.rng.below(n.min(3000)) } else { g.rng.below(n) } as usize;
    let before = txs[i].lines();
    let year = txs[i].year;
    if kind < 30 {
        let v = g.rng.below(txs[i].values.len() as u64) as usize;
        let value = &mut txs[i].values[v];
        value.text = format!("{} ({})", value.text.split(" (").next().unwrap_or(""), g.rng.below(1000));
        value.confidence = "1".into();
    } else if kind < 40 && txs[i].split.is_none() {
        let more = g.rng.between(1, 900) as i64;
        let cents = txs[i].cents + if txs[i].cents < 0 { -more } else { more };
        txs[i].cents = cents;
        txs[i].values[0].text = format!("${}", decimal(cents));
    } else if let Some(split) = txs[i].split.as_mut() {
        let p = g.rng.below(split.parts.len() as u64) as usize;
        split.parts[p].category = g.category_other_than(&split.parts[p].category);
    } else {
        history.push((i, txs[i].filing.clone()));
        txs[i].filing.category = g.category_other_than(&txs[i].filing.category.clone());
        txs[i].filing.method = "answer".into();
        txs[i].filing.at = g.moment(year);
    }
    diff(&before, &txs[i].lines())
}

pub fn make(seed: u64, triples: u64, out: &Path) -> Result<Meta, String> {
    fs::create_dir_all(out).map_err(s)?;
    for f in ["j0.sqlite", "j0.sqlite-wal", "j0.sqlite-shm", "j1.sqlite", "j1.sqlite-wal", "j1.sqlite-shm", "live.nq", "meta.json", "targets.json"] {
        let _ = fs::remove_file(out.join(f));
    }
    let mut g = Gen { rng: Rng(seed), accounts: vec![], categories: vec![] };
    let mut meta = Meta { seed, triples_target: triples, newest: YEARS[4], ..Meta::default() };
    let mut shared = Vec::new();
    let entities: Vec<String> = (0..3).map(|_| g.id()).collect();
    for e in &entities {
        shared.push(line(e, "a", &class("Entity"), SHARED));
        shared.push(line(e, "name", &text(&format!("{} HOLDINGS", g.word())), SHARED));
    }
    for i in 0..12 {
        let a = g.id();
        shared.push(line(&a, "a", &class("Account"), SHARED));
        shared.push(line(&a, "name", &text(&format!("Account {i}")), SHARED));
        shared.push(line(&a, "ownedBy", &iri(&entities[i % 3]), SHARED));
        g.accounts.push(a);
    }
    for i in 0..32 {
        let c = g.id();
        shared.push(line(&c, "a", &class("Category"), SHARED));
        shared.push(line(&c, "label", &text(&format!("Category {i}")), SHARED));
        if i < 30 {
            g.categories.push(c);
        } else {
            shared.push(line(&c, "a", &class("RetiredCategory"), SHARED));
            meta.retired.push(c);
        }
    }
    for _ in 0..20 {
        let r = g.id();
        shared.push(line(&r, "a", &class("Rule"), SHARED));
        shared.push(line(&r, "matches", &text(&g.word()), SHARED));
        let c = g.category();
        shared.push(line(&r, "files", &iri(&c), SHARED));
    }
    (meta.accounts, meta.categories) = (g.accounts.clone(), g.categories.clone());

    let mut j = Journals { j0: Writer::create(&out.join("j0.sqlite"), false)?, j1: Writer::create(&out.join("j1.sqlite"), true)?, added: vec![], removed_lines: HashSet::new(), live: 0, removed: 0, readded: 0 };
    j.append(&[], &shared)?;
    let (mut txs, mut imports, mut history) = (Vec::<Tx>::new(), Vec::<(u32, String)>::new(), Vec::new());
    let total_answers = (30_000.0 * triples as f64 / 2_000_000.0).round() as u64;
    while j.live + 21 < triples {
        let y = YEAR_END.iter().position(|e| j.live + 21 < (e * triples as f64) as u64).unwrap_or(4);
        let left = (YEAR_END[y] * triples as f64) - j.live as f64;
        let rows = g.rng.between(30, 90).min(((left / PER_TX).round() as u64).max(1));
        let (mut lines, new) = g.import(YEARS[y], rows);
        imports.extend(lines.iter().map(|l| (YEARS[y], l.clone())));
        for t in &new {
            lines.extend(t.lines());
        }
        txs.extend(new);
        j.append(&[], &lines)?;
        meta.imports += 1;
        let due = total_answers * j.live.min(triples) / triples;
        while meta.answers < due {
            let (remove, add) = answer(&mut g, &mut txs, &mut history);
            if remove.is_empty() {
                continue;
            }
            j.append(&remove, &add)?;
            meta.answers += 1;
        }
    }
    j.j0.finish()?;
    j.j1.finish()?;
    (meta.live, meta.removed, meta.readded, meta.journal_rows) = (j.live, j.removed, j.readded, j.j1.seq);

    // What is live, and what it adds up to, straight from the model: no graph involved.
    let mut file = std::io::BufWriter::new(fs::File::create(out.join("live.nq")).map_err(s)?);
    let (mut count, mut bytes, mut tx_lines) = (0u64, 0u64, 0u64);
    let mut by_year: BTreeMap<u32, u64> = BTreeMap::new();
    let mut put = |l: &str, year: u32| -> Result<(), String> {
        writeln!(file, "{l}").map_err(s)?;
        bytes += l.len() as u64 + 1;
        count += 1;
        *by_year.entry(year).or_insert(0) += 1;
        Ok(())
    };
    for l in &shared {
        put(l, 0)?;
    }
    for (year, l) in &imports {
        put(l, *year)?;
    }
    for t in &txs {
        for l in t.lines() {
            put(&l, t.year)?;
            tx_lines += 1;
        }
        let totals = meta.expected.entry(t.year).or_default();
        match &t.split {
            Some(split) => {
                meta.splits += 1;
                for p in &split.parts {
                    *totals.entry(iri(&p.category)).or_insert(0) += p.cents;
                }
            }
            None => *totals.entry(iri(&t.filing.category)).or_insert(0) += t.cents,
        }
    }
    file.flush().map_err(s)?;
    if count != meta.live {
        return Err(format!("the model holds {count} lines, the journal {}", meta.live));
    }
    meta.transactions = txs.len() as u64;
    meta.triples_by_year = by_year;
    meta.avg_line_bytes = (bytes as f64 / count as f64 * 10.0).round() / 10.0;
    meta.triples_per_transaction = (tx_lines as f64 / txs.len() as f64 * 10.0).round() / 10.0;

    // The snapshot holds everything up to the last row that leaves 1% of the triples for later rows.
    let mut row = j.added.len();
    while row > 1 && meta.tail_triples_added < meta.live / 100 {
        row -= 1;
        meta.tail_triples_added += j.added[row];
    }
    meta.snapshot_row = row as i64;
    let store = open::replay_to(out, meta.snapshot_row)?;
    let started = Instant::now();
    meta.snapshot_bytes = write_snapshot(&out.join("j1.sqlite"), &store, meta.snapshot_row, &j.j1.heads[row - 1])?;
    meta.snapshot_ms = (started.elapsed().as_secs_f64() * 1000.0).round();
    let started = Instant::now();
    meta.y_snapshot_bytes = write_year_snapshots(&out.join("j1.sqlite"), &store, meta.snapshot_row, &j.j1.heads[row - 1])?;
    meta.y_snapshot_ms = (started.elapsed().as_secs_f64() * 1000.0).round();

    drop(j);
    let size = |f: &str| fs::metadata(out.join(f)).map(|m| m.len()).unwrap_or(0);
    (meta.j0_file_bytes, meta.j1_file_bytes, meta.live_file_bytes) = (size("j0.sqlite"), size("j1.sqlite"), size("live.nq"));
    let step = (txs.len() / 3000).max(1);
    let sample: Vec<&Tx> = txs.iter().step_by(step).collect();
    fs::write(out.join("targets.json"), serde_json::to_vec(&sample).map_err(s)?).map_err(s)?;
    fs::write(out.join("meta.json"), serde_json::to_vec_pretty(&meta).map_err(s)?).map_err(s)?;
    Ok(meta)
}

fn write_snapshot(path: &Path, store: &oxigraph::store::Store, seq: i64, hash: &[u8; 32]) -> Result<u64, String> {
    let db = Connection::open(path).map_err(s)?;
    db.execute_batch("CREATE TABLE snapshot(block INTEGER PRIMARY KEY, total INTEGER NOT NULL, seq INTEGER NOT NULL, hash BLOB NOT NULL, nonce BLOB NOT NULL, sealed BLOB NOT NULL) STRICT; BEGIN;").map_err(s)?;
    let cipher = cipher();
    let count = store.len().map_err(s)?.div_ceil(SNAPSHOT_BLOCK) as u64;
    let mut quads = store.iter();
    let mut bytes = 0;
    for block in 0..count {
        let mut w = oxigraph::io::RdfSerializer::from_format(oxigraph::io::RdfFormat::NQuads).for_writer(Vec::new());
        for q in quads.by_ref().take(SNAPSHOT_BLOCK) {
            w.serialize_quad(&q.map_err(s)?).map_err(s)?;
        }
        let packed = zstd::bulk::compress(&w.finish().map_err(s)?, 3).map_err(s)?;
        let (nonce, sealed) = seal(&cipher, &snapshot_bound(block, count, seq, hash), &packed)?;
        bytes += (nonce.len() + sealed.len()) as u64;
        db.execute("INSERT INTO snapshot VALUES(?,?,?,?,?,?)", params![block as i64, count as i64, seq, &hash[..], &nonce[..], sealed]).map_err(s)?;
    }
    db.execute_batch("COMMIT;").map_err(s)?;
    Ok(bytes)
}

/// One snapshot per part, each at least one block, so that a missing year is noticed.
fn write_year_snapshots(path: &Path, store: &oxigraph::store::Store, seq: i64, hash: &[u8; 32]) -> Result<u64, String> {
    let db = Connection::open(path).map_err(s)?;
    db.execute_batch("CREATE TABLE year_snapshot(part INTEGER NOT NULL, block INTEGER NOT NULL, total INTEGER NOT NULL, seq INTEGER NOT NULL, hash BLOB NOT NULL, nonce BLOB NOT NULL, sealed BLOB NOT NULL, PRIMARY KEY(part,block)) STRICT; BEGIN;").map_err(s)?;
    let cipher = cipher();
    let mut bytes = 0;
    for part in 0..PARTS {
        let name = part_graph(part);
        let graph = oxigraph::model::NamedNodeRef::new(name.trim_matches(['<', '>'])).map_err(s)?;
        let pattern = || store.quads_for_pattern(None, None, None, Some(graph.into()));
        let count = pattern().count().div_ceil(SNAPSHOT_BLOCK).max(1) as u64;
        let mut quads = pattern();
        for block in 0..count {
            let mut w = oxigraph::io::RdfSerializer::from_format(oxigraph::io::RdfFormat::NQuads).for_writer(Vec::new());
            for q in quads.by_ref().take(SNAPSHOT_BLOCK) {
                w.serialize_quad(&q.map_err(s)?).map_err(s)?;
            }
            let packed = zstd::bulk::compress(&w.finish().map_err(s)?, 3).map_err(s)?;
            let (nonce, sealed) = seal(&cipher, &year_bound(part, block, count, seq, hash), &packed)?;
            bytes += (nonce.len() + sealed.len()) as u64;
            db.execute("INSERT INTO year_snapshot VALUES(?,?,?,?,?,?,?)", params![part as i64, block as i64, count as i64, seq, &hash[..], &nonce[..], sealed]).map_err(s)?;
        }
    }
    db.execute_batch("COMMIT;").map_err(s)?;
    Ok(bytes)
}

pub fn read_meta(dir: &Path) -> Result<Meta, String> {
    serde_json::from_slice(&fs::read(dir.join("meta.json")).map_err(s)?).map_err(s)
}
pub fn read_targets(dir: &Path) -> Result<Vec<Tx>, String> {
    serde_json::from_slice(&fs::read(dir.join("targets.json")).map_err(s)?).map_err(s)
}
