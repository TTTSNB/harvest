//! The run of `harvest-cli accept`: the papers are read once, filed into records of their own with the
//! same steps as the app and `past-check`, and the checks of [`harvest_cli::accept`] are made from what
//! is there. Then his workbooks are read, his answers put in one after another as the app takes them, and
//! the plan of each year is set against his totals. The records live in a folder made for this run and
//! are removed at its end, also after an error. Nothing is written but the tables in the output folder,
//! and nothing leaves the Mac.
use super::{day_of, file_papers, library, or_say, past, read_papers, set_up, Paper, What};
use harvest_cli::{
    accept::{
        self,
        books::{self as his, Targets},
        Check, Class, Folder, Judged, Look, Seen, Side, Signed, Stub, Traced, Twice, YEARS,
    },
    effort,
    export::{self, Counted},
    past_check::{day_text, read_plan, where_on_paper, Plan as BooksPlan},
};
use harvest_core::{
    export::{At, Cell, ExportRows, Piece, Plan},
    file::{
        ledger::{Books, Place},
        past::{compared, Joined},
    },
    model::{
        answer_change,
        ids::{AccountId, CategoryId, DocumentId, TransactionId},
        lit::Time,
        Answer, CategoryKind, Context, Decision, Fact, Filing, Mint, Random, Source, State, Use,
    },
    pdf::Engine,
    read::{book::{PastRow, Shape, Sort}, Date, Method, Refusal},
    rows::Region,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    ffi::OsString,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::Arc,
};

/// Where a refusal found its place on a page, if it names one.
fn spot(refusal: &Refusal) -> Option<(u32, i32)> {
    let at = |r: &Region| Some((r.page, r.top));
    match refusal {
        Refusal::BadDate(r)
        | Refusal::DateOutsidePeriod(r)
        | Refusal::BadAmount(r)
        | Refusal::UnreadRow(r)
        | Refusal::BadTable(r)
        | Refusal::UnknownWord(r)
        | Refusal::RowSum(r)
        | Refusal::BrokenChain(r) => at(r),
        _ => None,
    }
}

/// What a file turned out to be, for the checks of the papers.
fn class(paper: &Paper) -> Class {
    match &paper.what {
        What::Read(_) => Class::Proved,
        What::Refused(refusal @ (Refusal::UnknownLayout | Refusal::AmbiguousLayout)) => Class::Unknown(refusal.name()),
        What::Refused(refusal) => Class::Refused(refusal.name(), spot(refusal)),
        What::Unreadable => Class::Refused("unreadable", None),
        What::TooLarge => Class::Refused(Refusal::TooLarge.name(), None),
        What::Unopened => Class::Unopened,
        What::Other => Class::Other,
    }
}

/// How far the run is, in counts, on the screen: at most a line in 25 of one stage and the last.
fn told(stage: &str, n: usize, of: usize) {
    if n == of || n % 25 == 1 {
        eprintln!("{stage} {n} of {of}");
    }
}

struct Run<'a> {
    engine: &'a Engine,
    folder: &'a Folder,
    signed: &'a Signed,
    /// His workbooks and what his headings mean, with the paths made whole.
    plan: &'a BooksPlan,
    targets: &'a Targets,
    scratch: &'a Path,
    now: Time,
}

/// The checks, and the tables that belong to no one check.
type Checked = (Vec<Check>, Vec<(String, String)>);

