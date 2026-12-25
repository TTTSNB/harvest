//! What the records keep of an export: the number of a paper, the export itself, and its undo
//! (W3-export 5.1, 7.3; task A2). Every value is invented and every clock is given.
mod common;
use common::*;
use harvest_core::{
    model::{ids::*, lit::Time, vocab, *},
};
use std::collections::{BTreeMap, BTreeSet};

const JUNE: (Day, Day) = ((2025, 5, 21), (2025, 6, 20));
const MAY: (Day, Day) = ((2025, 4, 21), (2025, 5, 20));

fn shop(cents: i64, day: Day, text: &str) -> Ln {
    Ln { description: vec![text.into()], ..on(cents, day) }
}

/// Two statements, the later one added first, and an unread file.
fn house() -> World {
    let mut w = World::new();
    w.add(1, &card("1111", Some(JUNE.0), JUNE.1, &[shop(1_250, (2025, 6, 2), "RIVER HARDWARE #0412 DOVER NH")]));
    w.add_as(2, &card("1111", Some(MAY.0), MAY.1, &[shop(900, (2025, 5, 2), "CORNER PAPER SUPPLY")]), Account::ByRule, &[]);
    store_unread(&mut w, 3, NOW);
    w
}

/// A file nobody has read, added at `at`.
fn store_unread(w: &mut World, n: u8, at: Time) {
    let name = format!("unread-{n}.pdf");
    let built = store_change(&w.model, &file(n, &name), &mut Context { now: at, mint: &mut w.mint }).expect("builds").expect("new");
    w.commit(built);
}

