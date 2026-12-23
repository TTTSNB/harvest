//! His answers and his undos.
use super::{
    build::{Answer, BuildError, Context, Decision, Filing, Pair, Undo, Use},
    check::{self, Conflict},
    facts,
    ids::DocumentId,
    intake,
    lit,
    view::{iri, View},
    vocab::{self, class},
    work::{set_of, Work},
};
use crate::{money::Money, read::Date};
use oxigraph::model::NamedNode;
use std::collections::{BTreeSet, HashSet};

/// The amount in force of the charge a filing or correction is about, which must be in force.
fn in_force(v: View<'_>, tx: &NamedNode) -> Result<Money, BuildError> {
    if !v.is_a(tx, class::TRANSACTION)? {
        return Err(BuildError::Unknown);
    }
    v.money(tx, vocab::AMOUNT)?.ok_or(BuildError::NoSource)
}

fn check_use(v: View<'_>, used: &Use) -> Result<(), BuildError> {
    match used {
        Use::Business(c) if !v.is_a(&c.node(), class::CATEGORY)? => Err(BuildError::Unknown),
        _ => Ok(()),
    }
}

fn check_parts(v: View<'_>, parts: &[(Use, Money)], whole: Money) -> Result<(), BuildError> {
    if parts.len() < 2 {
        return Err(BuildError::SplitTooFew);
    }
    if parts.iter().any(|p| p.1 == Money::ZERO) {
        return Err(BuildError::SplitZero);
    }
    if parts.iter().any(|p| p.1.cents().signum() != whole.cents().signum()) {
        return Err(BuildError::SplitSign);
    }
    let mut sum = Money::ZERO;
    for (used, part) in parts {
        lit::money(*part).ok_or(BuildError::TooLarge)?;
        sum = sum.checked_add(*part).ok_or(BuildError::TooLarge)?;
        check_use(v, used)?;
    }
    if sum != whole {
        return Err(BuildError::SplitSum { whole, parts: sum });
    }
    Ok(())
}

fn used(work: &mut Work<'_>, node: &NamedNode, u: &Use) -> Result<(), BuildError> {
    let name = match u {
        Use::Business(category) => {
            work.state(node, vocab::CATEGORY, category.node())?;
            "business"
        }
        Use::Personal => "personal",
        Use::Transfer => "transfer",
        Use::SetAside => "set-aside",
    };
    Ok(work.state(node, vocab::USE, lit::text(name))?)
}

fn file(work: &mut Work<'_>, cx: &mut Context, tx: &NamedNode, filing: &Filing, reason: Option<&str>, amount: Option<Money>) -> Result<(), BuildError> {
    let whole = in_force(work.view(), tx)?;
    match filing {
        Filing::Whole(u) => check_use(work.view(), u)?,
        Filing::Split(parts) => {
            if reason.is_none_or(|r| r.trim().is_empty()) {
                return Err(BuildError::ReasonNeeded);
            }
            // A split may replace the amount in the same click.
            check_parts(work.view(), parts, amount.unwrap_or(whole))?;
        }
        Filing::Review => {}
    }
    let answer = work.answer(cx, class::FILING, Some(tx), reason)?;
    match filing {
        Filing::Whole(u) => used(work, &answer, u)?,
        Filing::Review => work.state(&answer, vocab::USE, lit::text("review"))?,
        Filing::Split(parts) => {
            work.state(&answer, vocab::USE, lit::text("split"))?;
            for (u, money) in parts {
                let part = work.mint(cx, "p")?;
                work.typed(&part, class::PART)?;
                work.state(&part, vocab::PART_OF, answer.clone())?;
                work.state(&part, vocab::AMOUNT, lit::money(*money).ok_or(BuildError::TooLarge)?)?;
                used(work, &part, u)?;
            }
        }
    }
    Ok(())
}

fn correct(work: &mut Work<'_>, cx: &mut Context, tx: &NamedNode, amount: Option<Money>, date: Option<Date>, reason: Option<&str>) -> Result<(), BuildError> {
    in_force(work.view(), tx)?;
    if reason.is_none_or(|r| r.trim().is_empty()) {
        return Err(BuildError::ReasonNeeded);
    }
    let amount = amount.map(|a| lit::money(a).ok_or(BuildError::TooLarge)).transpose()?;
    // The screen may send a day that does not exist.
    let date = date.map(|d| Date::new(d.year, d.month, d.day).ok_or(BuildError::TooLarge)).transpose()?;
    let answer = work.answer(cx, class::OVERRIDE, Some(tx), reason)?;
    if let Some(amount) = amount {
        work.state(&answer, vocab::AMOUNT, amount)?;
    }
    if let Some(date) = date {
        work.state(&answer, vocab::DATE, lit::date(date))?;
    }
    Ok(())
}