/// The stages of the run, each as a count of how many are done.
fn checks(run: &Run<'_>) -> Result<Checked, String> {
    let papers = read_papers(run.engine, &run.folder.papers, true, &mut |n, of| told("reading", n, of));
    // The same file under another name is one paper.
    let mut seen = HashSet::new();
    let distinct: Vec<&Paper> = papers.iter().filter(|p| matches!(p.what, What::Unopened) || seen.insert(p.sha256)).collect();
    let (statements, lists): (Vec<&Paper>, Vec<&Paper>) = distinct.iter().copied().partition(|p| !p.table);
    let (today, journal) = (day_of(run.now.0), |name: &str| run.scratch.join(name));
    eprintln!("filing 1 of 4");
    let mut mint = Counted::default();
    let all = file_papers(&distinct, &run.folder.papers, &journal("all"), run.now, &mut mint)?;
    eprintln!("filing 2 of 4");
    let only_statements = file_papers(&statements, &run.folder.papers, &journal("statements"), run.now, &mut Random)?;
    eprintln!("filing 3 of 4");
    let only_lists = file_papers(&lists, &run.folder.papers, &journal("lists"), run.now, &mut Random)?;
    eprintln!("filing 4 of 4");
    let mut again_mint = Counted::default();
    let again = file_papers(&distinct, &run.folder.papers, &journal("again"), run.now, &mut again_mint)?;

    let judged: Vec<Judged> = distinct
        .iter()
        .enumerate()
        .map(|(n, p)| Judged {
            sha: p.sha256,
            path: p.path.strip_prefix(&run.folder.papers).unwrap_or(&p.path).to_string_lossy().into_owned(),
            list: p.table,
            class: class(p),
            filed: !all.refused.iter().any(|r| r.0 == n),
            why: all.refused.iter().find(|r| r.0 == n).map_or("", |r| r.1),
        })
        .collect();
    let [statements_check, exports_check, layouts, filing] = accept::papers(&judged, run.signed);

    // The balances of each account chain.
    let stubs: Vec<Stub> = distinct
        .iter()
        .filter_map(|p| {
            let What::Read(r) = &p.what else { return None };
            let (account, previous, new) = (r.account()?, r.previous()?, r.new_balance()?);
            let path = p.path.strip_prefix(&run.folder.papers).unwrap_or(&p.path).to_string_lossy().into_owned();
            (r.method() == Method::Text).then(|| Stub { path, sha: p.sha256, account: account.value.clone(), closing: r.period()[1], previous: previous.value, new: new.value, page: previous.region.page })
        })
        .collect();
    let (chain, breaks) = accept::chain(&stubs, run.signed);

    // Statements, lists and both give one total for each account and month.
    let mut books = or_say(Books::open(all.model, today), "the records could not be read")?;
    let (both, key_of, paper_of) = {
        let docs = books.model().documents();
        let key_of: BTreeMap<_, String> = docs.iter().filter_map(|d| Some((d.id.clone(), d.account.as_ref()?.as_str().to_owned()))).collect();
        let place: BTreeMap<_, _> = all.places.iter().cloned().collect();
        let mut paper_of: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for d in &docs {
            if let (Some(key), Some(path)) = (key_of.get(&d.id), place.get(&d.id)) {
                paper_of.entry(key.clone()).or_default().insert(path.clone());
            }
        }
        // The charges of the whole records by day and amount, with the accounts they are of.
        let mut known: BTreeMap<(Date, i64), Vec<String>> = BTreeMap::new();
        for year in YEARS {
            for r in books.ledger().rows(year).into_iter().filter(|r| r.held.is_none()) {
                known.entry((r.date, r.amount.cents())).or_default().push(r.account.as_str().to_owned());
            }
        }
        (side(&books, &key_of, &BTreeMap::new()), (key_of, known), paper_of)
    };
    let (key_of, known) = key_of;
    let others = |filed: super::Filed| -> Result<Side, String> {
        let books = or_say(Books::open(filed.model, today), "the records could not be read")?;
        Ok(side(&books, &key_of, &known))
    };
    let (from_statements, from_lists) = (others(only_statements)?, others(only_lists)?);
    let overlap = accept::overlap_with(&from_statements, &from_lists, &both, &|key| paper_of.get(key).and_then(|paths| paths.first()).cloned().unwrap_or_default(), run.signed);

    // The plan of each year, followed back to the papers, and the workbook of each made twice.
    // The layout each paper was read as: what tells how a list prints an amount.
    let layout_of: BTreeMap<DocumentId, &'static str> = distinct.iter().filter_map(|p| if let What::Read(r) = &p.what { Some((DocumentId::of(&p.sha256), r.layout())) } else { None }).collect();
    let mut again_books = or_say(Books::open(again.model, today), "the records could not be read")?;
    let places: BTreeMap<_, _> = all.places.iter().cloned().collect();
    let (mut traced, mut twice) = (vec![], vec![]);
    for (n, year) in YEARS.into_iter().enumerate() {
        eprintln!("exporting {} of {}", n + 1, YEARS.len());
        let first = set_up(&mut books, year, run.now, &mut mint).and_then(|()| export::planned(&mut books, year, run.now, today, &mut mint));
        let second = set_up(&mut again_books, year, run.now, &mut again_mint).and_then(|()| export::planned(&mut again_books, year, run.now, today, &mut again_mint));
        let bytes = |planned: &Result<(ExportRows, Plan), String>| planned.as_ref().ok().filter(|(rows, _)| !rows.pieces.is_empty()).and_then(|(_, plan)| export::proved(plan).ok());
        twice.push(Twice { year, first: bytes(&first), second: bytes(&second) });
        traced.push(first.ok().map(|(rows, plan)| {
            let (numbers, mut findings) = accept::numbers(year, &plan);
            let looks = looks(&books, &rows.pieces, &places, &layout_of);
            findings.extend(accept::places(year, &looks));
            Traced { year, numbers, places: looks.len() as u64, findings }
        }));
    }
    let trace = accept::trace(&traced);
    let repeat = accept::repeat(&twice);

    // His workbooks come last: what is filed for them is no part of what the papers prove.
    let (mine, effort_check) = workbooks(run, &mut books, &mut mint, &places, today)?;
    // A signed `nothing overlap` fits only while there is nothing for the check to look at.
    let mut marks = mine.marks.clone();
    if overlap.looked == 0 {
        marks.insert((accept::Sign::Nothing, [0; 32]));
    }
    let signed = accept::signed_with(&judged, run.signed, &breaks, &marks);
    let mut checks = vec![statements_check, exports_check, layouts, filing, chain, overlap, trace, repeat];
    checks.extend(mine.checks);
    checks.extend([effort_check, signed]);
    Ok((checks, mine.tables))
}

