//! What an export knows of a year (W3-export sections 4, 5.2 and 7.1; task A4): every piece of every
//! payment once, where it is filed, on which paper it stands, and everything that is still open, in
//! words that are true. Every value is invented and every clock is given.
#[path = "common/house.rs"]
mod house;
mod common;

use common::*;
use common::Day;
use harvest_core::{
    export::{
        open::{group, group_of, left_out_of, open_items, why_words},
        ExportRows, Figure, Group, LeftOut, Of, OpenItem, Piece, PlaceKind, QuietGap, YearAccount, YearPaper,
    },
    file::{
        days::Missing,
        ledger::{Books, Complete, Input, Ledger, Open, Place, Why},
    },
    model::{ids::*, *},
    money::Money,
    read::Kind,
};
use harvest_synth::household::*;
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    str::FromStr,
    sync::Arc,
};

const TODAY: Day = (2026, 3, 1);

// ---- the pieces, over seeded households ----

fn home(seed: u64) -> Household {
    household(seed, 2025, 3, 1)
}

fn put(input: &mut Input, t: &TransactionId, filing: Option<Filing>) {
    let row = Arc::make_mut(input.rows.get_mut(t).expect("the row"));
    row.filing = filing;
    row.filed_by = Some(house::answer_id(900));
}

/// The row of one payment that names it, and the row that only shows the money.
fn true_pairs(h: &Household) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for event in 0..h.events.len() {
        let rows = h.rows.iter().enumerate().filter(move |(_, r)| r.event == event);
        let spoken = rows.clone().filter(|(_, r)| r.speaks.is_some()).max_by_key(|(_, r)| r.cents);
        let silent = rows.clone().find(|(_, r)| r.speaks.is_none() && r.account != APP && r.account != PAY_LIST);
        out.extend(spoken.zip(silent).map(|(a, b)| (a.0, b.0)));
    }
    out
}

/// Every payment answered from the truth, and every fifth that is big enough split in two.
fn answered(h: &Household, salt: u64) -> Input {
    let mut input = house::input(h, salt);
    house::routes_and_sources(&mut input);
    input.answers.same = true_pairs(h).into_iter().map(|(a, b)| [house::id_of(a, salt), house::id_of(b, salt)]).collect();
    let business = Use::Business(house::category());
    for (n, r) in h.rows.iter().enumerate() {
        let t = house::id_of(n, salt);
        let real = h.events[r.event].meaning == Meaning::Real;
        let filing = if !real {
            Filing::Whole(Use::Transfer)
        } else if n % 5 == 0 && r.cents >= 200 {
            Filing::Split(vec![(business.clone(), Money::from_cents(r.cents / 2)), (Use::Personal, Money::from_cents(r.cents - r.cents / 2))])
        } else {
            Filing::Whole(business.clone())
        };
        put(&mut input, &t, Some(filing));
    }
    input
}

/// A year's pieces, each charge's in the order the ledger gives them, and all of them in the order
/// of day, shop and id.
fn pieces_are_the_ledgers(l: &Ledger) -> usize {
    let mut seen = 0;
    for year in l.years() {
        let pieces = l.export_pieces(year);
        let mut by_charge: BTreeMap<&TransactionId, Vec<&Piece>> = BTreeMap::new();
        for p in &pieces {
            by_charge.entry(&p.charge).or_default().push(p);
        }
        let rows = l.rows(year);
        assert_eq!(by_charge.len(), rows.len(), "{year}: a piece for each payment and no other");
        for r in rows {
            let got: Vec<(Place, Money)> = by_charge[&r.id].iter().map(|p| (p.place.clone(), p.amount)).collect();
            let want: Vec<(Place, Money)> = l.why(&r.id).into_iter().map(|p| (p.0, p.1)).collect();
            assert_eq!(got, want, "{year}: the pieces of one payment, in the ledger's order");
            for p in &by_charge[&r.id] {
                assert!((p.whole, p.day, &p.account, p.sent_back) == (r.amount, r.date, &r.account, r.sent_back));
            }
            seen += want.len();
        }
        // The figures of the year are what the pieces add up to, place by place.
        let mut sums: BTreeMap<Place, (u32, i64)> = BTreeMap::new();
        for p in &pieces {
            let sum = sums.entry(p.place.clone()).or_default();
            *sum = (sum.0 + 1, sum.1 + p.amount.cents());
        }
        let figures: BTreeMap<Place, (u32, i64)> = l.year(year).expect("a year").places.into_iter().map(|(p, (n, m))| (p, (n, m.cents()))).collect();
        assert_eq!(sums, figures, "{year}: every figure is the sum of its pieces");
        let order = |p: &Piece| (p.day, p.shop.clone(), p.charge.clone());
        assert!(pieces.windows(2).all(|w| order(&w[0]) <= order(&w[1])), "{year}: by day, then shop, then id");
    }
    seen
}

fn name_of(place: &Place) -> &'static str {
    match place {
        Place::Business(_) => "business",
        Place::Personal => "personal",
        Place::SetAside => "set-aside",
        Place::Moved => "moved",
        Place::Twin => "twin",
        Place::OtherBooks => "other-books",
        Place::NotFinal => "not-final",
        Place::Waiting(_) => "waiting",
        Place::Held(_) => "held",
        Place::NotFiled => "not-filed",
    }
}

/// Would fail if a piece were dropped, doubled, put in another place or given another amount, if a
/// figure of the year were not what its pieces add up to, or if the order were not the plan's.
#[test]
fn every_piece_is_in_it_once() {
    let mut seen = 0;
    let (mut places, mut splits): (HashSet<&str>, usize) = (HashSet::new(), 0);
    for seed in 0..300u64 {
        let h = home(seed);
        let ledgers = [
            // Nothing answered: all that is open.
            Ledger::new(house::input(&h, seed), house::date(TODAY)).expect("a ledger"),
            Ledger::new(answered(&h, seed), house::date(TODAY)).expect("a ledger"),
            // A paper out: payments wait for it, or stand alone.
            Ledger::new(answered(&h.without(seed as usize % h.papers.len()), seed), house::date(TODAY)).expect("a ledger"),
        ];
        for l in &ledgers {
            seen += pieces_are_the_ledgers(l);
            for year in l.years() {
                for p in l.export_pieces(year) {
                    places.insert(name_of(&p.place));
                    splits += usize::from(p.amount != p.whole);
                }
            }
        }
    }
    // A property over nothing proves nothing: every kind of place and splits were there.
    assert!(seen > 20_000, "{seen} pieces");
    for kind in ["business", "personal", "moved", "twin"] {
        assert!(places.contains(kind), "no {kind} among {places:?}");
    }
    assert!(splits > 100, "{splits} parts of a split, or of a payment with a fee");
}