/// A pairing of a line in force. Returns the charges it touches.
fn pair(work: &mut Work<'_>, cx: &mut Context, line: &NamedNode, said: &Pair, reason: Option<&str>) -> Result<Vec<NamedNode>, BuildError> {
    let v = work.view();
    if !v.is_a(line, class::LINE)? {
        return Err(BuildError::Unknown);
    }
    let shown = facts::line(v, line)?;
    if !shown.current {
        return Err(BuildError::NoSource);
    }
    let before = facts::membership(v, line)?;
    let account = &shown.paper.account;
    let target = match said {
        Pair::With(tx) => {
            let tx = tx.node();
            if !v.is_a(&tx, class::TRANSACTION)? {
                return Err(BuildError::Unknown);
            }
            // A charge one of the two asks about may stand in another account: an account choice
            // parted them, and he may say it was one charge all along.
            let asked = facts::counterparts(v, line)?;
            let asks = facts::waiting(v, &tx)?.iter().any(|w| w.1.contains(&before));
            if v.node(&tx, vocab::ACCOUNT)?.as_ref() != Some(account) && !asks && !asked.contains(&tx) {
                return Err(BuildError::OtherAccount);
            }
            if facts::current_lines(v, &tx)?.iter().any(|l| l.document == shown.document && l.id != *line) {
                return Err(BuildError::SameDocument);
            }
            if asked.is_empty() && intake::settle(work, cx, &before, &tx, reason)? {
                return Ok(vec![before, tx]);
            }
            tx
        }
        Pair::Own => {
            if facts::current_lines(v, &shown.paired_with)?.iter().any(|l| l.id != *line) {
                let tx = work.mint(cx, "t")?;
                work.typed(&tx, class::TRANSACTION)?;
                work.state(&tx, vocab::ACCOUNT, account.clone())?;
                tx
            } else {
                shown.paired_with.clone()
            }
        }
    };
    let answer = work.answer(cx, class::PAIRING, Some(line), reason)?;
    work.state(&answer, vocab::TO, target.clone())?;
    Ok(vec![before, target])
}

/// "This file is not from that account", about the file and not the account.
fn not_account(work: &mut Work<'_>, cx: &mut Context, document: &NamedNode, account: &NamedNode, reason: Option<&str>) -> Result<(), BuildError> {
    let v = work.view();
    if !v.is_a(document, class::DOCUMENT)? || !v.is_a(account, class::ACCOUNT)? {
        return Err(BuildError::Unknown);
    }
    if facts::in_force(v, document)?.is_some_and(|p| p.account == *account) {
        return Err(BuildError::OwnAccount);
    }
    let answer = work.answer(cx, class::NOT_ACCOUNT, Some(document), reason)?;
    Ok(work.state(&answer, vocab::TO, account.clone())?)
}

/// What he has answered, as one thing answered once.
fn key(decision: &Decision) -> (&str, &'static str) {
    match decision {
        Decision::File(t, _) => (t.as_str(), "filing"),
        Decision::Amount(t, _) => (t.as_str(), "amount"),
        Decision::Date(t, _) => (t.as_str(), "date"),
        Decision::Pair(l, _) => (l.as_str(), "pair"),
        Decision::NotAccount(d, _) => (d.as_str(), "not-account"),
    }
}

/// The documents whose lines these charges have now.
fn documents_of(v: View<'_>, charges: &[NamedNode]) -> Result<BTreeSet<String>, BuildError> {
    let mut out = BTreeSet::new();
    for key in set_of(charges) {
        out.extend(facts::current_lines(v, &iri(&key))?.into_iter().map(|l| l.document.into_string()));
    }
    Ok(out)
}

fn conflicts(v: View<'_>, focus: &BTreeSet<String>) -> Result<BTreeSet<Conflict>, BuildError> {
    if focus.is_empty() {
        return Ok(BTreeSet::new());
    }
    let papers = facts::papers(v)?;
    Ok(check::table(v, &papers, focus)?.into_iter().collect())
}

/// The conflicts this change brought, those of `two-lines` first. `focus` is what the change could
/// reach before it was made, and `reached` what it can have touched since.
fn brought(work: &Work<'_>, focus: &BTreeSet<String>, reached: &BTreeSet<String>) -> Result<Vec<Conflict>, BuildError> {
    let after = conflicts(work.view(), reached)?;
    // The records are nearly always in order, so they are asked only when something is found.
    if after.is_empty() {
        return Ok(vec![]);
    }
    let before = conflicts(work.committed(), focus)?;
    let mut new: Vec<Conflict> = after.difference(&before).cloned().collect();
    new.sort_by_key(|c| c.what != "two-lines");
    Ok(new)
}