/// The word for where HARVEST has a payment that is in none of his categories.
fn place_words(place: &Place) -> &'static str {
    match place {
        Place::Business(_) => "in a category that is not a cost",
        Place::NotFiled | Place::Held(_) | Place::Waiting(_) => "not sorted",
        Place::Personal => "personal",
        Place::SetAside => "set aside",
        Place::Moved | Place::Twin | Place::OtherBooks | Place::NotFinal => "moved, a twin, another company's or not final",
    }
}

/// The number a payment has in the tables of a run, made as it is first seen.
fn number(numbers: &mut BTreeMap<TransactionId, u64>, charge: &TransactionId) -> u64 {
    let next = numbers.len() as u64;
    *numbers.entry(charge.clone()).or_insert(next)
}

/// The payments of the papers of a year and of the month before and after it, for what a line may be.
struct Pool {
    ids: Vec<TransactionId>,
    cands: Vec<his::Cand>,
    shops: Vec<String>,
}

fn pool(books: &Books, year: i32, taken: &BTreeSet<&TransactionId>) -> Pool {
    let mut out = Pool { ids: vec![], cands: vec![], shops: vec![] };
    for r in [year - 1, year, year + 1].into_iter().flat_map(|y| books.ledger().rows(y)) {
        out.ids.push(r.id.clone());
        out.cands.push(his::Cand { day: r.date, cents: r.amount.cents(), taken: taken.contains(&r.id), held: r.held.is_some() });
        out.shops.push(r.texts.first().cloned().unwrap_or_default());
    }
    out
}

