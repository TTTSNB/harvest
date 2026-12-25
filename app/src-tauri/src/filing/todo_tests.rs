//! The list of work from a ledger made by hand, one charge held for each reason there is. The
//! words and the answers offered for each code are held on the page's side (`filing.test.tsx`).
#[path = "../../../../crates/core/tests/common/house.rs"]
mod house;

use super::*;
use harvest_core::{
    file::{days::{Missing, NoPaper, PaperDays}, history::{Side, Suggestion, Way}, ledger::{Input, Ledger, Note, Open, Place, Step, Why}},
    model::{ids::*, Always, AlwaysRule, AlwaysUse, Filing, Held, Row, Use, UsedFor, Whose},
    read::Kind,
};
use harvest_synth::household::Day;
use house::*;
use std::{collections::{BTreeMap, BTreeSet}, sync::Arc};

const CHECK: usize = 0;
const PAYAPP: usize = 1;
const LENDER: usize = 7;

struct Case {
    input: Input,
    rows: u64,
    answers: u32,
}

impl Case {
    /// As the core's tests of the ledger: two accounts of his own, and one app payment taught.
    fn new() -> Case {
        let mut c = Case { input: Input::default(), rows: 0, answers: 10 };
        c.owner(CHECK, Whose::Own(UsedFor::Both));
        c.owner(PAYAPP, Whose::Own(UsedFor::Both));
        c.paper(CHECK, false, (2025, 5, 1), (2025, 7, 31));
        c.paper(PAYAPP, true, (2025, 5, 1), (2025, 7, 31));
        c.input.endings.push(("1010".to_owned(), account(CHECK)));
        c.input.own_endings.push((account(CHECK), "1010".to_owned()));
        let app = c.app_paid((2024, 1, 5), 111);
        let bank = c.row(CHECK, (2024, 1, 6), 111, Kind::Paid, "PAYAPP PURCHASE");
        c.input.answers.same.push([app, bank]);
        c
    }
    fn owner(&mut self, on: usize, whose: Whose) {
        self.answers += 1;
        self.input.answers.owned.push(owned(self.answers, on, whose, None, None));
    }
    fn paper(&mut self, on: usize, export: bool, from: Day, to: Day) {
        let opening = (!export).then(|| date(from));
        self.input.papers.push(PaperDays { account: account(on), export, opening, first: date(from), last: date(to), balances: None });
    }
    fn row(&mut self, on: usize, day: Day, cents: i64, kind: Kind, text: &str) -> TransactionId {
        self.rows += 1;
        let r = row(charge_id(1_000 + self.rows), on, day, cents, kind, text);
        let id = r.id.clone();
        self.input.rows.insert(id.clone(), Arc::new(r));
        id
    }
    fn app_paid(&mut self, day: Day, cents: i64) -> TransactionId {
        let t = self.row(PAYAPP, day, cents, Kind::Paid, "ANN ASH");
        self.edit(&t, |r| {
            r.through = Some("Town Bank x-1010".to_owned());
            r.layout = "app-list".to_owned();
        });
        t
    }
    fn edit(&mut self, t: &TransactionId, change: impl FnOnce(&mut Row)) {
        change(Arc::make_mut(self.input.rows.get_mut(t).expect("the row")));
    }
    fn file(&mut self, t: &TransactionId, used: Use) {
        self.edit(t, |r| {
            r.filing = Some(Filing::Whole(used));
            r.filed_by = Some(answer_id(900));
        });
    }
    fn rule(&mut self, on: &TransactionId, used: AlwaysUse) {
        self.answers += 1;
        let always = Always { used, since: date((2025, 1, 1)) };
        self.input.answers.rules.push(AlwaysRule { id: answer_id(self.answers), number: self.answers, on: on.clone(), always });
    }
    fn ledger(&self) -> Ledger {
        Ledger::new(self.input.clone(), date((2026, 3, 1))).expect("a ledger")
    }
    fn todo(&self) -> TodoView {
        todo_of(&self.ledger(), 2025)
    }
}

/// The question that is about this charge.
fn asked(view: &TodoView, t: &TransactionId) -> Item {
    let of = view.first.iter().chain(&view.then).find(|i| i.charges.iter().any(|c| c.id == t.as_str()));
    of.expect("asked").clone()
}

fn ids_of(list: &[Shown]) -> Vec<&str> {
    list.iter().map(|s| s.id.as_str()).collect()
}

