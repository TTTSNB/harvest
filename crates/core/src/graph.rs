//! The records as an RDF graph, rebuilt in memory from the journal. Each journal row is a small
//! change set: N-Quads to remove, then N-Quads to add.
use crate::journal::{Error as JournalError, Journal};
use oxigraph::{io::{RdfFormat, RdfParser, RdfSerializer}, model::Quad, store::{StorageError, Store, Transaction}};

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

/// What `commit_with` asks before and after the change is applied, inside the store transaction.
pub(crate) trait Check<E> {
    fn before(&mut self, t: &Transaction<'_>) -> Result<(), E>;
    fn after(&mut self, t: &Transaction<'_>) -> Result<(), E>;
}

/// Why nothing was written, or, for `Broken`, why the screen is behind the file.
#[derive(Debug)]
pub enum CommitError<E> { Refused(E), Journal(JournalError), Graph(String), Broken }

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
    pub fn len(&self) -> i64 { self.journal.len() }
    pub fn is_empty(&self) -> bool { self.journal.is_empty() }
    /// `check` runs before and after the change is applied, in one store transaction. The quads
    /// applied are the quads journaled. An error leaves no trace.
    pub(crate) fn commit_with<E>(&mut self, change: &Change, check: impl Check<E>) -> Result<i64, CommitError<E>> {
        self.commit_then(change, check, |t| t.commit())
    }
    fn commit_then<E>(&mut self, change: &Change, check: impl Check<E>, last: impl FnOnce(Transaction<'_>) -> Result<(), StorageError>) -> Result<i64, CommitError<E>> {
        let t = changed(&self.store, change, check)?;
        let bytes = change.encode().map_err(|e| CommitError::Graph(e.to_string()))?;
        let seq = self.journal.append(&bytes).map_err(CommitError::Journal)?;
        last(t).map_err(|_| CommitError::Broken)?;
        Ok(seq)
    }
    /// The same without the journal: always rolled back.
    pub(crate) fn try_with<E>(&self, change: &Change, check: impl Check<E>) -> Result<(), CommitError<E>> {
        changed(&self.store, change, check).map(drop)
    }
    pub fn store(&self) -> &Store { &self.store }
    /// Every statement, sorted, so two copies of the same records compare equal.
    pub fn export(&self) -> Result<String, Error> {
        let mut lines = self.store.iter().map(|q| q.map(|q| format!("{q} .")).map_err(graph)).collect::<Result<Vec<_>, _>>()?;
        lines.sort();
        Ok(lines.join("\n"))
    }
}
/// The change applied and checked, not yet committed: dropping it leaves no trace.
fn changed<'a, E>(store: &'a Store, change: &Change, mut check: impl Check<E>) -> Result<Transaction<'a>, CommitError<E>> {
    let mut t = store.start_transaction().map_err(|e| CommitError::Graph(e.to_string()))?;
    check.before(&t).map_err(CommitError::Refused)?;
    for q in &change.remove { t.remove(q); }
    for q in &change.add { t.insert(q); }
    check.after(&t).map_err(CommitError::Refused)?;
    Ok(t)
}
fn apply(store: &Store, c: &Change) -> Result<(), Error> {
    let mut t = store.start_transaction().map_err(graph)?;
    for q in &c.remove { t.remove(q); }
    for q in &c.add { t.insert(q); }
    t.commit().map_err(graph)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::DataKey;
    use oxigraph::model::{GraphName, Literal, NamedNode};

    struct Pass;
    impl Check<()> for Pass {
        fn before(&mut self, _: &Transaction<'_>) -> Result<(), ()> { Ok(()) }
        fn after(&mut self, t: &Transaction<'_>) -> Result<(), ()> { if t.is_empty().unwrap_or(true) { Err(()) } else { Ok(()) } }
    }

    fn change() -> Change {
        let n = NamedNode::new_unchecked("https://example.org/n");
        Change { remove: vec![], add: vec![Quad::new(n.clone(), n, Literal::from(1), GraphName::DefaultGraph)] }
    }

    /// T18: the row is on disk and the last step fails.
    #[test]
    fn a_change_saved_but_not_shown_is_broken() {
        let dir = tempfile::tempdir().expect("a folder");
        let open = || Records::load(Journal::open(&dir.path().join("j"), &DataKey::from_bytes([1; 32])).expect("opens")).expect("loads");
        let mut records = open();
        assert!(records.try_with(&change(), Pass).is_ok());
        assert_eq!((records.len(), records.is_empty()), (0, true));
        let refused = records.commit_with(&Change::default(), Pass);
        assert!(matches!(refused, Err(CommitError::Refused(()))));
        let failed = records.commit_then(&change(), Pass, |_| Err(StorageError::Other("the disk".into())));
        assert!(matches!(failed, Err(CommitError::Broken)));
        assert_eq!((records.len(), records.export().expect("exports")), (1, String::new()));
        assert_ne!(open().export().expect("exports"), "", "the file is ahead of the screen");
    }
}
