//! The run of `harvest-cli accept`: the papers are read once, filed into records of their own with the
//! same steps as the app and `past-check`, and the checks of [`harvest_cli::accept`] are made from what
//! is there. The records live in a folder made for this run and are removed at its end, also after an
//! error. Nothing is written but the tables in the output folder, and nothing leaves the Mac.
use super::{day_of, file_papers, library, or_say, read_papers, set_up, Paper, What};
use harvest_cli::{
    accept::{self, Check, Class, Folder, Judged, Look, Seen, Side, Signed, Stub, Traced, Twice, YEARS},
    export::{self, Counted},
    past_check::where_on_paper,
};
use harvest_core::{
    export::{ExportRows, Piece, Plan},
    file::ledger::Books,
    model::{
        ids::{AccountId, DocumentId},
        lit::Time,
        Fact, Random, Source, State,
    },
    pdf::Engine,
    read::{Date, Method, Refusal},
    rows::Region,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    ffi::OsString,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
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
    scratch: &'a Path,
    now: Time,
}

/// The stages of the run, each as a count of how many are done.
fn checks(run: &Run<'_>) -> Result<Vec<Check>, String> {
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
            filed: !all.refused.contains(&n),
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
    let signed = accept::signed(&judged, run.signed, &breaks);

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
    let overlap = accept::overlap(&from_statements, &from_lists, &both, &|key| paper_of.get(key).and_then(|paths| paths.first()).cloned().unwrap_or_default());

    // The plan of each year, followed back to the papers, and the workbook of each made twice.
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
            let looks = looks(&books, &rows.pieces, &places);
            findings.extend(accept::places(year, &looks));
            Traced { year, numbers, places: looks.len() as u64, findings }
        }));
    }
    let trace = accept::trace(&traced);
    let repeat = accept::repeat(&twice);
    Ok(vec![statements_check, exports_check, layouts, filing, chain, overlap, trace, repeat, signed])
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
fn looks(books: &Books, pieces: &[Piece], places: &BTreeMap<DocumentId, String>) -> Vec<Look> {
    let mut out = vec![];
    for p in pieces {
        let first = books.model().on_paper(&p.charge).ok().and_then(|on| on.into_iter().next());
        let (file, at) = first.map(|first| (places.get(&first.document).cloned().unwrap_or_default(), where_on_paper(first.amount_at))).unwrap_or_default();
        // This run files no answer of his, so no amount stands for another: a place that is not printed is none.
        let printed = if let Ok(Source::Page { text, .. } | Source::Cell { text, .. }) = books.model().trace(&p.charge, Fact::Amount) { Seen::Printed(text) } else { Seen::Nowhere };
        out.push(Look { file, at, expected: p.printed.unwrap_or(p.whole), seen: printed });
    }
    out
}

/// One table to a check, each into the output folder, written new and for the owner of this Mac alone.
fn write_tables(out: &Path, checks: &[Check]) -> Result<(), String> {
    for check in checks {
        let opened = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(out.join(format!("{}.tsv", check.name)));
        let mut file = or_say(opened, "a table could not be written")?;
        or_say(file.write_all(check.table.as_bytes()), "a table could not be written")?;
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
    let engine = or_say(Engine::load(&library(args.pdfium.as_ref())), "PDFium could not be loaded")?;
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let now = Time(i64::try_from(since.as_secs()).unwrap_or(0));
    let scratch = std::env::temp_dir().join(format!("harvest-accept-{}", std::process::id()));
    // The records hold the lines of the papers: his alone.
    or_say(std::fs::DirBuilder::new().mode(0o700).create(&scratch), "no room for the records")?;
    let run = Run { engine: &engine, folder: &folder, signed: &signed, scratch: &scratch, now };
    let done = catch_unwind(AssertUnwindSafe(|| checks(&run)));
    // Removed whether or not it worked, and whether or not it stopped.
    let removed = std::fs::remove_dir_all(&scratch);
    let checks = or_say(done, "the check stopped")??;
    or_say(removed, "the records made for this could not be removed")?;
    write_tables(&folder.out, &checks)?;
    Ok(accept::screen(&checks))
}