fn give(w: &mut World, files: &[DocumentId]) -> Option<usize> {
    let before = w.model.paper_numbers().expect("reads").len();
    let built = numbers_change(&w.model, files, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds")?;
    w.commit(built);
    Some(w.model.paper_numbers().expect("reads").len() - before)
}

fn numbers(w: &World) -> BTreeMap<DocumentId, u32> {
    w.model.paper_numbers().expect("reads")
}

const HASH_A: [u8; 32] = [0xab; 32];
const HASH_B: [u8; 32] = [0x0c; 32];

fn kept(w: &mut World, year: i32, number: u32) -> ExportKept {
    let (fuel, supplies) = (w.category("Fuel", CategoryKind::Expense), w.category("Supplies", CategoryKind::Expense));
    ExportKept {
        year,
        number,
        workbook: HASH_A,
        packet: HASH_B,
        workbook_name: format!("Rental {year} workbook, Feb 20 2026.xlsx"),
        packet_name: format!("Rental {year} ALL papers, keep for yourself, Feb 20 2026.zip"),
        only_sums: false,
        figures: vec![
            KeptFigure { category: Some(fuel), place: None, count: 14, amount: money(121_000) },
            KeptFigure { category: Some(supplies), place: None, count: 3, amount: money(-5_000) },
            KeptFigure { category: None, place: Some("personal".into()), count: 2, amount: money(30_000) },
            KeptFigure { category: None, place: Some("not-filed".into()), count: 12, amount: money(0) },
        ],
    }
}

/// The error a decision is refused with, and the records as they were.
fn refused(w: &mut World, decision: Decision) -> BuildError {
    let before = w.export();
    let error = w.try_answers(&[Answer { decision, reason: None }]).err().expect("refused");
    assert_eq!(w.export(), before, "nothing is written");
    error
}

fn sorted(mut k: ExportKept) -> ExportKept {
    k.figures.sort_by_key(|f| (f.category.clone(), f.place.clone()));
    k
}

fn exports(w: &World) -> Vec<ExportKept> {
    w.model.answers().expect("reads").exports.into_iter().map(|e| sorted(e.kept)).collect()
}

// ---- the number of a paper ----

#[test]
fn a_number_is_given_once() {
    let mut w = house();
    let all = [doc(1), doc(2), doc(3)];
    assert_eq!(give(&mut w, &all), Some(3));
    let first = numbers(&w);
    // By first day: May before June; the file nobody read comes last.
    assert_eq!([first[&doc(2)], first[&doc(1)], first[&doc(3)]], [1, 2, 3]);
    assert_eq!(give(&mut w, &all), None, "nothing to give is no change");
    // A paper taken out and put back keeps its number, and a new one goes on after.
    let out = w.remove(2);
    assert_eq!(give(&mut w, &all), None);
    w.undo(&out);
    assert_eq!(numbers(&w), first);
    // Two exports, one undone, one never stored: the papers keep theirs.
    let one = kept(&mut w, 2025, 1);
    let stored = w.answer(Decision::Export(one));
    w.undo(&stored);
    assert_eq!(numbers(&w), first);
    store_unread(&mut w, 4, NOW);
    assert_eq!(give(&mut w, &[doc(4), doc(1)]), Some(1));
    assert_eq!(numbers(&w)[&doc(4)], 4);
    assert_eq!(numbers(&w)[&doc(1)], first[&doc(1)], "never changed");
    w.settle();
}

#[test]
fn a_number_is_never_given_again() {
    let mut w = house();
    give(&mut w, &[doc(1), doc(2)]);
    // The paper with the highest number goes out; the next takes the one after it.
    let highest = numbers(&w)[&doc(1)];
    assert_eq!(highest, 2);
    w.remove(1);
    store_unread(&mut w, 4, NOW);
    give(&mut w, &[doc(4)]);
    assert_eq!(numbers(&w)[&doc(4)], highest + 1);
    let all: BTreeSet<u32> = numbers(&w).values().copied().collect();
    assert_eq!(all.len(), numbers(&w).len(), "two papers never share one");
    w.settle();
}

#[test]
fn six_hundred_papers_are_one_change() {
    let mut w = World::new();
    for n in 0..600u32 {
        let mut sha = [0u8; 32];
        sha[..4].copy_from_slice(&n.to_be_bytes());
        let name = format!("p{n}.pdf");
        let f = File { sha256: sha, name: &name, bytes: 10, media_type: "application/pdf", pages: Some(1) };
        let built = store_change(&w.model, &f, &mut Context { now: Time(NOW.0 + i64::from(n)), mint: &mut w.mint }).expect("builds").expect("new");
        w.commit(built);
    }
    let ids: Vec<DocumentId> = w.model.documents().into_iter().map(|d| d.id).collect();
    let rows = w.model.records().len();
    assert_eq!(give(&mut w, &ids), Some(600));
    assert_eq!(w.model.records().len(), rows + 1, "one change, not 600");
    assert_eq!(numbers(&w).values().copied().collect::<BTreeSet<_>>(), (1..=600).collect());
    // By the time added: the first one stored is 1.
    assert_eq!(numbers(&w)[&w.model.documents()[0].id], 1);
    w.settle();
}

#[test]
fn the_order_is_first_day_then_time_added_then_id() {
    let mut w = World::new();
    // Undated files: the later one was added first, two were added together.
    store_unread(&mut w, 9, Time(NOW.0 + 10));
    store_unread(&mut w, 7, NOW);
    store_unread(&mut w, 5, NOW);
    let mut ids: Vec<DocumentId> = [9, 7, 5].map(doc).to_vec();
    give(&mut w, &ids);
    assert_eq!([5, 7, 9].map(|n| numbers(&w)[&doc(n)]), [1, 2, 3]);
    // The order the caller names them in decides nothing.
    let mut v = World::new();
    store_unread(&mut v, 5, NOW);
    store_unread(&mut v, 7, NOW);
    store_unread(&mut v, 9, Time(NOW.0 + 10));
    ids.reverse();
    give(&mut v, &ids);
    assert_eq!(numbers(&v), numbers(&w));
    // A dated file comes before them all.
    w.add(1, &card("1111", Some(JUNE.0), JUNE.1, &[shop(1_250, (2025, 6, 2), "RIVER HARDWARE #0412 DOVER NH")]));
    give(&mut w, &[doc(1)]);
    assert_eq!(numbers(&w)[&doc(1)], 4, "later numbers go on after the highest");
}

#[test]
fn numbers_for_nothing_or_nobody_are_refused() {
    let mut w = house();
    let before = w.export();
    let ask = |w: &mut World, list: &[DocumentId]| numbers_change(&w.model, list, &mut Context { now: NOW, mint: &mut w.mint }).err();
    assert_eq!(ask(&mut w, &[]), Some(BuildError::Empty));
    assert_eq!(ask(&mut w, &[doc(1), doc(1)]), Some(BuildError::SameFactTwice));
    assert_eq!(ask(&mut w, &[doc(1), doc(99)]), Some(BuildError::Unknown));
    assert_eq!(w.export(), before);
    assert!(numbers(&w).is_empty());
}

// ---- the export ----

#[test]
fn an_export_is_stored_whole_and_read_back() {
    let mut w = house();
    let one = kept(&mut w, 2025, 1);
    let click = w.answer(Decision::Export(one.clone()));
    let found = w.model.answers().expect("reads");
    assert_eq!(found.exports.len(), 1);
    assert_eq!(found.exports[0].id, click.answers[0]);
    assert_eq!(sorted(found.exports[0].kept.clone()), sorted(one.clone()));
    assert_eq!(found.last_export(2025).map(|e| e.kept.number), Some(1));
    assert!(found.last_export(2024).is_none());
    // It says what it is in the shared graph, with one node for each figure.
    let text = w.export();
    assert_eq!(text.matches(&format!("<{}figure>", vocab::H)).count(), 4);
    // A tick and a second year, each of its own.
    let two = ExportKept { only_sums: true, ..kept_again(&one, 2024, 1) };
    w.answer(Decision::Export(two.clone()));
    assert_eq!(exports(&w).len(), 2);
    assert!(exports(&w).contains(&sorted(two)));
    w.settle();
}

/// The same figures of another year and number.
fn kept_again(of: &ExportKept, year: i32, number: u32) -> ExportKept {
    ExportKept { year, number, ..of.clone() }
}

#[test]
fn an_export_that_is_refused_leaves_nothing() {
    let mut w = house();
    let mut bad = kept(&mut w, 2025, 1);
    // The fourth figure is the bad one: the three before it are not left behind.
    bad.figures[3] = KeptFigure { category: bad.figures[0].category.clone(), place: Some("personal".into()), count: 1, amount: money(1) };
    assert_eq!(refused(&mut w, Decision::Export(bad)), BuildError::BadFigure);
    assert!(exports(&w).is_empty());
    assert!(!w.export().contains("#figure>"));
    w.settle();
}

#[test]
fn what_an_export_may_not_say() {
    let mut w = house();
    let good = kept(&mut w, 2025, 1);
    let with = |f: &dyn Fn(&mut ExportKept)| {
        let mut k = good.clone();
        f(&mut k);
        Decision::Export(k)
    };
    for year in [1989, 3000, -5, 0] {
        assert_eq!(refused(&mut w, with(&|k| k.year = year)), BuildError::YearOutOfRange, "{year}");
    }
    assert_eq!(refused(&mut w, with(&|k| k.number = 0)), BuildError::NotAChoice, "numbers start at 1");
    for name in [
        "", "  ", "a/b.xlsx", "a\\b.xlsx", "C:report.xlsx", "what?.xlsx", "tab\t.xlsx", "new\nline.xlsx", "report.zip", "report.xlsx.exe", ".xlsx", &format!("{}.xlsx", "x".repeat(251)),
    ] {
        assert_eq!(refused(&mut w, with(&|k| k.workbook_name = name.to_owned())), BuildError::BadFileName, "{name:?}");
    }
    assert_eq!(refused(&mut w, with(&|k| k.packet_name = "report.xlsx".into())), BuildError::BadFileName, "a packet is a zip");
    // The longest name that is allowed, and one with spaces and commas as he sees them.
    let longest = format!("{}.xlsx", "x".repeat(250));
    w.answer(with(&|k| k.workbook_name = longest.clone()));
    let (c, other) = (good.figures[0].category.clone(), good.figures[1].category.clone());
    let fig = |category: Option<CategoryId>, place: Option<&str>| KeptFigure { category, place: place.map(Into::into), count: 1, amount: money(1) };
    for (what, figures, error) in [
        ("both", vec![fig(c.clone(), Some("personal"))], BuildError::BadFigure),
        ("neither", vec![fig(None, None)], BuildError::BadFigure),
        ("twice", vec![fig(c.clone(), None), fig(c.clone(), None)], BuildError::BadFigure),
        ("a place twice", vec![fig(None, Some("moved")), fig(None, Some("moved"))], BuildError::BadFigure),
        ("a place that is none", vec![fig(None, Some("business"))], BuildError::NotAChoice),
        ("a category that is none", vec![fig(Some(nobody()), None)], BuildError::Unknown),
    ] {
        assert_eq!(refused(&mut w, with(&|k| (k.number, k.figures) = (2, figures.clone()))), error, "{what}");
    }
    // An amount the records cannot hold.
    let too_much = KeptFigure { amount: money(1_000_000_000_000), ..fig(c.clone(), None) };
    assert_eq!(refused(&mut w, with(&|k| (k.number, k.figures) = (2, vec![too_much.clone()]))), BuildError::TooLarge);
    // The largest count and amount, and a category beside another.
    let most = [KeptFigure { count: u32::MAX, amount: money(999_999_999_999), ..fig(c, None) }, fig(other, None)];
    w.answer(with(&|k| (k.number, k.figures) = (3, most.to_vec())));
    assert_eq!(exports(&w).iter().map(|e| e.figures.len()).collect::<Vec<_>>(), [4, 2]);
    w.settle();
}

fn nobody() -> CategoryId {
    CategoryId::parse(&format!("{}c/{}", vocab::ID, "0".repeat(32))).expect("a name")
}

#[test]
fn two_exports_of_one_year_never_share_a_number() {
    let mut w = house();
    let one = kept(&mut w, 2025, 1);
    assert_eq!(w.model.next_export(2025), Ok(1));
    let first = w.answer(Decision::Export(one.clone()));
    assert_eq!(w.model.next_export(2025), Ok(2));
    assert_eq!(w.model.next_export(2024), Ok(1), "each year counts for itself");
    assert_eq!(refused(&mut w, Decision::Export(kept_again(&one, 2025, 1))), BuildError::NumberTaken);
    // A gap is allowed: an export that was stopped leaves its number unused.
    w.answer(Decision::Export(kept_again(&one, 2025, 3)));
    assert_eq!(w.model.next_export(2025), Ok(4));
    // Undone, the number is still taken: its files may be with his accountant.
    w.undo(&first);
    assert_eq!(refused(&mut w, Decision::Export(kept_again(&one, 2025, 1))), BuildError::NumberTaken);
    assert_eq!(w.model.next_export(2025), Ok(4));
    w.answer(Decision::Export(kept_again(&one, 2024, 1)));
    // The same number twice in one click.
    let twice = [
        Answer { decision: Decision::Export(kept_again(&one, 2025, 9)), reason: None },
        Answer { decision: Decision::Export(kept_again(&one, 2025, 9)), reason: None },
    ];
    assert_eq!(w.try_answers(&twice).err(), Some(BuildError::SameFactTwice));
    w.settle();
}

#[test]
fn it_was_only_a_try_takes_the_export_back_and_leaves_the_numbers() {
    let mut w = house();
    give(&mut w, &[doc(1), doc(2), doc(3)]);
    let numbered = numbers(&w);
    let before = w.total(2025);
    let one = kept(&mut w, 2025, 1);
    let earlier = w.answer(Decision::Export(kept_again(&one, 2025, 1)));
    let later = w.answer(Decision::Export(kept_again(&one, 2025, 2)));
    assert_eq!(w.model.answers().expect("reads").last_export(2025).map(|e| e.kept.number), Some(2));
    let undone = w.undo(&later);
    assert_eq!(w.model.answers().expect("reads").last_export(2025).map(|e| e.kept.number), Some(1), "back to the earlier one");
    w.undo(&earlier);
    assert!(exports(&w).is_empty());
    assert_eq!(numbers(&w), numbered, "the numbers stay");
    assert_eq!(w.total(2025), before, "no figure moves");
    assert_eq!(w.model.next_export(2025), Ok(3), "and so do the export numbers");
    // Taking the undo back brings the export back as it was.
    w.undo(&undone);
    assert_eq!(exports(&w), [sorted(kept_again(&one, 2025, 2))]);
    // An undo of an answer by number, as the screens do.
    let id = w.model.answers().expect("reads").exports[0].id.clone();
    let built = w.try_undo(Undo::Answers(&[id])).expect("undoes");
    w.commit(built);
    assert!(exports(&w).is_empty());
    w.settle();
}

// ---- older records ----

#[test]
fn records_made_before_open_unchanged() {
    let mut w = house();
    let pottery = w.category("Pottery", CategoryKind::Expense);
    w.answer(Decision::PastBook(doc(1), Some(2021)));
    w.answer(Decision::Heading("pottery".into(), Some(pottery)));
    let written = w.export();
    // Nothing of the new terms is in what was written, and the version is the one it was.
    for term in ["paperNumber", "Export", "exportNumber", "workbookHash", "packetHash", "workbookName", "packetName", "onlySums", "Figure", "figure", "place", "count"] {
        assert!(!written.contains(&format!("#{term}>")), "{term}");
    }
    assert_eq!(vocab::MODEL_VERSION, 1);
    assert!(vocab::TERMS.iter().filter(|t| t.0.ends_with("#paperNumber") || t.0.ends_with("#Export") || t.0.ends_with("#Figure")).all(|t| t.1 == 1));
    // They open again, with no number and no export, and take the new ones as they come.
    let mut again = World { model: Model::open(records(w.path())).expect("opens"), ..w };
    assert_eq!(again.export(), written);
    assert!(numbers(&again).is_empty());
    assert!(again.model.answers().expect("reads").exports.is_empty());
    assert_eq!(again.model.next_export(2025), Ok(1));
    assert_eq!(give(&mut again, &[doc(1), doc(2), doc(3)]), Some(3));
    let one = kept(&mut again, 2025, 1);
    again.answer(Decision::Export(one));
    assert!(again.export().contains("#modelVersion> \"1\""));
    again.settle();
}

#[test]
fn what_he_may_have_sent_is_not_printed() {
    let mut w = house();
    let one = kept(&mut w, 2025, 1);
    let click = w.answer(Decision::Export(one.clone()));
    let said = w.model.answers().expect("reads");
    let shown = format!("{one:?} {:?} {:?} {:?}", one.figures[0], said.exports[0], BuildError::BadFileName);
    assert!(shown.contains("4 figures"), "{shown}");
    for secret in ["Rental", "xlsx", "zip"] {
        assert!(!shown.contains(secret), "{secret}: {shown}");
    }
    assert!(click.answers.len() == 1);
}
