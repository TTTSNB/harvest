//! The plan in HARVEST's own layout (`W3-export` 7.2; task A5): every sheet, row, number, formula
//! and sentence of the accountant's workbook, decided in memory as a pure function of the records
//! and the day. All the checks of 7.2 are made here, before anything is written: a difference is
//! `export_fault` and there is no plan.
//!
//! The sheets are made in three files: this one holds the checks, "Not sorted", "Papers" and the
//! figures kept for the next export; `builtin` a sheet of a category; `start` the first sheet.
use super::{
    builtin, open, start, xlsx, Area, Asked, At, Cell, CellAt, Entry, ExportError, ExportRows, Figure, From as Trace, Group, LeftOut, Layout, Look, Of, Piece, PlaceKind, Plan, PlanCell,
    PlanPaper, PlanSheet, YearPaper,
};
use crate::{
    cut::long_numbers,
    file::ledger::Place,
    model::{ids::*, CategoryKind, Spot},
    money::Money,
};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(super) const START: &str = "Start here";
const NOT_SORTED: &str = "Not sorted";
const PAPERS: &str = "Papers";
/// The folder of the complete packet for what HARVEST did not read or that holds no payment.
const NOT_READ: &str = "Not read by HARVEST";
/// The longest a folder's name is in the packet (section 5.3).
const FOLDER_NAME: usize = 40;

pub(super) fn fault<T>(why: &'static str) -> Result<T, ExportError> {
    Err(ExportError::Fault(why))
}

/// The sum of amounts; a sum that does not fit is a fault, not a wrong figure.
pub(super) fn sum<I: IntoIterator<Item = Money>>(amounts: I) -> Result<Money, ExportError> {
    amounts.into_iter().try_fold(Money::ZERO, |a, m| a.checked_add(m)).ok_or(ExportError::Fault("a sum that is too large"))
}

/// Cells being put on a sheet.
#[derive(Default)]
pub(super) struct Page {
    pub cells: Vec<PlanCell>,
}

impl Page {
    pub fn text(&mut self, row: u32, column: u32, text: impl Into<String>) {
        self.cells.push(PlanCell { at: At { row, column }, cell: Cell::Text(text.into()), from: None });
    }

    /// A number, with where it is from: no number is without.
    pub fn number(&mut self, row: u32, column: u32, cell: Cell, from: Trace) {
        self.cells.push(PlanCell { at: At { row, column }, cell, from: Some(from) });
    }
}

/// What the plan is made from, and the lookups every sheet needs.
pub(super) struct Ctx<'a> {
    pub rows: &'a ExportRows,
    pub asked: &'a Asked,
    numbers: HashMap<&'a DocumentId, u32>,
    /// The pieces of each payment, in the ledger's order.
    charges: HashMap<&'a TransactionId, Vec<&'a Piece>>,
}

impl<'a> Ctx<'a> {
    fn new(rows: &'a ExportRows, asked: &'a Asked) -> Ctx<'a> {
        let mut charges: HashMap<&TransactionId, Vec<&Piece>> = HashMap::new();
        for p in &rows.pieces {
            charges.entry(&p.charge).or_default().push(p);
        }
        Ctx { rows, asked, numbers: rows.papers.iter().filter_map(|p| Some((&p.document, p.number?))).collect(), charges }
    }

    /// "Checking 4417", as he named it: a long number in a name is cut, as in every text that leaves.
    pub fn account(&self, a: &AccountId) -> String {
        open::account_name(&self.rows.accounts, a)
    }

    /// The other pieces of the payment a piece is of.
    pub fn others<'s>(&'s self, piece: &'s Piece) -> impl Iterator<Item = &'s Piece> + 's {
        self.charges.get(&piece.charge).into_iter().flatten().copied().filter(move |q| !std::ptr::eq(*q, piece))
    }

    pub fn kind(&self, c: &CategoryId) -> Option<CategoryKind> {
        self.rows.categories.iter().find(|x| x.0 == *c).map(|x| x.2)
    }

    /// "P12" and "page 2", for a place on a paper. A paper without a number is a fault: the line
    /// would say "P", or nothing.
    pub fn paper(&self, on: &(DocumentId, Spot)) -> Result<(String, String), ExportError> {
        let number = self.numbers.get(&on.0).ok_or(ExportError::Fault("a payment stands on a paper that has no number"))?;
        let at = match on.1 {
            Spot::Page(region) => format!("page {}", region.page),
            Spot::Cell { row, .. } => format!("line {row}"),
        };
        Ok((format!("P{number}"), at))
    }
}

