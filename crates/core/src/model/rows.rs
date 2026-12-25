//! What an export reads of the records that the ledger does not hold (`W3-export` section 4): where
//! each payment is printed, the reason beside a split or a change, and every stored file. The
//! reasons and the files are read in one pass each. Where each payment is printed is not: the
//! lines of a payment are asked for one payment at a time (`facts::current_lines`), as `on_paper`
//! asks them, so that the two cannot differ. That is the time of `Books::export_rows`: linear in
//! the payments, and nearly all of it (measured in `docs/measurements`, task A11).
use super::{
    facts,
    ids::*,
    lit::Time,
    query::{spot, time_of},
    view::{Papers, View},
    vocab::{self, class},
    Model, QueryError, Spot, State,
};
use crate::{export::LeftOut, read::Date};
use std::collections::{BTreeMap, HashMap, HashSet};

/// A file that is read and in force: what the sheet "Papers" says of it.
pub(crate) struct ReadPaper {
    pub account: AccountId,
    pub from: Date,
    pub to: Date,
    pub export: bool,
}

/// A stored file as the export sees it.
pub(crate) struct Stored {
    pub id: DocumentId,
    pub name: String,
    pub media: String,
    pub state: State,
    /// For `State::Out`: whether it was replaced or taken out.
    pub away: Option<LeftOut>,
    pub paper: Option<ReadPaper>,
}

pub(crate) struct Facts {
    /// Every file that shows a charge now, the one its values are taken from first, and where. Those
    /// that print no place are not here.
    pub on: HashMap<TransactionId, Vec<(DocumentId, Spot)>>,
    /// His reason for a split, or for a change of the amount or day, where one stands.
    pub reasons: HashMap<TransactionId, String>,
    pub stored: Vec<Stored>,
    pub numbers: BTreeMap<DocumentId, u32>,
}

fn id<T>(node: &oxigraph::model::NamedNode, parse: fn(&str) -> Option<T>) -> Result<T, QueryError> {
    parse(node.as_str()).ok_or(QueryError::Damaged("a name is not in its form"))
}

impl Model {
    /// What the export needs of these charges (and of every stored file). `splits` are the charges
    /// he split, with the answer that did it: its reason is the one that stands for them.
    ///
    /// # Errors
    /// The records are damaged.
    pub(crate) fn export_facts(&self, charges: &[TransactionId], splits: &[(TransactionId, AnswerId)]) -> Result<Facts, QueryError> {
        let papers = Papers::default();
        let v = View(self.records().store(), Some(&papers));
        let mut on = HashMap::with_capacity(charges.len());
        for charge in charges {
            let mut shown: Vec<(DocumentId, Spot)> = vec![];
            for line in facts::current_lines(v, &self.charge(charge)?)? {
                let document = id(&line.document, DocumentId::parse)?;
                // The same file twice is shown once, as `on_paper` does.
                if !shown.iter().any(|s| s.0 == document) {
                    shown.extend(spot(line.region, line.paper.export).map(|s| (document, s)));
                }
            }
            on.insert(charge.clone(), shown);
        }
        let mut reasons = changes(v, &charges.iter().cloned().collect())?;
        for (charge, answer) in splits {
            // Only his own word is his reason: what HARVEST stored by itself says none. A split
            // always has one: the records refuse it without.
            let his = v.text(&answer.node(), vocab::BY)?.as_deref() == Some("owner");
            if let Some(reason) = v.text(&answer.node(), vocab::REASON)?.filter(|_| his) {
                reasons.insert(charge.clone(), reason);
            }
        }
        Ok(Facts { on, reasons, stored: self.stored(v)?, numbers: self.paper_numbers()? })
    }

    /// When an answer was stored: none where the records do not say.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn answer_time(&self, answer: &AnswerId) -> Result<Option<Time>, QueryError> {
        time_of(View(self.records().store(), None), &answer.node())
    }

    /// Whether another file took this one's place, as opposed to the owner leaving it out: the
    /// answer that keeps it out is a replacement.
    #[must_use]
    pub fn replaced(&self, d: &DocumentId) -> bool {
        let v = View(self.records().store(), None);
        matches!(self.document(d), Ok(State::Out(answer)) if v.is_a(&answer.node(), class::REPLACEMENT).unwrap_or(false))
    }

    fn stored(&self, v: View<'_>) -> Result<Vec<Stored>, QueryError> {
        let mut read: HashMap<String, ReadPaper> = HashMap::new();
        for p in facts::papers(v)? {
            let account = id(&p.account, AccountId::parse)?;
            read.insert(p.document.as_str().to_owned(), ReadPaper { account, from: p.from, to: p.to, export: p.export });
        }
        let mut out = Vec::new();
        for q in self.queue() {
            let away = match &q.state {
                State::Out(answer) if v.is_a(&answer.node(), class::REPLACEMENT)? => Some(LeftOut::Replaced),
                State::Out(_) => Some(LeftOut::TakenOut),
                _ => None,
            };
            let paper = read.remove(q.id.as_str());
            out.push(Stored { name: q.name, media: q.media_type, state: q.state, away, paper, id: q.id });
        }
        Ok(out)
    }
}

/// The reason of the answer of his that holds the amount of each of `wanted`, or else its day: of
/// the live ones, the highest number (`View::answers`: his outrank any other, as `history` shows
/// only his).
fn changes(v: View<'_>, wanted: &HashSet<TransactionId>) -> Result<HashMap<TransactionId, String>, QueryError> {
    // The number of the answer, and its reason.
    type Held = Option<(Option<i64>, Option<String>)>;
    let undone = v.undone()?;
    let mut best: HashMap<TransactionId, [Held; 2]> = HashMap::new();
    for answer in v.all_of(class::OVERRIDE)? {
        let Some(about) = v.node(&answer, vocab::ABOUT)?.and_then(|n| TransactionId::parse(n.as_str())) else { continue };
        let his = v.text(&answer, vocab::BY)?.as_deref() == Some("owner");
        if !his || !wanted.contains(&about) || (undone.contains(&answer) && !v.live(&answer)?) {
            continue;
        }
        let rank = v.int(&answer, vocab::NUMBER)?;
        let reason = v.text(&answer, vocab::REASON)?;
        for (slot, fact) in [(0, vocab::AMOUNT), (1, vocab::DATE)] {
            let held = &mut best.entry(about.clone()).or_default()[slot];
            if v.object(&answer, fact)?.is_some() && held.as_ref().is_none_or(|h| h.0 < rank) {
                *held = Some((rank, reason.clone()));
            }
        }
    }
    // The answer that holds the amount speaks for the change, even with no reason; else the day's.
    Ok(best.into_iter().filter_map(|(t, [amount, day])| Some((t, amount.or(day)?.1?))).collect())
}