/// Up to three payments of exactly the amount of a line that no line is joined to: they are why the paper of
/// the line may not be missing after all, only not joined, the names not fitting.
fn near(books: &Books, row: &PastRow, year: i32, pool: &Pool, places: &BTreeMap<DocumentId, String>) -> Vec<his::Near> {
    let whole = row.amount.cents().saturating_mul(i64::from(row.times));
    his::nearest(year, row.day, row.amount.cents(), whole, &pool.cands)
        .into_iter()
        .map(|(n, same_day)| {
            let on = books.model().on_paper(&pool.ids[n]).ok().and_then(|on| on.into_iter().next());
            let paper = on.as_ref().and_then(|o| places.get(&o.document).cloned()).unwrap_or_default();
            let page = where_on_paper(on.and_then(|o| o.amount_at));
            his::Near { day: pool.cands[n].day, shop: pool.shops[n].clone(), paper, page, same_day }
        })
        .collect()
}

/// A place in a workbook as a whole number, from the one the reader gives it.
fn at(n: impl TryInto<u32>) -> u32 {
    n.try_into().unwrap_or(0)
}

/// What the plan of a year says each of his categories comes to: the total that the sheet of the category
/// keeps in its first row, beside the word "Total".
fn category_totals(plan: &Plan, categories: &BTreeSet<&str>) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for sheet in &plan.sheets {
        let held = |row, column| sheet.cells.iter().find(|c| c.at == At { row, column }).map(|c| &c.cell);
        if let (Some(Cell::Text(title)), Some(Cell::Text(word)), Some(Cell::Sum { is, .. })) = (held(1, 1), held(1, 5), held(1, 6)) {
            if word == "Total" && categories.contains(title.as_str()) {
                out.insert(title.clone(), is.cents());
            }
        }
    }
    out
}

