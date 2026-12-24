//! One proven statement becomes the nodes of a change set: which account, which charge each line
//! is, and what has to be asked first.
use super::{
    same,
    build::{Account, BuildError, Context, File, Intake, Listing, Pair, Which},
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
    /// The documents that move to another account in this change: none parts from another, and
    /// what two files may not do is asked once all have moved.
    pub moving: &'a [NamedNode],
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
    /// Its own charge, taken along to another account if the file there shows no row for it.
    keeps: Option<NamedNode>,
    /// Joined to a charge of that account although he has said of it something about another: his
    /// "Yes" is said of it anew.
    rejoined: bool,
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

pub(super) fn reading_node(work: &mut Work<'_>, cx: &mut Context, document: &NamedNode, version: u32, confidence: i64, method: Method) -> Result<NamedNode, BuildError> {
    let id = work.mint(cx, "r")?;
    work.typed(&id, class::READING)?;
    work.state(&id, vocab::PROV_USED, document.clone())?;
    work.state(&id, vocab::PROV_ENDED_AT, lit::time(cx.now))?;
    work.state(&id, vocab::NUMBER, lit::int(work.number))?;
    work.state(&id, vocab::READER_VERSION, lit::int(version.into()))?;
    let method = if method == Method::Table { "table" } else { "text" };
    work.state(&id, vocab::METHOD, lit::text(method))?;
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
    if let Some(balance) = r.first_balance() {
        value(&mut out, id, "firstBalance", vocab::FIRST_BALANCE, balance, money(balance.value)?);
    }
    if let Some(holder) = r.holder() {
        value(&mut out, id, "accountName", vocab::ACCOUNT_NAME, holder, lit::text(&holder.value).into());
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
    if let Some(through) = &line.through {
        out.push((id.clone(), vocab::THROUGH, lit::text(&through.value).into()));
    }
    if let Some(fee) = &line.fee {
        value(&mut out, id, "fee", vocab::FEE, fee, money(fee.value)?);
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

/// Whether the reading says what the paper in force says. A newer reader may read other figures,
/// so of its reading only the method and the layout are held to the paper.
pub(super) fn reads_as(v: View<'_>, paper: &Paper, r: &Reading, reader: i64) -> Read<bool> {
    if paper.layout != r.layout() || paper.export != (r.method() == Method::Table) {
        return Ok(false);
    }
    if paper.version < reader {
        return Ok(true);
    }
    let said = [r.account().map(|a| a.value.as_str()), r.holder().map(|h| h.value.as_str())];
    if [paper.from, paper.to] != r.period() || paper.proof != r.proof() || said != [paper.ending.as_deref(), paper.name.as_deref()] {
        return Ok(false);
    }
    let day = |d: Option<Date>| d.map(Date::number);
    let mut mine: Vec<_> = r
        .lines()
        .iter()
        .map(|l| {
            let days = (day(l.made.as_ref().map(|d| d.value)), day(l.posted.as_ref().map(|d| d.value)));
            (days, l.amount.value.cents(), facts::kind_name(l.kind), l.reference.as_ref().map(|t| t.value.clone()))
        })
        .collect();
    let mut theirs = vec![];
    for id in facts::lines_of_reading(v, &paper.reading)? {
        let l = facts::line(v, &id)?;
        theirs.push(((day(l.made), day(l.posted)), l.amount.cents(), facts::kind_name(l.kind), l.reference));
    }
    mine.sort_unstable();
    theirs.sort_unstable();
    Ok(mine == theirs)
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
fn by_rule(v: View<'_>, in_force: &[Paper], r: &Reading, denied: &[NamedNode]) -> Result<Option<NamedNode>, BuildError> {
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
    if candidates.len() == 1 && shown(candidates[0], &layout) && !denied.contains(candidates[0]) {
        return Ok(Some(candidates[0].clone()));
    }
    let ever = ever(v)?;
    let has = |a: &NamedNode, what: &dyn Fn(&Paper) -> bool| ever.iter().any(|p| p.account == *a && what(p));
    if candidates.is_empty() {
        candidates = accounts.iter().filter(|a| has(a, &layout)).collect();
    }
    if ending.is_some() && candidates.len() == 1 && has(candidates[0], &prints) && has(candidates[0], &layout) && !denied.contains(candidates[0]) {
        return Ok(Some(candidates[0].clone()));
    }
    // It could also be any account known only from papers without an ending, or with none in force;
    // and without an ending of its own, any account at all.
    let could_be: Vec<&NamedNode> = accounts
        .iter()
        .filter(|a| ending.is_none() || candidates.contains(a) || !in_force.iter().any(|p| p.account == **a && p.ending.is_some()))
        .collect();
    // An account that only exports of another kind of paper ever showed cannot be this card, or
    // each new card would be asked about once an app is in the records.
    let kin = crate::read::kin(r.layout());
    let elsewhere = |a: &NamedNode| has(a, &|_| true) && !has(a, &|p| !p.export || kin.contains(&p.layout.as_str()));
    let could_be: Vec<&NamedNode> = could_be.into_iter().filter(|a| !elsewhere(a)).collect();
    if could_be.is_empty() {
        Ok(None)
    } else {
        Err(ask(&could_be))
    }
}

fn ask_which<'a>(found: impl IntoIterator<Item = &'a NamedNode>) -> BuildError {
    BuildError::WhichAccount(found.into_iter().filter_map(|a| AccountId::parse(a.as_str())).collect())
}

/// The accounts he has said this file is not from. No rule chooses one of them: he is asked.
fn denied(v: View<'_>, document: &NamedNode) -> Read<Vec<NamedNode>> {
    let mut out = vec![];
    for answer in v.answers(document, class::NOT_ACCOUNT)? {
        out.extend(v.node(&answer, vocab::TO)?);
    }
    Ok(out)
}

/// The account of an export he has not chosen one for, and whether a rule by pairing chose it.
/// `None`: a new one.
fn of_export(v: View<'_>, filing: &Filing, in_force: &[Paper]) -> Result<(Option<NamedNode>, bool), BuildError> {
    let r = filing.intake.reading;
    let denied = denied(v, &filing.document)?;
    let ever = ever(v)?;
    let accounts = v.all_of(class::ACCOUNT)?;
    let ever_of = |layouts: &[&str]| -> Vec<NamedNode> {
        accounts.iter().filter(|a| ever.iter().any(|p| p.account == **a && layouts.contains(&p.layout.as_str()))).cloned().collect()
    };
    if let Some(holder) = r.holder() {
        let named: Vec<&NamedNode> = accounts
            .iter()
            .filter(|a| in_force.iter().any(|p| p.account == **a && p.layout == r.layout() && p.name.as_deref() == Some(holder.value.as_str())))
            .collect();
        let known = ever_of(&[r.layout()]);
        return match named[..] {
            [one] if !denied.contains(one) => Ok((Some(one.clone()), false)),
            [_] => Err(ask_which(&known)),
            [] if known.is_empty() => Ok((None, false)),
            [] => Err(ask_which(&known)),
            _ => Err(ask_which(named)),
        };
    }
    let candidates = ever_of(crate::read::kin(r.layout()));
    // A rule chose once for this file: it stands, or he took it back and is asked.
    for answer in v.pointing(vocab::ABOUT, &filing.document)? {
        if v.is_a(&answer, class::ACCOUNT_CHOICE)? && v.text(&answer, vocab::BY)?.as_deref() == Some("rule") {
            return match v.node(&answer, vocab::TO)?.filter(|a| v.live(&answer).unwrap_or(false) && !denied.contains(a)) {
                Some(account) => Ok((Some(account), false)),
                None => Err(ask_which(&candidates)),
            };
        }
    }
    if candidates.is_empty() {
        return Ok((None, false));
    }
    let mine = pair::Period { first: Some(r.period()[0]), last: r.period()[1] };
    let mut found = Found::default();
    let mut paired = vec![];
    for account in &candidates {
        let against = Against { account: account.clone(), mine, proof: r.proof(), export: true, in_force, document: &filing.document, old: &filing.old, by_amount: filing.by_amount };
        let mut open = vec![];
        for line in r.lines() {
            let new = side(line, r);
            let among = against.candidates(v, &new, line.amount.value, &mut found)?;
            open.push(Some((new, among)));
        }
        let pairs: Vec<bool> = pair::pair(&open, &mut HashSet::new()).iter().map(Option::is_some).collect();
        if pairs.contains(&true) {
            paired.push((account, pairs));
        }
    }
    let [(account, pairs)] = &paired[..] else { return Err(ask_which(&candidates)) };
    let covered = |day: Date| in_force.iter().any(|p| p.account == **account && (p.from..=p.to).contains(&day));
    let (mut on, mut of_those) = (0, 0);
    for (line, paired) in r.lines().iter().zip(pairs) {
        if line.made.as_ref().is_some_and(|d| covered(d.value)) {
            on += 1;
            of_those += usize::from(*paired);
        }
    }
    let enough = pairs.iter().filter(|p| **p).count() >= 3 && 3 * of_those >= 2 * on;
    if !enough || denied.contains(account) {
        return Err(ask_which(&candidates));
    }
    let reach = if filing.by_amount { None } else { Some(within_reach(v, r, in_force, &mut found)?) };
    for other in accounts.iter().filter(|a| a != account) {
        let near = reach.as_ref().map(|by_account| by_account.get(other));
        if looks_like(v, r, in_force, other, near)? {
            return Err(ask_which(&candidates));
        }
    }
    Ok((Some((*account).clone()), true))
}

/// One line as two accounts are compared: its day made, day posted and signed amount.
pub(super) type Compared = (Option<Date>, Option<Date>, i64);

/// Matches each line with one of the other side: the same amount and a like day equal, made with
/// made and posted with posted first, else any of one's days with any of the other's.
pub(super) fn matches(mine: &[Compared], theirs: &[Compared]) -> Vec<Option<usize>> {
    let mut by_day: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let days = |c: &Compared| [c.0, c.1].into_iter().flatten().map(Date::number).collect::<BTreeSet<_>>();
    for (i, line) in theirs.iter().enumerate() {
        for day in days(line) {
            by_day.entry((line.2, day)).or_default().push(i);
        }
    }
    let mut taken = vec![false; theirs.len()];
    let mut done = vec![None; mine.len()];
    for alike in [true, false] {
        for (line, done) in mine.iter().zip(&mut done) {
            if done.is_some() {
                continue;
            }
            let like = |i: &&usize| {
                let other = &theirs[**i];
                !taken[**i] && (!alike || (line.0.is_some() && line.0 == other.0) || (line.1.is_some() && line.1 == other.1))
            };
            let found = days(line).into_iter().find_map(|day| by_day.get(&(line.2, day)).and_then(|at| at.iter().find(like)).copied());
            if let Some(i) = found {
                taken[i] = true;
                *done = Some(i);
            }
        }
    }
    done
}

/// For each account, the lines of the file that have a line of their amount on one of their days
/// there: no more lines than these can match, so most accounts need not be read.
fn within_reach(v: View<'_>, r: &Reading, in_force: &[Paper], found: &mut Found) -> Result<HashMap<NamedNode, HashSet<usize>>, BuildError> {
    let accounts: HashMap<&NamedNode, &NamedNode> = in_force.iter().map(|p| (&p.reading, &p.account)).collect();
    let mut out: HashMap<NamedNode, HashSet<usize>> = HashMap::new();
    for (n, line) in r.lines().iter().enumerate() {
        for day in [&line.made, &line.posted].into_iter().flatten() {
            for fact in [vocab::MADE, vocab::POSTED] {
                for other in found.day(v, fact, day.value)? {
                    if found.shows(v, &other)? != Some(line.amount.value) {
                        continue;
                    }
                    for (_, reading) in facts::showing(v, &other)? {
                        if let Some(account) = accounts.get(&reading) {
                            out.entry((*account).clone()).or_default().insert(n);
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Whether `same` of `mine` lines on one side and `theirs` on the other are alike enough.
pub(super) fn alike(same: usize, mine: usize, theirs: usize) -> bool {
    if mine < 3 || theirs < 3 {
        same == mine && same == theirs
    } else {
        same >= 3 && 3 * same >= 2 * mine && 3 * same >= 2 * theirs
    }
}

/// Whether the file looks like the papers of an account on the days both cover: two thirds of the
/// lines of each side and at least three, or all of them where a side has fewer.
/// `near`, when it is known, names the lines of the file that can match there at all.
fn looks_like(v: View<'_>, r: &Reading, in_force: &[Paper], account: &NamedNode, near: Option<Option<&HashSet<usize>>>) -> Read<bool> {
    let [from, to] = r.period();
    let papers: Vec<&Paper> = in_force.iter().filter(|p| p.account == *account && p.from <= to && from <= p.to).collect();
    if papers.is_empty() {
        return Ok(false);
    }
    let covered = |day: Option<Date>| day.is_some_and(|d| (from..=to).contains(&d) && papers.iter().any(|p| (p.from..=p.to).contains(&d)));
    let left_out = |kind: Kind| matches!(kind, Kind::Hold | Kind::Pending);
    let (mut mine, mut possible): (Vec<Compared>, usize) = (vec![], 0);
    for (n, l) in r.lines().iter().enumerate() {
        let day = |d: &Option<Traced<Date>>| d.as_ref().map(|d| d.value);
        if left_out(l.kind) || l.through.is_some() || !covered(day(&l.made).or(day(&l.posted))) {
            continue;
        }
        mine.push((day(&l.made), day(&l.posted), l.amount.value.cents()));
        possible += usize::from(near.is_none_or(|near| near.is_some_and(|set| set.contains(&n))));
    }
    // The other side has at least `possible` lines in the best case.
    if mine.is_empty() || (if mine.len() < 3 { possible < mine.len() } else { possible < 3 || 3 * possible < 2 * mine.len() }) {
        return Ok(false);
    }
    let mut theirs = vec![];
    let mut seen = HashSet::new();
    for paper in &papers {
        for id in facts::lines_of_reading(v, &paper.reading)? {
            let line = facts::line(v, &id)?;
            if left_out(line.kind) || !covered(line.made.or(line.posted)) || v.text(&id, vocab::THROUGH)?.is_some() {
                continue;
            }
            if seen.insert(facts::membership(v, &id)?) {
                theirs.push((line.made, line.posted, line.amount.cents()));
            }
        }
    }
    if theirs.is_empty() {
        return Ok(false);
    }
    Ok(alike(matches(&mine, &theirs).iter().flatten().count(), mine.len(), theirs.len()))
}

/// Money without a sign that left him and that came in, and the ends of the file.
pub(super) fn listing(r: &Reading) -> Result<Listing, BuildError> {
    let (mut out, mut into) = (0i64, 0i64);
    for line in r.lines() {
        let cents = line.amount.value.cents();
        let sum = if cents > 0 { &mut out } else { &mut into };
        *sum = cents.checked_abs().and_then(|c| sum.checked_add(c)).ok_or(BuildError::TooLarge)?;
    }
    let rows = u32::try_from(r.lines().len()).map_err(|_| BuildError::TooLarge)?;
    let day = |i: usize| r.lines().get(i).and_then(|l| l.made.as_ref()).map(|d| d.value);
    let newest_first = day(0) > day(r.lines().len().saturating_sub(1));
    Ok(Listing { rows, out: Money::from_cents(out), into: Money::from_cents(into), ends: if newest_first { [rows, 1] } else { [1, rows] } })
}

/// A list without a total is in only on his word about these very figures. It takes the place of
/// an older one among what the reading holds under.
fn acceptance(work: &mut Work<'_>, cx: &mut Context, filing: &Filing, under: &mut Vec<NamedNode>) -> Result<(), BuildError> {
    let shown = listing(filing.intake.reading)?;
    let v = work.view();
    let mut found = None;
    for answer in v.answers(&filing.document, class::ACCEPTANCE)? {
        let same = v.int(&answer, vocab::ROWS)? == Some(shown.rows.into())
            && v.money(&answer, vocab::OUT)? == Some(shown.out)
            && v.money(&answer, vocab::INTO)? == Some(shown.into);
        if same {
            found = Some(answer);
        }
    }
    let mut kept = vec![];
    for answer in under.drain(..) {
        if !v.is_a(&answer, class::ACCEPTANCE)? {
            kept.push(answer);
        }
    }
    *under = kept;
    let answer = match found {
        Some(answer) => answer,
        // His word counts only for the figures he was shown.
        None if !filing.intake.accepted.is_some_and(|seen| (seen.rows, seen.out, seen.into) == (shown.rows, shown.out, shown.into)) => {
            return Err(BuildError::NotProven(shown));
        }
        None => {
            let answer = work.answer(cx, class::ACCEPTANCE, Some(&filing.document), None)?;
            work.state(&answer, vocab::ROWS, lit::int(shown.rows.into()))?;
            work.state(&answer, vocab::OUT, money(shown.out)?)?;
            work.state(&answer, vocab::INTO, money(shown.into)?)?;
            answer
        }
    };
    under.push(answer);
    Ok(())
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
    let mut by_pairing = false;
    let found = match (&chosen, current) {
        (Some(chosen), _) => chosen.clone(),
        (None, Some(paper)) => Some(paper.account.clone()),
        (None, None) if filing.intake.reading.method() == Method::Table => {
            let (found, ruled) = of_export(work.view(), filing, in_force)?;
            by_pairing = ruled;
            found
        }
        (None, None) => by_rule(work.view(), in_force, filing.intake.reading, &denied(work.view(), &filing.document)?)?,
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
    if by_pairing {
        let answer = work.answer(cx, class::ACCOUNT_CHOICE, Some(&filing.document), None)?;
        work.answered_by(&answer, "rule")?;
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
    posted_only: Option<Vec<NamedNode>>,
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

    /// The lines that print a posting day and no day made. A line with only a day made may repeat
    /// one of them, whatever its day.
    fn posted_only(&mut self, v: View<'_>) -> Read<Vec<NamedNode>> {
        if self.posted_only.is_none() {
            let mut lines = vec![];
            for value in v.saying(vocab::POSTED)? {
                let Some(line) = v.node(&value, vocab::OF)? else { continue };
                let mut made = false;
                for other in v.pointing(vocab::OF, &line)? {
                    made |= !v.quads(&other, vocab::MADE)?.is_empty();
                }
                if !made {
                    lines.push(line);
                }
            }
            self.posted_only = Some(lines);
        }
        Ok(self.posted_only.clone().unwrap_or_default())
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
    proof: Proof,
    export: bool,
    in_force: &'a [Paper],
    document: &'a NamedNode,
    old: &'a [NamedNode],
    by_amount: bool,
}

fn side_of(line: &Line) -> Side {
    Side { made: line.made, posted: line.posted, reference: line.reference.clone(), kind: line.kind, from: line.paper.from, to: line.paper.to, export: line.paper.export }
}

fn side(line: &crate::read::Line, r: &Reading) -> Side {
    Side {
        made: line.made.as_ref().map(|d| d.value),
        posted: line.posted.as_ref().map(|d| d.value),
        reference: line.reference.as_ref().map(|d| d.value.clone()),
        kind: line.kind,
        from: r.period()[0],
        to: r.period()[1],
        export: r.method() == Method::Table,
    }
}

impl Against<'_> {
    /// A paper of the same kind whose period lies apart from this one: none of its charges is here.
    fn apart(&self, line: &Line) -> bool {
        let paper = &line.paper;
        !self.old.contains(&paper.document)
            && !self.export
            && !paper.export
            && paper.proof == self.proof
            && pair::relation(self.mine, paper.period()) == Relation::Apart
    }

    fn in_force_of_account(&self) -> impl Iterator<Item = &Paper> {
        self.in_force.iter().filter(|p| p.account == self.account && p.document != *self.document && !self.old.contains(&p.document))
    }

    /// The charges of the account with a line of this amount on another paper, those that no rule
    /// could pair with this line left out.
    fn candidates(&self, v: View<'_>, new: &Side, amount: Money, found: &mut Found) -> Result<Vec<Candidate>, BuildError> {
        // A line with both days can only pair by a day, a reference, or with an undated fee. So it
        // is looked for by those, which keeps a repeated amount from reading years of records.
        // So is a line of an export, which also may repeat a line that prints only a posting day.
        let by_day = !self.by_amount && (new.export || new.made.zip(new.posted).is_some());
        let mut charges = BTreeSet::new();
        let near: Vec<NamedNode> = match by_day {
            false => found.amount(v, amount)?.to_vec(),
            true => {
                let mut near = found.undated(v)?;
                for (fact, day) in [(vocab::MADE, new.made), (vocab::POSTED, new.posted)] {
                    if let Some(day) = day {
                        near.extend(found.day(v, fact, day)?);
                    }
                }
                if new.posted.is_none() {
                    near.extend(found.posted_only(v)?);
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
            pending: equal.iter().all(|l| l.kind == Kind::Pending),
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
        let stays = |l: &Line| l.document != filing.document && !filing.moving.contains(&l.document);
        if best.paper.account != against.account && facts::current_lines(v, &tx)?.iter().any(stays) {
            place.parted = Some(tx);
            continue;
        }
        let tx_of_best = tx.clone();
        if place.said.is_none() && !taken.insert(tx.into_string()) {
            continue;
        }
        used.insert(best.id.clone());
        // A file that moves to where another paper has the same charge must be one with it
        // there, or it counts twice. What he has said of the line goes first.
        // What he said of it was said of charges of the other account and does not bind here.
        if !filing.moving.is_empty() && place.said.is_none() && best.paper.account != against.account {
            place.keeps = Some(tx_of_best);
        } else {
            place.on = Some((best.paired_with.clone(), "follows"));
        }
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
    if !filing.moving.is_empty() {
        return moved(work, cx, filing, against, placed);
    }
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
            place.on = Some((fresh(work, cx, &against.account)?, "new"));
        }
    }
    Ok(())
}

fn fresh(work: &mut Work<'_>, cx: &mut Context, account: &NamedNode) -> Result<NamedNode, BuildError> {
    let tx = work.mint(cx, "t")?;
    work.typed(&tx, class::TRANSACTION)?;
    work.state(&tx, vocab::ACCOUNT, account.clone())?;
    Ok(tx)
}

/// The lines of a file that moves to another account. Those the question counted as the same are
/// joined to the charges it showed beside them; each other line keeps its own charge. No rule asks
/// anything here: he has said that it is one account.
fn moved(work: &mut Work<'_>, cx: &mut Context, filing: &Filing, against: &Against, placed: &mut [Placed]) -> Result<(), BuildError> {
    let charges: Vec<Option<NamedNode>> = placed.iter().map(|p| p.keeps.clone().or_else(|| p.parted.clone())).collect();
    let joined = same::joins(work.view(), against.in_force, &against.account, filing.moving, filing.intake.reading, &charges)
        .map_err(|e| BuildError::Graph(e.to_string()))?;
    for (place, joined) in placed.iter_mut().zip(joined) {
        if place.on.is_some() || place.said.is_some() {
            continue;
        }
        place.on = Some(match (joined, &place.keeps) {
            (Some(tx), _) => {
                place.rejoined = match &place.follows {
                    Some(old) => facts::answered(work.view(), &old.id)?.is_some(),
                    None => false,
                };
                (tx, "day")
            }
            (None, Some(own)) => (own.clone(), "follows"),
            (None, None) => (fresh(work, cx, &against.account)?, "new"),
        });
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
                left.insert((line.amount.cents(), pair::class(line.kind)), tx);
            }
        }
    }
    for (line, place) in filing.intake.reading.lines().iter().zip(placed) {
        if place.parted.is_none() {
            place.parted = left.get(&(line.amount.value.cents(), pair::class(line.kind))).cloned();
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
pub(super) fn contradiction(v: View<'_>, papers: &[Paper], document: &NamedNode) -> Result<(), BuildError> {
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
    // Exports may overlap, so another export of the same days is no copy.
    let Some(first) = papers.iter().find(|p| p.document == *old && !p.export) else { return Ok(vec![]) };
    let charges = |p: &Paper| -> Read<HashSet<NamedNode>> {
        facts::lines_of_reading(v, &p.reading)?.iter().map(|l| facts::membership(v, l)).collect()
    };
    let mine = charges(first)?;
    let mut out = vec![];
    for other in papers.iter().filter(|p| p.document != *old && p.document != *new) {
        let alike = other.account == first.account && other.proof == first.proof && !other.export;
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

/// The number of the pending row among `nodes` with the id of `held`, on a charge of its own
/// that he has said nothing of.
fn pending_row(v: View<'_>, nodes: &[NamedNode], held: &Line) -> Result<Option<u32>, BuildError> {
    if !held.kind.asks() || held.reference.is_none() {
        return Ok(None);
    }
    for (at, node) in nodes.iter().enumerate() {
        let line = facts::line(v, node)?;
        if line.kind != Kind::Pending || line.reference != held.reference || facts::answered(v, node)?.is_some() {
            continue;
        }
        let tx = facts::membership(v, node)?;
        if facts::current_lines(v, &tx)?.iter().all(|l| l.id == *node) {
            return Ok(u32::try_from(at + 1).ok());
        }
    }
    Ok(None)
}

/// The rule `report-disagrees` for the paper just filed.
fn report_disagrees(v: View<'_>, papers: &[Paper], document: &NamedNode, nodes: &[NamedNode]) -> Result<(), BuildError> {
    let mut sides = check::Sides::default();
    let Some(mine) = papers.iter().find(|p| p.document == *document) else { return Ok(()) };
    let mut new: BTreeMap<u32, BTreeSet<TransactionId>> = BTreeMap::new();
    let mut held: BTreeSet<TransactionId> = BTreeSet::new();
    let exports: HashSet<&NamedNode> = papers.iter().filter(|p| p.export).map(|p| &p.document).collect();
    for (first, second) in papers.iter().filter_map(|other| check::meet(mine, other)) {
        for asked in check::disagreements(v, papers, &mut sides, first, second)? {
            if asked.line.document != *document {
                let Some(shown) = charge_of(v, &asked.line.id)? else { continue };
                // A pending row of this file that carries its id may be the same payment at
                // another figure: without it "its own" would be his only answer.
                if let Some(n) = pending_row(v, nodes, &asked.line)? {
                    new.entry(n).or_default().insert(shown.clone());
                }
                held.insert(shown);
                continue;
            }
            // A charge another file also shows can only be called its own where it stands: taken
            // off it, it would count twice.
            let tx = facts::membership(v, &asked.line.id)?;
            let elsewhere: Vec<Line> = facts::current_lines(v, &tx)?.into_iter().filter(|l| l.document != *document).collect();
            let with_export = first.export || second.export || elsewhere.iter().any(|l| exports.contains(&l.document));
            if with_export && !elsewhere.is_empty() {
                held.extend(TransactionId::parse(tx.as_str()));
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

/// Adds everything one proven reading brings, then works the facts out again. Returns the lines.
pub(super) fn file(work: &mut Work<'_>, cx: &mut Context, filing: &Filing, version: u32) -> Result<Vec<NamedNode>, BuildError> {
    let reading = filing.intake.reading;
    let export = reading.method() == Method::Table;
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
    if reading.proof() == Proof::Listed {
        acceptance(work, cx, filing, &mut under)?;
    }

    let proof = reading.proof();
    let first = if proof == Proof::TotalOnly || export { Some(reading.period()[0]) } else { reading.opening().map(|d| d.value) };
    let mine = pair::Period { first, last: reading.period()[1] };
    let against = Against { account: account.clone(), mine, proof, export, in_force: &in_force, document, old: &filing.old, by_amount: filing.by_amount };
    let overlapping = against
        .in_force_of_account()
        .find(|p| !export && !p.export && p.proof == proof && pair::relation(mine, p.period()) == Relation::Overlapping);
    if let Some(d) = overlapping.and_then(|p| DocumentId::parse(p.document.as_str())) {
        return Err(BuildError::Overlaps(d));
    }

    let mut placed = vec![Placed::default(); reading.lines().len()];
    let mut taken = HashSet::new();
    answered_lines(work.view(), filing, &against, &mut placed, &mut taken)?;
    follow(work.view(), filing, &against, &old_lines, &mut placed, &mut taken)?;
    others(work, cx, filing, &against, &mut placed, &mut taken)?;
    part(work.view(), filing, &against, &mut placed)?;

    let id = reading_node(work, cx, document, version, 1, reading.method())?;
    work.state(&id, vocab::LAYOUT, lit::text(reading.layout()))?;
    work.state(&id, vocab::PROOF, lit::text(facts::proof_name(proof)))?;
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
        if place.rejoined {
            let answer = work.answer(cx, class::PAIRING, Some(node), None)?;
            work.state(&answer, vocab::TO, own.clone())?;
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
    if filing.moving.is_empty() {
        agrees(work.view(), &now, document, &nodes)?;
    }
    Ok(nodes)
}

/// What the files in force may not do, for one just filed.
pub(super) fn agrees(v: View<'_>, papers: &[Paper], document: &NamedNode, nodes: &[NamedNode]) -> Result<(), BuildError> {
    contradiction(v, papers, document)?;
    report_disagrees(v, papers, document, nodes)
}