/// A piece as the list of its charge and amount a figure leads to.
pub(super) fn pieces_of(pieces: &[&Piece]) -> Trace {
    Trace::Pieces(pieces.iter().map(|p| (p.charge.clone(), p.amount)).collect())
}

/// Where a piece of a payment stands in the export. A `match` without a catch-all: a kind of place
/// that is new does not compile until it has been given a place here.
enum Stands<'a> {
    Sheet(&'a CategoryId),
    Unsorted,
    Apart(PlaceKind),
}

fn stands(place: &Place) -> Stands<'_> {
    match place {
        Place::Business(c) => Stands::Sheet(c),
        Place::NotFiled | Place::Held(_) | Place::Waiting(_) => Stands::Unsorted,
        Place::Personal => Stands::Apart(PlaceKind::Personal),
        Place::SetAside => Stands::Apart(PlaceKind::SetAside),
        Place::Moved => Stands::Apart(PlaceKind::Moved),
        Place::Twin => Stands::Apart(PlaceKind::Twin),
        Place::OtherBooks => Stands::Apart(PlaceKind::OtherBooks),
        Place::NotFinal => Stands::Apart(PlaceKind::NotFinal),
    }
}

/// What goes where: each piece of the year in exactly one of the three.
struct Sorted<'a> {
    by_category: BTreeMap<&'a CategoryId, Vec<&'a Piece>>,
    unsorted: Vec<&'a Piece>,
    apart: BTreeMap<PlaceKind, Vec<&'a Piece>>,
}

/// The checks of 7.2 that are about the ledger: the pieces are the figures of the year.
fn sort_and_check(rows: &ExportRows) -> Result<Sorted<'_>, ExportError> {
    let mut sorted = Sorted { by_category: BTreeMap::new(), unsorted: Vec::new(), apart: BTreeMap::new() };
    let mut places: BTreeMap<&Place, (u32, i64)> = BTreeMap::new();
    for p in &rows.pieces {
        let held = places.entry(&p.place).or_default();
        *held = (held.0 + 1, held.1.checked_add(p.amount.cents()).ok_or(ExportError::Fault("a sum that is too large"))?);
        match stands(&p.place) {
            Stands::Sheet(c) => {
                if !rows.categories.iter().any(|x| x.0 == *c) {
                    return fault("a payment is in a category that is not in his list");
                }
                sorted.by_category.entry(c).or_default().push(p);
            }
            Stands::Unsorted => sorted.unsorted.push(p),
            Stands::Apart(kind) => sorted.apart.entry(kind).or_default().push(p),
        }
    }
    // The rows of each place are the figures of the year, place by place and no place more.
    let figures: BTreeMap<&Place, (u32, i64)> = rows.year.places.iter().map(|(p, (n, m))| (p, (*n, m.cents()))).collect();
    if places != figures {
        return fault("the payments are not the figures of the year");
    }
    Ok(sorted)
}

/// Money out and money in apart, neither with a sign: what a payment paid out and what came in.
pub(super) fn out_in(pieces: &[&Piece]) -> Result<(Money, Money), ExportError> {
    let out = sum(pieces.iter().map(|p| p.amount).filter(|m| m.cents() >= 0))?;
    let into = sum(pieces.iter().map(|p| p.amount).filter(|m| m.cents() < 0).map(|m| -m))?;
    Ok((out, into))
}

/// What the plan decides before any sheet is written: the papers, the names of the sheets (the fixed
/// ones first, so that a category of that name is the one that gives way) and the block of each
/// category that has a payment.
struct Laid<'a> {
    papers: Vec<PlanPaper>,
    start_name: String,
    not_sorted_name: Option<String>,
    papers_name: Option<String>,
    blocks: Vec<builtin::Block<'a>>,
}

