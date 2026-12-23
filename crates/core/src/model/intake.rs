//! One proven statement becomes the nodes of a change set: which account, which charge each line
//! is, and what has to be asked first.
use super::{
    build::{Account, BuildError, Context, File, Intake, Pair, Which},
    check,
    facts::{self, Line, Paper},
    ids::{to_hex, AccountId, DocumentId, TransactionId},
    lit,
    pair::{self, Candidate, Relation, Side},
    view::{iri, Read, View},
    vocab::{self, class},
    work::{set_of, Work},
};
use crate::{
    money::Money,
    read::{Date, Kind, Method, Proof, Reading},
    rows::{Region, Traced},
};
use oxigraph::model::{NamedNode, Term, TermRef};
use std::{
    collections::{hash_map::Entry, BTreeMap, BTreeSet, HashMap, HashSet},
    rc::Rc,
};

type Said = Vec<(NamedNode, &'static str, Term)>;

/// What is being filed, and the documents it replaces.
pub(super) struct Filing<'a> {
    pub intake: &'a Intake<'a>,
    pub document: NamedNode,
    pub old: Vec<NamedNode>,
    pub reason: Option<&'a str>,
    pub by_amount: bool,
}

/// What a line of the new reading turns out to be.
#[derive(Default, Clone)]
struct Placed {
    follows: Option<Line>,
    /// Its account is now another one: the charge it leaves with another paper.
    parted: Option<NamedNode>,
    /// The transaction it rests on, and the rule that put it there.
    on: Option<(NamedNode, &'static str)>,
    /// His answer about it.
    said: Option<Pair>,
}

/// The file's node name, from its bytes.
pub(super) fn document_of(sha256: &[u8; 32]) -> NamedNode {
    iri(&format!("{}d/{}", vocab::ID, to_hex(sha256)))
}

fn money(m: Money) -> Result<Term, BuildError> {
    lit::money(m).map(Term::from).ok_or(BuildError::TooLarge)
}

pub(super) fn add_document(work: &mut Work<'_>, cx: &Context, file: &File, document: &NamedNode) -> Result<(), BuildError> {
    if work.view().is_a(document, class::DOCUMENT)? {
        // Stored before anyone could count its pages; its first name and time stay.
        if let (Some(pages), None) = (file.pages, work.view().int(document, vocab::PAGE_COUNT)?) {
            work.state(document, vocab::PAGE_COUNT, lit::int(pages.into()))?;
        }
        return Ok(());
    }
    work.typed(document, class::DOCUMENT)?;
    work.state(document, vocab::FILE_NAME, lit::text(file.name))?;
    work.state(document, vocab::ADDED_AT, lit::time(cx.now))?;
    work.state(document, vocab::BYTE_COUNT, lit::int(i64::try_from(file.bytes).map_err(|_| BuildError::TooLarge)?))?;
    work.state(document, vocab::MEDIA_TYPE, lit::text(file.media_type))?;
    if let Some(pages) = file.pages {
        work.state(document, vocab::PAGE_COUNT, lit::int(pages.into()))?;
    }
    Ok(())
}

pub(super) fn reading_node(work: &mut Work<'_>, cx: &mut Context, document: &NamedNode, version: u32, confidence: i64) -> Result<NamedNode, BuildError> {
    let id = work.mint(cx, "r")?;
    work.typed(&id, class::READING)?;
    work.state(&id, vocab::PROV_USED, document.clone())?;
    work.state(&id, vocab::PROV_ENDED_AT, lit::time(cx.now))?;
    work.state(&id, vocab::NUMBER, lit::int(work.number))?;
    work.state(&id, vocab::READER_VERSION, lit::int(version.into()))?;
    work.state(&id, vocab::METHOD, lit::text("text"))?;
    work.state(&id, vocab::CONFIDENCE, money(Money::from_cents(confidence * 100))?)?;
    Ok(id)
}

// ---- what a statement and its lines say ----

/// A node for one printed value.
fn value<T>(out: &mut Said, of: &NamedNode, name: &str, fact: &'static str, traced: &Traced<T>, value: Term) -> NamedNode {
    let node = iri(&format!("{}/{name}", of.as_str()));
    let mut say = |p, o| out.push((node.clone(), p, o));
    say(vocab::RDF_TYPE, iri(class::VALUE).into());
    say(vocab::OF, of.clone().into());
    say(vocab::TEXT, lit::text(&traced.text).into());
    say(vocab::REGION, lit::region(&traced.region).into());
    say(fact, value);
    node
}

fn statement_said(id: &NamedNode, r: &Reading, account: &NamedNode) -> Result<Said, BuildError> {
    let mut out: Said = vec![
        (id.clone(), vocab::RDF_TYPE, iri(class::STATEMENT).into()),
        (id.clone(), vocab::ACCOUNT, account.clone().into()),
        (id.clone(), vocab::FROM, lit::date(r.period()[0]).into()),
        (id.clone(), vocab::TO, lit::date(r.period()[1]).into()),
    ];
    for region in r.set_aside() {
        out.push((id.clone(), vocab::SET_ASIDE, lit::region(region).into()));
    }
    for (name, fact, total) in [
        ("previousBalance", vocab::PREVIOUS_BALANCE, r.previous()),
        ("newBalance", vocab::NEW_BALANCE, r.new_balance()),
        ("reportTotal", vocab::REPORT_TOTAL, r.report_total()),
    ] {
        if let Some(total) = total {
            value(&mut out, id, name, fact, total, money(total.value)?);
        }
    }
    for (kind, total) in r.totals() {
        let name = format!("printedTotal/{}", facts::kind_name(*kind));
        let node = value(&mut out, id, &name, vocab::PRINTED_TOTAL, total, money(total.value)?);
        out.push((node, vocab::PRINTED_KIND, lit::text(facts::kind_name(*kind)).into()));
    }
    for (name, fact, day) in [("opening", vocab::OPENING, r.opening()), ("closing", vocab::CLOSING, r.closing())] {
        if let Some(day) = day {
            value(&mut out, id, name, fact, day, lit::date(day.value).into());
        }
    }
    if let Some(ending) = r.account() {
        value(&mut out, id, "accountEnding", vocab::ACCOUNT_ENDING, ending, lit::text(&ending.value).into());
    }
    Ok(out)
}

/// The printed row: what the dates, the amount, the reference and the first description row span.
fn row_of(line: &crate::read::Line) -> Region {
    let amount = line.amount.region;
    let others = [
        line.made.as_ref().map(|d| d.region),
        line.posted.as_ref().map(|d| d.region),
        line.reference.as_ref().map(|d| d.region),
        line.description.first().map(|d| d.region),
    ];
    others.into_iter().flatten().filter(|r| r.page == amount.page).fold(amount, crate::rows::union)
}

/// What a line says of itself and its values, apart from where it came from and how it was paired.
fn line_said(id: &NamedNode, line: &crate::read::Line, charge: &NamedNode) -> Result<Said, BuildError> {
    let mut out: Said = vec![
        (id.clone(), vocab::RDF_TYPE, iri(class::LINE).into()),
        (id.clone(), vocab::PRINTED_KIND, lit::text(facts::kind_name(line.kind)).into()),
        (id.clone(), vocab::REGION, lit::region(&row_of(line)).into()),
        (id.clone(), vocab::PAIRED_WITH, charge.clone().into()),
    ];
    for (p, text) in [(vocab::REFERENCE, &line.reference), (vocab::MERCHANT_CODE, &line.merchant_code), (vocab::CARD, &line.card)] {
        if let Some(text) = text {
            out.push((id.clone(), p, lit::text(&text.value).into()));
        }
    }
    for (name, fact, day) in [("made", vocab::MADE, &line.made), ("posted", vocab::POSTED, &line.posted)] {
        if let Some(day) = day {
            value(&mut out, id, name, fact, day, lit::date(day.value).into());
        }
    }
    for (i, row) in line.description.iter().enumerate() {
        value(&mut out, id, &format!("description/{}", i + 1), vocab::DESCRIPTION, row, lit::text(&row.value).into());
    }
    value(&mut out, id, "amount", vocab::AMOUNT, &line.amount, money(line.amount.value)?);
    Ok(out)
}

/// Whether an earlier node and its values say exactly this.
fn says(v: View<'_>, node: &NamedNode, said: &Said) -> Read<bool> {
    const ORIGIN: [&str; 5] = [vocab::PROV_GENERATED_BY, vocab::CONFIRMED_BY, vocab::PAIRED_BY, vocab::FOLLOWS, vocab::PARTED_FROM];
    let mut nodes = v.pointing(vocab::OF, node)?;
    nodes.push(node.clone());
    let mut stored = BTreeSet::new();
    for n in nodes {
        let quads = v.about(&n)?.into_iter().filter(|q| !ORIGIN.contains(&q.predicate.as_str()));
        stored.extend(quads.map(|q| format!("{} {} {}", q.subject, q.predicate, q.object)));
    }
    let wanted: BTreeSet<String> = said.iter().map(|(s, p, o)| format!("{s} <{p}> {o}")).collect();
    Ok(stored == wanted)
}

fn state_all(work: &mut Work<'_>, said: Said) -> Read<()> {
    said.into_iter().try_for_each(|(s, p, o)| work.state(&s, p, o))
}

// ---- which account ----

/// Every statement any reading ever found, in force or not.
fn ever(v: View<'_>) -> Read<Vec<Paper>> {
    let mut out = vec![];
    for document in v.all_of(class::DOCUMENT)? {
        for (_, reading) in facts::proven(v, &document)? {
            out.extend(facts::paper(v, &reading)?);
        }
    }
    Ok(out)
}

/// The account the printed ending and the layout point to. A new one, `None`, only when no
/// account there is could be this one: a second account would count every shared charge twice.
fn by_rule(v: View<'_>, in_force: &[Paper], r: &Reading) -> Result<Option<NamedNode>, BuildError> {
    let accounts = v.all_of(class::ACCOUNT)?;
    if accounts.is_empty() {
        return Ok(None);
    }
    let ending = r.account().map(|a| a.value.as_str());
    let prints = |p: &Paper| ending.is_some() && p.ending.as_deref() == ending;
    let ask = |found: &[&NamedNode]| BuildError::WhichAccount(found.iter().filter_map(|a| AccountId::parse(a.as_str())).collect());
    // The accounts that show this ending on a paper in force; failing that, those of this layout,
    // because the card may have been replaced. Papers taken out count there.
    let mut candidates: Vec<&NamedNode> = accounts.iter().filter(|a| in_force.iter().any(|p| p.account == **a && prints(p))).collect();
    let shown = |a: &NamedNode, what: &dyn Fn(&Paper) -> bool| in_force.iter().any(|p| p.account == *a && what(p));
    let layout = |p: &Paper| p.layout == r.layout();
    // Most months the papers in force settle it, and the older readings need not be read.
    if candidates.len() == 1 && shown(candidates[0], &layout) {
        return Ok(Some(candidates[0].clone()));
    }
    let ever = ever(v)?;
    let has = |a: &NamedNode, what: &dyn Fn(&Paper) -> bool| ever.iter().any(|p| p.account == *a && what(p));
    if candidates.is_empty() {
        candidates = accounts.iter().filter(|a| has(a, &layout)).collect();
    }
    if ending.is_some() && candidates.len() == 1 && has(candidates[0], &prints) && has(candidates[0], &layout) {
        return Ok(Some(candidates[0].clone()));
    }
    // It could also be any account known only from papers without an ending, or with none in force;
    // and without an ending of its own, any account at all.
    let could_be: Vec<&NamedNode> = accounts
        .iter()
        .filter(|a| ending.is_none() || candidates.contains(a) || !in_force.iter().any(|p| p.account == **a && p.ending.is_some()))
        .collect();
    if could_be.is_empty() {
        Ok(None)
    } else {
        Err(ask(&could_be))
    }
}

/// The account of this filing, and the answers its reading holds under.
fn account(work: &mut Work<'_>, cx: &mut Context, filing: &Filing, current: Option<&Paper>, in_force: &[Paper]) -> Result<(NamedNode, Vec<NamedNode>), BuildError> {
    let mut under = match current {
        Some(paper) => facts::under(work.view(), &paper.reading)?,
        None => vec![],
    };
    let chosen = match &filing.intake.account {
        Account::ByRule => None,
        Account::New => Some(None),
        Account::Existing(a) => {
            if !work.view().is_a(&a.node(), class::ACCOUNT)? {
                return Err(BuildError::Unknown);
            }
            Some(Some(a.node()))
        }
    };
    let found = match (&chosen, current) {
        (Some(chosen), _) => chosen.clone(),
        (None, Some(paper)) => Some(paper.account.clone()),
        (None, None) => by_rule(work.view(), in_force, filing.intake.reading)?,
    };
    let account = match found {
        Some(account) => account,
        None => {
            let account = work.mint(cx, "a")?;
            work.typed(&account, class::ACCOUNT)?;
            account
        }
    };
    if chosen.is_some() {
        // An earlier choice is not this reading's: undoing that one must not take this one away.
        let mut kept = vec![];
        for answer in under {
            if !work.view().is_a(&answer, class::ACCOUNT_CHOICE)? {
                kept.push(answer);
            }
        }
        under = kept;
        let answer = work.answer(cx, class::ACCOUNT_CHOICE, Some(&filing.document), None)?;
        work.state(&answer, vocab::TO, account.clone())?;
        under.push(answer);
    }
    Ok((account, under))
}

// ---- which charge ----

/// What the search for candidates has read already.
#[derive(Default)]
struct Found {
    /// The lines that show an amount, and the amount a line shows.
    amounts: HashMap<Money, Rc<Vec<NamedNode>>>,
    shown: HashMap<NamedNode, Option<Money>>,
    days: HashMap<(&'static str, i64), Vec<NamedNode>>,
    fees: Option<Vec<NamedNode>>,
    /// The lines of a charge, on other papers.
    charges: HashMap<NamedNode, Vec<Line>>,
}

impl Found {
    fn amount(&mut self, v: View<'_>, amount: Money) -> Result<Rc<Vec<NamedNode>>, BuildError> {
        Ok(match self.amounts.entry(amount) {
            Entry::Occupied(known) => Rc::clone(known.get()),
            Entry::Vacant(new) => {
                let lines = of_values(v, vocab::AMOUNT, money(amount)?.as_ref())?;
                Rc::clone(new.insert(Rc::new(lines.into_iter().collect())))
            }
        })
    }