/// Would fail if every held charge were asked alike, or without the rows it is to be told from.
#[test]
fn each_held_charge_asks_its_own_question() {
    let business = || Use::Business(category());

    let mut c = Case::new();
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    let app = c.app_paid((2025, 6, 2), 5_000);
    c.file(&bank, business());
    c.file(&app, Use::Personal);
    let item = asked(&c.todo(), &app);
    assert_eq!(item.code, Code::FiledTwice);
    assert_eq!(item.charges[0].filed.as_ref().map(|f| f.used), Some("personal"));
    assert_eq!(item.others[0].filed.as_ref().map(|f| f.used), Some("business"));

    let mut c = Case::new();
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP TRANSFER");
    c.row(PAYAPP, (2025, 6, 3), -5_000, Kind::Transfer, "Moved");
    c.rule(&bank, AlwaysUse::Transfer(vec![account(PAYAPP)]));
    c.file(&bank, business());
    assert_eq!(asked(&c.todo(), &bank).code, Code::FiledButMoved);

    let mut c = Case::new();
    let app = c.app_paid((2025, 6, 2), 5_000);
    let bank = c.row(CHECK, (2025, 6, 10), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    let item = asked(&c.todo(), &app);
    assert_eq!((item.code, ids_of(&item.others)), (Code::WhichPayment, vec![bank.as_str()]));

    let mut c = Case::new();
    let app = c.app_paid((2025, 6, 2), 5_000);
    let same = c.row(CHECK, (2025, 6, 22), 5_000, Kind::Paid, "SHOP BIRCH");
    let smaller = c.row(CHECK, (2025, 6, 3), 1_200, Kind::Paid, "SHOP CEDAR");
    let item = asked(&c.todo(), &app);
    assert_eq!((item.code, item.account.as_deref()), (Code::NotShown, Some(account(CHECK).as_str())));
    assert_eq!((ids_of(&item.others), ids_of(&item.parts)), (vec![same.as_str()], vec![smaller.as_str()]));

    let mut c = Case::new();
    let party = PartyId::parse(&format!("https://github.com/TTTSNB/harvest/id/e/{:032x}", 9)).expect("an id");
    c.owner(CHECK, Whose::Other(party));
    let filed = c.row(CHECK, (2025, 6, 1), 1_000, Kind::Paid, "SHOP ALDER");
    c.file(&filed, business());
    assert_eq!(asked(&c.todo(), &filed).code, Code::NotMine);

    let mut c = Case::new();
    let held = c.row(CHECK, (2025, 6, 2), 1_000, Kind::Paid, "SHOP ALDER");
    c.edit(&held, |r| r.held = Some(Held::SourcesDisagree));
    assert_eq!(asked(&c.todo(), &held).code, Code::Held);
}

/// Would fail if the pairs of one shop were asked one by one, or a source not asked first.
#[test]
fn pay_or_moved_is_asked_once_for_a_shop_and_a_source_comes_first() {
    let mut c = Case::new();
    c.owner(CHECK, Whose::Business(UsedFor::Business));
    let first = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP TRANSFER");
    let second = c.row(CHECK, (2025, 6, 18), 6_000, Kind::Paid, "PAYAPP TRANSFER");
    c.row(PAYAPP, (2025, 6, 3), -5_000, Kind::Transfer, "Moved");
    c.row(PAYAPP, (2025, 6, 17), -6_000, Kind::Transfer, "Moved");
    c.rule(&first, AlwaysUse::Transfer(vec![account(PAYAPP)]));
    c.input.answers.own_tax_return = Some(true);
    let view = c.todo();
    let item = asked(&view, &first);
    assert_eq!(item.code, Code::PayOrMoved);
    assert!(ids_of(&item.charges).contains(&second.as_str()), "one question for the shop");

    let mut c = Case::new();
    let app = c.app_paid((2025, 6, 2), 5_000);
    c.edit(&app, |r| r.through = Some("Elsewhere x-7777".to_owned()));
    let view = c.todo();
    let source = view.first.iter().find(|i| i.code == Code::WhichSource).expect("asked first");
    assert_eq!((source.ending.as_deref(), ids_of(&source.charges)), (Some("7777"), vec![app.as_str()]));
    assert!(view.then.iter().all(|i| i.code != Code::WhichSource));
}

/// Would fail if a route, two rules that differ, a paper waited for or a check had no question of
/// its own.
#[test]
fn routes_rules_papers_and_checks() {
    let mut c = Case::new();
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP TRANSFER");
    c.row(PAYAPP, (2025, 6, 3), -5_000, Kind::Transfer, "Moved");
    let item = asked(&c.todo(), &bank);
    assert_eq!((item.code, item.accounts.as_slice()), (Code::Route, [account(PAYAPP).as_str().to_owned()].as_slice()));

    let mut c = Case::new();
    let a = c.row(CHECK, (2025, 6, 1), 1_000, Kind::Paid, "SHOP ALDER");
    let b = c.row(CHECK, (2025, 6, 2), 1_000, Kind::Paid, "SHOP ALDER");
    let check = c.row(CHECK, (2025, 6, 3), 2_000, Kind::Paid, "CHECK 101");
    c.rule(&a, AlwaysUse::Business(category(), None));
    c.rule(&b, AlwaysUse::Personal(None));
    let view = c.todo();
    let code_of = |code: Code| view.then.iter().find(|i| i.code == code).expect("asked");
    assert_eq!(code_of(Code::RulesDiffer).rules.len(), 2);
    assert_eq!(ids_of(&code_of(Code::Payee).charges), [check.as_str()]);

    let mut c = Case::new();
    c.paper(CHECK, false, (2025, 1, 1), (2025, 12, 31));
    let loan = c.row(CHECK, (2025, 3, 4), 40_000, Kind::Paid, "LAKE LENDING LOAN");
    c.rule(&loan, AlwaysUse::Transfer(vec![account(LENDER)]));
    c.paper(LENDER, false, (2024, 12, 1), (2024, 12, 31));
    let item = asked(&c.todo(), &loan);
    assert_eq!((item.code, item.account.as_deref()), (Code::WaitingPaper, Some(account(LENDER).as_str())));
    c.input.answers.no_paper.push(NoPaper { account: account(LENDER), from: date((2025, 1, 1)), to: None });
    assert_eq!(asked(&c.todo(), &loan).code, Code::NoPaper);
}

/// Would fail if a place, a note, a suggestion or what keeps a year open were told as another.
#[test]
fn each_place_note_and_suggestion_has_its_word() {
    let names = Names { categories: vec![(category(), "Supplies".to_owned())], accounts: vec![(account(1), Some("Card".to_owned()))] };
    let held = Place::Held;
    let places = [
        (Place::Business(category()), "business", None),
        (Place::Personal, "personal", None),
        (Place::SetAside, "set_aside", None),
        (Place::Moved, "moved", None),
        (Place::Twin, "twin", None),
        (Place::OtherBooks, "other_books", None),
        (Place::NotFinal, "not_final", None),
        (Place::Waiting(account(1)), "waiting", None),
        (Place::NotFiled, "not_filed", None),
        (held(Why::Model(Held::SourcesDisagree)), "held", Some("sources_disagree")),
        (held(Why::Model(Held::SplitDiffers)), "held", Some("split_differs")),
        (held(Why::Model(Held::NotAnswered)), "held", Some("not_answered")),
        (held(Why::WhichPayment), "held", Some("which_payment")),
        (held(Why::WhichSource), "held", Some("which_source")),
        (held(Why::FiledTwice), "held", Some("filed_twice")),
        (held(Why::FiledButMoved), "held", Some("filed_but_moved")),
        (held(Why::PayOrMoved), "held", Some("pay_or_moved")),
        (held(Why::NotMine), "held", Some("not_mine")),
        (held(Why::NotShown(account(1))), "held", Some("not_shown")),
    ];
    for (place, kind, why) in places {
        let shown = place_ref(&place, &names);
        assert_eq!((shown.kind, shown.why), (kind, why));
    }

    let rule = answer_id(1);
    let notes = [
        (Note::RulesDiffer(rule.clone(), answer_id(2)), "rules_differ"),
        (Note::AboveLimit(rule.clone()), "above_limit"),
        (Note::RuleOnTwin(rule), "rule_on_twin"),
        (Note::CardIsPersonal(category()), "card_is_personal"),
        (Note::OtherParty, "other_party"),
        (Note::PerhapsOtherParty(account(1)), "other_party"),
    ];
    for (found, kind) in notes {
        assert_eq!(super::views::note(found).kind, kind);
    }

    let usual = suggest(&Suggestion::Usual { side: Side::Business(category()), times: 3 });
    assert_eq!((usual.kind, usual.used, usual.times), ("usual", Some("business"), Some(3)));
    assert_eq!(suggest(&Suggestion::Once { side: Side::Personal }).used, Some("personal"));
    let ways = [Way::Business(category()), Way::Personal, Way::SetAside, Way::Split].map(|w| (w, 1));
    let mixed = suggest(&Suggestion::NoSuggestion(ways.to_vec()));
    assert_eq!(mixed.ways.iter().map(|w| w.used).collect::<Vec<_>>(), ["business", "personal", "set_aside", "split"]);
    assert_eq!(suggest(&Suggestion::New).kind, "new");

    let document = DocumentId::parse(&format!("https://github.com/TTTSNB/harvest/id/d/{}", "0".repeat(64))).expect("an id");
    let day = date((2025, 6, 1));
    let open = [
        (Open::NotOver, "not_over"),
        (Open::Missing(Missing::Days(account(1), day, day)), "days"),
        (Open::Missing(Missing::Break(account(1), day, day)), "break"),
        (Open::Whose(account(1)), "whose"),
        (Open::Document(document), "document"),
        (Open::Place(Place::NotFiled), "place"),
    ];
    for (found, kind) in open {
        assert_eq!(super::views::open_ref(&found, &names).kind, kind);
    }
    assert_eq!(filed_as(&Filing::Review).used, "review");
    for (used, word) in [(Use::Transfer, "transfer"), (Use::SetAside, "set_aside"), (Use::Business(category()), "business")] {
        assert_eq!(filed_as(&Filing::Whole(used)).used, word);
    }
}

/// Would fail if a charge without a name were nowhere in the list, or stayed once filed.
#[test]
fn a_charge_the_bank_gives_no_name_is_asked_alone() {
    let mut c = Case::new();
    let nameless = c.row(CHECK, (2025, 6, 4), 1_200, Kind::Paid, "0042");
    let view = c.todo();
    let item = asked(&view, &nameless);
    assert_eq!((item.code, ids_of(&item.charges)), (Code::NoName, vec![nameless.as_str()]));
    assert_eq!(item.charges[0].text.as_deref(), Some("0042"));
    c.file(&nameless, Use::Personal);
    assert!(c.todo().then.iter().all(|i| i.code != Code::NoName));
}

/// A household with some rows without a name, some filed, and some of its pairs told.
fn mixed_household(seed: u64, state: u64) -> Input {
    // Into the next year, so that pairs lie across 31 December; in the last state over three years.
    let h = harvest_synth::household::household(seed, 2025, if state == 6 { 26 } else { 14 }, 1);
    let mut input = house::input(&h, 0);
    if state > 0 {
        house::routes_and_sources(&mut input);
    }
    for (n, row) in h.rows.iter().enumerate() {
        let t = house::id_of(n, 0);
        let Some(found) = input.rows.get_mut(&t) else { continue };
        let row_of = Arc::make_mut(found);
        if state >= 2 && (n as u64 + seed).is_multiple_of(7) {
            (row_of.texts, row_of.description) = (vec!["0042".to_owned()], vec!["0042".to_owned()]);
        }
        if state >= 3 && (n as u64 + seed).is_multiple_of(5) {
            row_of.filing = Some(Filing::Whole(Use::Business(category())));
            row_of.filed_by = Some(answer_id(900));
        }
        let pair = h.rows.iter().enumerate().find(|(m, o)| *m != n && o.event == row.event && o.speaks.is_none());
        if state >= 3 && row.speaks.is_some() && row.event % 3 == 0 {
            if let Some((m, _)) = pair {
                input.answers.same.push([t.clone(), house::id_of(m, 0)]);
            }
        }
    }
    if state >= 4 {
        let party = PartyId::parse(&format!("https://github.com/TTTSNB/harvest/id/e/{:032x}", 9)).expect("an id");
        for owned in input.answers.owned.iter_mut().filter(|o| o.account == account(0)) {
            owned.owner.whose = Whose::Business(UsedFor::Business);
        }
        for owned in input.answers.owned.iter_mut().filter(|o| o.account == account(2)) {
            owned.owner.whose = Whose::Other(party.clone());
        }
        input.answers.own_tax_return = Some(true);
    }
    if state >= 5 {
        // Some payments wait for their file's question; some pairs across 31 December are refused.
        for (n, t) in (0..h.rows.len()).map(|n| (n, house::id_of(n, 0))) {
            if let Some(row) = input.rows.get_mut(&t).filter(|_| (n as u64 + seed).is_multiple_of(11)) {
                Arc::make_mut(row).held = Some(Held::NotAnswered);
            }
        }
        let ledger = Ledger::new(input.clone(), date((2027, 3, 1))).expect("a ledger");
        let mut across: Vec<[TransactionId; 2]> = Vec::new();
        for row in ledger.rows(2025) {
            let later = |o: &TransactionId| ledger.row(o).is_some_and(|o| o.date.year != 2025);
            across.extend(ledger.others(&row.id).into_iter().filter(later).map(|o| [row.id.clone(), o]));
        }
        input.answers.not_same.extend(across.into_iter().step_by(2));
    }
    input
}

/// What the year's totals do not count: held, not filed, or waiting for a statement.
fn not_counted(place: &Place) -> bool {
    !matches!(place, Place::Business(_) | Place::Personal | Place::SetAside | Place::Moved | Place::Twin | Place::OtherBooks | Place::NotFinal)
}

/// Who put a charge before him: the year of the list, and the question.
type By = BTreeMap<String, Vec<(i32, String)>>;
/// The charges a year names as waiting, each with the year whose answer it waits for.
type Waiting = BTreeSet<(String, i32)>;

/// What the lists of all years put before him: every question that asks each charge, and which
/// charges a year only names as waiting for another's answer.
fn lists(ledger: &Ledger) -> (By, BTreeSet<String>, Waiting) {
    let (mut asked, mut named) = (By::new(), BTreeSet::new());
    let waiting: Waiting = ledger
        .years()
        .into_iter()
        .flat_map(|year| todo_of(ledger, year).then)
        .filter(|i| i.code == Code::WaitingAnswer)
        .flat_map(|i| i.charges.into_iter().filter_map(move |c| Some((c.id, i.year?))))
        .collect();
    for year in ledger.years() {
        let view = todo_of(ledger, year);
        let list = ledger.todo(year);
        assert_eq!(view.app_names.len(), list.apps.len());
        let shown: BTreeSet<&str> = view.app_names.iter().flat_map(|a| a.pairs.iter().flatten()).map(|s| s.id.as_str()).collect();
        let mut put = |id: &str, by: String| asked.entry(id.to_owned()).or_default().push((year, by));
        for item in view.first.iter().chain(&view.then) {
            for c in &item.charges {
                if item.code == Code::WaitingAnswer {
                    named.insert(c.id.clone());
                } else {
                    put(&c.id, format!("{:?}", item.code));
                }
            }
            // His answer about a route settles the rows on its other side.
            if item.code == Code::Route {
                item.others.iter().for_each(|c| put(&c.id, "Route, other side".to_owned()));
            }
        }
        view.suggested.iter().chain(&view.groups).flat_map(|g| &g.charges).for_each(|c| put(&c.id, "group".to_owned()));
        let freed: BTreeSet<&str> = list.apps.iter().flat_map(|a| &a.frees).map(|t| t.as_str()).collect();
        assert!(freed.iter().all(|id| shown.contains(id)), "a question frees a row it does not show");
        freed.iter().for_each(|id| put(id, "app question".to_owned()));
        // A row of another year that waits for this one is settled by the question that offers it.
        let offered: BTreeSet<&str> = view
            .then
            .iter()
            .filter(|i| i.code == Code::WhichPayment)
            .flat_map(|i| &i.others)
            .map(|c| c.id.as_str())
            .filter(|id| waiting.contains(&((*id).to_owned(), year)) && !freed.contains(id))
            .collect();
        for id in offered {
            let by = asked.entry(id.to_owned()).or_default();
            if by.iter().all(|b| b.0 != year) {
                by.push((year, "offered by the app's row".to_owned()));
            }
        }
        // One pair is one question: a row that may be nothing but the other is offered by it, and
        // two that may be nothing but each other are not both asked.
        let pairs: Vec<(&str, &str)> = view
            .then
            .iter()
            .filter(|i| i.code == Code::WhichPayment && i.charges.len() == 1)
            .flat_map(|i| i.others.iter().map(move |o| (i.charges[0].id.as_str(), o.id.as_str())))
            .collect();
        let only = |of: &str, is: &str| {
            let t = TransactionId::parse(of).expect("an id");
            let mut left = ledger.others(&t);
            left.retain(|o| !ledger.answers().not_same.iter().any(|[a, b]| (a, b) == (&t, o) || (a, b) == (o, &t)));
            left.len() == 1 && left[0].as_str() == is
        };
        for &(charge, other) in &pairs {
            assert!(!(only(charge, other) && only(other, charge) && pairs.contains(&(other, charge))), "one pair twice: {charge} {other}");
            let taken = !asked.contains_key(other) && only(other, charge) && !named.contains(other);
            if taken && ledger.why(&TransactionId::parse(other).expect("an id")).iter().any(|p| p.0 == Place::Held(Why::WhichPayment)) {
                asked.entry(other.to_owned()).or_default().push((year, "offered by the other row".to_owned()));
            }
        }
    }
    (asked, named, waiting)
}

/// A charge with all that bears on where it is asked. Every value is invented.
fn told(ledger: &Ledger, t: &TransactionId) -> String {
    let Some(r) = ledger.row(t) else { return "no row".to_owned() };
    let places: Vec<String> = ledger.why(t).iter().map(|p| format!("{:?} {} {}", p.0, p.1, match p.2 {
        Step::Pair(_) => "pair",
        _ => "-",
    })).collect();
    format!(
        "{}-{:02}-{:02} {} {:?} {:?} layout {} through {:?} [{}]",
        r.date.year, r.date.month, r.date.day, r.amount, r.kind, r.texts, r.layout, r.through, places.join("; ")
    )
}

/// Would fail if a charge the totals of a year do not count were put before him by no list or by
/// two, if a year named one as waiting that no other year asks, or if a counted charge were asked.
#[test]
fn every_charge_the_totals_leave_out_is_asked_about_exactly_once() {
    // Each kind of fault once, with how many there are and one charge in full.
    let mut wrong: BTreeMap<String, (u32, String)> = BTreeMap::new();
    for seed in 0..20 {
        for state in 0..7 {
            let ledger = Ledger::new(mixed_household(seed, state), date((2027, 3, 1))).expect("a ledger");
            let (asked, named, waiting) = lists(&ledger);
            let none = Vec::new();
            for year in ledger.years() {
                let totals = ledger.year(year).expect("a year");
                let left_out = totals.places.iter().filter(|p| not_counted(p.0));
                let expected = left_out.fold((0, 0), |sum, (_, of)| (sum.0 + of.0, sum.1 + of.1.cents()));
                let mut found = (0, 0);
                for row in ledger.rows(year) {
                    let by = asked.get(row.id.as_str()).unwrap_or(&none);
                    let pieces: Vec<_> = ledger.why(&row.id).into_iter().filter(|p| not_counted(&p.0)).collect();
                    let fault = if by.len() > 1 {
                        "asked more than once"
                    } else if !pieces.is_empty() && by.is_empty() {
                        "asked nowhere"
                    } else if pieces.is_empty() && !by.is_empty() {
                        "counted, but asked"
                    } else if named.contains(row.id.as_str()) && by.len() != 1 {
                        "named as waiting, asked nowhere"
                    } else if named.contains(row.id.as_str()) && !by.iter().all(|b| waiting.contains(&(row.id.as_str().to_owned(), b.0))) {
                        "waits for another year than asks it"
                    } else {
                        ""
                    };
                    if !by.is_empty() {
                        found = pieces.iter().fold(found, |sum, p| (sum.0 + 1, sum.1 + p.1.cents()));
                    }
                    if fault.is_empty() {
                        continue;
                    }
                    let who: Vec<String> = by.iter().map(|(y, code)| format!("{code} ({:+})", y - year)).collect();
                    let why: Vec<String> = ledger.why(&row.id).iter().map(|p| format!("{:?}", p.0)).collect();
                    let kind = format!("{fault}: {who:?} {why:?}");
                    let entry = wrong.entry(kind).or_insert_with(|| {
                        let others: Vec<String> = ledger.others(&row.id).iter().map(|o| {
                            format!("    with {} named by {:?}", told(&ledger, o), asked.get(o.as_str()))
                        }).collect();
                        (0, format!("seed {seed} state {state}: {}\n{}", told(&ledger, &row.id), others.join("\n")))
                    });
                    entry.0 += 1;
                }
                if found != expected {
                    let entry = wrong.entry("the totals differ".to_owned());
                    entry.or_insert_with(|| (0, format!("seed {seed} state {state} {year}: {found:?} of {expected:?}"))).0 += 1;
                }
            }
        }
    }
    let kinds: Vec<String> = wrong.iter().map(|(kind, (n, one))| format!("== {n} x {kind}\n  {one}")).collect();
    assert!(wrong.is_empty(), "{} kinds:\n{}", wrong.len(), kinds.join("\n"));
}

/// Would fail if a pair across the turn of the year were asked in both years, or the second year
/// did not say where it is asked.
#[test]
fn a_pair_across_the_new_year_is_asked_in_the_year_of_the_apps_row() {
    let mut c = Case::new();
    c.paper(CHECK, false, (2025, 12, 1), (2026, 1, 31));
    c.paper(PAYAPP, true, (2025, 12, 1), (2026, 1, 31));
    let app = c.app_paid((2025, 12, 30), 5_000);
    let bank = c.row(CHECK, (2026, 1, 2), 5_000, Kind::Paid, "SHOP BIRCH");
    let ledger = c.ledger();
    let later = todo_of(&ledger, 2026);
    let item = asked(&later, &bank);
    assert_eq!((item.code, item.year, ids_of(&item.others)), (Code::WaitingAnswer, Some(2025), vec![app.as_str()]));
    assert!(later.app_names.is_empty());
    let freed = ledger.todo(2025).apps.iter().any(|a| a.frees.contains(&bank));
    assert!(freed, "asked with the app's row");
}

/// Would fail if the other side of a route were asked again beside it, a refused row were offered,
/// or a charge waiting for its file's question read as two files that differ.
#[test]
fn a_route_a_refused_row_and_a_files_question() {
    let mut c = Case::new();
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP TRANSFER");
    let load = c.row(PAYAPP, (2025, 6, 3), -5_000, Kind::Transfer, "Moved");
    let view = c.todo();
    assert_eq!(ids_of(&asked(&view, &bank).others), [load.as_str()]);
    assert!(view.then.iter().all(|i| i.charges.iter().all(|x| x.id != load.as_str())));

    let mut c = Case::new();
    c.input.answers.same.clear();
    let app = c.app_paid((2025, 6, 2), 5_000);
    let first = c.row(CHECK, (2025, 6, 3), 1_200, Kind::Paid, "SHOP ALDER");
    let second = c.row(CHECK, (2025, 6, 3), 1_300, Kind::Paid, "SHOP BIRCH");
    c.input.answers.not_same.push([app.clone(), first.clone()]);
    let item = asked(&c.todo(), &app);
    let offered: Vec<&str> = item.others.iter().chain(&item.parts).map(|s| s.id.as_str()).collect();
    assert!(offered.contains(&second.as_str()) && !offered.contains(&first.as_str()), "{offered:?}");

    let mut c = Case::new();
    let held = c.row(CHECK, (2025, 6, 2), 1_000, Kind::Paid, "SHOP ALDER");
    c.edit(&held, |r| r.held = Some(Held::NotAnswered));
    assert_eq!(asked(&c.todo(), &held).code, Code::FileQuestion);
}

/// Would fail if two years each said a row waits for the other: the app's row is asked away from
/// its own year, so a bank row that only it fits must not be sent there.
#[test]
fn a_row_waits_for_the_year_the_apps_row_is_asked_in() {
    let mut c = Case::new();
    // He has told the other bank row's words for this app, so no question about names holds the pair.
    let said = c.row(CHECK, (2024, 2, 6), 333, Kind::Paid, "SAVER TRANSFER");
    let paid = c.app_paid((2024, 2, 5), 333);
    c.input.answers.same.push([paid, said]);
    c.paper(CHECK, false, (2025, 12, 1), (2026, 1, 31));
    c.paper(PAYAPP, true, (2025, 12, 1), (2026, 1, 31));
    let app = c.app_paid((2025, 12, 30), 4_000);
    let moved = c.row(PAYAPP, (2026, 1, 5), -4_000, Kind::Transfer, "Moved");
    let route = c.row(CHECK, (2026, 1, 6), 4_000, Kind::Paid, "SAVER TRANSFER");
    let bank = c.row(CHECK, (2026, 1, 3), 4_000, Kind::Paid, "0042");
    c.input.answers.not_same.push([moved, bank.clone()]);
    let ledger = c.ledger();
    let (by, _, waiting) = lists(&ledger);
    let shown = |t: &TransactionId| by.get(t.as_str()).map(|b| b.iter().map(|b| b.0).collect::<Vec<_>>());
    let all: Vec<String> = [&app, &route, &bank].map(|t| told(&ledger, t)).into();
    assert_eq!(shown(&app), Some(vec![2026]), "the route asks the app's row: {all:?} {by:?} {waiting:?}");
    assert_eq!(shown(&bank), Some(vec![2026]), "{all:?} {by:?} {waiting:?}");
    for (id, year) in &waiting {
        assert!(by.get(id).is_some_and(|b| b.iter().any(|b| b.0 == *year)), "{id} waits for {year}: {waiting:?} {by:?}");
    }
}

/// Would fail if a look at the list took longer than he would wait. 12,000 payments in 8 accounts
/// with nothing answered: before and after the accounts are known to be his.
#[test]
#[ignore = "a timing: run in release"]
fn todo_of_within_budget() {
    let h = (1..).map(|s| harvest_synth::household::household(1, 2022, 48, s)).find(|h| h.rows.len() >= 12_000).unwrap();
    let mut worst = std::time::Duration::ZERO;
    for owned in [false, true] {
        let mut input = house::input(&h, 0);
        if !owned {
            input.answers.owned.clear();
        }
        let ledger = Ledger::new(input, date((2026, 3, 1))).expect("a ledger");
        // What parts of a look take, to read a miss by.
        let start = std::time::Instant::now();
        let near = [2021, 2022, 2024, 2025].map(|y| ledger.asking(y));
        let asking = start.elapsed();
        let start = std::time::Instant::now();
        let rows = (0..10).map(|_| ledger.rows(2023).len()).sum::<usize>() / 10;
        let sorting = start.elapsed() / 10;
        let start = std::time::Instant::now();
        let held = ledger.todo(2023).held;
        let smaller: usize = held.iter().map(|t| ledger.not_shown_rows(t).1.len()).sum();
        println!("TIMING parts: {} lists near {asking:?}; {rows} rows of the year {sorting:?} a read; the list and the rows offered for {} held ({smaller}) {:?}", near.len(), held.len(), start.elapsed());
        let start = std::time::Instant::now();
        let list = ledger.todo(2023);
        let one = start.elapsed();
        let mut times = Vec::new();
        let begun = std::time::Instant::now();
        while times.len() < 20 && begun.elapsed().as_secs() < 60 {
            let start = std::time::Instant::now();
            let view = todo_of(&ledger, 2023);
            times.push(start.elapsed());
            assert_eq!(view.year, 2023);
        }
        times.sort();
        let at = times[(times.len() * 19 / 20).min(times.len() - 1)];
        println!(
            "TIMING owned {owned}: {} rows, todo_of 95th percentile {at:?} of {} looks; the core's list of one year {one:?}, {} held, {} apps, {} routes",
            h.rows.len(), times.len(), list.held.len(), list.apps.len(), list.routes.len()
        );
        worst = worst.max(at);
    }
    assert!(worst.as_millis() <= 300, "{worst:?}");
}

#[path = "sorting_todo_tests.rs"]
mod sorting;

// ---- the note "this may be the other party", sent with the payment ----

const OTHER: usize = 2;

/// `OTHER` belongs to a company that is not his; its statement is there.
fn with_other() -> Case {
    let mut c = Case::new();
    let party = PartyId::parse(&format!("https://github.com/TTTSNB/harvest/id/e/{:032x}", 1)).expect("an id");
    c.owner(OTHER, Whose::Other(party));
    c.paper(OTHER, false, (2025, 5, 1), (2025, 7, 31));
    c.input.endings.push(("9999".to_owned(), account(OTHER)));
    c
}

/// Every place of the list where this payment is shown.
fn shown_everywhere<'a>(view: &'a TodoView, t: &TransactionId) -> Vec<&'a Shown> {
    let items = view.first.iter().chain(&view.then);
    let from_items = items.flat_map(|i| i.charges.iter().chain(&i.others).chain(&i.parts));
    let from_groups = view.suggested.iter().chain(&view.groups).flat_map(|g| &g.charges);
    from_items.chain(from_groups).filter(|s| s.id == t.as_str()).collect()
}

