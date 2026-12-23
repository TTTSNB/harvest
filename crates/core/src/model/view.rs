//! Reading the graph, from the store or from a transaction that holds a change. No query is ever
//! built from input: everything is a lookup by pattern.
use super::{lit, vocab::{self, class}};
use crate::{money::Money, read::Date};
use oxigraph::{
    model::{NamedNode, NamedNodeRef, Quad, Term, TermRef},
    store::{Store, Transaction},
};

pub(crate) type Read<T> = Result<T, String>;

pub(crate) trait Graphs {
    fn find(&self, s: Option<NamedNodeRef<'_>>, p: Option<NamedNodeRef<'_>>, o: Option<TermRef<'_>>) -> Read<Vec<Quad>>;
}

macro_rules! graphs {
    ($type:ty) => {
        impl Graphs for $type {
            fn find(&self, s: Option<NamedNodeRef<'_>>, p: Option<NamedNodeRef<'_>>, o: Option<TermRef<'_>>) -> Read<Vec<Quad>> {
                self.quads_for_pattern(s.map(Into::into), p, o, None).map(|q| q.map_err(|e| e.to_string())).collect()
            }
        }
    };
}
graphs!(Store);
graphs!(Transaction<'_>);

pub(crate) fn iri(text: &str) -> NamedNode {
    NamedNode::new_unchecked(text)
}

#[derive(Clone, Copy)]
pub(crate) struct View<'a>(pub &'a dyn Graphs);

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
            oxigraph::model::NamedOrBlankNode::NamedNode(n) => Some(n),
            oxigraph::model::NamedOrBlankNode::BlankNode(_) => None,
        }).collect();
        out.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
        out.dedup();
        Ok(out)
    }
    pub fn pointing(&self, p: &str, o: &NamedNode) -> Read<Vec<NamedNode>> {
        self.subjects(p, o.as_ref().into())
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

    /// An answer is live while no live undo points to it. Walked without recursion: a long chain
    /// of undos is data, and data must not overflow the stack.
    pub fn live(&self, answer: &NamedNode) -> Read<bool> {
        let mut order = vec![answer.clone()];
        let mut undos = std::collections::HashMap::new();
        let mut at = 0;
        while let Some(node) = order.get(at).cloned() {
            at += 1;
            let found = self.pointing(vocab::UNDOES, &node)?;
            order.extend(found.iter().filter(|u| !undos.contains_key(*u)).cloned());
            undos.insert(node, found);
        }
        let mut live = std::collections::HashMap::new();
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