    fn shows(&mut self, v: View<'_>, line: &NamedNode) -> Read<Option<Money>> {
        if let Some(known) = self.shown.get(line) {
            return Ok(*known);
        }
        let mut shown = None;
        for value in v.pointing(vocab::OF, line)? {
            shown = shown.or(v.money(&value, vocab::AMOUNT)?);
        }
        self.shown.insert(line.clone(), shown);
        Ok(shown)
    }

    fn day(&mut self, v: View<'_>, fact: &'static str, day: Date) -> Read<Vec<NamedNode>> {
        Ok(match self.days.entry((fact, day.number())) {
            Entry::Occupied(known) => known.get().clone(),
            Entry::Vacant(new) => new.insert(of_values(v, fact, Term::from(lit::date(day)).as_ref())?.into_iter().collect()).clone(),
        })
    }

    /// The fees and interest, which may print no day.
    fn undated(&mut self, v: View<'_>) -> Read<Vec<NamedNode>> {
        if self.fees.is_none() {
            let mut lines = vec![];
            for kind in [Kind::Fee, Kind::Interest] {
                let name = Term::from(lit::text(facts::kind_name(kind)));
                lines.extend(v.subjects(vocab::PRINTED_KIND, name.as_ref())?);
            }
            self.fees = Some(lines);
        }
        Ok(self.fees.clone().unwrap_or_default())
    }
}

/// What the values that say this are values of.
fn of_values(v: View<'_>, fact: &str, says: TermRef<'_>) -> Read<HashSet<NamedNode>> {
    let mut out = HashSet::new();
    for node in v.subjects(fact, says)? {
        out.extend(v.node(&node, vocab::OF)?);
    }
    Ok(out)
}

struct Against<'a> {
    account: NamedNode,
    mine: pair::Period,
    total_only: bool,
    in_force: &'a [Paper],
    document: &'a NamedNode,
    old: &'a [NamedNode],
    by_amount: bool,
}

fn side_of(line: &Line) -> Side {
    Side { made: line.made, posted: line.posted, reference: line.reference.clone(), kind: line.kind, from: line.paper.from, to: line.paper.to }
}

fn side(line: &crate::read::Line, r: &Reading) -> Side {
    Side {
        made: line.made.as_ref().map(|d| d.value),
        posted: line.posted.as_ref().map(|d| d.value),
        reference: line.reference.as_ref().map(|d| d.value.clone()),
        kind: line.kind,
        from: r.period()[0],
        to: r.period()[1],
    }
}

impl Against<'_> {
    /// A paper of the same kind whose period lies apart from this one: none of its charges is here.
    fn apart(&self, line: &Line) -> bool {
        let paper = &line.paper;
        !self.old.contains(&paper.document) && paper.total_only == self.total_only && pair::relation(self.mine, paper.period()) == Relation::Apart
    }