/// His workbooks against HARVEST's, for each of his years in turn: his answers are put in one after
/// another as the app takes them (a filing of each payment a line is joined to, as a cost of the category
/// of its heading, or as personal where the heading says so), the plan of the year is made, and its
/// totals are set against his. Before a year is answered, the decisions that sort it are counted with his
/// workbook of that year, and of the later ones, held out.
fn workbooks(run: &Run<'_>, books: &mut Books, mint: &mut dyn Mint, places: &BTreeMap<DocumentId, String>, today: Date) -> Result<(his::Output, Check), String> {
    const SETUP: &str = "the workbooks could not be set up";
    let plan = his::canonical(run.plan);
    let opening = past::open_books(&plan);
    past::said(books, &plan, &opening, run.now)?;
    // Every line is joined once, with all the workbooks in use, as `past-check` joins them.
    let mut snapshot = books.past_rows();
    snapshot.sort_by(|a, b| a.0.cmp(&b.0));
    let categories = or_say(books.model().categories(), SETUP)?;
    let by_name: BTreeMap<String, CategoryId> = categories.iter().map(|(id, name, _)| (compared(name), id.clone())).collect();
    let name_of: BTreeMap<CategoryId, String> = categories.iter().map(|(id, name, _)| (id.clone(), name.clone())).collect();
    let heading_of: BTreeMap<String, Option<String>> = plan
        .headings
        .iter()
        .map(|(heading, category)| {
            let shown = category.as_ref().map(|c| by_name.get(&compared(c)).and_then(|id| name_of.get(id)).cloned().unwrap_or_else(|| c.clone()));
            (compared(heading), shown)
        })
        .collect();
    let category_of = |heading: &str| match heading_of.get(&compared(heading)) {
        Some(Some(name)) => his::Category::Cost(name.clone()),
        Some(None) => his::Category::NoCost,
        None => his::Category::Unsaid,
    };
    let (mut numbers, mut years, mut figures) = (BTreeMap::new(), vec![], vec![]);
    // The payments that a line of his is joined to, in any year: the others may be what a line is.
    let taken: BTreeSet<&TransactionId> = snapshot.iter().filter_map(|r| if let Joined::To(ids) = &r.3 { Some(ids) } else { None }).flatten().collect();
    for year in YEARS {
        let Some(in_use) = opening.in_use.iter().rev().find(|w| w.year == year) else { continue };
        let pool = pool(books, year, &taken);
        let mine: Vec<&(_, i32, _, Joined)> = snapshot.iter().filter(|r| r.1 == year && r.0.document == in_use.document).collect();

        // His lines, as the join read them.
        let (mut lines, mut empty) = (vec![], 0u64);
        for r in &mine {
            let row = &r.2;
            if row.sort == Sort::Empty {
                empty += 1;
                continue;
            }
            let joined = &r.3;
            let said = match joined {
                Joined::To(ids) => his::Said::To(ids.iter().map(|t| number(&mut numbers, t)).collect::<BTreeSet<_>>().into_iter().collect()),
                Joined::Open { .. } => his::Said::Open,
                Joined::Carried => his::Said::Carried,
                Joined::Unmatched => his::Said::Unmatched,
            };
            lines.push(his::Line {
                sheet: row.at.page,
                column: at(row.at.left),
                row: at(row.at.top),
                heading: row.heading.clone(),
                category: category_of(&row.heading),
                name: row.name.clone().unwrap_or_default(),
                day: row.day_text.clone().or_else(|| row.day.as_ref().map(day_text)).unwrap_or_default(),
                cents: row.amount.cents().saturating_mul(i64::from(row.times)),
                times: row.times,
                sort: row.sort,
                near: if matches!(joined, Joined::Unmatched) && row.sort == Sort::Payment { near(books, row, year, &pool, places) } else { vec![] },
                said,
            });
        }
        let (mut totals, mut outside) = (vec![], 0u64);
        for sheet in &in_use.book.sheets {
            outside += sheet.outside.len() as u64;
            for total in &sheet.totals {
                totals.push(his::His {
                    sheet: sheet.number,
                    column: at(total.at.left),
                    row: at(total.at.top),
                    heading: total.heading.clone(),
                    category: category_of(&total.heading),
                    says: total.says.cents(),
                    adds: total.adds.cents(),
                });
            }
        }

        // The decisions that sort this year with his workbook of it, and of later years, held out.
        let held: Vec<&past::InUse> = opening.in_use.iter().filter(|w| w.year >= year).collect();
        for w in &held {
            or_say(books.set_book(w.document.clone(), None), SETUP)?;
        }
        let mut answers: Vec<effort::Line> = vec![];
        for r in &mine {
            let Joined::To(ids) = &r.3 else { continue };
            let way = match category_of(&r.2.heading) {
                his::Category::Cost(name) => effort::Way { filed: effort::Filed::Business, category: name },
                his::Category::NoCost => effort::Way { filed: effort::Filed::Personal, category: String::new() },
                his::Category::Unsaid => continue,
            };
            for t in ids {
                if let Some(row) = books.ledger().row(t) {
                    let charge = effort::Charge { day: row.date, cents: row.amount.cents(), account: "a".to_owned(), text: row.texts.first().cloned().unwrap_or_default() };
                    answers.push(effort::Line { charge, way: way.clone() });
                }
            }
        }
        let called = |c: &CategoryId| name_of.get(c).cloned().unwrap_or_default();
        let list = effort::list(books.ledger(), &answers, year, &called);
        figures.push((year, effort::count(&list, &answers, year)));
        for w in &held {
            or_say(books.set_book(w.document.clone(), Some(Arc::clone(&w.book))), SETUP)?;
        }

        // His answers, one after another, as the clicks of the app.
        let mut refused = vec![];
        for (n, r) in mine.iter().enumerate() {
            told("answering", n + 1, mine.len());
            let Joined::To(ids) = &r.3 else { continue };
            let usage = match category_of(&r.2.heading) {
                his::Category::Cost(name) => by_name.get(&compared(&name)).cloned().map(Use::Business),
                his::Category::NoCost => Some(Use::Personal),
                his::Category::Unsaid => None,
            };
            let Some(usage) = usage else { continue };
            for t in ids {
                let answer = Answer { decision: Decision::File(t.clone(), Filing::Whole(usage.clone())), reason: None };
                let built = answer_change(books.model(), &[answer], &mut Context { now: run.now, mint: &mut *mint });
                if !built.ok().is_some_and(|built| books.commit(built).is_ok()) {
                    refused.push((r.2.at.page, at(r.2.at.left), at(r.2.at.top)));
                }
            }
        }

        // What HARVEST says of the year, once his answers are in.
        let planned = export::planned(books, year, run.now, today, &mut *mint);
        let (mut pays, mut elsewhere, mut plan_totals) = (vec![], BTreeMap::new(), None);
        if let Ok((rows, made)) = &planned {
            let kinds: BTreeMap<&CategoryId, (&str, CategoryKind)> = rows.categories.iter().map(|(id, name, kind)| (id, (name.as_str(), *kind))).collect();
            for p in &rows.pieces {
                let n = number(&mut numbers, &p.charge);
                let cost = match &p.place {
                    Place::Business(c) => kinds.get(c).filter(|k| k.1 == CategoryKind::Expense).map(|k| k.0),
                    _ => None,
                };
                match cost {
                    Some(name) => {
                        let (paper, page) = p.on.first().map(|(doc, spot)| (places.get(doc).cloned().unwrap_or_default(), where_on_paper(Some(*spot)))).unwrap_or_default();
                        pays.push(his::Pay { number: n, category: name.to_owned(), cents: p.amount.cents(), day: p.day, shop: p.shop.clone(), paper, page });
                    }
                    None => {
                        elsewhere.entry(n).or_insert_with(|| place_words(&p.place).to_owned());
                    }
                }
            }
            let names: BTreeSet<&str> = rows.categories.iter().filter(|c| c.2 == CategoryKind::Expense).map(|c| c.1.as_str()).collect();
            plan_totals = Some(category_totals(made, &names));
        }
        // The last year is not over: HARVEST's payments after his last dated line are not asked for.
        let until = if year == YEARS[YEARS.len() - 1] { mine.iter().filter_map(|r| r.2.day).max() } else { None };
        let unused = in_use.book.sheets.iter().filter(|s| s.shape == Shape::NoTotals).map(|s| (s.number, s.name.clone())).collect();
        years.push(his::Year { year, lines, totals, empty, outside, unused, pays, plan: plan_totals, elsewhere, until, refused });
    }
    Ok((his::judge(&years, &YEARS, run.signed), his::effort(&figures, &YEARS, run.targets)))
}

