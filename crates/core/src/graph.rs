//! The records as an RDF graph, rebuilt in memory from the journal. Each journal row is a small
//! change set: N-Quads to remove, then N-Quads to add.
use crate::journal::{Error as JournalError, Journal};
use oxigraph::{io::{RdfFormat, RdfParser, RdfSerializer}, model::Quad, store::Store};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Journal(#[from] JournalError),
    #[error("record {0} is not a valid change")]
    Change(i64),
    #[error("the graph could not be updated: {0}")]
    Graph(String),
}
fn graph(e: impl std::fmt::Display) -> Error { Error::Graph(e.to_string()) }

#[derive(Default)]
pub struct Change { pub remove: Vec<Quad>, pub add: Vec<Quad> }

fn write(quads: &[Quad]) -> Result<Vec<u8>, Error> {
    let mut w = RdfSerializer::from_format(RdfFormat::NQuads).for_writer(Vec::new());
    for q in quads { w.serialize_quad(q).map_err(graph)?; }
    w.finish().map_err(graph)
}
impl Change {
    fn encode(&self) -> Result<Vec<u8>, Error> {
        let (r, a) = (write(&self.remove)?, write(&self.add)?);
        Ok([&(r.len() as u64).to_be_bytes()[..], &r, &a].concat())
    }
    fn decode(seq: i64, bytes: &[u8]) -> Result<Self, Error> {
        let bad = || Error::Change(seq);
        let (n, rest) = bytes.split_at_checked(8).ok_or_else(bad)?;
        let n = usize::try_from(u64::from_be_bytes(n.try_into().map_err(|_| bad())?)).map_err(|_| bad())?;
        let (r, a) = rest.split_at_checked(n).ok_or_else(bad)?;
        let read = |b: &[u8]| RdfParser::from_format(RdfFormat::NQuads).for_slice(b).collect::<Result<Vec<_>, _>>().map_err(|_| bad());
        Ok(Change { remove: read(r)?, add: read(a)? })
    }
}

pub struct Records { journal: Journal, store: Store }
impl Records {
    pub fn load(journal: Journal) -> Result<Self, Error> {
        let store = Store::new().map_err(graph)?;
        let mut failed = None;
        journal.replay(|seq, b| {
            if failed.is_none() { failed = Change::decode(seq, b).and_then(|c| apply(&store, &c)).err(); }
        })?;
        match failed { Some(e) => Err(e), None => Ok(Records { journal, store }) }
    }
    /// Saves the change first, then shows it: the graph never holds something the file does not.
    pub fn commit(&mut self, change: &Change) -> Result<i64, Error> {
        let seq = self.journal.append(&change.encode()?)?;
        apply(&self.store, change)?;
        Ok(seq)
    }
    pub fn store(&self) -> &Store { &self.store }
    /// Every statement, sorted, so two copies of the same records compare equal.
    pub fn export(&self) -> Result<String, Error> {
        let mut lines = self.store.iter().map(|q| q.map(|q| format!("{q} .")).map_err(graph)).collect::<Result<Vec<_>, _>>()?;
        lines.sort();
        Ok(lines.join("\n"))
    }
}
fn apply(store: &Store, c: &Change) -> Result<(), Error> {
    let mut t = store.start_transaction().map_err(graph)?;
    for q in &c.remove { t.remove(q); }
    for q in &c.add { t.insert(q); }
    t.commit().map_err(graph)
}