    fn in_force_of_account(&self) -> impl Iterator<Item = &Paper> {
        self.in_force.iter().filter(|p| p.account == self.account && p.document != *self.document && !self.old.contains(&p.document))
    }

    /// The charges of the account with a line of this amount on another paper, those that no rule
    /// could pair with this line left out.
    fn candidates(&self, v: View<'_>, new: &Side, amount: Money, found: &mut Found) -> Result<Vec<Candidate>, BuildError> {
        // A line with both days can only pair by a day, a reference, or with an undated fee. So it
        // is looked for by those, which keeps a repeated amount from reading years of records.
        let by_day = new.made.zip(new.posted).filter(|_| !self.by_amount);
        let mut charges = BTreeSet::new();
        let near: Vec<NamedNode> = match by_day {
            None => found.amount(v, amount)?.to_vec(),
            Some((made, posted)) => {
                let mut near = found.undated(v)?;
                for (fact, day) in [(vocab::MADE, made), (vocab::POSTED, posted)] {
                    near.extend(found.day(v, fact, day)?);
                }
                if let Some(reference) = &new.reference {
                    let text = Term::from(lit::text(reference));
                    near.extend(v.subjects(vocab::REFERENCE, text.as_ref())?);
                }
                let mut alike = vec![];
                for line in near {
                    if found.shows(v, &line)? == Some(amount) {
                        alike.push(line);
                    }
                }
                alike
            }
        };
        for line in near {
            // A line this change has not written yet has no reading, and is no candidate.
            if v.is_a(&line, class::LINE)? && v.node(&line, vocab::PROV_GENERATED_BY)?.is_some() {
                charges.insert(facts::membership(v, &line)?.into_string());
            }
        }
        let mut out = vec![];
        for key in charges {
            let tx = iri(&key);
            if v.node(&tx, vocab::ACCOUNT)?.as_ref() != Some(&self.account) {
                continue;
            }
            if !found.charges.contains_key(&tx) {
                let mut lines = vec![];
                for id in facts::lines_of(v, &tx)? {
                    let line = facts::line(v, &id)?;
                    if line.document != *self.document {
                        lines.push(line);
                    }
                }
                found.charges.insert(tx.clone(), lines);
            }
            out.extend(self.candidate(v, &tx, &found.charges[&tx], amount)?);
        }
        pair::order(&mut out);
        Ok(out)
    }

