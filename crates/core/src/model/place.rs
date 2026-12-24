//! Which graph each node belongs in: the shared one, or the year of the charge its group is about.
use super::{facts, vocab::{self, class}, view::{iri, Read, View}};
use oxigraph::model::{GraphName, NamedNode};

pub(crate) fn shared() -> NamedNode {
    iri(&format!("{}g/shared", vocab::ID))
}
pub(crate) fn records_node() -> NamedNode {
    iri(&format!("{}records", vocab::ID))
}
pub(crate) fn year_graph(year: i32) -> NamedNode {
    iri(&format!("{}g/{year}", vocab::ID))
}
pub(crate) fn is_year(graph: &NamedNode) -> bool {
    graph.as_str().strip_prefix(&format!("{}g/", vocab::ID)).is_some_and(|y| y.len() == 4 && y.bytes().all(|b| b.is_ascii_digit()))
}

/// The graphs a node has statements in.
pub(crate) fn graphs(v: View<'_>, node: &NamedNode) -> Read<Vec<NamedNode>> {
    // The default graph counts as a graph of its own, and a wrong one.
    let mut out: Vec<NamedNode> = v.about(node)?.into_iter().map(|q| match q.graph_name {
        GraphName::NamedNode(n) => n,
        _ => iri(vocab::ID),
    }).collect();
    out.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    out.dedup();
    Ok(out)
}

/// The graph a node is in now: the one its type is stated in.
pub(crate) fn graph_of(v: View<'_>, node: &NamedNode) -> Read<Option<NamedNode>> {
    Ok(v.quads(node, vocab::RDF_TYPE)?.into_iter().find_map(|q| match q.graph_name {
        GraphName::NamedNode(n) => Some(n),
        _ => None,
    }))
}

pub(crate) enum Anchor {
    Shared,
    /// With this transaction.
    Of(NamedNode),
}

/// What a node's graph follows. `None` for a node of no class.
pub(crate) fn anchor(v: View<'_>, start: &NamedNode) -> Read<Option<Anchor>> {
    let mut node = start.clone();
    // An undo leads to what it undoes, a part to its filing, a value to its line: a few steps, and
    // never round in a circle.
    for _ in 0..10_000 {
        if node == records_node() {
            return Ok(Some(Anchor::Shared));
        }
        let types: Vec<NamedNode> = v.nodes(&node, vocab::RDF_TYPE)?;
        let is = |c: &str| types.iter().any(|t| t.as_str() == c);
        let next = if is(class::TRANSACTION) {
            return Ok(Some(Anchor::Of(node)));
        } else if is(class::LINE) {
            return Ok(Some(Anchor::Of(facts::membership(v, &node)?)));
        } else if is(class::VALUE) {
            v.node(&node, vocab::OF)?
        } else if is(class::PART) {
            v.node(&node, vocab::PART_OF)?
        } else if is(class::UNDO) {
            v.node(&node, vocab::UNDOES)?
        } else if [class::FILING, class::OVERRIDE, class::PAIRING, class::PAID_FROM, class::SAME_MONEY, class::NOT_SAME].into_iter().any(is) {
            v.node(&node, vocab::ABOUT)?
        } else {
            return Ok((!types.is_empty()).then_some(Anchor::Shared));
        };
        match next {
            Some(n) => node = n,
            None => return Ok(None),
        }
    }
    Ok(None)
}

/// Whether a node with statements is anywhere but in its one right graph.
pub(crate) fn misplaced(v: View<'_>, node: &NamedNode) -> Read<bool> {
    let found = graphs(v, node)?;
    let [graph] = found.as_slice() else { return Ok(!found.is_empty()) };
    let tx = match anchor(v, node)? {
        Some(Anchor::Shared) => return Ok(*graph != shared()),
        Some(Anchor::Of(tx)) => tx,
        None => return Ok(true),
    };
    if tx == *node {
        // A transaction without a source stays where it is.
        return Ok(match v.date(&tx, vocab::DATE)? {
            Some(date) => *graph != year_graph(date.year),
            None => !is_year(graph),
        });
    }
    Ok(graph_of(v, &tx)?.is_none_or(|g| g != *graph))
}