fn lay_out<'a>(cx: &Ctx<'a>, sorted: &Sorted<'a>) -> Result<Laid<'a>, ExportError> {
    let rows = cx.rows;
    let papers = plan_papers(cx, sorted)?;
    let cited = cited(cx, sorted);
    let listed = papers.iter().any(|p| on_the_sheet(p, &cited));
    let mut taken: Vec<String> = Vec::new();
    let mut name = |wanted: &str| {
        let got = xlsx::sheet_name(wanted, &taken);
        taken.push(got.clone());
        got
    };
    let start_name = name(START);
    let not_sorted_name = (!sorted.unsorted.is_empty()).then(|| name(NOT_SORTED));
    let papers_name = listed.then(|| name(PAPERS));
    let mut blocks: Vec<builtin::Block> = Vec::new();
    // Income first, then costs, then those only for his own overview, each in the order of his list.
    for wanted in [CategoryKind::Income, CategoryKind::Expense, CategoryKind::NotCounted] {
        for (id, title, kind) in rows.categories.iter().filter(|c| c.2 == wanted) {
            let Some(pieces) = sorted.by_category.get(id) else { continue };
            let shown = if wanted == CategoryKind::Income { -sum(pieces.iter().map(|p| p.amount))? } else { sum(pieces.iter().map(|p| p.amount))? };
            blocks.push(builtin::Block { id, title: title.clone(), sheet_name: name(title), index: blocks.len() + 1, kind: *kind, pieces: pieces.clone(), total: shown });
        }
    }
    Ok(Laid { papers, start_name, not_sorted_name, papers_name, blocks })
}

/// The lines "What changed since the last export" says of these rows, made as the first sheet makes
/// them, so that the screen and the sheet never differ. No paper number is needed or given out: the
/// papers are numbered here only in a copy, to lay the sheets out, and the numbers are not read.
///
/// # Errors
/// As [`plan`].
pub fn changed_since(rows: &ExportRows) -> Result<Vec<String>, ExportError> {
    let mut numbered = rows.clone();
    let mut next = u32::MAX;
    for p in &mut numbered.papers {
        if p.number.is_none() {
            p.number = Some(next);
            next -= 1;
        }
    }
    let asked = Asked {
        year: rows.for_year,
        now: crate::model::lit::Time(0),
        today: crate::read::Date { year: rows.for_year, month: 1, day: 1 },
        only_sums: false,
        mark: super::Mark { year: rows.for_year, number: 0, check: 0 },
        gone: std::collections::BTreeSet::new(),
    };
    let cx = Ctx::new(&numbered, &asked);
    let sorted = sort_and_check(&numbered)?;
    let laid = lay_out(&cx, &sorted)?;
    Ok(start::what_changed(&cx, &laid.blocks, &figures(&numbered, &laid.blocks)))
}

/// The plan of the whole export in HARVEST's own layout.
///
/// # Errors
/// [`ExportError::Fault`] if the figures do not fit together, if the rows are of another year or a
/// paper that is named has no number; [`ExportError::TooLarge`] over the limits of the reader.
pub fn plan(rows: &ExportRows, layout: &Layout, asked: &Asked) -> Result<Plan, ExportError> {
    match layout {
        Layout::Own => {}
    }
    if rows.for_year != asked.year || asked.mark.year != asked.year {
        return fault("the rows are of another year");
    }
    let cx = Ctx::new(rows, asked);
    // An export of another year says nothing of this one.
    if rows.last.as_ref().is_some_and(|l| l.year != asked.year) {
        return fault("the last export is of another year");
    }
    let sorted = sort_and_check(rows)?;
    let Laid { papers, start_name, not_sorted_name, papers_name, blocks } = lay_out(&cx, &sorted)?;
    check_totals(rows, &blocks, &sorted)?;

    let sheet_of: HashMap<&CategoryId, &str> = blocks.iter().map(|b| (b.id, b.sheet_name.as_str())).collect();
    let mut sheets = Vec::with_capacity(blocks.len() + 3);
    let figures = figures(rows, &blocks);
    let own_sheets = {
        let mut out = Vec::with_capacity(blocks.len());
        for b in &blocks {
            let names = |c: &CategoryId| sheet_of.get(c).map_or_else(|| rows.categories.iter().find(|x| x.0 == *c).map_or_else(String::new, |x| x.1.clone()), |s| (*s).to_owned());
            out.push(builtin::category_sheet(&cx, b, &names)?);
        }
        out
    };
    sheets.push(start::sheet(&cx, &start_name, &blocks, &sorted.apart, sorted.unsorted.len(), papers_name.is_some(), &figures)?);
    sheets.extend(own_sheets);
    if let Some(n) = not_sorted_name {
        sheets.push(not_sorted(&cx, n, sheets.len(), &sorted.unsorted)?);
    }
    if let Some(n) = papers_name {
        sheets.push(papers_sheet(&cx, n, &papers, &sorted)?);
    }
    let cells: usize = sheets.iter().map(|s| s.cells.len()).sum();
    if sheets.len() > xlsx::MAX_SHEETS || cells > xlsx::MAX_CONTENT {
        return Err(ExportError::TooLarge);
    }
    formulas_come_to_their_results(&sheets)?;
    Ok(Plan { year: asked.year, made: asked.now, sheets, papers, open: open::open_items(rows), figures, mark: asked.mark })
}