    /// Judged by its current lines; by any line it ever had only when it has none.
    fn candidate(&self, v: View<'_>, tx: &NamedNode, lines: &[Line], amount: Money) -> Read<Option<Candidate>> {
        let current: Vec<&Line> = lines.iter().filter(|l| l.current).collect();
        let has_current = !current.is_empty();
        let pool = if has_current { current } else { lines.iter().collect() };
        if pool.iter().any(|l| self.apart(l)) {
            return Ok(None);
        }
        let equal: Vec<&Line> = pool.into_iter().filter(|l| l.amount == amount && l.paper.account == self.account).collect();
        let Some(first) = equal.first() else { return Ok(None) };
        let place = first.amount_region;
        let printed = first.made.or(first.posted).unwrap_or(first.paper.to);
        Ok(Some(Candidate {
            tx: tx.as_str().to_owned(),
            current: has_current,
            date: v.date(tx, vocab::DATE)?.unwrap_or(printed),
            place: (place.page, place.top, place.left),
            lines: equal.iter().map(|l| side_of(l)).collect(),
        }))
    }
}

fn overlap(a: Region, b: Region) -> i64 {
    let shared = |low_a: i32, high_a: i32, low_b: i32, high_b: i32| i64::from(high_a.min(high_b)) - i64::from(low_a.max(low_b));
    let wide = shared(a.left, a.right, b.left, b.right).max(0);
    let high = shared(a.top, a.bottom, b.top, b.bottom).max(0);
    if a.page == b.page {
        wide.saturating_mul(high)
    } else {
        0
    }
}

