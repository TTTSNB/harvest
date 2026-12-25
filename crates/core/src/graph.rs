//! The records as an RDF graph, rebuilt in memory from the journal. Each journal row is a small
//! change set: N-Quads to remove, then N-Quads to add.
use crate::journal::{self, Error as JournalError, Journal, SlotRow};
use oxigraph::{io::{RdfFormat, RdfParser, RdfSerializer}, model::Quad, store::{StorageError, Store, Transaction}};
use std::{collections::{hash_map::RandomState, HashSet}, hash::BuildHasher};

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
        // A row that cannot be read back would close the whole file for good. Names are not checked
        // when they are made, only when they are read.
        let same = |text: &[u8], quads: &[Quad]| parse(0, text).map(Result::ok).eq(quads.iter().cloned().map(Some));
        if !same(&r, &self.remove) || !same(&a, &self.add) { return Err(graph("a statement cannot be read back")); }
        Ok([&(r.len() as u64).to_be_bytes()[..], &r, &a].concat())
    }
}
/// What a row removes and what it adds, still as N-Quads.
fn sections(seq: i64, bytes: &[u8]) -> Result<(&[u8], &[u8]), Error> {
    let bad = || Error::Change(seq);
    let (n, rest) = bytes.split_first_chunk::<8>().ok_or_else(bad)?;
    let n = usize::try_from(u64::from_be_bytes(*n)).map_err(|_| bad())?;
    rest.split_at_checked(n).ok_or_else(bad)
}
fn parse(seq: i64, nquads: &[u8]) -> impl Iterator<Item = Result<Quad, Error>> + '_ {
    RdfParser::from_format(RdfFormat::NQuads).for_slice(nquads).map(move |q| q.map_err(|_| Error::Change(seq)))
}

/// Whether a row only sets a floor of the numbers (`papersAbove`, `exportsAbove`): what a restore
/// that could not know the highest number writes, and nothing of his.
pub(crate) fn is_floor_row(bytes: &[u8]) -> bool {
    use crate::model::vocab;
    let Ok((removed, added)) = sections(0, bytes) else { return false };
    let mut any = false;
    for nquads in [removed, added] {
        for quad in parse(0, nquads) {
            match quad {
                Ok(q) if [vocab::PAPERS_ABOVE, vocab::EXPORTS_ABOVE].contains(&q.predicate.as_str()) => any = true,
                _ => return false,
            }
        }
    }
    any
}

pub struct Records { journal: Journal, store: Store }
impl Records {
    pub fn load(journal: Journal) -> Result<Self, Error> {
        let store = loaded(&journal)?;
        Ok(Records { journal, store })
    }
    /// Saves the change first, then shows it: the graph never holds something the file does not.
    pub fn commit(&mut self, change: &Change) -> Result<i64, Error> {
        let seq = self.journal.append(&change.encode()?)?;
        apply(&self.store, change)?;
        Ok(seq)
    }
    pub fn store_id(&self) -> Option<crate::slot::StoreId> { self.journal.store_id() }
    pub fn len(&self) -> i64 { self.journal.len() }
    pub fn is_empty(&self) -> bool { self.journal.is_empty() }
    pub fn head_at(&self, length: i64) -> Option<[u8; 32]> { self.journal.head_at(length) }
    /// How many rows at the end only set a floor of the numbers.
    pub(crate) fn trailing_floor_rows(&self) -> i64 { self.journal.trailing(is_floor_row) }
    pub fn mend_slot(&mut self, row: &SlotRow) -> Result<(), JournalError> { self.journal.mend_slot(row) }
    pub(crate) fn writable(&mut self, path: &std::path::Path) -> Result<(), JournalError> { self.journal.writable(path) }
    /// The journal without the graph, to compare heads without holding the records.
    pub(crate) fn into_journal(self) -> Journal { self.journal }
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
    /// The change applied and checked, read, then rolled back.
    pub(crate) fn try_read<E, T>(&self, change: &Change, check: impl Check<E>, read: impl FnOnce(&Transaction<'_>) -> T) -> Result<T, CommitError<E>> {
        let t = changed(&self.store, change, check)?;
        Ok(read(&t))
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
/// The graph that applying every row in turn would give, built with the bulk loader, which cannot
/// remove. So whatever some row removes from is set aside and applied in order afterwards. A
/// removal is matched by subject, predicate and graph, never by its text: the store holds one form
/// of a number, so a row may remove `91.3` where an earlier one added `91.30`.
fn loaded(journal: &Journal) -> Result<Store, Error> {
    /// Statements between two commits of the bulk loader, which bounds its memory.
    const COMMIT_EVERY: usize = 200_000;
    let hasher = RandomState::new();
    // Two places with one hash only mean that a statement more is applied in order.
    let place = |q: &Quad| hasher.hash_one((&q.subject, &q.predicate, &q.graph_name));
    // First every row is checked and its removals noted. The rows stay compressed meanwhile.
    let (mut rows, mut removed) = (Vec::new(), HashSet::new());
    journal.payloads(|seq, payload| {
        let change = journal::unpack(seq, &payload)?;
        let removes = parse(seq, sections(seq, &change)?.0).collect::<Result<Vec<_>, _>>()?;
        removed.extend(removes.iter().map(&place));
        rows.push((seq, payload, removes));
        Ok::<_, Error>(())
    })?;
    let store = Store::new().map_err(graph)?;
    let (mut in_order, mut loader, mut pending) = (Vec::new(), None, 0);
    for (seq, payload, removes) in rows {
        let change = journal::unpack(seq, &payload)?;
        in_order.extend(removes.into_iter().map(|q| (false, q)));
        let mut bad = None;
        let adds = parse(seq, sections(seq, &change)?.1).map_while(|q| q.map_err(|e| bad = Some(e)).ok()).filter_map(|q| {
            if !removed.contains(&place(&q)) {
                pending += 1;
                return Some(q);
            }
            in_order.push((true, q));
            None
        });
        loader.get_or_insert_with(|| store.bulk_loader()).load_quads(adds).map_err(graph)?;
        if let Some(e) = bad { return Err(e); }
        if pending >= COMMIT_EVERY {
            if let Some(full) = loader.take() { full.commit().map_err(graph)?; }
            pending = 0;
        }
    }
    if let Some(last) = loader.take() { last.commit().map_err(graph)?; }
    drop(loader);
    let mut t = store.start_transaction().map_err(graph)?;
    for (add, q) in &in_order {
        if *add { t.insert(q); } else { t.remove(q); }
    }
    t.commit().map_err(graph)?;
    Ok(store)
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