/// The totals of each account and month of the three years, and the days the papers cover, in the
/// words of one set of records: an account is called by the account of the same paper in `key_of`.
fn side(books: &Books, key_of: &BTreeMap<DocumentId, String>, known: &BTreeMap<(Date, i64), Vec<String>>) -> Side {
    let docs = books.model().documents();
    let mut mine: BTreeMap<AccountId, String> = docs.iter().filter_map(|d| Some((d.account.clone()?, key_of.get(&d.id)?.clone()))).collect();
    let rows = || YEARS.into_iter().flat_map(|year| books.ledger().rows(year)).filter(|r| r.held.is_none());
    // An account whose papers the whole records did not take, because they disagree with others', is the
    // account whose charges it shares most, where that is one.
    let mut votes: BTreeMap<AccountId, BTreeMap<&str, u32>> = BTreeMap::new();
    for r in rows().filter(|r| !mine.contains_key(&r.account)) {
        for key in known.get(&(r.date, r.amount.cents())).into_iter().flatten() {
            *votes.entry(r.account.clone()).or_default().entry(key).or_default() += 1;
        }
    }
    for (account, tally) in votes {
        let most = tally.values().copied().max();
        if let [(key, _)] = tally.iter().filter(|(_, n)| Some(**n) == most).collect::<Vec<_>>()[..] {
            mine.insert(account, (*key).to_owned());
        }
    }
    let mut out = Side::default();
    for r in rows() {
        let Some(key) = mine.get(&r.account) else { continue };
        let total = out.totals.entry((key.clone(), r.date.year, r.date.month)).or_default();
        *total = (total.0 + 1, total.1 + r.amount.cents());
    }
    for d in docs.iter().filter(|d| matches!(d.state, State::In(_))) {
        if let (Some(key), Some([from, to])) = (d.account.as_ref().and_then(|a| mine.get(a)), d.period) {
            out.covered.push((key.clone(), from, to));
        }
    }
    out
}