/// The number of the last reading that showed a line and holds: one under an answer he took back
/// never was, as far as the next reading is concerned.
fn last_held(v: View<'_>, line: &NamedNode) -> Read<Option<i64>> {
    let mut last = None;
    for (number, reading) in facts::showing(v, line)? {
        let mut holds = true;
        for answer in facts::under(v, &reading)? {
            holds &= v.live(&answer)?;
        }
        if holds {
            last = last.max(Some(number));
        }
    }
    Ok(last)
}

/// Rule 1: the document was read before, so a line takes the place of the one printed there.
fn follow(v: View<'_>, filing: &Filing, against: &Against, old: &[(i64, Line)], placed: &mut [Placed], taken: &mut HashSet<String>) -> Read<()> {
    let mut used = HashSet::new();
    for (line, place) in filing.intake.reading.lines().iter().zip(placed) {
        let region = line.amount.region;
        let best = old
            .iter()
            .filter(|o| !used.contains(&o.1.id) && overlap(o.1.amount_region, region) > 0)
            .max_by_key(|o| (o.0, overlap(o.1.amount_region, region), o.1.number, o.1.place()));
        let Some((_, best)) = best else { continue };
        let tx = facts::membership(v, &best.id)?;
        // Moving to another account must not take another paper's charge along.
        if best.paper.account != against.account && facts::current_lines(v, &tx)?.iter().any(|l| l.document != filing.document) {
            place.parted = Some(tx);
            continue;
        }
        if place.said.is_none() && !taken.insert(tx.into_string()) {
            continue;
        }
        used.insert(best.id.clone());
        place.on = Some((best.paired_with.clone(), "follows"));
        place.follows = Some(best.clone());
    }
    Ok(())
}

fn existing(v: View<'_>, tx: &TransactionId, account: &NamedNode) -> Result<(), BuildError> {
    if !v.is_a(&tx.node(), class::TRANSACTION)? {
        return Err(BuildError::Unknown);
    }
    match v.node(&tx.node(), vocab::ACCOUNT)? {
        Some(a) if a == *account => Ok(()),
        _ => Err(BuildError::OtherAccount),
    }
}

/// His answers about lines of this file.
fn answered_lines(v: View<'_>, filing: &Filing, against: &Against, placed: &mut [Placed], taken: &mut HashSet<String>) -> Result<(), BuildError> {
    for (which, said) in filing.intake.pairs {
        let Which::Line(n) = which else { continue };
        let place = (*n as usize).checked_sub(1).and_then(|i| placed.get_mut(i)).ok_or(BuildError::Unknown)?;
        if place.said.replace(said.clone()).is_some() {
            return Err(BuildError::SameFactTwice);
        }
        if let Pair::With(tx) = said {
            existing(v, tx, &against.account)?;
            if !taken.insert(tx.as_str().to_owned()) {
                return Err(BuildError::SameDocument);
            }
        }
    }
    Ok(())
}

/// New lines that may repeat a charge: one side prints only the day made, the other only the
/// posting day, so no rule can say.
fn repeats(open: &[Option<(Side, Vec<Candidate>)>], paired: &[Option<(String, pair::Rule)>], taken: &HashSet<String>) -> Vec<(u32, TransactionId)> {
    let mut out = vec![];
    for (i, (line, found)) in open.iter().zip(paired).enumerate() {
        let (Some((new, candidates)), None) = (line, found) else { continue };
        for c in candidates.iter().filter(|c| !taken.contains(&c.tx)) {
            if c.lines.iter().any(|old| pair::may_consider(new, old) && pair::may_repeat(new, old)) {
                out.extend(TransactionId::parse(&c.tx).map(|tx| (i as u32 + 1, tx)));
            }
        }
    }
    out
}

