//! Reading the graph, from the store or from a transaction that holds a change. No query is ever
//! built from input: everything is a lookup by pattern.
use super::{facts::Paper, lit, vocab::{self, class}};
use crate::{money::Money, read::Date};
use oxigraph::{
    model::{NamedNode, NamedNodeRef, NamedOrBlankNode, Quad, Term, TermRef},
    store::{Store, Transaction},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};

pub(crate) type Read<T> = Result<T, String>;

pub(crate) trait Graphs {
    fn find(&self, s: Option<NamedNodeRef<'_>>, p: Option<NamedNodeRef<'_>>, o: Option<TermRef<'_>>) -> Read<Vec<Quad>>;
    fn find_in(&self, p: Option<NamedNodeRef<'_>>, o: TermRef<'_>, graph: NamedNodeRef<'_>) -> Read<Vec<NamedNode>>;
}

macro_rules! graphs {
    ($type:ty) => {
        impl Graphs for $type {
            fn find(&self, s: Option<NamedNodeRef<'_>>, p: Option<NamedNodeRef<'_>>, o: Option<TermRef<'_>>) -> Read<Vec<Quad>> {
                self.quads_for_pattern(s.map(Into::into), p, o, None).map(|q| q.map_err(|e| e.to_string())).collect()
            }
            fn find_in(&self, p: Option<NamedNodeRef<'_>>, o: TermRef<'_>, graph: NamedNodeRef<'_>) -> Read<Vec<NamedNode>> {
                let mut out = vec![];
                for quad in self.quads_for_pattern(None, p, Some(o), Some(graph.into())) {
                    if let NamedOrBlankNode::NamedNode(n) = quad.map_err(|e| e.to_string())?.subject {
                        out.push(n);
                    }
                }
                out.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
                Ok(out)
            }
        }
    };
}
graphs!(Store);
graphs!(Transaction<'_>);

/// What one node says, read once, so that each of its properties costs no lookup in the store.
impl Graphs for Vec<Quad> {
    fn find(&self, s: Option<NamedNodeRef<'_>>, p: Option<NamedNodeRef<'_>>, o: Option<TermRef<'_>>) -> Read<Vec<Quad>> {
        let wanted = |q: &&Quad| {
            s.is_none_or(|s| q.subject.as_ref() == s.into()) && p.is_none_or(|p| q.predicate.as_ref() == p) && o.is_none_or(|o| q.object.as_ref() == o)
        };
        Ok(self.iter().filter(wanted).cloned().collect())
    }
    fn find_in(&self, p: Option<NamedNodeRef<'_>>, o: TermRef<'_>, graph: NamedNodeRef<'_>) -> Read<Vec<NamedNode>> {
        let found = self.find(None, p, Some(o))?.into_iter().filter(|q| q.graph_name.as_ref() == graph.into());
        let mut out: Vec<NamedNode> = found.filter_map(|q| match q.subject {
            NamedOrBlankNode::NamedNode(n) => Some(n),
            NamedOrBlankNode::BlankNode(_) => None,
        }).collect();
        out.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
        Ok(out)
    }
}

pub(crate) fn iri(text: &str) -> NamedNode {
    NamedNode::new_unchecked(text)
}

/// The statement of each reading already looked up. A reading's statement is written with it and
/// never changes, and every line of the reading asks for it.
pub(crate) type Papers = RefCell<HashMap<NamedNode, Paper>>;

#[derive(Clone, Copy)]
pub(crate) struct View<'a>(pub &'a dyn Graphs, pub Option<&'a Papers>);

impl View<'_> {
    pub fn about(&self, s: &NamedNode) -> Read<Vec<Quad>> {
        self.0.find(Some(s.as_ref()), None, None)
    }
    pub fn quads(&self, s: &NamedNode, p: &str) -> Read<Vec<Quad>> {
        self.0.find(Some(s.as_ref()), Some(NamedNodeRef::new_unchecked(p)), None)
    }
    pub fn objects(&self, s: &NamedNode, p: &str) -> Read<Vec<Term>> {
        Ok(self.quads(s, p)?.into_iter().map(|q| q.object).collect())
    }
    pub fn object(&self, s: &NamedNode, p: &str) -> Read<Option<Term>> {
        Ok(self.quads(s, p)?.into_iter().next().map(|q| q.object))
    }
    pub fn nodes(&self, s: &NamedNode, p: &str) -> Read<Vec<NamedNode>> {
        let mut out: Vec<NamedNode> = self.objects(s, p)?.into_iter().filter_map(named).collect();
        out.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
        Ok(out)
    }
    pub fn node(&self, s: &NamedNode, p: &str) -> Read<Option<NamedNode>> {
        Ok(self.nodes(s, p)?.into_iter().next())
    }
    /// Every subject with this statement, sorted so that no choice depends on the store's order.
    pub fn subjects(&self, p: &str, o: TermRef<'_>) -> Read<Vec<NamedNode>> {
        let found = self.0.find(None, Some(NamedNodeRef::new_unchecked(p)), Some(o))?;
        let mut out: Vec<NamedNode> = found.into_iter().filter_map(|q| match q.subject {
            NamedOrBlankNode::NamedNode(n) => Some(n),
            NamedOrBlankNode::BlankNode(_) => None,
        }).collect();
        out.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
        out.dedup();
        Ok(out)
    }
    /// Every subject that says anything with this predicate, sorted.
    pub fn saying(&self, p: &str) -> Read<Vec<NamedNode>> {
        let found = self.0.find(None, Some(NamedNodeRef::new_unchecked(p)), None)?;
        let mut out: Vec<NamedNode> = found.into_iter().filter_map(|q| match q.subject {
            NamedOrBlankNode::NamedNode(n) => Some(n),
            NamedOrBlankNode::BlankNode(_) => None,
        }).collect();
        out.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
        out.dedup();
        Ok(out)
    }
    pub fn pointing(&self, p: &str, o: &NamedNode) -> Read<Vec<NamedNode>> {
        self.subjects(p, o.as_ref().into())
    }
    /// The subjects of a statement in one graph. Cheap where the other graphs hold thousands more.
    pub fn pointing_in(&self, p: &str, o: &NamedNode, graph: &NamedNode) -> Read<Vec<NamedNode>> {
        self.0.find_in(Some(NamedNodeRef::new_unchecked(p)), o.as_ref().into(), graph.as_ref())
    }
    pub fn is_a(&self, s: &NamedNode, class: &str) -> Read<bool> {
        Ok(self.quads(s, vocab::RDF_TYPE)?.iter().any(|q| matches!(&q.object, Term::NamedNode(n) if n.as_str() == class)))
    }
    pub fn all_of(&self, class: &str) -> Read<Vec<NamedNode>> {
        self.pointing(vocab::RDF_TYPE, &iri(class))
    }
    pub fn text(&self, s: &NamedNode, p: &str) -> Read<Option<String>> {
        Ok(self.object(s, p)?.and_then(|t| lit::read_text(&t).map(str::to_owned)))
    }
    pub fn money(&self, s: &NamedNode, p: &str) -> Read<Option<Money>> {
        Ok(self.object(s, p)?.and_then(|t| lit::read_money(&t)))
    }
    pub fn date(&self, s: &NamedNode, p: &str) -> Read<Option<Date>> {
        Ok(self.object(s, p)?.and_then(|t| lit::read_date(&t)))
    }
    pub fn int(&self, s: &NamedNode, p: &str) -> Read<Option<i64>> {
        Ok(self.object(s, p)?.and_then(|t| lit::read_int(&t)))
    }

    /// Every answer that some undo points to, that undo live or not. An answer that is not here
    /// is live, without a lookup of its own.
    pub fn undone(&self) -> Read<HashSet<NamedNode>> {
        let found = self.0.find(None, Some(NamedNodeRef::new_unchecked(vocab::UNDOES)), None)?;
        Ok(found.into_iter().filter_map(|q| named(q.object)).collect())
    }

    /// An answer is live while no live undo points to it. Walked without recursion: a long chain
    /// of undos is data, and data must not overflow the stack.
    pub fn live(&self, answer: &NamedNode) -> Read<bool> {
        let mut order = vec![answer.clone()];
        let mut undos = HashMap::new();
        let mut at = 0;
        while let Some(node) = order.get(at).cloned() {
            at += 1;
            let found = self.pointing(vocab::UNDOES, &node)?;
            order.extend(found.iter().filter(|u| !undos.contains_key(*u)).cloned());
            undos.insert(node, found);
        }
        let mut live = HashMap::new();
        for node in order.iter().rev() {
            let dead = undos.get(node).is_some_and(|u| u.iter().any(|u| live.get(u) == Some(&true)));
            live.insert(node.clone(), !dead);
        }
        Ok(live.get(answer) == Some(&true))
    }

    /// The live answers of one class about a node, weakest first: the owner's outrank any other,
    /// then the highest number wins.
    pub fn answers(&self, about: &NamedNode, class: &str) -> Read<Vec<NamedNode>> {
        let mut found = vec![];
        for answer in self.pointing(vocab::ABOUT, about)? {
            if self.is_a(&answer, class)? && self.live(&answer)? {
                let owner = self.text(&answer, vocab::BY)?.as_deref() == Some("owner");
                found.push((owner, self.int(&answer, vocab::NUMBER)?, answer));
            }
        }
        found.sort_by(|a, b| (a.0, a.1, a.2.as_str()).cmp(&(b.0, b.1, b.2.as_str())));
        Ok(found.into_iter().map(|a| a.2).collect())
    }
    pub fn winner(&self, about: &NamedNode, class: &str) -> Read<Option<NamedNode>> {
        Ok(self.answers(about, class)?.pop())
    }

    /// A removal or replacement that keeps a document out.
    pub fn kept_out(&self, document: &NamedNode) -> Read<Option<NamedNode>> {
        Ok(match self.winner(document, class::REMOVAL)? {
            Some(answer) => Some(answer),
            None => self.winner(document, class::REPLACEMENT)?,
        })
    }
}

pub(crate) fn named(term: Term) -> Option<NamedNode> {
    match term {
        Term::NamedNode(n) => Some(n),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxigraph::model::{BlankNode, GraphName, Literal};

    /// The three places a view can read from give the same answer to every kind of question.
    #[test]
    fn a_list_of_quads_answers_like_the_store_and_a_change() {
        let node = |n: &str| iri(&format!("urn:x:{n}"));
        let quad = |s: NamedOrBlankNode, p: &str, o: Term, g: &str| Quad::new(s, node(p), o, GraphName::from(node(g)));
        let word = Term::from(Literal::new_simple_literal("a word"));
        let quads = vec![
            quad(node("b").into(), "of", node("paper").into(), "one"),
            quad(node("a").into(), "of", node("paper").into(), "one"),
            quad(node("c").into(), "of", node("paper").into(), "two"),
            quad(BlankNode::new_unchecked("nobody").into(), "of", node("paper").into(), "one"),
            quad(node("a").into(), "says", word.clone(), "one"),
            quad(node("a").into(), "of", node("other").into(), "one"),
        ];
        let store = Store::new().expect("a store");
        for q in &quads {
            store.insert(q).expect("inserts");
        }
        let change = store.start_transaction().expect("begins");
        let sorted = |found: Read<Vec<Quad>>| {
            let mut out: Vec<String> = found.expect("reads").iter().map(ToString::to_string).collect();
            out.sort();
            out
        };

        // How many quads each question finds, counted by hand.
        let (a, of, paper) = (node("a"), node("of"), Term::from(node("paper")));
        for (s, p, o, count) in [
            (None, None, None, 6),
            (Some(&a), None, None, 3),
            (None, Some(&of), None, 5),
            (None, None, Some(&word), 1),
            (Some(&a), Some(&of), Some(&paper), 1),
            (Some(&paper_node()), None, None, 0),
        ] {
            let ask = |g: &dyn Graphs| sorted(g.find(s.map(NamedNode::as_ref), p.map(NamedNode::as_ref), o.map(Term::as_ref)));
            assert_eq!(ask(&quads).len(), count);
            assert_eq!(ask(&quads), ask(&store));
            assert_eq!(ask(&quads), ask(&change));
        }

        // By name, without what has none, and from one graph only.
        for g in [&quads as &dyn Graphs, &store, &change] {
            let found = |graph: &str| g.find_in(Some(of.as_ref()), paper.as_ref(), node(graph).as_ref()).expect("reads");
            assert_eq!(found("one"), [node("a"), node("b")]);
            assert_eq!(found("two"), [node("c")]);
            assert!(found("three").is_empty());
        }
    }

    fn paper_node() -> NamedNode { iri("urn:x:paper") }
}