/// What stands where each payment of a year is from.
fn looks(books: &Books, pieces: &[Piece], places: &BTreeMap<DocumentId, String>, layout_of: &BTreeMap<DocumentId, &'static str>) -> Vec<Look> {
    let mut out = vec![];
    for p in pieces {
        let first = books.model().on_paper(&p.charge).ok().and_then(|on| on.into_iter().next());
        let (file, at) = first.map(|first| (places.get(&first.document).cloned().unwrap_or_default(), where_on_paper(first.amount_at))).unwrap_or_default();
        // This run files no answer of his, so no amount stands for another: a place that is not printed is none.
        let seen = match books.model().trace(&p.charge, Fact::Amount) {
            // A list prints an amount in the form of its layout: the reader's own way reads it.
            Ok(Source::Cell { document, text, .. }) => Seen::Printed(accept::printed_as_read(layout_of.get(&document).copied(), &text)),
            Ok(Source::Page { text, .. }) => Seen::Printed(text),
            _ => Seen::Nowhere,
        };
        out.push(Look { file, at, expected: p.printed.unwrap_or(p.whole), seen });
    }
    out
}

/// One table to a check, and the others, each into the output folder, written new and for the owner of
/// this Mac alone.
fn write_tables(out: &Path, checks: &[Check], more: &[(String, String)]) -> Result<(), String> {
    let tables = checks.iter().map(|c| (c.name, c.table.as_str())).chain(more.iter().map(|(name, table)| (name.as_str(), table.as_str())));
    for (name, table) in tables {
        let opened = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(out.join(format!("{name}.tsv")));
        let mut file = or_say(opened, "a table could not be written")?;
        or_say(file.write_all(table.as_bytes()), "a table could not be written")?;
    }
    Ok(())
}

/// The screen, and whether every line of it says yes.
pub fn run(args: &[OsString]) -> Result<(String, bool), String> {
    let args = accept::parse(args)?;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    // Before anything is read that matters, and long before anything is written.
    let folder = accept::folder(&args.folder, home.as_deref())?;
    let text = or_say(std::fs::read_to_string(&folder.signed), "signed.tsv cannot be read")?;
    let signed = Signed::read(&text).map_err(|bad| bad.to_string())?;
    let text = or_say(std::fs::read_to_string(&folder.books), "books.tsv cannot be read")?;
    let plan = his::resolved(read_plan(&text).map_err(|bad| bad.to_string())?, &folder.dir);
    let text = or_say(std::fs::read_to_string(&folder.targets), "targets.txt cannot be read")?;
    let targets = Targets::read(&text).map_err(|bad| bad.to_string())?;
    let engine = or_say(Engine::load(&library(args.pdfium.as_ref())), "PDFium could not be loaded")?;
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let now = Time(i64::try_from(since.as_secs()).unwrap_or(0));
    let scratch = std::env::temp_dir().join(format!("harvest-accept-{}", std::process::id()));
    // The records hold the lines of the papers: his alone.
    or_say(std::fs::DirBuilder::new().mode(0o700).create(&scratch), "no room for the records")?;
    let run = Run { engine: &engine, folder: &folder, signed: &signed, plan: &plan, targets: &targets, scratch: &scratch, now };
    let done = catch_unwind(AssertUnwindSafe(|| checks(&run)));
    // Removed whether or not it worked, and whether or not it stopped.
    let removed = std::fs::remove_dir_all(&scratch);
    let (checks, more) = or_say(done, "the check stopped")??;
    or_say(removed, "the records made for this could not be removed")?;
    write_tables(&folder.out, &checks, &more)?;
    Ok(accept::screen(&checks))
}