/// The blocks of "Start here" and "Not sorted" are the totals of the ledger, to the cent.
fn check_totals(rows: &ExportRows, blocks: &[builtin::Block], sorted: &Sorted<'_>) -> Result<(), ExportError> {
    let of_kind = |kind: CategoryKind| sum(blocks.iter().filter(|b| b.kind == kind).map(|b| b.total));
    if of_kind(CategoryKind::Income)? != rows.totals.income || of_kind(CategoryKind::Expense)? != rows.totals.expenses {
        return fault("the sheets are not the totals of the ledger");
    }
    let apart: Vec<&Piece> = blocks.iter().filter(|b| b.kind == CategoryKind::NotCounted).flat_map(|b| b.pieces.iter().copied()).collect();
    let (out, into) = out_in(&apart)?;
    let own = rows.totals.own_only;
    if (apart.len(), out, into) != (own.count as usize, own.out, own.into) {
        return fault("what is kept apart is not the total of the ledger");
    }
    let (out, into) = out_in(&sorted.unsorted)?;
    let open = rows.totals.open;
    if (sorted.unsorted.len(), out, into) != (open.count as usize, open.out, open.into) {
        return fault("what is not sorted is not what the ledger says is open");
    }
    Ok(())
}

/// What is kept for the next export to read what changed: a figure for each category with a sheet,
/// and for each place that is none. A category as its sheet shows it, a place as the ledger sums it.
fn figures(rows: &ExportRows, blocks: &[builtin::Block]) -> Vec<Figure> {
    let mut out: Vec<Figure> = blocks.iter().map(|b| Figure { of: Of::Category(b.id.clone()), count: u32::try_from(b.pieces.len()).unwrap_or(u32::MAX), amount: b.total }).collect();
    for (kind, _) in PlaceKind::ALL {
        let of: Vec<&Piece> = rows.pieces.iter().filter(|p| PlaceKind::of(&p.place) == Some(kind)).collect();
        if !of.is_empty() {
            let amount = Money::from_cents(of.iter().map(|p| p.amount.cents()).fold(0i64, i64::saturating_add));
            out.push(Figure { of: Of::Place(kind), count: u32::try_from(of.len()).unwrap_or(u32::MAX), amount });
        }
    }
    out
}

// ---- "Not sorted" ----