/// Rules 2 and 3 for the lines not yet placed.
fn others(work: &mut Work<'_>, cx: &mut Context, filing: &Filing, against: &Against, placed: &mut [Placed], taken: &mut HashSet<String>) -> Result<(), BuildError> {
    let reading = filing.intake.reading;
    let mut found = Found::default();
    let mut open = vec![];
    for (line, place) in reading.lines().iter().zip(placed.iter()) {
        open.push(if place.on.is_none() && place.said.is_none() {
            let new = side(line, reading);
            let candidates = against.candidates(work.view(), &new, line.amount.value, &mut found)?;
            Some((new, candidates))
        } else {
            None
        });
    }
    let paired = pair::pair(&open, taken);
    let asked = repeats(&open, &paired, taken);
    if !asked.is_empty() {
        return Err(BuildError::MayRepeat(asked));
    }
    for (place, found) in placed.iter_mut().zip(paired) {
        if let Some((tx, rule)) = found {
            place.on = Some((iri(&tx), rule.name()));
        }
        if place.on.is_none() {
            let tx = work.mint(cx, "t")?;
            work.typed(&tx, class::TRANSACTION)?;
            work.state(&tx, vocab::ACCOUNT, against.account.clone())?;
            place.on = Some((tx, "new"));
        }
    }
    Ok(())
}

/// Marks the lines an account choice took from a charge that another paper still shows: they are
/// held until he says whether they are one charge or two. A replacement into another account does
/// the same to the charges of the old statement.
fn part(v: View<'_>, filing: &Filing, against: &Against, placed: &mut [Placed]) -> Read<()> {
    let mut left = HashMap::new();
    for old in &filing.old {
        for id in facts::lines_of_document(v, old)? {
            let line = facts::line(v, &id)?;
            let tx = facts::membership(v, &id)?;
            let kept = |l: &Line| l.document != filing.document && !filing.old.contains(&l.document);
            if line.paper.account != against.account && facts::current_lines(v, &tx)?.iter().any(kept) {
                left.insert(line.amount.cents(), tx);
            }
        }
    }
    for (line, place) in filing.intake.reading.lines().iter().zip(placed) {
        if place.parted.is_none() {
            place.parted = left.get(&line.amount.value.cents()).cloned();
        }
        if place.parted.is_some() && place.said.is_none() {
            if let Some((_, rule)) = &mut place.on {
                *rule = "parted";
            }
        }
    }
    Ok(())
}

/// Writes each line, or one quad for a line read again unchanged. Returns their nodes.
fn write_lines(work: &mut Work<'_>, reading: &Reading, id: &NamedNode, placed: &[Placed]) -> Result<Vec<NamedNode>, BuildError> {
    let mut out = vec![];
    for (i, (line, place)) in reading.lines().iter().zip(placed).enumerate() {
        let Some((charge, rule)) = &place.on else { return Err(BuildError::Graph("a line without a charge".into())) };
        if let Some(old) = &place.follows {
            if says(work.view(), &old.id, &line_said(&old.id, line, charge)?)? {
                work.state(&old.id, vocab::CONFIRMED_BY, id.clone())?;
                out.push(old.id.clone());
                continue;
            }
        }
        let node = iri(&format!("{}/l/{}", id.as_str(), i + 1));
        state_all(work, line_said(&node, line, charge)?)?;
        work.state(&node, vocab::PROV_GENERATED_BY, id.clone())?;
        work.state(&node, vocab::PAIRED_BY, lit::text(rule))?;
        if let Some(old) = place.parted.as_ref().filter(|_| *rule == "parted") {
            work.state(&node, vocab::PARTED_FROM, old.clone())?;
        }
        if let Some(old) = &place.follows {
            work.state(&node, vocab::FOLLOWS, old.id.clone())?;
        }
        out.push(node);
    }
    Ok(out)
}

/// "One charge" said of a line that rests on `here`, with a charge that waits for his answer
/// about this very pair: the waiting lines come to `here`, where what he has already settled is.
/// Returns false when the charge does not wait for this.
pub(super) fn settle(work: &mut Work<'_>, cx: &mut Context, here: &NamedNode, there: &NamedNode, reason: Option<&str>) -> Result<bool, BuildError> {
    let waiting: Vec<NamedNode> = facts::waiting(work.view(), there)?.into_iter().filter(|w| w.1.contains(here)).map(|w| w.0).collect();
    for line in &waiting {
        let answer = work.answer(cx, class::PAIRING, Some(line), reason)?;
        work.state(&answer, vocab::TO, here.clone())?;
    }
    Ok(!waiting.is_empty())
}

