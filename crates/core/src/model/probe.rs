//! Read-only doors for the tests of the checks. Nothing here writes.
use super::shapes::{self, Nodes, Rules};
use crate::graph::Change;
use oxigraph::store::Store;

fn pairs(found: Vec<shapes::Verdict>) -> Vec<(String, String)> {
    found.into_iter().map(|(node, shape, _)| (node, shape.to_owned())).collect()
}

/// Whether a shapes file is one this build reads in full.
///
/// # Errors
/// The first statement it does not know.
pub fn load_shapes(turtle: &str) -> Result<(), String> {
    Rules::load(turtle).map(|_| ())
}

/// The shapes' verdict on the nodes a change touches. The change is rolled back.
///
/// # Errors
/// The store or the validator failed.
pub fn touched(store: &Store, change: &Change) -> Result<Vec<(String, String)>, String> {
    let rules = shapes::rules()?;
    let mut t = store.start_transaction().map_err(|e| e.to_string())?;
    let mut nodes = Nodes::new();
    rules.follow(&t, &change.remove, &mut nodes)?;
    for q in &change.remove {
        t.remove(q);
    }
    for q in &change.add {
        t.insert(q);
    }
    rules.follow(&t, &change.add, &mut nodes)?;
    rules.touched(&t, &nodes).map(pairs)
}

/// The shapes' verdict on every node.
///
/// # Errors
/// The store or the validator failed.
pub fn whole(store: &Store) -> Result<Vec<(String, String)>, String> {
    shapes::rules()?.whole(store).map(pairs)
}