// ---- one by one, with real papers ----

fn shop(cents: i64, day: Day, text: &str) -> Ln {
    Ln { description: vec![text.into()], ..on(cents, day) }
}

/// A year of one card, with every kind of payment, a yearly report that shows some of them again,
/// a file nobody has read, and a statement he took out.
struct Home {
    books: Books,
    mint: Counted,
    _dir: tempfile::TempDir,
    fuel: CategoryId,
    supplies: CategoryId,
}

fn home_world() -> Home {
    let mut w = World::new();
    let june = [
        shop(1_250, (2025, 6, 2), "PRAIRIE GAS #0412 DOVER NH"),
        shop(3_000, (2025, 6, 10), "RIVER HARDWARE DOVER"),
        shop(6_124, (2025, 6, 11), "RIVER HARDWARE SALEM"),
        shop(9_137, (2025, 6, 12), "CORNER PAPER SUPPLY"),
        shop(-500, (2025, 6, 13), "RIVER HARDWARE DOVER").kind(Kind::Credit),
        shop(800, (2025, 6, 14), "SUNNY CAFE"),
        shop(700, (2025, 6, 15), "LAKE BAKERY"),
        shop(450, (2025, 6, 16), "UNKNOWN SHOP"),
        shop(2_000, (2025, 6, 17), "OLD MILL TOOLS"),
        shop(5_000, (2025, 6, 18), "TRANSFER OUT"),
    ];
    w.add(1, &card("1111", Some((2025, 5, 21)), (2025, 6, 20), &june));
    // The report of the year shows them once more.
    let account = w.model.documents().into_iter().find(|d| d.id == doc(1)).and_then(|d| d.account).expect("an account");
    w.add_as(2, &report_between("1111", [(2025, 5, 21), (2025, 6, 20)], &june), Account::Existing(account), &[]);
    // Another company's card, on a statement of its own.
    w.add_as(5, &card("2222", Some((2025, 5, 21)), (2025, 6, 20), &[shop(6_600, (2025, 6, 19), "OTHER LLC DUES")]), Account::New, &[]);
    let other_card = w.model.documents().into_iter().find(|d| d.id == doc(5)).and_then(|d| d.account).expect("an account");
    let (party, built) = party_change(&w.model, "Other LLC", &mut Context { now: NOW, mint: &mut w.mint }).expect("a party");
    w.commit(built);
    w.answer(Decision::Owner(other_card, Owner { whose: Whose::Other(party), card: None, since: None }));
    // A file nobody read, and a statement that was added and taken out.
    let unread = store_change(&w.model, &file(3, "scan-0007.jpg"), &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
    w.commit(unread);
    w.add(4, &card("1111", Some((2025, 6, 21)), (2025, 7, 20), &[shop(1_111, (2025, 7, 2), "PRAIRIE GAS #0412 DOVER NH")]));
    w.remove(4);
    let card_account = w.rows(2025)[0].account.clone();
    w.answer(Decision::Owner(card_account.clone(), Owner { whose: Whose::Own(UsedFor::Both), card: None, since: None }));
    let (fuel, supplies) = (w.category("Fuel", CategoryKind::Expense), w.category("Supplies", CategoryKind::Expense));
    let file_as = |w: &mut World, cents: i64, filing: Filing, reason: Option<&str>| {
        let t = w.id(2025, cents);
        w.answers(&[Answer { decision: Decision::File(t, filing), reason: reason.map(Into::into) }]);
    };
    file_as(&mut w, 1_250, Filing::Whole(Use::Business(fuel.clone())), None);
    file_as(&mut w, 3_000, Filing::Whole(Use::Business(supplies.clone())), Some("for the shop roof"));
    let split = w.id(2025, 6_124);
    let parts = vec![(Use::Business(supplies.clone()), money(3_062), None), (Use::Business(fuel.clone()), money(1_000), None), (Use::Personal, money(2_062), None)];
    w.answers(&[Answer { decision: Decision::SplitTo(split, parts), reason: Some("half was for the house".into()) }]);
    // His amount for a payment: the statement says 91.37.
    let changed = w.id(2025, 9_137);
    w.answers(&[Answer { decision: Decision::Amount(changed.clone(), money(9_170)), reason: Some("the paper has a smudge".into()) }]);
    file_as(&mut w, 9_170, Filing::Whole(Use::Business(fuel.clone())), None);
    file_as(&mut w, -500, Filing::Whole(Use::Business(supplies.clone())), None);
    file_as(&mut w, 800, Filing::Whole(Use::Personal), None);
    file_as(&mut w, 700, Filing::Whole(Use::SetAside), None);
    file_as(&mut w, 2_000, Filing::Review, None);
    file_as(&mut w, 5_000, Filing::Whole(Use::Transfer), None);
    let World { dir, model, mint } = w;
    let books = Books::open(model, date(TODAY)).expect("opens");
    Home { books, mint, _dir: dir, fuel, supplies }
}

fn parse(text: &str) -> Money {
    Money::from_str(text.trim()).expect("an amount")
}

/// Would fail if a row said otherwise than the records say of its payment one by one: its places
/// and amounts (`why`), its papers and where on them (`on_paper`), its amount, day and filing
/// (`current`, `trace`), or the reason beside a split or a change (`history`).
#[test]
fn the_same_as_asking_one_by_one() {
    let h = home_world();
    let rows = h.books.export_rows(2025).expect("rows");
    let (model, ledger) = (h.books.model(), h.books.ledger());
    let mut reasons = 0;
    for p in &rows.pieces {
        let t = &p.charge;
        // The core's own place and amount.
        assert!(ledger.why(t).iter().any(|w| w.0 == p.place && w.1 == p.amount), "a piece the ledger does not have");
        // The papers, and where each prints it.
        let on_paper: Vec<_> = model.on_paper(t).expect("on paper").into_iter().filter_map(|o| Some((o.document, o.whole?))).collect();
        assert_eq!(p.on, on_paper, "its papers and the places on them");
        // The amount, the day.
        assert_eq!(Current::Amount(p.whole), model.current(t, Fact::Amount).expect("amount"));
        assert_eq!(Current::Date(p.day), model.current(t, Fact::Date).expect("day"));
        // What the statement says, only if he changed it.
        let printed = match model.trace(t, Fact::Amount).expect("traces") {
            Source::Owner { instead_of: Some(first), .. } => match *first {
                Source::Page { text, .. } | Source::Cell { text, .. } => Some(parse(&text)),
                _ => None,
            },
            _ => None,
        };
        assert_eq!(p.printed, printed.filter(|m| *m != p.whole), "what the statement says, if he changed it");
        // The reason beside a split or a change.
        let past = model.history(t).expect("history");
        let split = past.iter().find(|x| x.holds && matches!(x.did, Did::Filed(Filing::Split(_))));
        let amount = past.iter().find(|x| x.holds && matches!(x.did, Did::Amount(_)));
        let day = past.iter().find(|x| x.holds && matches!(x.did, Did::Date(_)));
        let want = split.or(amount).or(day).and_then(|x| x.reason.clone());
        assert_eq!(p.reason, want, "his reason");
        reasons += usize::from(want.is_some());
        // Money back is negative, and a piece of a split is only a part of the whole.
        if p.amount.cents() < 0 {
            assert_eq!(p.whole, p.amount);
        }
    }
    assert!(reasons >= 3, "the split's three pieces carry its reason: {reasons}");
    // A payment on two papers shows both.
    assert!(rows.pieces.iter().any(|p| p.on.len() == 2), "a payment the report shows again");
    // Every kind of place a household has is here, among them the split's own categories.
    let places: BTreeSet<&str> = rows.pieces.iter().map(|p| name_of(&p.place)).collect();
    for kind in ["business", "personal", "set-aside", "moved", "not-filed", "other-books"] {
        assert!(places.contains(kind), "no {kind} among {places:?}");
    }
    let split: Vec<&Piece> = rows.pieces.iter().filter(|p| p.whole.cents() == 6_124).collect();
    assert_eq!(split.len(), 3);
    assert_eq!(split.iter().map(|p| p.amount.cents()).sum::<i64>(), 6_124);
    // "Also on the sheet": each business piece names the other categories of its payment.
    for p in &split {
        match &p.place {
            Place::Business(c) if *c == h.supplies => assert_eq!(p.also, std::slice::from_ref(&h.fuel)),
            Place::Business(c) if *c == h.fuel => assert_eq!(p.also, std::slice::from_ref(&h.supplies)),
            _ => assert!(p.also.is_empty()),
        }
    }
}

// ---- what is open, in words ----

fn acct(n: usize, name: &str, ending: &str, runs: &[(Day, Day)]) -> YearAccount {
    YearAccount {
        account: house::account(n),
        name: name.into(),
        ending: ending.into(),
        personal_only: false,
        covered: runs.iter().map(|r| (date(r.0), date(r.1))).collect(),
    }
}

fn paper(n: u8, name: &str, group: Group, number: Option<u32>) -> YearPaper {
    YearPaper {
        document: doc(n),
        number,
        name: name.into(),
        group,
        what: String::new(),
        media: "text/csv".into(),
        left_out: None,
        account: None,
        first: None,
        last: None,
        payments: 0,
        personal_only: false,
    }
}

fn piece(n: u64, place: Place, cents: i64, account: usize) -> Piece {
    Piece {
        charge: house::charge_id(n),
        place,
        amount: money(cents),
        whole: money(cents),
        day: date((2025, 3, 1 + (n % 27) as u8)),
        shop: "SHOP".into(),
        account: house::account(account),
        reason: None,
        printed: None,
        sent_back: false,
        on: vec![],
        answer: None,
        also: vec![],
    }
}

/// A year with nothing open but what is always: two accounts, whole.
fn calm() -> ExportRows {
    ExportRows {
        for_year: 2025,
        pieces: vec![],
        papers: vec![],
        accounts: vec![
            acct(1, "Checking", "4417", &[((2025, 1, 1), (2025, 12, 31))]),
            acct(2, "Card", "8820", &[((2025, 1, 1), (2025, 7, 31)), ((2025, 9, 1), (2025, 12, 31))]),
        ],
        categories: vec![],
        year: Default::default(),
        totals: Default::default(),
        complete: Complete { papers: true, sorted: true, open: vec![] },
        quiet: vec![],
        ends: vec![],
        own_return: Some(false),
        last: None,
    }
}

fn says(rows: &ExportRows) -> Vec<(String, Option<String>)> {
    open_items(rows).into_iter().map(|i| (i.says, i.touches)).collect()
}

/// The lines before the two that are always there.
fn extra(rows: &ExportRows) -> Vec<(String, Option<String>)> {
    let all = says(rows);
    let end = all.iter().position(|i| i.0.starts_with("Not in this workbook yet")).expect("the line that is always there");
    all[..end].to_vec()
}

fn line(says: &str, touches: Option<&str>) -> (String, Option<String>) {
    (says.to_owned(), touches.map(str::to_owned))
}

/// Would fail if a line of 7.1 said less or more than the core knows: each is checked as it is
/// worded there, one case for each.
#[test]
fn each_open_item_has_its_words() {
    // Nothing open: the accounts, and that nothing is open for them.
    let rows = calm();
    assert_eq!(
        says(&rows),
        [
            line("Not in this workbook yet: figures from tax forms, receipts and mileage.", None),
            line(
                "This workbook rests on: Checking 4417, Jan 1 to Dec 31, 2025; Card 8820, Jan 1 to Jul 31 and Sep 1 to Dec 31, 2025. Is an account missing here? HARVEST can only know of those it was given.",
                None
            ),
            line("Nothing is open for the accounts listed here.", None),
        ]
    );

    // Place::NotFiled and Place::Held: not sorted, in no total.
    let mut r = calm();
    r.pieces = vec![
        piece(1, Place::NotFiled, 700_000, 1),
        piece(2, Place::NotFiled, 121_000, 1),
        piece(3, Place::Held(Why::WhichPayment), -31_000, 1),
        piece(4, Place::Business(house::category()), 5_000, 1),
    ];
    assert_eq!(
        extra(&r),
        [line("3 payments are not sorted: $8,210.00 paid out, $310.00 received. They are in no total.", Some("Costs and income may be higher or lower."))]
    );
    r.pieces.truncate(1);
    assert_eq!(extra(&r)[0].0, "1 payment is not sorted: $7,000.00 paid out, $0.00 received. They are in no total.".replace("They are", "It is"));

    // Place::Waiting(a): for the account, with what is paid out.
    let mut r = calm();
    r.pieces = vec![piece(1, Place::Waiting(house::account(2)), 5_000, 1), piece(2, Place::Waiting(house::account(2)), 7_000, 1), piece(3, Place::Waiting(house::account(2)), 0, 1)];
    assert_eq!(
        extra(&r),
        [line("3 payments, $120.00 paid out, wait for a statement of Card 8820. They are in no total.", Some("Costs and income may be higher or lower."))]
    );
    r.pieces = vec![piece(1, Place::Waiting(house::account(1)), -2_000, 2)];
    assert_eq!(extra(&r)[0].0, "1 payment, $0.00 paid out, $20.00 received, waits for a statement of Checking 4417. It is in no total.");

    // Missing::Days and Missing::Break.
    let mut r = calm();
    r.complete.open = vec![
        Open::Missing(Missing::Days(house::account(2), date((2025, 8, 1)), date((2025, 8, 31)))),
        Open::Missing(Missing::Break(house::account(1), date((2025, 3, 31)), date((2025, 4, 1)))),
        Open::Missing(Missing::Days(house::account(1), date((2025, 5, 5)), date((2025, 5, 5)))),
    ];
    assert_eq!(
        extra(&r),
        [
            line("Card 8820: no statement for Aug 1 to Aug 31, 2025.", Some("Payments of Card 8820 in these days are missing from every total.")),
            line("Checking 4417: the balance does not carry over between Mar 31 and Apr 1.", Some("Payments may be missing from every total.")),
            line("Checking 4417: no statement for May 5, 2025.", Some("Payments of Checking 4417 in these days are missing from every total.")),
        ]
    );

    // The end of a list.
    let mut r = calm();
    r.ends = vec![(house::account(1), date((2025, 12, 20)))];
    assert_eq!(
        extra(&r),
        [line(
            "The list of Checking 4417 ends on Dec 20. HARVEST was not told whether the account was used after that day.",
            Some("Payments may be missing from every total.")
        )]
    );

    // Open::Whose, with and without missing days; a quiet account only personal.
    let mut r = calm();
    r.accounts.push(acct(5, "Card", "5521", &[((2025, 1, 1), (2025, 2, 28))]));
    r.accounts.push(acct(6, "Card", "6600", &[((2025, 1, 1), (2025, 2, 28))]));
    r.complete.open = vec![Open::Whose(house::account(5)), Open::Whose(house::account(6))];
    let march = (date((2025, 3, 1)), date((2025, 3, 31)));
    r.quiet = vec![QuietGap { account: house::account(5), asked: true, costs: (0, money(0)), missing: vec![march, (date((2025, 6, 1)), date((2025, 6, 10)))] }];
    assert_eq!(
        extra(&r),
        [
            line(
                "HARVEST was not told what Card 5521 is used for. It has no statement for Mar 1 to Mar 31 and Jun 1 to Jun 10.",
                Some("Costs of the business on it may be missing.")
            ),
            line("HARVEST was not told what Card 6600 is used for.", Some("Costs of the business on it may be missing.")),
        ]
    );
    let mut r = calm();
    r.accounts.push(acct(7, "Card", "8820", &[((2025, 1, 1), (2025, 2, 28))]));
    r.quiet = vec![QuietGap { account: house::account(7), asked: false, costs: (3, money(21_240)), missing: vec![march] }];
    assert_eq!(
        extra(&r),
        [line(
            "Card 8820 is marked only personal, but 3 payments on it are sorted as costs, $212.40. It has no statement for Mar 1 to Mar 31, and HARVEST does not ask for it.",
            Some("More costs of the business may be on it.")
        )]
    );
    r.quiet[0].costs = (1, money(70_000));
    assert!(extra(&r)[0].0.starts_with("Card 8820 is marked only personal, but 1 payment on it is sorted as a cost, $700.00. "));

    // Files, by group.
    let mut r = calm();
    r.papers = vec![
        paper(1, "april.pdf", Group::NotCounted, Some(7)),
        paper(2, "list.csv", Group::NotCounted, Some(9)),
        paper(3, "june.csv", Group::NeedsAnswer, Some(11)),
        paper(4, "noprint.csv", Group::NotProven, Some(12)),
        paper(5, "may.csv", Group::Empty, Some(13)),
        paper(6, "scan.jpg", Group::NotRead, Some(14)),
        paper(7, "scan2.jpg", Group::NotRead, None),
        paper(8, "counted.csv", Group::Counted, None),
    ];
    r.complete.open = (1..=7).map(|n| Open::Document(doc(n))).collect();
    assert_eq!(
        extra(&r),
        [
            line("2 files are not counted: P7 april.pdf, P9 list.csv. HARVEST could not read them safely, or they do not add up.", Some("What is on them is missing from every total.")),
            line("1 file waits for an answer: P11 june.csv.", Some("Nothing in it is counted until then.")),
            line("P12 noprint.csv prints no total, and HARVEST was not told that the list is complete.", Some("Nothing in it is counted until then.")),
            line("P13 may.csv has no payments in it.", None),
            line("2 files were not read by HARVEST.", Some("If one of them is a statement, its payments are missing from every total.")),
        ]
    );
    // Five names at most, then how many more; a name with a long number is cut as everywhere.
    let mut r = calm();
    r.papers = (1..=8).map(|n| paper(n, &format!("jan {n} 12345678901.csv"), Group::NotCounted, None)).collect();
    r.complete.open = (1..=8).map(|n| Open::Document(doc(n))).collect();
    let text = &extra(&r)[0].0;
    assert!(text.starts_with("8 files are not counted: jan 1 …8901.csv, jan 2 …8901.csv, jan 3 …8901.csv, jan 4 …8901.csv, jan 5 …8901.csv and 3 more. "), "{text}");
    assert!(!text.contains("12345678901"));

    // One file that is not counted, two that print no total; a file that counts says nothing even
    // if it is listed; an account that HARVEST was not given is called what it is.
    let mut r = calm();
    r.papers = vec![
        paper(1, "april.pdf", Group::NotCounted, None),
        paper(2, "a.csv", Group::NotProven, Some(1)),
        paper(3, "b.csv", Group::NotProven, Some(2)),
        paper(4, "fine.csv", Group::Counted, None),
    ];
    r.complete.open = (1..=4).map(|n| Open::Document(doc(n))).chain([Open::Document(doc(9))]).collect();
    r.ends = vec![(house::account(9), date((2025, 12, 20)))];
    assert_eq!(
        extra(&r),
        [
            line("The list of an account ends on Dec 20. HARVEST was not told whether the account was used after that day.", Some("Payments may be missing from every total.")),
            line("1 file is not counted: april.pdf. HARVEST could not read it safely, or it does not add up.", Some("What is on it is missing from every total.")),
            line("P1 a.csv, P2 b.csv print no total, and HARVEST was not told that the lists are complete.", Some("Nothing in them is counted until then.")),
            line("1 file was not read by HARVEST.", Some("If it is a statement, its payments are missing from every total.")),
        ],
        "doc 9 is in no row: it is a file that was not read"
    );

    // The year is not over; HARVEST was not told of the rental's own return.
    let mut r = calm();
    r.complete.open = vec![Open::NotOver];
    r.own_return = None;
    r.year.you_and_business = money(90_000);
    assert_eq!(
        extra(&r),
        [
            line("2025 is not over yet.", Some("The figures go up to the last statements.")),
            line(
                "HARVEST was not told whether the rental files its own tax return.",
                Some("Money between the owner and the business is in no total: $900.00.")
            ),
        ]
    );
    r.year.you_and_business = money(0);
    assert_eq!(extra(&r)[1].1, None, "with nothing between them there is nothing to say of it");

    // Open::Place says nothing of its own: the pieces do.
    let mut r = calm();
    r.complete.open = vec![Open::Place(Place::NotFiled)];
    assert_eq!(extra(&r), []);
}

/// Would fail if a reason were worded otherwise than section 4, or if a place that is no reason
/// had words.
#[test]
fn each_why_a_payment_is_open_has_its_words() {
    let name = |a: &AccountId| if *a == house::account(2) { "Card 8820" } else { "Checking 4417" }.to_owned();
    let words = |place: Place, back: bool| why_words(&place, back, &name);
    let held = |why: Why| words(Place::Held(why), false);
    assert_eq!(words(Place::NotFiled, false).as_deref(), Some("Not sorted yet"));
    assert_eq!(words(Place::NotFiled, true).as_deref(), Some("Put back by the owner, to look at again"));
    assert_eq!(words(Place::Waiting(house::account(2)), false).as_deref(), Some("Waiting for a statement of Card 8820"));
    assert_eq!(held(Why::Model(Held::SourcesDisagree)).as_deref(), Some("Two files show different amounts"));
    assert_eq!(held(Why::Model(Held::SplitDiffers)).as_deref(), Some("Its amount changed after it was split"));
    assert_eq!(held(Why::Model(Held::NotAnswered)).as_deref(), Some("A question about its file is open"));
    assert_eq!(held(Why::WhichPayment).as_deref(), Some("May be the same as another payment"));
    assert_eq!(held(Why::WhichSource).as_deref(), Some("Not known which account it was paid from"));
    assert_eq!(held(Why::FiledTwice).as_deref(), Some("On two lists, sorted in two ways"));
    assert_eq!(held(Why::FiledButMoved).as_deref(), Some("Sorted, but a statement shows that the money was only moved"));
    assert_eq!(held(Why::PayOrMoved).as_deref(), Some("Pay from the business, or only moved"));
    assert_eq!(held(Why::NotMine).as_deref(), Some("Sorted, but the account is said to be another's"));
    assert_eq!(held(Why::NotShown(house::account(1))).as_deref(), Some("Checking 4417 does not show it"));
    // What is sorted, or in no total for another reason, is not "open".
    for place in [Place::Business(house::category()), Place::Personal, Place::SetAside, Place::Moved, Place::Twin, Place::OtherBooks, Place::NotFinal] {
        assert_eq!(words(place, false), None);
    }
}

/// Would fail if a stored name were put in another group than the Documents screen puts it in,
/// for a table or for a file of another kind (the app has a test of its own that walks every name
/// the core can store against the screen).
#[test]
fn a_refusal_is_in_the_group_its_name_says() {
    const CSV: &str = "text/csv";
    const PDF: &str = "application/pdf";
    assert_eq!((group("not-proven", CSV), group("not-proven", PDF)), (Group::NotProven, Group::NotProven));
    for name in ["which-account", "may-repeat", "report-disagrees", "replaces-statement", "overlaps-statement"] {
        assert_eq!((group(name, PDF), group(name, CSV)), (Group::NeedsAnswer, Group::NeedsAnswer), "{name}");
    }
    for name in ["section-total", "total", "balance", "row-sum", "broken-chain", "rule-one-fact", "rule-two-rows-of-one-day"] {
        assert_eq!((group(name, PDF), group(name, CSV)), (Group::NotCounted, Group::NotCounted), "{name}");
    }
    // A table only: what a statement of another kind says with these names is not "read".
    for name in ["resaved", "bad-date", "cut-short", "bad-table", "bad-amount", "unread-row", "missing-label", "unknown-word", "too-large"] {
        assert_eq!((group(name, CSV), group(name, PDF)), (Group::NotCounted, Group::NotRead), "{name}");
    }
    assert_eq!((group("no-rows", CSV), group("no-rows", PDF)), (Group::Empty, Group::NotRead));
    for name in [
        "unknown-layout", "ambiguous-layout", "label-conflict", "date-outside-period", "overflow", "damaged", "locked", "no-text", "hidden-text", "reader-stopped",
        "past-workbook", "blank-workbook", "other-spreadsheet", "old-workbook", "workbook-too-large", "own-export", "a-name-nobody-has-stored-yet", "",
    ] {
        assert_eq!((group(name, PDF), group(name, CSV)), (Group::NotRead, Group::NotRead), "{name:?}");
    }
    assert_eq!(left_out_of("past-workbook"), Some(LeftOut::PastWorkbook));
    assert_eq!(left_out_of("own-export"), Some(LeftOut::OwnExport));
    for name in ["blank-workbook", "other-spreadsheet", "old-workbook", "damaged", "total", ""] {
        assert_eq!(left_out_of(name), None, "{name:?}");
    }
    let refused = |name: &str| State::Refused { name: name.into(), against: None };
    assert_eq!(group_of(&refused("total"), PDF), Group::NotCounted);
    assert_eq!(group_of(&refused("no-rows"), CSV), Group::Empty);
    assert_eq!(group_of(&State::Waiting, PDF), Group::NotRead);
    assert_eq!(group_of(&State::Out(AnswerId::parse(&format!("{}x/{}", vocab::ID, "1".repeat(32))).expect("an id")), PDF), Group::NotRead);
    assert_eq!(group_of(&State::In(ReadingId::parse(&format!("{}r/{}", vocab::ID, "1".repeat(32))).expect("an id")), PDF), Group::Counted);
}

fn stored(w: &mut World, n: u8, name: &str, media: &'static str, why: Refused) {
    let f = File { sha256: [n; 32], name, bytes: 1_000, media_type: media, pages: None };
    let built = refused_change(&w.model, &f, why, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
    w.commit(built);
}

fn paper_of(rows: &ExportRows, n: u8) -> Option<&YearPaper> {
    rows.papers.iter().find(|p| p.document == doc(n))
}

/// Would fail if a paper of another year were counted in, a paper whose days touch the year or on
/// which a payment of it stands were left out, an undated file were missed, or a kind that never
/// goes in were not marked, and for what each paper says of itself.
#[test]
fn papers_of_a_year() {
    let mut w = World::new();
    let lines = |n: i64, day: Day| [shop(n, day, "PRAIRIE GAS")];
    w.add(1, &card("1111", Some((2025, 5, 21)), (2025, 6, 20), &[shop(1_250, (2025, 6, 2), "PRAIRIE GAS"), shop(3_000, (2025, 6, 10), "RIVER HARDWARE DOVER")]));
    w.add(2, &card("1111", Some((2024, 11, 21)), (2024, 12, 20), &lines(7_777, (2024, 12, 5))));
    w.add(3, &card("1111", Some((2024, 12, 21)), (2025, 1, 20), &lines(1_900, (2025, 1, 3))));
    w.add(4, &card("1111", Some((2024, 2, 21)), (2024, 3, 20), &lines(2_468, (2024, 3, 5))));
    // A card only personal, and a statement that was added and taken out, and one that was replaced.
    // Other kinds of paper are called what they are where he has not named the account.
    for (n, layout, ending) in [(20, "bank-list", "3333"), (21, "app-list", "4444"), (22, "a-layout-nobody-named", "5555")] {
        w.add_as(n, &card_as(layout, Some(ending), Some((2025, 6, 1)), (2025, 6, 30), &lines(1_001, (2025, 6, 8))), Account::New, &[]);
    }
    w.add_as(8, &card("2222", Some((2025, 5, 21)), (2025, 6, 20), &lines(4_321, (2025, 6, 7))), Account::New, &[]);
    w.add(5, &card("1111", Some((2025, 6, 21)), (2025, 7, 20), &lines(1_111, (2025, 7, 2))));
    w.remove(5);
    w.add(6, &card("1111", Some((2025, 7, 21)), (2025, 8, 20), &lines(2_222, (2025, 8, 2))));
    w.replace(6, 7, &card("1111", Some((2025, 7, 21)), (2025, 8, 20), &lines(2_222, (2025, 8, 2))));
    let unread = store_change(&w.model, &file(10, "scan-0007.jpg"), &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
    w.commit(unread);
    stored(&mut w, 11, "noprint.csv", "text/csv", Refused::NotProven);
    stored(&mut w, 12, "which.pdf", "application/pdf", Refused::WhichAccount);
    stored(&mut w, 13, "adds.pdf", "application/pdf", Refused::Reader(harvest_core::read::Refusal::Total));
    stored(&mut w, 14, "empty.csv", "text/csv", Refused::Reader(harvest_core::read::Refusal::NoRows));
    stored(&mut w, 15, "old-year.xlsx", "application/zip", Refused::Book(harvest_core::read::book::Outcome::Past));
    stored(&mut w, 16, "locked.pdf", "application/pdf", Refused::Pdf(harvest_core::pdf::PdfError::Locked));
    let card_2222 = w.model.documents().into_iter().find(|d| d.id == doc(8)).and_then(|d| d.account).expect("an account");
    w.answer(Decision::Owner(card_2222, Owner { whose: Whose::Own(UsedFor::Personal), card: None, since: None }));
    let main = w.model.documents().into_iter().find(|d| d.id == doc(1)).and_then(|d| d.account).expect("an account");
    let built = rename_change(&w.model, main.as_str(), "Checking").expect("renames");
    w.commit(built);
    let built = numbers_change(&w.model, &[doc(1), doc(10)], &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new numbers");
    w.commit(built);
    let mut h = {
        let World { dir, model, mint } = w;
        (Books::open(model, date(TODAY)).expect("opens"), mint, dir)
    };
    let rows = h.0.export_rows(2025).expect("rows");

    // Days that touch the year, and not the others.
    let counted = |n| paper_of(&rows, n).map(|p| (p.group, p.left_out));
    assert_eq!(counted(1), Some((Group::Counted, None)));
    assert_eq!(counted(3), Some((Group::Counted, None)), "its days run into January");
    assert_eq!((counted(2), counted(4)), (None, None), "of another year only, and no payment of this one stands on them");
    let first = paper_of(&rows, 1).expect("in");
    assert_eq!((first.number, first.what.as_str(), first.media.as_str(), first.name.as_str()), (Some(1), "Statement", "application/pdf", "file-1.pdf"));
    assert_eq!(first.last, Some(date((2025, 6, 20))));
    assert!(first.first.is_some_and(|d| d <= date((2025, 6, 2))));
    assert_eq!((first.payments, first.personal_only, first.account.is_some()), (2, false, true), "two payments of this workbook, not sorted yet");
    // Every kind of file that cannot be read: all of them, since one may belong to this year.
    let unread = paper_of(&rows, 10).expect("an unread file");
    assert_eq!((unread.group, unread.left_out, unread.what.as_str(), unread.number, unread.account.clone()), (Group::NotRead, None, "Not read by HARVEST", Some(2), None));
    for (n, group) in [(11, Group::NotProven), (12, Group::NeedsAnswer), (13, Group::NotCounted), (14, Group::Empty)] {
        assert_eq!(counted(n), Some((group, None)), "file {n}");
    }
    // What never goes in, with the reason.
    assert_eq!(counted(15), Some((Group::NotRead, Some(LeftOut::PastWorkbook))));
    assert_eq!(paper_of(&rows, 15).map(|p| p.what.as_str()), Some("Workbook of an earlier year"));
    assert_eq!(paper_of(&rows, 16).map(|p| (p.group, p.what.as_str())), Some((Group::NotRead, "Not read by HARVEST")));
    assert_eq!(counted(5), Some((Group::NotRead, Some(LeftOut::TakenOut))));
    assert_eq!(counted(6), Some((Group::NotRead, Some(LeftOut::Replaced))));
    assert_eq!(counted(7), Some((Group::Counted, None)), "the one that replaced it counts");
    // A card only personal with no payment of the workbook on it.
    assert_eq!(paper_of(&rows, 8).map(|p| (p.personal_only, p.payments)), Some((true, 0)));

    // A payment of the year on a paper of another year: he moved it to January.
    let t = h.0.model().transactions(2024).expect("lists").into_iter().find(|r| r.amount.cents() == 7_777).expect("the payment").id;
    let built = answer_change(h.0.model(), &[Answer { decision: Decision::Date(t, date((2025, 1, 5))), reason: Some("the bank was late".into()) }], &mut Context { now: NOW, mint: &mut h.1 }).expect("answers");
    h.0.commit(built).expect("commits");
    let rows = h.0.export_rows(2025).expect("rows");
    assert_eq!(paper_of(&rows, 2).map(|p| (p.group, p.payments)), Some((Group::Counted, 1)), "a payment of this year stands on it");

    // The accounts the workbook rests on, as he names them, with the days that are covered.
    let names: Vec<(String, String, bool)> = rows.accounts.iter().map(|a| (a.name.clone(), a.ending.clone(), a.personal_only)).collect();
    let said = |name: &str, ending: &str, personal: bool| (name.to_owned(), ending.to_owned(), personal);
    assert_eq!(
        names,
        [said("Checking", "1111", false), said("Bank account", "3333", false), said("Payment app", "4444", false), said("Account", "5555", false), said("Card", "2222", true)]
    );
    for a in &rows.accounts {
        assert!(!a.covered.is_empty() && a.covered.iter().all(|r| r.0 <= r.1 && r.0.year == 2025 && r.1.year == 2025));
        assert!(a.covered.windows(2).all(|w| w[0].1 < w[1].0), "runs are apart, in order");
    }
}

/// Would fail if the row of a year did not carry what the ledger says of it: its figures, its
/// completeness, what is quiet, where the lists end, and what he was asked of the return.
#[test]
fn the_rows_carry_what_the_ledger_says() {
    let mut h = home_world();
    let rows = h.books.export_rows(2025).expect("rows");
    let l = h.books.ledger();
    assert_eq!((rows.year == l.year(2025).expect("year"), rows.complete == l.complete(2025), rows.quiet == l.quiet_gaps(2025)), (true, true, true));
    assert_eq!(rows.categories, h.books.model().categories().expect("categories"));
    assert_eq!(rows.own_return, None);
    // The totals are the headline figures with each category's kind.
    let kinds = |c: &CategoryId| if *c == h.fuel || *c == h.supplies { CategoryKind::Expense } else { CategoryKind::NotCounted };
    assert_eq!(rows.totals, l.totals(2025, kinds).expect("totals"));
    // Pieces that are open add up to the figure of "not sorted".
    let open: Vec<&Piece> = rows.pieces.iter().filter(|p| matches!(p.place, Place::NotFiled | Place::Held(_) | Place::Waiting(_))).collect();
    assert_eq!(open.len() as u32, rows.totals.open.count);
    assert_eq!(open.iter().filter(|p| p.amount.cents() > 0).map(|p| p.amount.cents()).sum::<i64>(), rows.totals.open.out.cents());
    // Sent back by him is told from never sorted.
    assert!(rows.pieces.iter().any(|p| p.sent_back && p.place == Place::NotFiled));
    assert!(rows.pieces.iter().any(|p| !p.sent_back && p.place == Place::NotFiled));
    let built = answer_change(h.books.model(), &[Answer { decision: Decision::OwnTaxReturn(true), reason: None }], &mut Context { now: NOW, mint: &mut h.mint }).expect("answers");
    h.books.commit(built).expect("commits");
    assert_eq!(h.books.export_rows(2025).expect("rows").own_return, Some(true));
}

fn kept(year: i32, number: u32, workbook: &str, only_sums: bool, figures: Vec<KeptFigure>) -> ExportKept {
    ExportKept {
        year,
        number,
        workbook: [0xab; 32],
        packet: [0x0c; 32],
        workbook_name: workbook.into(),
        packet_name: format!("Rental {year} ALL papers, keep for yourself, Feb 20 2026.zip"),
        only_sums,
        figures,
    }
}

/// Would fail if the last export in force were not the one with the highest number, if its day
/// were not the one its name carries, or if what it kept (figures, hashes, the tick) were lost.
#[test]
fn the_last_export_is_what_was_stored() {
    let mut h = home_world();
    assert!(h.books.export_rows(2025).expect("rows").last.is_none(), "the first export has none");
    let fuel = h.fuel.clone();
    let figures = vec![
        KeptFigure { category: Some(fuel.clone()), place: None, count: 14, amount: money(121_000) },
        KeptFigure { category: None, place: Some("not-filed".into()), count: 12, amount: money(-30_000) },
    ];
    let store = |h: &mut Home, k: ExportKept| {
        let answer = Answer { decision: Decision::Export(k), reason: None };
        let built = answer_change(h.books.model(), &[answer], &mut Context { now: NOW, mint: &mut h.mint }).expect("answers");
        let click = built.click().cloned().expect("a click");
        h.books.commit(built).expect("commits");
        click
    };
    store(&mut h, kept(2025, 1, "Rental 2025 workbook, Feb 20 2026.xlsx", false, figures.clone()));
    let second = store(&mut h, kept(2025, 2, "Rental 2025 workbook, Mar 3 2026 (2).xlsx", true, vec![]));
    let last = h.books.export_rows(2025).expect("rows").last.expect("the second");
    assert_eq!((last.year, last.number, last.day, last.only_sums), (2025, 2, date((2026, 3, 3)), true));
    assert_eq!((last.workbook, last.packet, last.figures.len()), ([0xab; 32], [0x0c; 32], 0));
    assert_eq!(last.workbook_name, "Rental 2025 workbook, Mar 3 2026 (2).xlsx");
    // "Only a try" brings the first back, with its figures as they were.
    let built = undo_change(h.books.model(), Undo::Click(&second), &mut Context { now: NOW, mint: &mut h.mint }).expect("undoes");
    h.books.commit(built).expect("commits");
    let last = h.books.export_rows(2025).expect("rows").last.expect("the first");
    assert_eq!((last.number, last.day), (1, date((2026, 2, 20))));
    let mut want = vec![Figure { of: Of::Category(fuel), count: 14, amount: money(121_000) }, Figure { of: Of::Place(PlaceKind::NotFiled), count: 12, amount: money(-30_000) }];
    let mut got = last.figures.clone();
    for f in [&mut want, &mut got] {
        f.sort_by_key(|x| format!("{:?}", x.of));
    }
    assert!(got == want, "the figures are what was kept");
    // A name that says no day: the day of the time it was stored, in UTC.
    store(&mut h, kept(2025, 3, "Rental 2025 workbook.xlsx", false, vec![]));
    assert_eq!(h.books.export_rows(2025).expect("rows").last.map(|l| l.day), Some(date((2026, 1, 5))));
    // The other years have none.
    assert!(h.books.export_rows(2024).expect("rows").last.is_none());
}

/// Would fail if the lines for a real year did not follow from the same figures as the screen: the
/// open payments counted as the ledger counts them, and what is read as what the stored files are.
#[test]
fn the_open_items_of_a_real_year() {
    let h = home_world();
    let rows = h.books.export_rows(2025).expect("rows");
    let items = open_items(&rows);
    let all: Vec<&str> = items.iter().map(|i| i.says.as_str()).collect();
    let open = rows.totals.open;
    let unsorted = format!("{} payments are not sorted: ${} paid out, ${} received. They are in no total.", open.count, plain(open.out), plain(open.into));
    assert!(all.contains(&unsorted.as_str()) || open.count == 1, "{all:?}");
    assert!(all.iter().any(|s| s.starts_with("1 file was not read by HARVEST.")), "{all:?}");
    assert!(all.iter().any(|s| s.starts_with("2025 is not over yet.") || h.books.ledger().complete(2025).open.iter().all(|o| *o != Open::NotOver)));
    assert!(all.iter().any(|s| s.starts_with("This workbook rests on: ")));
    // The same twice: the lines are a pure function of the rows.
    assert_eq!(open_items(&rows).len(), items.len());
    let _: Vec<OpenItem> = items;
}

fn plain(m: Money) -> String {
    let text = m.to_string();
    let (whole, cents) = text.split_once('.').expect("cents");
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{out}.{cents}")
}

/// Would fail if a name that carries a day were read as another, or one that does not were read
/// as any: the day is the owner's own, written into the name by the app.
#[test]
fn a_day_in_a_name() {
    use harvest_core::export::open::day_in_name;
    for (name, want) in [
        ("Rental 2025 workbook, Feb 20 2026.xlsx", Some((2026, 2, 20))),
        ("Rental 2025 workbook, Mar 3 2026 (2).xlsx", Some((2026, 3, 3))),
        ("Rental 2025 ALL papers, keep for yourself, Dec 31 2025 (12).zip", Some((2025, 12, 31))),
        ("Rental 2025 workbook, Feb 30 2026.xlsx", None),
        ("Rental 2025 workbook, Feb 20 26.xlsx", None),
        ("Rental 2025 workbook, Foo 20 2026.xlsx", None),
        ("Rental 2025 workbook, Feb 20 2026 (x).xlsx", None),
        ("Rental 2025 workbook, Feb 20 2026.pdf", None),
        ("Rental 2025 workbook.xlsx", None),
        ("2026.xlsx", None),
        (".xlsx", None),
        ("", None),
    ] {
        assert_eq!(day_in_name(name), want.map(date), "{name:?}");
    }
}

/// Would fail if a file that is no statement were called by another word than the one for its
/// state, or if a place that names no account named one.
#[test]
fn a_file_and_a_place_are_called_what_they_are() {
    use harvest_core::export::open::{account_of, what_words};
    for (left_out, group, words) in [
        (Some(LeftOut::PastWorkbook), Group::NotRead, "Workbook of an earlier year"),
        (Some(LeftOut::OwnExport), Group::NotRead, "Export of HARVEST"),
        (Some(LeftOut::TakenOut), Group::NotRead, "Taken out"),
        (Some(LeftOut::Replaced), Group::Counted, "Replaced by another file"),
        (Some(LeftOut::Gone), Group::Counted, "Its stored copy could not be opened"),
        (None, Group::NotCounted, "Not counted by HARVEST"),
        (None, Group::NeedsAnswer, "Waiting for an answer"),
        (None, Group::NotProven, "Waiting for an answer"),
        (None, Group::Empty, "No payments in it"),
        (None, Group::Counted, "Read by HARVEST"),
        (None, Group::NotRead, "Not read by HARVEST"),
    ] {
        assert_eq!(what_words(left_out, group), words, "{left_out:?} {group:?}");
    }
    let a = house::account(3);
    assert_eq!((account_of(&Place::Waiting(a.clone())), account_of(&Place::Held(Why::NotShown(a.clone())))), (Some(&a), Some(&a)));
    for place in [Place::Personal, Place::NotFiled, Place::Business(house::category()), Place::Held(Why::NotMine), Place::Twin, Place::Moved] {
        assert_eq!(account_of(&place), None);
    }
}