/// "One charge" with a transaction, or "its own": the one it is on, or a fresh one. Returns the
/// charges this touches.
fn say(work: &mut Work<'_>, cx: &mut Context, account: &NamedNode, line: &NamedNode, said: &Pair, own: &NamedNode) -> Result<Vec<NamedNode>, BuildError> {
    let target = match said {
        Pair::With(tx) => {
            if settle(work, cx, own, &tx.node(), None)? {
                return Ok(vec![own.clone(), tx.node()]);
            }
            tx.node()
        }
        Pair::Own => {
            let chain = facts::chain(work.view(), line)?;
            if facts::current_lines(work.view(), own)?.iter().any(|l| !chain.contains(&l.id)) {
                let tx = work.mint(cx, "t")?;
                work.typed(&tx, class::TRANSACTION)?;
                work.state(&tx, vocab::ACCOUNT, account.clone())?;
                tx
            } else {
                own.clone()
            }
        }
    };
    let answer = work.answer(cx, class::PAIRING, Some(line), None)?;
    work.state(&answer, vocab::TO, target.clone())?;
    Ok(vec![target])
}

/// His answers about charges on papers already in force: each is a charge of its own.
fn answered_held(work: &mut Work<'_>, cx: &mut Context, filing: &Filing, against: &Against) -> Result<Vec<NamedNode>, BuildError> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for (which, said) in filing.intake.pairs {
        let Which::Held(tx) = which else { continue };
        if *said != Pair::Own {
            return Err(BuildError::OwnOnly);
        }
        if !seen.insert(tx) || filing.intake.pairs.iter().any(|p| p.1 == Pair::With(tx.clone())) {
            return Err(BuildError::SameFactTwice);
        }
        existing(work.view(), tx, &against.account)?;
        let lines = facts::current_lines(work.view(), &tx.node())?;
        let first = lines.iter().find(|l| l.document != *against.document).ok_or(BuildError::NoSource)?;
        let answer = work.answer(cx, class::PAIRING, Some(&first.id), None)?;
        work.state(&answer, vocab::TO, tx.node())?;
        out.push(tx.node());
    }
    Ok(out)
}

// ---- what two files in force may not do ----

/// Said as the question he has to answer.
fn contradiction(v: View<'_>, papers: &[Paper], document: &NamedNode) -> Result<(), BuildError> {
    let found = check::table(v, papers, &set_of(std::slice::from_ref(document)))?;
    let has = |what: &str| found.iter().any(|c| c.what == what);
    if has("two-lines") {
        return Err(BuildError::SameDocument);
    }
    if has("accounts") {
        return Err(BuildError::OtherAccount);
    }
    let Some(d) = found.iter().find_map(|c| DocumentId::parse(&c.other)) else { return Ok(()) };
    let mine = papers.iter().find(|p| p.document == *document);
    let other = papers.iter().find(|p| p.document.as_str() == d.as_str());
    Err(match mine.zip(other).map(|(a, b)| pair::relation(a.period(), b.period())) {
        Some(Relation::Same) => BuildError::Replaces(d),
        Some(Relation::Overlapping) => BuildError::Overlaps(d),
        _ => BuildError::WouldConflict(d),
    })
}

fn charge_of(v: View<'_>, line: &NamedNode) -> Read<Option<TransactionId>> {
    Ok(TransactionId::parse(facts::membership(v, line)?.as_str()))
}

/// The other documents in force that show the old one's statement: its account and period, and
/// no charge it does not have.
pub(super) fn copies(v: View<'_>, old: &NamedNode, new: &NamedNode) -> Read<Vec<NamedNode>> {
    let papers = facts::papers(v)?;
    let Some(first) = papers.iter().find(|p| p.document == *old) else { return Ok(vec![]) };
    let charges = |p: &Paper| -> Read<HashSet<NamedNode>> {
        facts::lines_of_reading(v, &p.reading)?.iter().map(|l| facts::membership(v, l)).collect()
    };
    let mine = charges(first)?;
    let mut out = vec![];
    for other in papers.iter().filter(|p| p.document != *old && p.document != *new) {
        let alike = other.account == first.account && other.total_only == first.total_only;
        if alike && pair::relation(first.period(), other.period()) == Relation::Same {
            let theirs = charges(other)?;
            if !theirs.is_empty() && theirs.is_subset(&mine) {
                out.push(other.document.clone());
            }
        }
    }
    out.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    Ok(out)
}

/// The rule `report-disagrees` for the paper just filed.
fn report_disagrees(v: View<'_>, papers: &[Paper], document: &NamedNode, nodes: &[NamedNode]) -> Result<(), BuildError> {
    let mut sides = check::Sides::default();
    let Some(mine) = papers.iter().find(|p| p.document == *document) else { return Ok(()) };
    let mut new: BTreeMap<u32, BTreeSet<TransactionId>> = BTreeMap::new();
    let mut held: BTreeSet<TransactionId> = BTreeSet::new();
    for (statement, report) in papers.iter().filter_map(|other| check::meet(mine, other)) {
        for asked in check::disagreements(v, papers, &mut sides, statement, report)? {
            if asked.line.document != *document {
                held.extend(charge_of(v, &asked.line.id)?);
                continue;
            }
            // Its number in this reading: a line read unchanged keeps an older name.
            let at = nodes.iter().position(|n| *n == asked.line.id).ok_or_else(|| BuildError::Graph("a line of this file is missing".into()))?;
            let same = new.entry(at as u32 + 1).or_default();
            for line in &asked.same_day {
                same.extend(charge_of(v, &line.id)?);
            }
        }
    }
    if new.is_empty() && held.is_empty() {
        return Ok(());
    }
    let new = new.into_iter().map(|(n, same)| (Which::Line(n), same.into_iter().collect()));
    Err(BuildError::ReportDisagrees(new.chain(held.into_iter().map(|t| (Which::Held(t), vec![]))).collect()))
}