/// Every piece that is not sorted, by day, with why it is open; or, if the owner ticked "send only
/// their number and sum", the number and the sums and nothing of the payments.
fn not_sorted(cx: &Ctx<'_>, name: String, index: usize, pieces: &[&Piece]) -> Result<PlanSheet, ExportError> {
    let (out, into) = out_in(pieces)?;
    let mut page = Page::default();
    page.text(1, 1, "Not sorted");
    let mark = cx.asked.mark.text();
    if cx.asked.only_sums {
        // A page of its own: the words of what it holds beside the numbers, and none of the payments.
        let all = pieces_of(pieces);
        let n = pieces.len();
        let dollars = open::dollars;
        page.text(
            2,
            1,
            format!(
                "{n} {} not sorted: {} paid out, {} received. The owner has the list.",
                if n == 1 { "payment is" } else { "payments are" },
                dollars(out),
                dollars(into)
            ),
        );
        page.text(4, 1, "Payments");
        page.number(4, 2, Cell::Count(u32::try_from(n).map_err(|_| ExportError::TooLarge)?), all.clone());
        page.text(5, 1, "Paid out");
        page.number(5, 2, Cell::Money(out), all.clone());
        page.text(6, 1, "Received");
        page.number(6, 2, Cell::Money(into), all);
        page.text(1, 3, mark);
        return Ok(PlanSheet {
            name,
            cells: page.cells,
            headings: 1,
            widths: vec![62, 14, 4],
            wrap: vec![1],
            looks: vec![(1, Look::Title)],
            print_columns: 2,
            ..Default::default()
        });
    }
    page.text(1, 2, "Total");
    for (i, h) in ["Day", "Shop or person", "Paid out", "Received", "Paid with", "Why it is open", "Paper", "Where"].iter().enumerate() {
        page.text(2, u32::try_from(i + 1).unwrap_or(1), *h);
    }
    page.text(2, 9, mark);
    let mut ordered = pieces.to_vec();
    ordered.sort_by(|a, b| (a.day, &a.shop, &a.charge).cmp(&(b.day, &b.shop, &b.charge)));
    let account = |a: &AccountId| cx.account(a);
    let (mut outs, mut ins) = (Vec::new(), Vec::new());
    for (i, p) in ordered.iter().enumerate() {
        let row = u32::try_from(i + 3).map_err(|_| ExportError::TooLarge)?;
        let from = Trace::Pieces(vec![(p.charge.clone(), p.amount)]);
        page.number(row, 1, Cell::Day(p.day), day_source(p));
        page.text(row, 2, long_numbers(&p.shop));
        // Paid out or received, never a minus: which side it is on says which way the money went.
        let column = if p.amount.cents() < 0 { 4 } else { 3 };
        let shown = if p.amount.cents() < 0 { -p.amount } else { p.amount };
        page.number(row, column, Cell::Money(shown), from);
        if column == 3 {
            outs.push(row);
        } else {
            ins.push(row);
        }
        page.text(row, 5, cx.account(&p.account));
        if let Some(why) = open::why_words(&p.place, p.sent_back, &account) {
            page.text(row, 6, why);
        }
        if let Some(first) = p.on.first() {
            let (number, at) = cx.paper(first)?;
            page.text(row, 7, number);
            page.text(row, 8, at);
        }
    }
    // The two sums, over the whole column: a cell of the other side is empty and adds nothing.
    let last = u32::try_from(ordered.len() + 2).map_err(|_| ExportError::TooLarge)?;
    for (column, total, rows) in [(3, out, &outs), (4, into, &ins)] {
        let area = Area { from: At { row: 3, column }, to: At { row: last, column } };
        let cells = rows.iter().map(|row| CellAt { sheet: index, at: At { row: *row, column } }).collect();
        page.number(1, column, Cell::Sum { areas: vec![area], is: total }, Trace::Cells(cells));
    }
    Ok(PlanSheet {
        name,
        cells: page.cells,
        headings: 2,
        widths: vec![12, 30, 13, 13, 18, 40, 7, 9, 4],
        landscape: true,
        wrap: vec![2, 6],
        numbers: vec![1, 3, 4],
        looks: vec![(1, Look::Title), (2, Look::Head)],
        print_columns: 8,
        frozen_columns: 2,
    })
}

/// Where the day of a payment is from: the papers that print it, else the payment itself.
pub(super) fn day_source(p: &Piece) -> Trace {
    if p.on.is_empty() { Trace::Pieces(vec![(p.charge.clone(), p.amount)]) } else { Trace::Paper(p.on.clone()) }
}

// ---- "Papers", and the papers of the packet ----

/// A folder name of the packet: nothing Windows refuses, no dot or space at the end, at most 40
/// characters, never inside one.
fn folder_name(text: &str) -> String {
    let clean: String = text
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') { '_' } else { c })
        .take(FOLDER_NAME)
        .collect();
    let trimmed = clean.trim_end_matches(['.', ' ']);
    if trimmed.is_empty() { "_".to_owned() } else { trimmed.to_owned() }
}