/// Would fail if the note stayed in `TxView` alone, so that the page had to ask for each payment,
/// or if a payment without it carried an empty one.
#[test]
fn a_payment_that_may_be_the_other_party_says_so_where_it_is_asked() {
    let mut c = with_other();
    let load = c.row(PAYAPP, (2025, 6, 3), -8_000, Kind::Transfer, "Moved");
    c.row(OTHER, (2025, 6, 5), 8_000, Kind::Paid, "SHOP ALDER");
    let plain = c.row(CHECK, (2025, 6, 9), 1_900, Kind::Paid, "SHOP BIRCH");
    let view = c.todo();
    let found = shown_everywhere(&view, &load);
    assert!(!found.is_empty(), "the load is asked about");
    for s in found {
        let said: Vec<_> = s.notes.iter().map(|n| (n.kind, n.code, n.account.as_deref())).collect();
        assert_eq!(said, vec![("other_party", Some(Code::OtherPartyPerhaps), Some(account(OTHER).as_str()))]);
    }
    assert!(shown_everywhere(&view, &plain).iter().all(|s| s.notes.is_empty()));
}

/// Would fail if an account that is only named by its ending were told as "perhaps".
#[test]
fn a_payment_that_names_the_other_party_says_so_without_an_account() {
    let mut c = with_other();
    let named = c.row(PAYAPP, (2025, 6, 3), -8_000, Kind::Transfer, "Added from x-9999");
    let view = c.todo();
    let found = shown_everywhere(&view, &named);
    assert!(!found.is_empty());
    for s in found {
        let said: Vec<_> = s.notes.iter().map(|n| (n.kind, n.code, n.account.as_deref())).collect();
        assert_eq!(said, vec![("other_party", None, None)]);
    }
}