/// Refuses what was not broken before, naming the other document.
fn refuse_new(new: &[Conflict], restored: &BTreeSet<String>) -> Result<(), BuildError> {
    let Some(first) = new.first() else { return Ok(()) };
    let other = if restored.contains(&first.other) { &first.document } else { &first.other };
    let other = DocumentId::parse(other).ok_or(BuildError::Graph("a document without a name".into()))?;
    Err(match first.what {
        "accounts" => BuildError::OtherAccount,
        _ => BuildError::WouldConflict(other),
    })
}

/// The charges a click's pairings can change.
fn paired_charges(v: View<'_>, answers: &[Answer]) -> Result<Vec<NamedNode>, BuildError> {
    let mut out = vec![];
    for answer in answers {
        let Decision::Pair(line, said) = &answer.decision else { continue };
        if v.is_a(&line.node(), class::LINE)? {
            out.push(facts::membership(v, &line.node())?);
        }
        if let Pair::With(tx) = said {
            out.push(tx.node());
        }
    }
    Ok(out)
}

pub(super) fn answers(work: &mut Work<'_>, cx: &mut Context, answers: &[Answer]) -> Result<(), BuildError> {
    if answers.is_empty() {
        return Err(BuildError::Empty);
    }
    let mut seen = HashSet::new();
    if !answers.iter().all(|a| seen.insert(key(&a.decision))) {
        return Err(BuildError::SameFactTwice);
    }
    // What is already broken where a pairing may reach. A click without one changes no charge's
    // lines, and looks at no paper.
    let pairs = answers.iter().any(|a| matches!(a.decision, Decision::Pair(..)));
    let focus = documents_of(work.view(), &paired_charges(work.view(), answers)?)?;
    let mut touched = vec![];
    for Answer { decision, reason } in answers {
        let reason = reason.as_deref();
        match decision {
            Decision::File(tx, filing) => {
                let amount = answers.iter().find_map(|a| match &a.decision {
                    Decision::Amount(t, money) if t == tx => Some(*money),
                    _ => None,
                });
                file(work, cx, &tx.node(), filing, reason, amount)?;
                touched.push(tx.node());
            }
            Decision::Amount(tx, money) => {
                correct(work, cx, &tx.node(), Some(*money), None, reason)?;
                touched.push(tx.node());
            }
            Decision::Date(tx, date) => {
                correct(work, cx, &tx.node(), None, Some(*date), reason)?;
                touched.push(tx.node());
            }
            Decision::Pair(line, said) => touched.extend(pair(work, cx, &line.node(), said, reason)?),
            Decision::NotAccount(document, account) => not_account(work, cx, &document.node(), &account.node(), reason)?,
        }
    }
    work.derive(&[], &touched)?;
    if !pairs {
        return Ok(());
    }
    let new = brought(work, &focus, &focus)?;
    // Two of his pairings in one click can put two lines of a file on one charge.
    if new.first().is_some_and(|c| c.what == "two-lines") {
        return Err(BuildError::SameDocument);
    }
    refuse_new(&new, &BTreeSet::new())
}

/// The answers an undo names, those still live among them.
fn targets(v: View<'_>, what: Undo) -> Result<Vec<NamedNode>, BuildError> {
    let named = match what {
        Undo::Click(click) => {
            let found = v.pointing(vocab::CLICK, &click.node())?;
            if found.is_empty() {
                return Err(BuildError::Unknown);
            }
            found
        }
        Undo::Answers(answers) => {
            if answers.is_empty() {
                return Err(BuildError::Empty);
            }
            let mut seen = HashSet::new();
            if !answers.iter().all(|a| seen.insert(a)) {
                return Err(BuildError::SameFactTwice);
            }
            let nodes: Vec<NamedNode> = answers.iter().map(|a| a.node()).collect();
            for node in &nodes {
                if !v.is_a(node, class::ANSWER)? {
                    return Err(BuildError::Unknown);
                }
            }
            nodes
        }
    };
    let mut live = vec![];
    for node in named {
        if v.live(&node)? {
            live.push(node);
        }
    }
    if live.is_empty() {
        return Err(BuildError::NothingToUndo);
    }
    Ok(live)
}