/// The folder of the complete packet a paper goes into (section 5.3). A paper that never goes in
/// has none.
fn folder_of(cx: &Ctx<'_>, p: &YearPaper) -> String {
    if p.left_out.is_some() {
        return String::new();
    }
    match p.group {
        Group::NotRead | Group::Empty => NOT_READ.to_owned(),
        Group::NotCounted | Group::NeedsAnswer | Group::NotProven => "Not counted".to_owned(),
        Group::Counted => {
            let account = p.account.as_ref().map(|a| folder_name(&cx.account(a)));
            match (p.personal_only, account) {
                (true, Some(a)) => format!("Statements/Personal only/{a}"),
                (false, Some(a)) => format!("Statements/{a}"),
                (true, None) => "Statements/Personal only".to_owned(),
                (false, None) => "Statements".to_owned(),
            }
        }
    }
}

/// The papers of the packet, by number. A paper that is to go in and has no number is a fault: no
/// line may say "P", or leave its number empty.
fn plan_papers(cx: &Ctx<'_>, sorted: &Sorted<'_>) -> Result<Vec<PlanPaper>, ExportError> {
    let mut out = Vec::with_capacity(cx.rows.papers.len());
    for p in &cx.rows.papers {
        let why = p.left_out.or_else(|| cx.asked.gone.contains(&p.document).then_some(LeftOut::Gone));
        let entry = match (why, p.number) {
            (Some(why), number) => Entry::Out { why, number },
            (None, Some(n)) => Entry::In(n),
            (None, None) => return fault("a paper has no number"),
        };
        // The payments of the workbook that stand on it, once each, as the rows say.
        let mut on_it: HashSet<&TransactionId> = HashSet::new();
        for piece in sorted.by_category.values().flatten().chain(&sorted.unsorted) {
            if piece.on.iter().any(|o| o.0 == p.document) {
                on_it.insert(&piece.charge);
            }
        }
        if on_it.len() != p.payments as usize {
            return fault("the payments on a paper are not the pieces that stand on it");
        }
        out.push(PlanPaper {
            document: p.document.clone(),
            entry,
            name: p.name.clone(),
            // Only a file HARVEST did not read may have a name that says whose it is: a list that was
            // read and has no payments in it is named, as the lines of what is open name it.
            named_in_workbook: p.group != Group::NotRead,
            media: p.media.clone(),
            what: if p.group == Group::Empty && p.left_out.is_none() { "List, no payments in it".to_owned() } else { p.what.clone() },
            account: p.account.as_ref().map(|a| cx.account(a)),
            first: p.first,
            last: p.last,
            payments: p.payments,
            folder: folder_of(cx, p),
        });
    }
    // By number; a paper that never goes in and has none comes last.
    out.sort_by_key(|p| match p.entry {
        Entry::In(n) | Entry::Out { number: Some(n), .. } => (false, n),
        Entry::Out { number: None, .. } => (true, 0),
    });
    Ok(out)
}

/// The papers a row of the workbook cites: they are on "Papers" whether or not they are in the packet,
/// else "P7, page 2" would send the accountant to a file that is not listed.
fn cited<'a>(cx: &Ctx<'a>, sorted: &Sorted<'a>) -> HashSet<&'a DocumentId> {
    // With only their number and sum, the payments that are not sorted have no row.
    let unsorted: &[&Piece] = if cx.asked.only_sums { &[] } else { &sorted.unsorted };
    sorted.by_category.values().flatten().chain(unsorted).flat_map(|p| p.on.iter().map(|o| &o.0)).collect()
}

fn on_the_sheet(p: &PlanPaper, cited: &HashSet<&DocumentId>) -> bool {
    matches!(p.entry, Entry::In(_)) || cited.contains(&p.document)
}

/// Why a paper is not in the packet, in the words of its line.
fn not_in_the_packet(why: LeftOut) -> &'static str {
    match why {
        LeftOut::PastWorkbook => "Not in the packet: a workbook of an earlier year.",
        LeftOut::OwnExport => "Not in the packet: an export of HARVEST.",
        LeftOut::TakenOut => "Not in the packet: the owner took it out.",
        LeftOut::Replaced => "Not in the packet: the owner replaced it with another file.",
        LeftOut::Gone => "Not in the packet: HARVEST's stored copy could not be opened.",
    }
}