/// Would fail if both sent the note in a shape of their own: the same `NoteRef` stands in the list,
/// in Transactions and on a payment's page, and a payment's own fields keep one `notes`.
#[test]
fn the_note_has_one_shape_everywhere_it_is_sent() {
    let mut c = with_other();
    let load = c.row(PAYAPP, (2025, 6, 3), -8_000, Kind::Transfer, "Moved");
    c.row(OTHER, (2025, 6, 5), 8_000, Kind::Paid, "SHOP ALDER");
    let ledger = c.ledger();
    let view = todo_of(&ledger, 2025);
    let in_list = shown_everywhere(&view, &load)[0].notes[0].clone();
    let sent = super::views::note(ledger.notes(&load).into_iter().next().expect("a note"));
    assert_eq!(in_list, sent);
    let list = serde_json::to_value(&view).expect("json");
    let wire = &list["groups"][0]["charges"][0]["notes"][0];
    assert_eq!(wire["kind"], "other_party");
    assert_eq!(wire["code"], "other_party_perhaps");
    assert_eq!(wire["account"], account(OTHER).as_str());
    assert_eq!(wire, &serde_json::to_value(&sent).expect("json"));
    // A page that reads `TxView` finds exactly one list under `notes`.
    let row = ledger.row(&load).expect("the row");
    let tx = TxView {
        charge: super::views::shown(row),
        card: None,
        payee: None,
        pieces: Vec::new(),
        notes: ledger.notes(&load).into_iter().map(super::views::note).collect(),
        suggestion: suggest(&Suggestion::New),
        offers_always: false,
    };
    let text = serde_json::to_string(&tx).expect("json");
    assert_eq!(text.matches(r#""notes""#).count(), 1, "{text}");
}

// ---- how far an answer about an account reaches ----

const THIRD: usize = 3;

fn counts(item: &Item) -> Vec<(i32, u32)> {
    item.per_year.iter().map(|c| (c.year, c.count)).collect()
}

/// Would fail if the count were of this year only, left out the older years, counted a card's
/// payments again under its account, or kept a year with none.
#[test]
fn a_question_about_an_account_says_how_many_payments_it_decides_about_in_each_year() {
    let mut c = Case::new();
    // 2023: 2, 2024: 1, 2025: 3 on the account itself; 2024: 1 and 2025: 2 on its card 8820; none in 2022.
    for (year, n) in [(2023, 2), (2024, 1), (2025, 3)] {
        for i in 0..n {
            c.row(THIRD, (year, 3, 1 + i as u8), 500 + i64::from(i), Kind::Paid, "SHOP ALDER");
        }
    }
    for (year, n) in [(2024, 1), (2025, 2)] {
        for i in 0..n {
            let t = c.row(THIRD, (year, 5, 2 + i as u8), 700 + i64::from(i), Kind::Paid, "SHOP BIRCH");
            c.edit(&t, |r| r.card = Some("8820".to_owned()));
        }
    }
    let view = c.todo();
    let of = |code| view.first.iter().find(|i| i.code == code).expect("asked");
    assert_eq!(counts(of(Code::WhoseAccount)), [(2023, 2), (2024, 1), (2025, 3)]);
    assert_eq!(counts(of(Code::WhoseCard)), [(2024, 1), (2025, 2)]);
    // The words on the wire.
    let wire = serde_json::to_value(of(Code::WhoseCard)).expect("json");
    assert_eq!(wire["per_year"], serde_json::json!([{ "year": 2024, "count": 1 }, { "year": 2025, "count": 2 }]));
}

/// Would fail if the answer to the card stopped the account's count at the card's answer, or the
/// account's answer were counted for the card's payments.
#[test]
fn a_card_with_its_own_answer_is_not_counted_under_its_account() {
    let mut c = Case::new();
    c.row(THIRD, (2024, 3, 1), 500, Kind::Paid, "SHOP ALDER");
    let t = c.row(THIRD, (2025, 3, 1), 600, Kind::Paid, "SHOP BIRCH");
    c.edit(&t, |r| r.card = Some("8820".to_owned()));
    c.input.answers.owned.push(owned(500, THIRD, Whose::Own(UsedFor::Both), Some("8820"), None));
    let view = c.todo();
    let item = view.first.iter().find(|i| i.code == Code::WhoseAccount).expect("asked");
    assert_eq!(counts(item), [(2024, 1)]);
    assert!(view.first.iter().all(|i| i.code != Code::WhoseCard), "the card has its answer");
}