/// The documents and charges an answer can change, through any chain of undos.
fn reach(v: View<'_>, answer: &NamedNode, documents: &mut Vec<NamedNode>, charges: &mut Vec<NamedNode>) -> Result<(), BuildError> {
    let mut node = answer.clone();
    let mut steps = 0;
    while let Some(undone) = v.node(&node, vocab::UNDOES)? {
        node = undone;
        steps += 1;
        if steps > 100_000 {
            return Err(BuildError::Graph("undos in a circle".into()));
        }
    }
    let about = facts::target(v, &node)?.ok_or(BuildError::Graph("an answer about nothing".into()))?;
    if v.is_a(&about, class::DOCUMENT)? {
        documents.push(about);
        if let Some(to) = v.node(&node, vocab::TO)? {
            if v.is_a(&to, class::DOCUMENT)? {
                documents.push(to);
            }
        }
        for reading in v.pointing(vocab::UNDER, &node)? {
            documents.extend(v.node(&reading, vocab::PROV_USED)?);
        }
    } else if v.is_a(&about, class::LINE)? {
        for line in facts::followers(v, &about)? {
            charges.push(facts::membership(v, &line)?);
        }
        charges.extend(v.node(&node, vocab::TO)?);
    } else {
        charges.push(about);
    }
    Ok(())
}

/// Whether any of these answers, followed through its undos, is about lines or papers.
fn moves(v: View<'_>, answers: &[NamedNode]) -> Result<bool, BuildError> {
    for answer in answers {
        let mut node = answer.clone();
        let mut seen = HashSet::new();
        while let Some(undone) = v.node(&node, vocab::UNDOES)? {
            if !seen.insert(node) {
                return Err(BuildError::Graph("undos in a circle".into()));
            }
            node = undone;
        }
        for kind in [class::PAIRING, class::REPLACEMENT, class::REMOVAL, class::ACCOUNT_CHOICE, class::ACCEPTANCE] {
            if v.is_a(&node, kind)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The documents in force, each with the reading that is.
fn in_force_among(v: View<'_>, documents: &[NamedNode]) -> Result<BTreeSet<(String, String)>, BuildError> {
    let mut out = BTreeSet::new();
    for key in set_of(documents) {
        if let Some(paper) = facts::in_force(v, &iri(&key))? {
            out.insert((key, paper.reading.into_string()));
        }
    }
    Ok(out)
}

/// A paper that comes back, or back to another account, must not disagree with one filed
/// meanwhile: both amounts would count.
fn restored_disagrees(v: View<'_>, restored: &BTreeSet<String>) -> Result<(), BuildError> {
    let papers = facts::papers(v)?;
    let mut sides = check::Sides::default();
    for mine in papers.iter().filter(|p| restored.contains(p.document.as_str())) {
        for other in &papers {
            let Some((statement, report)) = check::meet(mine, other) else { continue };
            if !check::disagreements(v, &papers, &mut sides, statement, report)?.is_empty() {
                let other = DocumentId::parse(other.document.as_str()).ok_or(BuildError::Graph("a document without a name".into()))?;
                return Err(BuildError::WouldConflict(other));
            }
        }
    }
    Ok(())
}

/// `guarded` is off only in the test that shows the refused undo would have broken the records.
pub(super) fn undo(work: &mut Work<'_>, cx: &mut Context, what: Undo, guarded: bool) -> Result<(), BuildError> {
    let targets = targets(work.view(), what)?;
    let (mut documents, mut charges) = (vec![], vec![]);
    for answer in &targets {
        reach(work.view(), answer, &mut documents, &mut charges)?;
    }
    charges.extend(work.charges_of(&documents)?);
    // A filing or a correction taken back moves no line and no paper.
    let moves = moves(work.view(), &targets)?;
    let were_in = in_force_among(work.view(), &documents)?;
    let mut focus = BTreeSet::new();
    if moves {
        focus = documents_of(work.view(), &charges)?;
        focus.extend(set_of(&documents));
    }
    let was = focus.clone();
    for answer in &targets {
        let id = work.answer(cx, class::UNDO, None, None)?;
        work.state(&id, vocab::UNDOES, answer.clone())?;
    }
    // A reading that comes back may put lines on charges the lines in force before were not on.
    work.derive(&documents, &[])?;
    charges.extend(work.charges_of(&documents)?);
    for answer in &targets {
        reach(work.view(), answer, &mut documents, &mut charges)?;
    }
    work.derive(&documents, &charges)?;
    if !guarded || !moves {
        return Ok(());
    }
    let restored: BTreeSet<String> = in_force_among(work.view(), &documents)?.difference(&were_in).map(|p| p.0.clone()).collect();
    focus.extend(documents_of(work.view(), &charges)?);
    refuse_new(&brought(work, &was, &focus)?, &restored)?;
    restored_disagrees(work.view(), &restored)
}