/// The last sheet: the papers of the complete packet, and those a row cites that are not in it, with no
/// name for one that was not read.
fn papers_sheet(cx: &Ctx<'_>, name: String, papers: &[PlanPaper], sorted: &Sorted<'_>) -> Result<PlanSheet, ExportError> {
    let cited = cited(cx, sorted);
    let mut page = Page::default();
    page.text(1, 1, "Papers");
    page.text(2, 1, "All of these are in the complete packet unless their line says otherwise. A packet that was sent has a list of its own.");
    for (i, h) in ["Paper", "File name", "What it is", "Account", "First day", "Last day", "Payments here", "Folder in the complete packet"].iter().enumerate() {
        page.text(3, u32::try_from(i + 1).unwrap_or(1), *h);
    }
    page.text(3, 9, cx.asked.mark.text());
    let mut row = 4;
    for paper in papers.iter().filter(|p| on_the_sheet(p, &cited)) {
        let (Entry::In(number) | Entry::Out { number: Some(number), .. }) = paper.entry else { continue };
        page.text(row, 1, format!("P{number}"));
        if paper.named_in_workbook {
            page.text(row, 2, long_numbers(&paper.name));
        } else {
            page.text(row, 2, "Not read by HARVEST. The owner has its name.");
        }
        page.text(row, 3, paper.what.clone());
        if let Some(account) = &paper.account {
            page.text(row, 4, account.clone());
        }
        // A day of a paper is a word, not a date: the rows give no place on the paper that prints it.
        for (column, day) in [(5, paper.first), (6, paper.last)] {
            if let Some(day) = day {
                page.text(row, column, open::day_year(day));
            }
        }
        let charges: Vec<(TransactionId, Money)> = {
            let mut seen = HashSet::new();
            sorted
                .by_category
                .values()
                .flatten()
                .chain(&sorted.unsorted)
                .filter(|p| p.on.iter().any(|o| o.0 == paper.document) && seen.insert(&p.charge))
                .map(|p| (p.charge.clone(), p.whole))
                .collect()
        };
        page.number(row, 7, Cell::Count(paper.payments), Trace::Pieces(charges));
        match paper.entry {
            Entry::Out { why, .. } => page.text(row, 8, not_in_the_packet(why)),
            Entry::In(_) => page.text(row, 8, paper.folder.clone()),
        }
        row += 1;
    }
    Ok(PlanSheet {
        name,
        cells: page.cells,
        headings: 3,
        widths: vec![7, 34, 22, 18, 13, 13, 10, 34, 4],
        landscape: true,
        wrap: vec![2, 8],
        numbers: vec![7],
        looks: vec![(1, Look::Title), (3, Look::Head)],
        print_columns: 8,
        frozen_columns: 1,
    })
}

// ---- the formulas, added again ----