// ---- the whole filing ----

/// For the check in debug runs that the papers put together above are those in the records.
fn same_papers(a: &[Paper], b: &[Paper]) -> bool {
    a.len() == b.len() && a.iter().all(|p| b.contains(p))
}

/// Adds everything one proven reading brings, then works the facts out again.
pub(super) fn file(work: &mut Work<'_>, cx: &mut Context, filing: &Filing, version: u32) -> Result<(), BuildError> {
    let reading = filing.intake.reading;
    if reading.method() == Method::Table {
        return Err(BuildError::TableNotYet);
    }
    let document = &filing.document;
    // The statement as the latest proven reading of this document found it, before this one.
    let before = match facts::proven(work.view(), document)?.pop() {
        Some((_, r)) => facts::paper(work.view(), &r)?,
        None => None,
    };
    let current = facts::in_force(work.view(), document)?;
    let in_force = work.papers_in_force()?;
    let mut old_lines = vec![];
    for id in facts::lines_of_document(work.view(), document)? {
        if let Some(held) = last_held(work.view(), &id)? {
            old_lines.push((held, facts::line(work.view(), &id)?));
        }
    }
    add_document(work, cx, &filing.intake.file, document)?;
    let mut documents = vec![document.clone()];
    let mut touched = work.charges_of(&documents)?;
    let mut replacements = vec![];
    for old in &filing.old {
        let answer = work.answer(cx, class::REPLACEMENT, Some(old), filing.reason)?;
        work.state(&answer, vocab::TO, document.clone())?;
        documents.push(old.clone());
        replacements.push(answer);
    }
    let (account, mut under) = account(work, cx, filing, current.as_ref(), &in_force)?;
    under.extend(replacements);

    let total_only = reading.proof() == Proof::TotalOnly;
    let first = if total_only { Some(reading.period()[0]) } else { reading.opening().map(|d| d.value) };
    let mine = pair::Period { first, last: reading.period()[1] };
    let against = Against { account: account.clone(), mine, total_only, in_force: &in_force, document, old: &filing.old, by_amount: filing.by_amount };
    let overlapping = against.in_force_of_account().find(|p| p.total_only == total_only && pair::relation(mine, p.period()) == Relation::Overlapping);
    if let Some(d) = overlapping.and_then(|p| DocumentId::parse(p.document.as_str())) {
        return Err(BuildError::Overlaps(d));
    }

    let mut placed = vec![Placed::default(); reading.lines().len()];
    let mut taken = HashSet::new();
    answered_lines(work.view(), filing, &against, &mut placed, &mut taken)?;
    follow(work.view(), filing, &against, &old_lines, &mut placed, &mut taken)?;
    others(work, cx, filing, &against, &mut placed, &mut taken)?;
    part(work.view(), filing, &against, &mut placed)?;

    let id = reading_node(work, cx, document, version, 1)?;
    work.state(&id, vocab::LAYOUT, lit::text(reading.layout()))?;
    work.state(&id, vocab::PROOF, lit::text(if total_only { "total-only" } else { "balanced" }))?;
    for answer in under {
        work.state(&id, vocab::UNDER, answer)?;
    }
    match before {
        Some(old) if says(work.view(), &old.statement, &statement_said(&old.statement, reading, &account)?)? => {
            work.state(&old.statement, vocab::CONFIRMED_BY, id.clone())?;
        }
        _ => {
            let statement = iri(&format!("{}/s", id.as_str()));
            state_all(work, statement_said(&statement, reading, &account)?)?;
            work.state(&statement, vocab::PROV_GENERATED_BY, id.clone())?;
        }
    }
    let nodes = write_lines(work, reading, &id, &placed)?;
    for (node, place) in nodes.iter().zip(&placed) {
        let Some((own, _)) = &place.on else { continue };
        touched.push(own.clone());
        if let Some(said) = &place.said {
            touched.extend(say(work, cx, &account, node, said, own)?);
        }
    }
    touched.extend(answered_held(work, cx, filing, &against)?);
    touched.extend(work.charges_of(&documents)?);
    work.derive(&documents, &touched)?;
    // Only the documents of this change can have another reading in force now.
    let mut now = in_force;
    now.retain(|p| !documents.contains(&p.document));
    for d in &documents {
        now.extend(facts::in_force(work.view(), d)?);
    }
    debug_assert!(same_papers(&now, &facts::papers(work.view())?), "the papers in force differ from the records");
    contradiction(work.view(), &now, document)?;
    report_disagrees(work.view(), &now, document, &nodes)
}