/// A formula's stored result is what Excel will work out from the same cells (7.2): each is worked
/// out again here, from the cells it names, and a difference is a fault.
pub(super) fn formulas_come_to_their_results(sheets: &[PlanSheet]) -> Result<(), ExportError> {
    const WRONG: &str = "a formula does not come to its stored result";
    let grid: Vec<HashMap<At, &Cell>> = sheets.iter().map(|s| s.cells.iter().map(|c| (c.at, &c.cell)).collect()).collect();
    // A cell as a number: a formula is worked out again, never taken at its word.
    fn value(grid: &[HashMap<At, &Cell>], sheet: usize, at: At, depth: u8) -> Result<Option<i64>, ExportError> {
        if depth > 8 {
            return fault(WRONG);
        }
        Ok(match grid[sheet].get(&at) {
            Some(Cell::Money(m)) => Some(m.cents()),
            Some(Cell::Product { price, times, .. }) => {
                let (Some(p), Some(Cell::Count(n))) = (value(grid, sheet, *price, depth + 1)?, grid[sheet].get(times)) else { return fault(WRONG) };
                Some(p.checked_mul(i64::from(*n)).ok_or(ExportError::Fault(WRONG))?)
            }
            Some(Cell::Sum { areas, .. }) => {
                let mut total = 0i64;
                for area in areas {
                    for row in area.from.row..=area.to.row {
                        for column in area.from.column..=area.to.column {
                            let here = At { row, column };
                            match grid[sheet].get(&here) {
                                None | Some(Cell::Text(_)) => {}
                                // Excel adds a count and a date as numbers, which they are not here: no sum takes one in.
                                Some(Cell::Count(_) | Cell::Day(_)) => return fault(WRONG),
                                Some(_) => total = total.checked_add(value(grid, sheet, here, depth + 1)?.ok_or(ExportError::Fault(WRONG))?).ok_or(ExportError::Fault(WRONG))?,
                            }
                        }
                    }
                }
                Some(total)
            }
            Some(Cell::Link { sheet: other, at, .. }) if *other < grid.len() => value(grid, *other, *at, depth + 1)?,
            Some(Cell::Link { .. }) => return fault(WRONG),
            Some(Cell::Text(_) | Cell::Count(_) | Cell::Day(_)) | None => None,
        })
    }
    for (n, sheet) in sheets.iter().enumerate() {
        for cell in &sheet.cells {
            if let Cell::Product { is, .. } | Cell::Sum { is, .. } | Cell::Link { is, .. } = &cell.cell {
                if value(&grid, n, cell.at, 0)? != Some(is.cents()) {
                    return fault(WRONG);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(row: u32, column: u32, cell: Cell) -> PlanCell {
        PlanCell { at: At { row, column }, cell, from: None }
    }

    fn at(row: u32, column: u32) -> At {
        At { row, column }
    }

    fn sheet(cells: Vec<PlanCell>) -> PlanSheet {
        PlanSheet { name: "S".to_owned(), cells, ..Default::default() }
    }

    fn column_of_sum(is: i64) -> Vec<PlanCell> {
        vec![
            cell(1, 1, Cell::Money(Money::from_cents(100))),
            cell(2, 1, Cell::Money(Money::from_cents(250))),
            cell(3, 1, Cell::Sum { areas: vec![Area { from: at(1, 1), to: at(2, 1) }], is: Money::from_cents(is) }),
        ]
    }

    /// The stored result of a formula is what is worked out again from its cells, to the cent.
    #[test]
    fn a_formula_that_does_not_come_to_its_result_is_a_fault() {
        assert_eq!(formulas_come_to_their_results(&[sheet(column_of_sum(350))]), Ok(()));
        // One cent off.
        assert!(matches!(formulas_come_to_their_results(&[sheet(column_of_sum(351))]), Err(ExportError::Fault(_))));
        // A product with a count of 2, stored as if it were 1.
        let product = |is| vec![cell(1, 1, Cell::Money(Money::from_cents(100))), cell(1, 2, Cell::Count(2)), cell(1, 3, Cell::Product { price: at(1, 1), times: at(1, 2), is: Money::from_cents(is) })];
        assert_eq!(formulas_come_to_their_results(&[sheet(product(200))]), Ok(()));
        assert!(matches!(formulas_come_to_their_results(&[sheet(product(100))]), Err(ExportError::Fault(_))));
        // A link to the wrong cell, and to a sheet that is not there.
        let book = |is, to| vec![sheet_with(to, is), sheet(column_of_sum(350))];
        assert_eq!(formulas_come_to_their_results(&book(350, 1)), Ok(()));
        assert!(matches!(formulas_come_to_their_results(&book(349, 1)), Err(ExportError::Fault(_))));
        assert!(matches!(formulas_come_to_their_results(&book(350, 7)), Err(ExportError::Fault(_))));
    }

    fn sheet_with(to: usize, is: i64) -> PlanSheet {
        sheet(vec![cell(1, 1, Cell::Link { sheet: to, at: at(3, 1), is: Money::from_cents(is) })])
    }

    /// Excel adds a date or a count as a number: no sum may take one in.
    #[test]
    fn a_sum_that_takes_in_a_day_or_a_count_is_a_fault() {
        let day = crate::read::Date { year: 2025, month: 1, day: 2 };
        for odd in [Cell::Day(day), Cell::Count(3)] {
            let cells = vec![cell(1, 1, odd), cell(2, 1, Cell::Sum { areas: vec![Area { from: at(1, 1), to: at(1, 1) }], is: Money::ZERO })];
            assert!(matches!(formulas_come_to_their_results(&[sheet(cells)]), Err(ExportError::Fault(_))));
        }
    }
}
