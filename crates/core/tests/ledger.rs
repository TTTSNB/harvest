//! W2 sections 6, 7 and 9: where every charge stands. F9 on invented households; F10, F13, F14,
//! F15, F17 and the rows of the table of section 6 by hand. Every value is invented, and what is
//! expected comes from the generator or is written here.
#[path = "common/house.rs"]
mod house;

use harvest_core::{
    file::{
        days::{NoPaper, PaperDays},
        history::{Record, Side, Suggestion},
        merchant,
        ledger::{Changed, Input, Ledger, Note, Open, OutIn, Place, Step, What, Why, Year},
        links,
        todo::Group,
    },
    model::{ids::*, Always, AlwaysRule, AlwaysUse, CategoryKind, FilesFromHistory, Filing, Held, Row, Use, UsedFor, Whose},
    money::Money,
    read::Kind,
};
use harvest_synth::household::*;
use house::*;
use std::{collections::BTreeMap, sync::Arc};

const TODAY: Day = (2026, 3, 1);

fn ledger(input: &Input) -> Ledger {
    Ledger::new(input.clone(), date(TODAY)).expect("a ledger")
}
fn money(cents: i64) -> Money {
    Money::from_cents(cents)
}
fn business() -> Place {
    Place::Business(category())
}
fn filed(used: Use) -> Option<Filing> {
    Some(Filing::Whole(used))
}
fn cost() -> Option<Filing> {
    filed(Use::Business(category()))
}
fn edit(input: &mut Input, t: &TransactionId, change: impl FnOnce(&mut Row)) {
    change(Arc::make_mut(input.rows.get_mut(t).expect("the row")));
}
fn file(input: &mut Input, t: &TransactionId, filing: Option<Filing>) {
    edit(input, t, |r| {
        r.filing = filing;
        r.filed_by = Some(answer_id(900));
    });
}
fn places(l: &Ledger, t: &TransactionId) -> Vec<Place> {
    l.why(t).into_iter().map(|p| p.0).collect()
}
fn total(l: &Ledger, year: i32, place: &Place) -> (u32, i64) {
    let found = l.year(year).expect("a year").places.get(place).copied();
    found.map_or((0, 0), |f| (f.0, f.1.cents()))
}

// ---- F9 ----

/// 200 households; more through the environment.
fn households() -> u64 {
    std::env::var("HARVEST_HOUSEHOLDS").ok().and_then(|v| v.parse().ok()).unwrap_or(200)
}

/// Fails with the number of failures and the first three, so that one run shows all of them.
fn none_of(failures: &[String]) {
    let first: Vec<&str> = failures.iter().take(3).map(String::as_str).collect();
    assert!(failures.is_empty(), "{} failures, the first:\n{}", failures.len(), first.join("\n"));
}

/// The households 0 to `households()`, and two that 200 do not reach: seeds 2100 and 3904 each
/// have two payments of X and 2X within days, both half from the app's balance.
fn seeds() -> impl Iterator<Item = u64> {
    let n = households();
    (0..n).chain([2_100, 3_904].into_iter().filter(move |&s| s >= n))
}

fn home(seed: u64) -> Household {
    household(seed, 2025, 3, 1)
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

/// Every answer from the truth.
fn all_answered(h: &Household, salt: u64) -> Input {
    let mut input = input(h, salt);
    routes_and_sources(&mut input);
    input.answers.same = true_pairs(h).into_iter().map(|(a, b)| [id_of(a, salt), id_of(b, salt)]).collect();
    // A refund is no payment to the card, whatever bank row has its amount.
    for (a, r) in h.rows.iter().enumerate().filter(|(_, r)| r.kind == Type::PaymentOrCredit) {
        for (b, _) in h.rows.iter().enumerate().filter(|(_, s)| s.speaks.is_none() && s.cents == -r.cents) {
            input.answers.not_same.push([id_of(a, salt), id_of(b, salt)]);
        }
    }
    for (n, r) in h.rows.iter().enumerate() {
        let real = h.events[r.event].meaning == Meaning::Real;
        file(&mut input, &id_of(n, salt), if real { cost() } else { filed(Use::Transfer) });
    }
    input
}

/// (d): each piece stands in one place, and every figure is the sum of what is behind it.
fn adds_up(input: &Input, l: &Ledger) {
    let mut amounts: BTreeMap<i32, i64> = BTreeMap::new();
    for (t, r) in &input.rows {
        let pieces = l.why(t);
        assert_eq!(pieces.iter().map(|p| p.1.cents()).sum::<i64>(), r.amount.cents());
        *amounts.entry(r.date.year).or_default() += r.amount.cents();
    }
    for (year, amount) in amounts {
        let found = l.year(year).expect("a year");
        assert_eq!(found.places.values().map(|p| p.1.cents()).sum::<i64>(), amount);
        for (place, (count, sum)) in &found.places {
            let behind = l.behind(year, place);
            assert_eq!(behind.len(), *count as usize);
            assert_eq!(behind.iter().map(|b| b.1.cents()).sum::<i64>(), sum.cents());
        }
    }
}

#[test]
fn nothing_twice_nothing_lost_with_every_answer() {
    for seed in 0..households() {
        let h = home(seed);
        let seen: std::collections::BTreeSet<usize> = h.rows.iter().map(|r| r.event).collect();
        let truth: i64 = seen.iter().map(|&e| h.events[e]).filter(|e| e.meaning == Meaning::Real).map(|e| e.cents).sum();
        let mut first: Option<Vec<Year>> = None;
        for salt in 0..5 {
            let input = all_answered(&h, salt);
            let l = ledger(&input);
            let years: Vec<Year> = [2025, 2026].map(|y| l.year(y).expect("a year")).into();
            let costs: i64 = [2025, 2026].iter().map(|&y| total(&l, y, &business()).1).sum();
            assert_eq!(costs, truth, "seed {seed}");
            let held = years.iter().flat_map(|y| y.places.keys()).any(|p| matches!(p, Place::Held(_)));
            assert!(!held, "seed {seed}");
            adds_up(&input, &l);
            assert_eq!(*first.get_or_insert_with(|| years.clone()), years, "seed {seed}, order {salt}");
        }
    }
}

/// Payments alike: the cents counted, how many they are, and those with a row held.
#[derive(Default)]
struct Alike {
    counted: i64,
    payments: i64,
    shown: i64,
}

/// (a) with his first answers only: every row filed from the truth, the pairs left to the matcher.
/// Payments alike in who, from where, year and amount may change places.
#[test]
fn every_filing_and_first_answers_count_each_payment_once_or_show_it() {
    let mut failures = vec![];
    for seed in seeds() {
        let h = home(seed);
        let mut input = taught(&h);
        for (n, r) in h.rows.iter().enumerate() {
            let real = h.events[r.event].meaning == Meaning::Real;
            file(&mut input, &id_of(n, 0), if real { cost() } else { filed(Use::Transfer) });
        }
        let l = ledger(&input);
        // Cents counted, payments, and those with a row held.
        let mut classes: BTreeMap<(&str, usize, i32, i64), Alike> = BTreeMap::new();
        for (event, e) in h.events.iter().enumerate().filter(|e| e.1.meaning == Meaning::Real) {
            let rows: Vec<usize> = (0..h.rows.len()).filter(|&n| h.rows[n].event == event).collect();
            let Some(&first) = rows.first() else { continue };
            let c = classes.entry((e.payee, e.from, h.rows[first].day.0, e.cents)).or_default();
            let pieces = rows.iter().flat_map(|&n| l.why(&id_of(n, 0)));
            c.counted += pieces.filter(|p| p.0 == business()).map(|p| p.1.cents()).sum::<i64>();
            c.payments += 1;
            c.shown += i64::from(rows.iter().any(|&n| held(&l, n).is_some()));
        }
        for (key, Alike { counted, payments, shown }) in classes {
            let (sign, amount) = (key.3.signum(), key.3.abs());
            if counted * sign > payments * amount || counted * sign < (payments - shown) * amount {
                failures.push(format!("seed {seed}: {key:?}: {counted} for {payments} payments, {shown} shown"));
            }
        }
    }
    none_of(&failures);
}

/// The rows of one event and those of the same amount near it, each with where it stands: what a
/// failure of a generated household needs to say.
fn told(h: &Household, l: &Ledger, event: usize) -> String {
    let amounts: Vec<i64> = h.rows.iter().filter(|r| r.event == event).map(|r| r.cents.abs()).collect();
    let mut out = format!("{:?}\n", h.events[event]);
    for (n, r) in h.rows.iter().enumerate().filter(|(_, r)| r.event == event || amounts.contains(&r.cents.abs())) {
        let mark = if r.event == event { "*" } else { " " };
        out.push_str(&format!("{mark} {n}: {r:?}\n     {:?}\n", l.why(&id_of(n, 0))));
    }
    out
}

/// A little above what was measured, in 100: nothing answered; sources and routes; and first answers.
const CEILINGS: [usize; 3] = [51, 47, 14];

/// What he has answered when the rows are looked at.
#[derive(Clone, Copy, Debug)]
enum State {
    Nothing,
    /// The sources and the routes.
    Answered,
    /// And one true "same money" for each app, bank account and carrier.
    Taught,
}

const STATES: [State; 3] = [State::Nothing, State::Answered, State::Taught];

fn start(h: &Household, state: State) -> Input {
    let mut input = input(h, 0);
    if !matches!(state, State::Nothing) {
        routes_and_sources(&mut input);
    }
    if matches!(state, State::Taught) {
        first_answers(h, &mut input);
    }
    input
}

fn taught(h: &Household) -> Input {
    start(h, State::Taught)
}

/// Files every row that is wholly not filed as a cost, until none is left.
fn careless(input: &mut Input) -> Ledger {
    for _ in 0..10 {
        let l = ledger(input);
        let open: Vec<TransactionId> = input
            .rows
            .iter()
            .filter(|(t, r)| r.filing.is_none() && places(&l, t).iter().all(|p| *p == Place::NotFiled))
            .map(|(t, _)| t.clone())
            .collect();
        if open.is_empty() {
            return l;
        }
        for t in &open {
            file(input, t, cost());
        }
    }
    panic!("filing does not come to an end");
}

#[test]
fn a_careless_owner_counts_nothing_twice() {
    let mut failures = vec![];
    for seed in seeds() {
        let h = home(seed);
        for state in STATES {
            let mut input = start(&h, state);
            let l = careless(&mut input);
            let counts = |n: usize| places(&l, &id_of(n, 0)).contains(&business());
            for (event, e) in h.events.iter().enumerate() {
                let rows: Vec<usize> = (0..h.rows.len()).filter(|&n| h.rows[n].event == event).collect();
                let named = rows.iter().any(|&n| h.rows[n].speaks.is_some() && counts(n));
                let shown = rows.iter().any(|&n| h.rows[n].speaks.is_none() && counts(n));
                let wrong = match e.meaning {
                    Meaning::Real => (named && shown).then_some("one payment twice"),
                    Meaning::Moved if rows.len() > 1 => (named || shown).then_some("moved money counts"),
                    Meaning::Moved | Meaning::Own => None,
                };
                if let Some(wrong) = wrong {
                    failures.push(format!("seed {seed}, {state:?}: {wrong}\n{}", told(&h, &l, event)));
                }
            }
        }
    }
    none_of(&failures);
}

#[test]
fn a_paper_left_out_hides_no_cost() {
    let mut failures = vec![];
    for seed in 0..households() {
        let whole = home(seed);
        for (paper, state) in (0..whole.papers.len()).flat_map(|p| [(p, State::Answered), (p, State::Taught)]) {
            let h = whole.without(paper);
            let l = ledger(&start(&h, state));
            for (event, e) in h.events.iter().enumerate().filter(|e| e.1.meaning == Meaning::Real) {
                let rows: Vec<usize> = (0..h.rows.len()).filter(|&n| h.rows[n].event == event).collect();
                let hidden = |n: &usize| {
                    places(&l, &id_of(*n, 0)).iter().all(|p| matches!(p, Place::Moved | Place::Twin | Place::Waiting(_)))
                };
                if !rows.is_empty() && rows.iter().all(hidden) {
                    failures.push(format!("seed {seed}, paper {paper}, {state:?}: {} is hidden\n{}", e.payee, told(&h, &l, event)));
                }
            }
        }
    }
    none_of(&failures);
}

// ---- how much is asked ----

fn held(l: &Ledger, n: usize) -> Option<Why> {
    l.why(&id_of(n, 0)).into_iter().find_map(|p| match p.0 {
        Place::Held(why) => Some(why),
        _ => None,
    })
}

/// He answers one question at a time from the truth, about the first held row not yet asked about
/// (its source is one question, which row is its payment another), app rows first. The questions asked, and the rows still held after them.
fn answers_until_nothing_is_held(h: &Household, input: &mut Input) -> (usize, usize) {
    let pairs = true_pairs(h);
    let mut order: Vec<usize> = (0..h.rows.len()).collect();
    order.sort_by_key(|&n| (h.rows[n].speaks.is_none(), n));
    let mut asked = std::collections::BTreeSet::new();
    loop {
        let l = ledger(input);
        let source = |n: usize| held(&l, n) == Some(Why::WhichSource);
        let next = order.iter().find(|&&n| held(&l, n).is_some() && !asked.contains(&(n, source(n))));
        let Some(&n) = next else {
            return (asked.len(), order.iter().filter(|&&n| held(&l, n).is_some()).count());
        };
        asked.insert((n, source(n)));
        answer(h, &l, &pairs, n, input);
    }
}

/// The answer from the truth about a held row.
fn answer(h: &Household, l: &Ledger, pairs: &[(usize, usize)], n: usize, input: &mut Input) {
    let r = &h.rows[n];
    let partner = pairs.iter().find(|p| p.0 == n || p.1 == n);
    match (held(l, n), partner) {
        (Some(Why::WhichSource), _) => input.answers.paid_from.push(links::PaidFrom {
            number: 500,
            about: Ok(account(r.account)),
            through: r.through.clone(),
            to: vec![account(CHECKING)],
            not_from: vec![],
        }),
        // Said once: a charge named in two answers gets neither.
        (_, Some(&(a, b))) if !input.answers.same.contains(&[id_of(a, 0), id_of(b, 0)]) => {
            input.answers.same.push([id_of(a, 0), id_of(b, 0)]);
        }
        // A bank row that is no payment of an app: "it is another payment".
        _ if r.speaks.is_none() => {
            for (m, other) in h.rows.iter().enumerate() {
                if other.speaks.is_some() && other.cents.abs() == r.cents.abs() {
                    input.answers.not_same.push([id_of(n, 0), id_of(m, 0)]);
                }
            }
        }
        // No paper shows its other side: it was paid another way.
        _ => input.answers.paid_from.push(links::PaidFrom {
            number: 501,
            about: Err(id_of(n, 0)),
            through: None,
            to: vec![],
            not_from: (0..7).map(account).collect(),
        }),
    }
}

/// One true pair for each text the app's payments have at a bank: what his first answers give.
fn first_answers(h: &Household, input: &mut Input) -> usize {
    let mut texts = std::collections::BTreeSet::new();
    for (a, b) in true_pairs(h) {
        let (app, bank) = (&h.rows[a], &h.rows[b]);
        let by = merchant::carrier(&bank.text).map(|c| c.as_str().to_owned());
        if app.speaks == Some(Speaks::Behind) && texts.insert((app.account, bank.account, by)) {
            input.answers.same.push([id_of(a, 0), id_of(b, 0)]);
        }
    }
    texts.len()
}

/// Holding everything would pass the tests above: what is held has a ceiling in each state.
#[test]
fn what_is_held_stays_under_its_ceiling() {
    for (state, ceiling) in STATES.into_iter().zip(CEILINGS) {
        let (mut rows, mut held_rows, mut questions, mut left) = (0, 0, 0, 0);
        for seed in 0..households() {
            let h = home(seed);
            let mut input = start(&h, state);
            let l = ledger(&input);
            rows += h.rows.len();
            held_rows += (0..h.rows.len()).filter(|&n| held(&l, n).is_some()).count();
            let (q, still) = answers_until_nothing_is_held(&h, &mut input);
            (questions, left) = (questions + q, left + still);
        }
        println!("FIGURES {state:?}: {rows} rows, {held_rows} held, {questions} questions, {left} left held");
        assert_eq!(left, 0, "{state:?}: a held row no answer frees");
        assert!(held_rows * 100 <= rows * ceiling, "{state:?}: {held_rows} of {rows} held, over {ceiling} in 100");
    }
}

/// The first hour of an owner with one bank account, two cards and one app, from the top of the
/// list of work, each answer from the truth.
#[test]
fn the_first_hour_walks_the_list_of_work() {
    let (mut sources, mut apps, mut routes, mut merchants, mut singles) = (0, 0, 0, 0, 0);
    let households = 50;
    for seed in 0..households {
        let mut h = home(seed);
        let own = [CHECKING, CARD_A, CARD_B, APP];
        h.rows.retain(|r| own.contains(&r.account));
        h.papers.retain(|p| own.contains(&p.account));
        for r in &mut h.rows {
            r.paper = h.papers.iter().position(|p| p.account == r.account && (p.first..=p.last).contains(&r.day)).expect("its paper");
        }
        let mut input = input(&h, 0);
        input.answers.own_tax_return = Some(false);
        let pairs = true_pairs(&h);
        let of = |t: &TransactionId| (0..h.rows.len()).find(|&n| id_of(n, 0) == *t).expect("a row");
        let (mut done, mut last) = (false, String::new());
        let mut asked = std::collections::BTreeSet::new();
        for _ in 0..1_000 {
            let l = ledger(&input);
            let todo = l.todo(2025);
            last = format!("{todo:?}");
            if let Some(source) = todo.sources.first() {
                sources += 1;
                let on = if source.through.as_deref() == Some(CARD_WORD) { CARD_A } else { CHECKING };
                let about = Ok(source.account.clone());
                let through = source.through.clone();
                input.answers.paid_from.push(links::PaidFrom { number: 500 + sources, about, through, to: vec![account(on)], not_from: vec![] });
            } else if let Some(asked) = todo.apps.first() {
                apps += 1;
                let [a, b] = asked.example.clone();
                let again = input.answers.same.contains(&[a.clone(), b.clone()]) || input.answers.not_same.contains(&[a.clone(), b.clone()]);
                let (first, second) = (h.rows[of(&a)].event, h.rows[of(&b)].event);
                assert!(!again, "seed {seed}: asked again: {}{}", told(&h, &l, first), told(&h, &l, second));
                if pairs.contains(&(of(&a), of(&b))) {
                    input.answers.same.push([a, b]);
                } else {
                    input.answers.not_same.push([a, b]);
                }
            } else if let Some(route) = todo.routes.first() {
                routes += 1;
                let n = of(&route.charges[0]);
                let to = match h.rows[n].text.as_str() {
                    CARD_TEXT => vec![account(CARD_A), account(CARD_B)],
                    APP_TEXT => vec![account(APP)],
                    _ => vec![],
                };
                if input.answers.rules.iter().any(|r| r.on == route.charges[0]) || to.is_empty() {
                    // It is no payment there: the pair he knows of, else none of these.
                    for t in &route.charges {
                        let n = of(t);
                        let known = pairs.iter().find(|p| p.0 == n || p.1 == n).map(|&(a, b)| [id_of(a, 0), id_of(b, 0)]);
                        match known.filter(|k| !input.answers.same.contains(k)) {
                            Some(pair) => input.answers.same.push(pair),
                            None => {
                                let others = (0..h.rows.len()).filter(|&m| h.rows[m].speaks.is_some());
                                input.answers.not_same.extend(others.map(|m| [t.clone(), id_of(m, 0)]));
                            }
                        }
                    }
                } else {
                    let number = 600 + routes;
                    let always = Always { used: AlwaysUse::Transfer(to), since: date((2025, 1, 1)) };
                    input.answers.rules.push(AlwaysRule { id: answer_id(number), number, on: route.charges[0].clone(), always });
                }
            } else if let Some(group) = todo.suggested.first().or(todo.groups.first()) {
                merchants += 1;
                for (t, money) in &group.charges {
                    let row = &h.rows[of(t)];
                    let real = h.events[row.event].meaning == Meaning::Real;
                    if money.cents().abs() < row.cents.abs() {
                        // A fee inside a transfer is filed as a part of its own.
                        let rest = Money::from_cents(input.rows[t].amount.cents() - money.cents());
                        file(&mut input, t, Some(Filing::Split(vec![(Use::Transfer, rest), (Use::Personal, *money)])));
                    } else {
                        file(&mut input, t, if real { cost() } else { filed(Use::Transfer) });
                    }
                }
            } else if let Some(t) = todo.held.iter().find(|t| !asked.contains(&(of(t), held(&l, of(t)) == Some(Why::WhichSource)))) {
                singles += 1;
                asked.insert((of(t), held(&l, of(t)) == Some(Why::WhichSource)));
                answer(&h, &l, &pairs, of(t), &mut input);
            } else {
                for t in &todo.held {
                    last = format!("held for good: {}", told(&h, &l, h.rows[of(t)].event));
                }
                done = todo.held.is_empty();
                break;
            }
        }
        assert!(done, "seed {seed}: the list does not come to an end: {last:.2500}");
    }
    let per = |n: u32| f64::from(n) / households as f64;
    println!(
        "FIRSTHOUR a household: {:.1} sources, {:.1} app questions, {:.1} routes, {:.1} merchants, {:.1} single",
        per(sources), per(apps), per(routes), per(merchants), per(singles)
    );
    assert!(apps <= 8 * households as u32 && singles <= 20 * households as u32, "asking too often is a fault");
}

/// The payments of a shop in the open pane stand newest first, those of one day by amount and then by id,
/// whatever the ids are: the ids are random, so a list in the order of the ids changed from run to run.
#[test]
fn the_payments_of_a_shop_stand_newest_first_whatever_their_ids() {
    let spots: [(Day, i64); 6] = [((2025, 7, 28), 12_500), ((2025, 6, 8), 9_900), ((2025, 5, 6), 8_800), ((2025, 5, 8), 8_866), ((2025, 7, 31), 13_427), ((2025, 7, 28), 7_000)];
    let expected = vec![((2025, 7, 31), 13_427), ((2025, 7, 28), 7_000), ((2025, 7, 28), 12_500), ((2025, 6, 8), 9_900), ((2025, 5, 8), 8_866), ((2025, 5, 6), 8_800)];
    for salt in 0..12u64 {
        let mut c = Case::new();
        for (n, (day, cents)) in spots.iter().enumerate() {
            let r = row(id_of(n + 500, salt), CHECK, *day, *cents, Kind::Paid, "SHOP ALDER");
            c.input.rows.insert(r.id.clone(), Arc::new(r));
        }
        let todo = ledger(&c.input).todo(2025);
        let group = todo.groups.iter().chain(&todo.suggested).find(|g| g.charges.len() == spots.len()).expect("the shop is one group");
        let got: Vec<(Day, i64)> = group
            .charges
            .iter()
            .map(|(t, money)| {
                let r = &c.input.rows[t];
                ((r.date.year, r.date.month, r.date.day), money.cents())
            })
            .collect();
        assert_eq!(got, expected, "salt {salt}");
    }
}

/// The list of Transactions comes from `rows`: payments of one day stand by amount, whatever the ids are.
#[test]
fn the_rows_of_a_year_stand_by_day_then_amount_whatever_their_ids() {
    let spots: [(Day, i64); 5] = [((2025, 6, 8), 9_900), ((2025, 6, 8), 1_200), ((2025, 5, 6), 8_800), ((2025, 6, 8), 5_000), ((2025, 5, 6), -300)];
    let mut first: Option<Vec<(Day, i64)>> = None;
    for salt in 0..12u64 {
        let mut c = Case::new();
        for (n, (day, cents)) in spots.iter().enumerate() {
            let r = row(id_of(n + 500, salt), CHECK, *day, *cents, Kind::Paid, "SHOP ALDER");
            c.input.rows.insert(r.id.clone(), Arc::new(r));
        }
        let l = ledger(&c.input);
        let got: Vec<(Day, i64)> = l.rows(2025).iter().map(|r| ((r.date.year, r.date.month, r.date.day), r.amount.cents())).collect();
        assert_eq!(got, vec![((2025, 5, 6), -300), ((2025, 5, 6), 8_800), ((2025, 6, 8), 1_200), ((2025, 6, 8), 5_000), ((2025, 6, 8), 9_900)], "salt {salt}");
        assert_eq!(*first.get_or_insert_with(|| got.clone()), got);
    }
}

#[test]
fn an_unknown_carrier_is_one_question_for_all_its_rows() {
    let mut c = Case::new();
    let mut rows = vec![];
    for (day, cents, text) in [(2, 5_000, "PAYPAL *SHOP ALDER"), (9, 6_000, "PAYPAL *SHOP BIRCH")] {
        let app = c.app_paid((2025, 6, day), cents);
        let bank = c.row(CHECK, (2025, 6, day + 1), cents, Kind::Paid, text);
        rows.push([app, bank]);
    }
    let todo = ledger(&c.input).todo(2025);
    assert_eq!((todo.apps.len(), todo.held.len(), todo.routes.len()), (1, 0, 0));
    // Both pairs are equally likely: the newer one is the example.
    assert_eq!((todo.apps[0].example.clone(), todo.apps[0].frees.len()), (rows[1].clone(), 4));
    assert_eq!(ledger(&c.input).carrier_words(&rows[0][1]).as_deref(), Some("PAYPAL"));
    // "Not the same": the next pair is the example.
    let mut no = c.input.clone();
    no.answers.not_same.push(rows[1].clone());
    assert_eq!(ledger(&no).todo(2025).apps[0].example, rows[0]);
    // Two rows of one cluster: the one he rules out is not put to him again.
    let near = c.row(CHECK, (2025, 6, 2), 5_000, Kind::Paid, "TRANSFER TO SAVINGS");
    let mut ruled = c.input.clone();
    ruled.answers.not_same.push([rows[0][0].clone(), near.clone()]);
    let asked = ledger(&ruled).todo(2025).apps;
    assert!(asked.iter().all(|a| a.example != [rows[0][0].clone(), near.clone()]));
    c.input.rows.remove(&near);
    c.input.answers.same.push(rows[0].clone());
    let l = ledger(&c.input);
    assert!(l.todo(2025).apps.is_empty());
    assert_eq!(places(&l, &rows[1][1]), vec![Place::Twin]);
}

/// Would fail if a bank row of January were freed by December's question although an app payment of
/// January may be it, or if one he has ruled out still held it back.
#[test]
fn a_bank_row_across_the_year_is_asked_with_the_app_row_of_its_own_year() {
    let mut c = Case::new();
    let december = c.app_paid((2024, 12, 30), 5_000);
    let bank = c.row(CHECK, (2025, 1, 2), 5_000, Kind::Paid, "PAYPAL *SHOP ALDER");
    let freed = |c: &Case, year: i32| -> Vec<TransactionId> { ledger(&c.input).asking(year).apps.into_iter().flat_map(|a| a.frees).collect() };
    let both = |mut a: Vec<TransactionId>| { a.sort(); a };
    assert_eq!(both(freed(&c, 2024)), both(vec![december.clone(), bank.clone()]));
    assert_eq!(freed(&c, 2025), []);
    let january = c.app_paid((2025, 1, 1), 5_000);
    assert_eq!(freed(&c, 2024), std::slice::from_ref(&december), "January asks about it");
    assert_eq!(both(freed(&c, 2025)), both(vec![january.clone(), bank.clone()]));
    // Ruled out; another bank row keeps the two in one cluster, which still names the pair.
    let second = c.row(CHECK, (2025, 1, 3), 5_000, Kind::Paid, "PAYPAL *SHOP BIRCH");
    c.input.answers.not_same.push([bank.clone(), january.clone()]);
    assert_eq!(both(freed(&c, 2024)), both(vec![december, bank]), "no app row of January is left for it");
    assert_eq!(both(freed(&c, 2025)), both(vec![january, second]));
    // What another year's list reads is what this year's list says.
    let l = ledger(&c.input);
    for year in [2024, 2025] {
        let (asking, todo) = (l.asking(year), l.todo(year));
        assert_eq!((asking.sources, asking.apps, asking.routes), (todo.sources, todo.apps, todo.routes));
    }
}

/// Would fail if two amounts were put to him as the example of an app's question.
#[test]
fn unequal_amounts_are_asked_singly() {
    let mut c = Case::new();
    c.input.answers.same.clear();
    let app = c.app_paid((2025, 6, 2), 5_000);
    let bank = c.row(CHECK, (2025, 6, 3), 4_800, Kind::Paid, "PAYPAL *SHOP ALDER");
    let todo = ledger(&c.input).todo(2025);
    assert!(todo.apps.is_empty());
    assert!(todo.held.contains(&app), "{bank:?} is offered with it");
}

// ---- by hand ----

const CHECK: usize = 0;
const PAYAPP: usize = 1;
const OTHER: usize = 2;
const LENDER: usize = 7;

struct Case {
    input: Input,
    rows: u64,
    answers: u32,
}

impl Case {
    /// Two accounts of his own for both uses, each with papers from May to July 2025.
    fn new() -> Case {
        let mut c = Case { input: Input::default(), rows: 0, answers: 10 };
        c.owner(CHECK, Whose::Own(UsedFor::Both), None);
        c.owner(PAYAPP, Whose::Own(UsedFor::Both), None);
        c.statement(CHECK, (2025, 5, 1), (2025, 7, 31));
        c.export(PAYAPP, (2025, 5, 1), (2025, 7, 31));
        c.input.endings.push(("1010".to_owned(), account(CHECK)));
        c.input.own_endings.push((account(CHECK), "1010".to_owned()));
        // He has once said which bank row was a payment of the app, in an earlier year.
        let app = c.app_paid((2024, 1, 5), 111);
        let bank = c.row(CHECK, (2024, 1, 6), 111, Kind::Paid, "PAYAPP PURCHASE");
        c.input.answers.same.push([app, bank]);
        c
    }
    fn owner(&mut self, on: usize, whose: Whose, since: Option<Day>) {
        self.answers += 1;
        self.input.answers.owned.push(owned(self.answers, on, whose, None, since));
    }
    fn statement(&mut self, on: usize, from: Day, to: Day) {
        let p = PaperDays { account: account(on), export: false, opening: Some(date(from)), first: date(from), last: date(to), balances: None };
        self.input.papers.push(p);
    }
    fn export(&mut self, on: usize, from: Day, to: Day) {
        let p = PaperDays { account: account(on), export: true, opening: None, first: date(from), last: date(to), balances: None };
        self.input.papers.push(p);
    }
    fn row(&mut self, on: usize, day: Day, cents: i64, kind: Kind, text: &str) -> TransactionId {
        self.rows += 1;
        let r = row(charge_id(1_000 + self.rows), on, day, cents, kind, text);
        let id = r.id.clone();
        self.input.rows.insert(id.clone(), Arc::new(r));
        id
    }
    fn shop(&mut self, day: Day, cents: i64) -> TransactionId {
        self.row(CHECK, day, cents, Kind::Paid, "SHOP ALDER")
    }
    /// A payment the app lists as paid from the checking account.
    fn app_paid(&mut self, day: Day, cents: i64) -> TransactionId {
        let t = self.row(PAYAPP, day, cents, Kind::Paid, "ANN ASH");
        edit(&mut self.input, &t, |r| {
            r.through = Some("Town Bank x-1010".to_owned());
            r.layout = "app-list".to_owned();
        });
        t
    }
    fn rule(&mut self, on: &TransactionId, used: AlwaysUse, since: Day) -> AnswerId {
        self.answers += 1;
        let id = answer_id(self.answers);
        let always = Always { used, since: date(since) };
        self.input.answers.rules.push(AlwaysRule { id: id.clone(), number: self.answers, on: on.clone(), always });
        id
    }
}

/// Two payments of 50.00 and 100.00 within days, each half from the app's balance under the text
/// he has taught: the part of the larger is as much as the whole of the smaller, and must not be
/// taken for it.
fn two_halves() -> (Case, [TransactionId; 4]) {
    let mut c = Case::new();
    let small = c.app_paid((2025, 6, 16), 5_000);
    let large = c.app_paid((2025, 6, 17), 10_000);
    let part = c.row(CHECK, (2025, 6, 24), 2_500, Kind::Paid, "PAYAPP PURCHASE");
    let whole = c.row(CHECK, (2025, 6, 19), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    (c, [small, large, part, whole])
}

fn is_held(l: &Ledger, t: &TransactionId) -> bool {
    places(l, t).iter().any(|p| matches!(p, Place::Held(_)))
}

/// What a careless owner counts of the four rows, and whether any is held.
fn counted_and_held(c: &Case, rows: &[TransactionId]) -> (i64, bool) {
    let mut input = c.input.clone();
    let l = careless(&mut input);
    (total(&l, 2025, &business()).1, rows.iter().any(|t| is_held(&l, t)))
}

#[test]
fn a_part_of_one_payment_is_not_the_whole_of_another() {
    let (mut c, rows) = two_halves();
    let [small, large, part, whole] = rows.clone();
    let l = ledger(&c.input);
    assert!(is_held(&l, &small), "the 50.00 is asked: {:?}", places(&l, &small));
    assert!(!places(&l, &whole).contains(&Place::Twin), "the 50.00 bank row is no twin of it");
    let (counted, held) = counted_and_held(&c, &rows);
    assert!(counted <= 15_000 && (counted == 15_000 || held), "{counted} counted for 150.00, held: {held}");
    // He says what is true: each part with its payment.
    c.input.answers.same.push([small.clone(), part.clone()]);
    c.input.answers.same.push([large.clone(), whole.clone()]);
    let l = ledger(&c.input);
    assert!(rows.iter().all(|t| !is_held(&l, t)));
    assert_eq!(counted_and_held(&c, &rows), (15_000, false));
    assert_eq!((places(&l, &part), places(&l, &whole)), (vec![Place::Twin], vec![Place::Twin]));
}

/// What the owner counts of some rows: the cents of their pieces placed as business.
fn counted_of(l: &Ledger, rows: &[TransactionId]) -> i64 {
    rows.iter().flat_map(|t| l.why(t)).filter(|p| p.0 == business()).map(|p| p.1.cents()).sum()
}

/// Payments of 200.00, 100.00 and 50.00, each half from the app's balance: the 200.00 is 19 days
/// from the bank row of 50.00, yet the 50.00 bank row is the part of the 100.00, whose 100.00 bank
/// row is the part of the 200.00. A careless owner must not count more than the 50.00 for the
/// smallest, unless a row of it is held.
#[test]
fn a_chain_of_halves_is_not_taken_for_whole_payments() {
    let mut c = Case::new();
    let apps = [c.app_paid((2025, 6, 1), 20_000), c.app_paid((2025, 6, 12), 10_000), c.app_paid((2025, 6, 18), 5_000)];
    let banks = [
        c.row(CHECK, (2025, 6, 9), 10_000, Kind::Paid, "PAYAPP PURCHASE"),
        c.row(CHECK, (2025, 6, 20), 5_000, Kind::Paid, "PAYAPP PURCHASE"),
        c.row(CHECK, (2025, 6, 26), 2_500, Kind::Paid, "PAYAPP PURCHASE"),
    ];
    let smallest = [apps[2].clone(), banks[1].clone(), banks[2].clone()];
    let mut input = c.input.clone();
    let l = careless(&mut input);
    let (counted, held) = (counted_of(&l, &smallest), smallest.iter().any(|t| is_held(&l, t)));
    assert!(counted <= 5_000 || held, "{counted} counted for 50.00, none of its rows held");
    // He says what is true.
    for (app, bank) in apps.iter().zip(&banks) {
        c.input.answers.same.push([app.clone(), bank.clone()]);
    }
    let mut input = c.input.clone();
    let l = careless(&mut input);
    assert_eq!(total(&l, 2025, &business()).1, 35_000);
    assert!(apps.iter().chain(&banks).all(|t| !is_held(&l, t)));
}

/// "It was paid another way" about the 100.00 is his word: no bank row is left for it to rival, the
/// 50.00 pair stands, and a careless owner who files the 25.00 row as a cost counts it (W2-filing.md
/// section 5). Before his word, both payments are held.
#[test]
fn a_false_word_about_the_larger_is_his_own_by_hand() {
    let (mut c, rows) = two_halves();
    let l = ledger(&c.input);
    assert!(is_held(&l, &rows[0]) && is_held(&l, &rows[1]));
    c.input.answers.paid_from.push(links::PaidFrom {
        number: 77,
        about: Err(rows[1].clone()),
        through: None,
        to: vec![],
        not_from: vec![account(CHECK)],
    });
    let l = ledger(&c.input);
    assert!(!is_held(&l, &rows[0]) && !is_held(&l, &rows[3]));
    assert_eq!(counted_and_held(&c, &rows), (17_500, false));
}

fn personal_rule() -> AlwaysUse {
    AlwaysUse::Personal(None)
}
fn business_rule(up_to: Option<i64>) -> AlwaysUse {
    AlwaysUse::Business(category(), up_to.map(money))
}

// ---- F10, rows 4, 5 and 6 ----

#[test]
fn the_apps_paper_that_comes_later() {
    let mut c = Case::new();
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    file(&mut c.input, &bank, cost());
    assert_eq!(total(&ledger(&c.input), 2025, &business()), (1, 5_000));
    let app = c.app_paid((2025, 6, 2), 5_000);
    let l = ledger(&c.input);
    assert_eq!((places(&l, &bank), places(&l, &app)), (vec![business()], vec![Place::Twin]));
    assert_eq!(total(&l, 2025, &business()), (1, 5_000));
    file(&mut c.input, &app, cost());
    let l = ledger(&c.input);
    assert_eq!((places(&l, &app), places(&l, &bank)), (vec![business()], vec![Place::Twin]));
    file(&mut c.input, &app, filed(Use::Personal));
    let l = ledger(&c.input);
    assert_eq!(places(&l, &app), vec![Place::Held(Why::FiledTwice)]);
    assert_eq!(places(&l, &bank), vec![Place::Twin]);
    assert_eq!(total(&l, 2025, &business()), (0, 0));
}

#[test]
fn a_transfer_filed_as_a_cost_is_held() {
    let mut c = Case::new();
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP TRANSFER");
    let app = c.row(PAYAPP, (2025, 6, 3), -5_000, Kind::Transfer, "Moved");
    c.rule(&bank, AlwaysUse::Transfer(vec![account(PAYAPP)]), (2025, 1, 1));
    file(&mut c.input, &bank, cost());
    let l = ledger(&c.input);
    assert_eq!(places(&l, &bank), vec![Place::Held(Why::FiledButMoved)]);
    assert_eq!(places(&l, &app), vec![Place::Moved]);
    // "It only moved".
    let mut moved = c.input.clone();
    file(&mut moved, &bank, filed(Use::Transfer));
    assert_eq!(places(&ledger(&moved), &bank), vec![Place::Moved]);
    // "It is another payment".
    c.input.answers.not_same.push([bank.clone(), app]);
    assert_eq!(total(&ledger(&c.input), 2025, &business()), (1, 5_000));
}

#[test]
fn charges_of_one_shop_have_one_number_and_a_check_has_none() {
    let mut c = Case::new();
    let [one, again] = [2, 9].map(|day| c.shop((2025, 6, day), 5_000));
    let other = c.row(CHECK, (2025, 6, 3), 5_000, Kind::Paid, "BIRCH HARDWARE");
    let check = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "CHECK 101");
    let l = ledger(&c.input);
    assert!(l.merchant(&one).is_some());
    assert_eq!(l.merchant(&one), l.merchant(&again));
    assert!(l.merchant(&other).is_some_and(|m| Some(m) != l.merchant(&one)));
    assert_eq!(l.merchant(&check), None);
    assert_eq!(l.merchant(&charge_id(9_999)), None, "no such charge");
}

#[test]
fn a_rule_for_the_bank_text_does_not_file_the_app_row() {
    let mut c = Case::new();
    let earlier = c.row(CHECK, (2025, 5, 10), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    let app = c.app_paid((2025, 6, 2), 5_000);
    let rule = c.rule(&earlier, business_rule(None), (2025, 1, 1));
    let l = ledger(&c.input);
    assert_eq!(places(&l, &earlier), vec![business()]);
    assert_eq!((places(&l, &app), places(&l, &bank)), (vec![Place::NotFiled], vec![Place::Twin]));
    assert_eq!(l.notes(&app), vec![Note::RuleOnTwin(rule)]);
}

#[test]
fn a_late_bank_row_is_held_or_missed() {
    let mut late = Case::new();
    let app = late.app_paid((2025, 6, 2), 5_000);
    let bank = late.row(CHECK, (2025, 6, 10), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    let l = ledger(&late.input);
    assert_eq!(places(&l, &app), vec![Place::Held(Why::WhichPayment)]);
    assert_eq!(places(&l, &bank), vec![Place::Held(Why::WhichPayment)]);

    let mut gone = Case::new();
    let app = gone.app_paid((2025, 6, 2), 5_000);
    let bank = gone.row(CHECK, (2025, 6, 22), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    let l = ledger(&gone.input);
    assert_eq!(places(&l, &app), vec![Place::Held(Why::NotShown(account(CHECK)))]);
    assert_eq!(places(&l, &bank), vec![Place::NotFiled]);
    // "It was paid another way".
    let other_way = links::PaidFrom { number: 99, about: Err(app.clone()), through: None, to: vec![], not_from: vec![account(CHECK)] };
    gone.input.answers.paid_from.push(other_way);
    assert_eq!(places(&ledger(&gone.input), &app), vec![Place::NotFiled]);
}

#[test]
fn a_filed_pending_payment_counts_once() {
    let mut c = Case::new();
    let app = c.app_paid((2025, 6, 2), 5_000);
    edit(&mut c.input, &app, |r| r.kind = Kind::Pending);
    assert_eq!(places(&ledger(&c.input), &app), vec![Place::NotFinal], "row 3");
    file(&mut c.input, &app, cost());
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    let l = ledger(&c.input);
    assert_eq!((places(&l, &app), places(&l, &bank)), (vec![business()], vec![Place::Twin]));
}

#[test]
fn the_rows_to_pick_where_a_paper_does_not_show_a_payment() {
    let mut c = Case::new();
    let app = c.app_paid((2025, 6, 2), 5_000);
    let same = c.row(CHECK, (2025, 6, 22), 5_000, Kind::Paid, "SHOP BIRCH");
    let near = c.row(CHECK, (2025, 6, 3), 1_200, Kind::Paid, "SHOP CEDAR");
    let far = c.row(CHECK, (2025, 6, 9), 1_300, Kind::Paid, "SHOP MAPLE");
    c.row(CHECK, (2025, 6, 25), 900, Kind::Paid, "SHOP ALDER");
    c.row(CHECK, (2025, 6, 4), 9_000, Kind::Paid, "SHOP ALDER");
    c.row(CHECK, (2025, 6, 4), -700, Kind::Paid, "SHOP ALDER");
    let l = ledger(&c.input);
    assert_eq!(places(&l, &app), vec![Place::Held(Why::NotShown(account(CHECK)))]);
    assert_eq!(l.not_shown_rows(&app), (vec![same], vec![near, far]));
    assert!(l.years().contains(&2025) && l.years().contains(&2024));
}

// ---- rows 1, 3, 7 and 11 ----

#[test]
fn what_the_model_holds_and_what_is_not_final() {
    let mut c = Case::new();
    let held = c.shop((2025, 6, 2), 1_000);
    file(&mut c.input, &held, cost());
    edit(&mut c.input, &held, |r| r.held = Some(Held::SourcesDisagree));
    let hold = c.row(CHECK, (2025, 6, 3), 700, Kind::Hold, "SHOP BIRCH");
    let plain = c.row(CHECK, (2025, 6, 4), 900, Kind::Paid, "SHOP CEDAR");
    let l = ledger(&c.input);
    assert_eq!(places(&l, &held), vec![Place::Held(Why::Model(Held::SourcesDisagree))], "row 1");
    assert_eq!(places(&l, &hold), vec![Place::NotFinal], "row 3");
    assert_eq!(l.why(&plain), vec![(Place::NotFiled, money(900), Step::Nothing)], "row 11");
}

#[test]
fn a_payment_alone_moved_and_a_refund_does_not() {
    let mut c = Case::new();
    let paid = c.row(PAYAPP, (2025, 6, 2), -5_000, Kind::Payment, "PAYMENT RECEIVED");
    let either = c.row(PAYAPP, (2025, 6, 12), -700, Kind::PaymentOrCredit, "RETURNED GOODS");
    let l = ledger(&c.input);
    assert_eq!((places(&l, &paid), places(&l, &either)), (vec![Place::Moved], vec![Place::NotFiled]), "row 7");
}

#[test]
fn a_fee_inside_a_transfer_is_a_piece() {
    let mut c = Case::new();
    let app = c.row(PAYAPP, (2025, 6, 3), 10_000, Kind::Transfer, "Moved");
    edit(&mut c.input, &app, |r| r.fee = Some(money(175)));
    let bank = c.row(CHECK, (2025, 6, 4), -9_825, Kind::Received, "PAYAPP TRANSFER");
    c.rule(&bank, AlwaysUse::Transfer(vec![account(PAYAPP)]), (2025, 1, 1));
    let l = ledger(&c.input);
    assert_eq!(places(&l, &app), vec![Place::Moved, Place::NotFiled]);
    assert_eq!(l.why(&app)[1].1, money(175));
}

// ---- row 9: "always" ----

#[test]
fn always_by_day_amount_and_direction() {
    let mut c = Case::new();
    let first = c.shop((2025, 6, 1), 1_000);
    let before = c.shop((2024, 12, 30), 1_000);
    let larger = c.shop((2025, 6, 5), 1_500);
    let too_large = c.shop((2025, 6, 9), 2_500);
    let refund = c.row(CHECK, (2025, 7, 2), -1_000, Kind::Credit, "SHOP ALDER");
    let deposit = c.row(CHECK, (2025, 7, 3), -9_000, Kind::Received, "SHOP ALDER");
    let rule = c.rule(&first, business_rule(Some(2_000)), (2025, 1, 1));
    let l = ledger(&c.input);
    for t in [&first, &larger, &refund] {
        assert_eq!(l.why(t)[0].0, business());
        assert_eq!(l.why(t)[0].2, Step::Always(rule.clone()));
    }
    for t in [&before, &too_large, &deposit] {
        assert_eq!(places(&l, t), vec![Place::NotFiled]);
    }
    assert_eq!(l.notes(&too_large), vec![Note::AboveLimit(rule)]);
}

#[test]
fn a_second_cardholders_card_needs_his_own_filings() {
    let mut c = Case::new();
    let plain = c.shop((2025, 6, 1), 1_000);
    let other: Vec<TransactionId> = (2..6).map(|d| c.shop((2025, 6, d), 1_000)).collect();
    for t in &other {
        edit(&mut c.input, t, |r| r.card = Some("8820".to_owned()));
    }
    c.rule(&plain, business_rule(None), (2025, 1, 1));
    assert_eq!(places(&ledger(&c.input), &other[3]), vec![Place::NotFiled], "the card has no answer");
    c.input.answers.owned.push(owned(80, CHECK, Whose::Own(UsedFor::Both), Some("8820"), None));
    for t in &other[..2] {
        file(&mut c.input, t, cost());
    }
    assert_eq!(places(&ledger(&c.input), &other[3]), vec![Place::NotFiled], "two of his own are not enough");
    file(&mut c.input, &other[2], cost());
    assert_eq!(places(&ledger(&c.input), &other[3]), vec![business()]);
}

#[test]
fn two_rules_of_one_day_that_differ_file_nothing() {
    let mut c = Case::new();
    let a = c.shop((2025, 6, 1), 1_000);
    let b = c.shop((2025, 6, 2), 1_000);
    let third = c.shop((2025, 6, 3), 1_000);
    let older = c.rule(&a, business_rule(None), (2025, 1, 1));
    let newer = c.rule(&b, personal_rule(), (2025, 1, 1));
    let l = ledger(&c.input);
    assert_eq!(places(&l, &third), vec![Place::NotFiled]);
    assert_eq!(l.notes(&third), vec![Note::RulesDiffer(older.clone(), newer.clone())]);
    // Undo of the newer: the older holds again.
    c.input.answers.rules.retain(|r| r.id != newer);
    assert_eq!(ledger(&c.input).why(&third)[0].2, Step::Always(older));
}

/// What is said before he removes a rule must be what happens once it is gone.
#[test]
fn the_rule_that_takes_over_is_the_one_that_files_once_this_one_is_gone() {
    let mut c = Case::new();
    let shops: Vec<TransactionId> = (1..6).map(|d| c.shop((2025, 6, d), 1_000)).collect();
    let elsewhere = c.row(CHECK, (2025, 6, 7), 1_000, Kind::Paid, "SHOP BIRCH");
    let first = c.rule(&shops[0], personal_rule(), (2023, 1, 1));
    let second = c.rule(&shops[1], business_rule(None), (2024, 1, 1));
    let third = c.rule(&shops[2], personal_rule(), (2025, 1, 1));
    let same_day = c.rule(&shops[3], business_rule(None), (2025, 1, 1));
    c.rule(&elsewhere, personal_rule(), (2024, 6, 1));
    let held = |c: &Case, id: &AnswerId| {
        let l = ledger(&c.input);
        let rule = c.input.answers.rules.iter().find(|r| r.id == *id).expect("the rule");
        let said = l.takes_over(rule).map(|r| r.id.clone());
        // The proof: the ledger without the rule.
        let mut without = c.input.clone();
        without.answers.rules.retain(|r| r.id != *id);
        let filed = match &ledger(&without).why(&shops[4])[0].2 {
            Step::Always(by) => Some(by.clone()),
            _ => None,
        };
        (said, filed)
    };
    assert_eq!(held(&c, &third), (Some(same_day.clone()), Some(same_day.clone())), "of the same day");
    c.input.answers.rules.retain(|r| r.id != same_day);
    assert_eq!(held(&c, &third), (Some(second.clone()), Some(second.clone())), "the latest before it");
    // Two of one day that differ file nothing.
    c.rule(&shops[3], personal_rule(), (2024, 1, 1));
    assert_eq!(held(&c, &third), (None, None), "two that differ");
    c.input.answers.rules.retain(|r| r.id == first);
    assert_eq!(held(&c, &first), (None, None), "none before it");
}

#[test]
fn always_names_every_year_it_would_file() {
    let mut c = Case::new();
    let a = c.shop((2023, 6, 1), 1_000);
    c.shop((2022, 6, 1), 5_000);
    c.shop((2025, 6, 2), 2_000);
    c.shop((2025, 7, 2), 3_000);
    let would = ledger(&c.input).would(&a, &Always { used: personal_rule(), since: date((2023, 1, 1)) });
    let found: Vec<(i32, u32, i64)> = would.into_iter().map(|(y, w)| (y, w.0, w.1.cents())).collect();
    assert_eq!(found, vec![(2023, 1, 1_000), (2025, 2, 5_000)]);
}

// ---- F13, rows 2 and 8 ----

#[test]
fn owners() {
    // No answer: nothing is filed by a rule.
    let mut c = Case::new();
    c.input.answers.owned.clear();
    let a = c.shop((2025, 6, 1), 1_000);
    let b = c.shop((2025, 6, 2), 1_000);
    c.rule(&a, personal_rule(), (2025, 1, 1));
    assert_eq!(places(&ledger(&c.input), &b), vec![Place::NotFiled]);

    // "Both", then "only personal" from 2026.
    let mut c = Case::new();
    c.owner(CHECK, Whose::Own(UsedFor::Personal), Some((2026, 1, 1)));
    let old = c.shop((2025, 6, 2), 1_000);
    let new = c.shop((2026, 1, 5), 1_000);
    let l = ledger(&c.input);
    assert_eq!((places(&l, &old), places(&l, &new)), (vec![Place::NotFiled], vec![Place::Personal]), "row 8");

    // A shop filed for the business elsewhere.
    let mut c = Case::new();
    c.owner(OTHER, Whose::Own(UsedFor::Personal), None);
    let elsewhere = c.shop((2025, 6, 1), 1_000);
    file(&mut c.input, &elsewhere, cost());
    let same = c.row(OTHER, (2025, 6, 2), 800, Kind::Paid, "SHOP ALDER");
    let never = c.row(OTHER, (2025, 6, 3), 900, Kind::Paid, "SHOP BIRCH");
    let l = ledger(&c.input);
    assert_eq!((places(&l, &same), places(&l, &never)), (vec![Place::NotFiled], vec![Place::Personal]), "row 8");
    assert_eq!(l.notes(&same), vec![Note::CardIsPersonal(category())]);

    // Another company's account.
    let party = PartyId::parse(&format!("https://github.com/TTTSNB/harvest/id/e/{:032x}", 9)).expect("an id");
    let mut c = Case::new();
    c.owner(CHECK, Whose::Other(party), None);
    let filed_one = c.shop((2025, 6, 1), 1_000);
    let open = c.shop((2025, 6, 2), 1_000);
    file(&mut c.input, &filed_one, cost());
    let l = ledger(&c.input);
    assert_eq!(places(&l, &filed_one), vec![Place::Held(Why::NotMine)], "row 2");
    assert_eq!(places(&l, &open), vec![Place::OtherBooks], "row 2");
}

#[test]
fn a_business_with_its_own_tax_return() {
    let mut c = Case::new();
    c.owner(CHECK, Whose::Business(UsedFor::Business), None);
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP TRANSFER");
    let app = c.row(PAYAPP, (2025, 6, 3), -5_000, Kind::Transfer, "Moved");
    c.rule(&bank, AlwaysUse::Transfer(vec![account(PAYAPP)]), (2025, 1, 1));
    c.input.answers.own_tax_return = Some(true);
    let l = ledger(&c.input);
    assert_eq!(places(&l, &bank), vec![Place::Held(Why::PayOrMoved)]);
    assert_eq!(places(&l, &app), vec![Place::Held(Why::PayOrMoved)]);
    let mut rent = c.input.clone();
    file(&mut rent, &bank, cost());
    let l = ledger(&rent);
    assert_eq!((places(&l, &bank), places(&l, &app)), (vec![business()], vec![Place::Moved]));
    c.input.answers.own_tax_return = Some(false);
    let year = ledger(&c.input).year(2025).expect("a year");
    assert_eq!(year.places.get(&Place::Moved), Some(&(2, money(0))));
    assert_eq!(year.you_and_business, money(5_000));
}

/// What taking back "the rental files its own tax return" does: a payment between the two books that
/// he filed as pay or a cost is held again, one he had not filed is no longer asked about as pay or
/// moved; "it goes on my own return" and no answer at all are alike.
#[test]
fn taking_back_the_tax_return_answer_moves_what_the_words_say() {
    let mut c = Case::new();
    c.owner(CHECK, Whose::Business(UsedFor::Business), None);
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP TRANSFER");
    let app = c.row(PAYAPP, (2025, 6, 3), -5_000, Kind::Transfer, "Moved");
    c.rule(&bank, AlwaysUse::Transfer(vec![account(PAYAPP)]), (2025, 1, 1));
    let at = |input: &Input| (places(&ledger(input), &bank), places(&ledger(input), &app));
    // Not filed: asked "pay or moved" under yes, and only moved without it.
    c.input.answers.own_tax_return = Some(true);
    assert_eq!(at(&c.input), (vec![Place::Held(Why::PayOrMoved)], vec![Place::Held(Why::PayOrMoved)]));
    let mut asked = c.input.clone();
    asked.answers.own_tax_return = None;
    let mut said_no = c.input.clone();
    said_no.answers.own_tax_return = Some(false);
    assert_eq!(at(&asked), at(&said_no), "no answer and no are alike");
    assert!(!matches!(at(&asked).0[0], Place::Held(Why::PayOrMoved)));
    // Filed as pay: it counts under yes, and is held again as "filed, but it is money moved" without.
    let mut rent = c.input.clone();
    file(&mut rent, &bank, cost());
    assert_eq!(at(&rent), (vec![business()], vec![Place::Moved]));
    rent.answers.own_tax_return = None;
    assert_eq!(places(&ledger(&rent), &bank), vec![Place::Held(Why::FiledButMoved)]);
    rent.answers.own_tax_return = Some(false);
    assert_eq!(places(&ledger(&rent), &bank), vec![Place::Held(Why::FiledButMoved)]);
}

// ---- F14 ----

#[test]
fn loans_and_splits() {
    let mut c = Case::new();
    c.statement(CHECK, (2025, 1, 1), (2025, 12, 31));
    let paid: Vec<TransactionId> = (1..=12).map(|m| c.row(CHECK, (2025, m, 4), 40_000, Kind::Paid, "LAKE LENDING LOAN")).collect();
    c.rule(&paid[0], AlwaysUse::Transfer(vec![account(LENDER)]), (2025, 1, 1));
    let l = ledger(&c.input);
    assert_eq!(total(&l, 2025, &Place::NotFiled), (12, 480_000));
    assert_eq!(l.year(2025).expect("a year").share, Some(0));

    let mut split = c.input.clone();
    let parts = vec![(Use::Business(category()), money(10_000)), (Use::Transfer, money(30_000))];
    edit(&mut split, &paid[0], |r| r.to = vec![(money(30_000), account(LENDER))]);
    file(&mut split, &paid[0], Some(Filing::Split(parts)));
    let l = ledger(&split);
    assert_eq!((total(&l, 2025, &business()), total(&l, 2025, &Place::Moved)), ((1, 10_000), (1, 30_000)));

    // The lender's paper is expected; then "there is none".
    c.statement(LENDER, (2024, 12, 1), (2024, 12, 31));
    assert_eq!(total(&ledger(&c.input), 2025, &Place::Waiting(account(LENDER))), (12, 480_000), "row 7");
    c.input.answers.no_paper.push(NoPaper { account: account(LENDER), from: date((2025, 1, 1)), to: None });
    assert_eq!(total(&ledger(&c.input), 2025, &Place::NotFiled), (12, 480_000));

    let halves = vec![(Use::Business(category()), money(20_000)), (Use::Personal, money(20_000))];
    for t in &paid {
        file(&mut c.input, t, Some(Filing::Split(halves.clone())));
    }
    let l = ledger(&c.input);
    assert_eq!(total(&l, 2025, &business()), (12, 240_000));
    assert_eq!(total(&l, 2025, &Place::Personal), (12, 240_000));
}

// ---- F15 ----

#[test]
fn a_new_year_is_empty_and_money_is_on_the_way() {
    let mut c = Case::new();
    c.statement(CHECK, (2025, 12, 1), (2026, 1, 31));
    c.export(PAYAPP, (2025, 12, 1), (2026, 1, 31));
    let bank = c.row(CHECK, (2025, 12, 30), 50_000, Kind::Paid, "PAYAPP TRANSFER");
    c.rule(&bank, AlwaysUse::Transfer(vec![account(PAYAPP)]), (2025, 1, 1));
    assert_eq!(ledger(&c.input).year(2026).expect("a year"), Year::default());
    let before = ledger(&c.input);
    c.row(PAYAPP, (2026, 1, 2), -50_000, Kind::Transfer, "Moved");
    let l = ledger(&c.input);
    assert!(before.differs(&l).iter().any(|x| x.year == 2025 && matches!(x.what, What::OnTheWay(..))));
    assert_eq!(l.year(2025).expect("a year").on_the_way, money(50_000));
    assert_eq!(total(&l, 2025, &business()), (0, 0));
    assert_eq!(total(&l, 2026, &business()), (0, 0));

    let mut c = Case::new();
    c.statement(CHECK, (2025, 12, 1), (2026, 1, 31));
    c.export(PAYAPP, (2025, 12, 1), (2026, 1, 31));
    let app = c.app_paid((2025, 12, 30), 5_000);
    c.row(CHECK, (2026, 1, 2), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    file(&mut c.input, &app, cost());
    let l = ledger(&c.input);
    assert_eq!(total(&l, 2025, &business()), (1, 5_000));
    assert_eq!((total(&l, 2026, &business()), total(&l, 2026, &Place::Twin)), ((0, 0), (1, 5_000)));
}

// ---- F17 ----

/// One account with a statement for the whole year and one filed row.
fn whole_year() -> (Case, TransactionId) {
    let mut c = Case { input: Input::default(), rows: 0, answers: 10 };
    c.owner(CHECK, Whose::Own(UsedFor::Both), None);
    c.statement(CHECK, (2025, 1, 1), (2025, 12, 31));
    let t = c.shop((2025, 6, 1), 1_000);
    file(&mut c.input, &t, cost());
    (c, t)
}

#[test]
fn complete() {
    let (c, _) = whole_year();
    let done = ledger(&c.input).complete(2025);
    assert!(done.papers && done.sorted && done.open.is_empty(), "{:?}", done.open);

    let early = Ledger::new(c.input.clone(), date((2025, 12, 1))).expect("a ledger").complete(2025);
    assert!(!early.papers && early.open.contains(&Open::NotOver));

    let (mut c, t) = whole_year();
    edit(&mut c.input, &t, |r| r.filing = None);
    let unsorted = ledger(&c.input).complete(2025);
    assert!(unsorted.papers && !unsorted.sorted);
    assert_eq!(unsorted.open, vec![Open::Place(Place::NotFiled)]);

    for (used, open) in [(UsedFor::Both, true), (UsedFor::Personal, false)] {
        let (mut c, _) = whole_year();
        c.owner(OTHER, Whose::Own(used), None);
        c.statement(OTHER, (2025, 1, 1), (2025, 1, 31));
        c.statement(OTHER, (2025, 3, 1), (2025, 12, 31));
        assert_eq!(ledger(&c.input).complete(2025).papers, !open);
    }

    let (mut c, _) = whole_year();
    c.statement(OTHER, (2025, 1, 1), (2025, 12, 31));
    let asked = ledger(&c.input).complete(2025);
    assert_eq!(asked.open, vec![Open::Whose(account(OTHER))]);

    let (mut c, _) = whole_year();
    let waiting = DocumentId::parse(&format!("https://github.com/TTTSNB/harvest/id/d/{:064x}", 3)).expect("an id");
    c.input.documents.push(waiting.clone());
    let done = ledger(&c.input).complete(2025);
    assert!(!done.papers);
    assert_eq!(done.open, vec![Open::Document(waiting)]);
}

// ---- the learned rule ----

/// Shops he filed as personal three times in 2024 and three times in 2025: each shop gives six
/// checked rows, none wrong.
fn filed_shops(c: &mut Case, shops: u32) {
    for n in 0..shops {
        let letter = |i: u32| char::from(b'A' + (i % 26) as u8);
        let name = format!("SHOP {}{}", letter(n / 26), letter(n));
        for (year, month) in [(2024, 6), (2025, 5)] {
            for day in [3, 10, 17] {
                let t = c.row(CHECK, (year, month, day), 5_000, Kind::Paid, &name);
                file(&mut c.input, &t, filed(Use::Personal));
            }
        }
    }
}

/// A case with that history and one charge of its first shop that he has not filed.
fn with_history(shops: u32) -> (Case, TransactionId) {
    let mut c = Case::new();
    filed_shops(&mut c, shops);
    let new = c.row(CHECK, (2025, 6, 20), 5_000, Kind::Paid, "SHOP AA");
    (c, new)
}

fn switch_on(input: &mut Input, since: Day) -> AnswerId {
    let id = answer_id(800);
    input.answers.files_from_history.push(FilesFromHistory { id: id.clone(), business: false, since: date(since) });
    input.learned_may_file = true;
    id
}

#[test]
fn a_passing_record_files_nothing_until_he_switches_it_on() {
    let (mut c, new) = with_history(40);
    let off = ledger(&c.input);
    assert_eq!(places(&off, &new), vec![Place::NotFiled]);
    let record = Record { rows: 240, wrong: 0, shops: 40, shops_wrong: 0 };
    assert_eq!((off.record(false), off.record(true)), (record, Record::default()));
    let start = switch_on(&mut c.input, (2025, 1, 1));
    let on = ledger(&c.input);
    assert_eq!(on.why(&new), vec![(Place::Personal, money(5_000), Step::Learned(start, 6))]);
    assert_eq!(on.learned(2025), vec![(new, money(5_000))]);
    // What it filed is no row he checked.
    assert_eq!(on.record(false), record);
}

#[test]
fn the_learned_rule_needs_its_record_its_limit_and_its_day() {
    let left = |shops: u32, certainty: u8, since: Day| {
        let (mut c, new) = with_history(shops);
        switch_on(&mut c.input, since);
        c.input.answers.certainty = certainty;
        places(&ledger(&c.input), &new)
    };
    assert_eq!(left(39, 90, (2025, 1, 1)), vec![Place::NotFiled]);
    assert_eq!(left(40, 100, (2025, 1, 1)), vec![Place::NotFiled]);
    assert_eq!(left(40, 90, (2025, 7, 1)), vec![Place::NotFiled]);
}

#[test]
fn nothing_is_filed_from_history_while_it_may_not_start() {
    let (mut c, new) = with_history(40);
    switch_on(&mut c.input, (2025, 1, 1));
    c.input.learned_may_file = false;
    let l = ledger(&c.input);
    assert_eq!((places(&l, &new), l.learned(2025)), (vec![Place::NotFiled], vec![]));
}

// ---- another's account ----

/// `OTHER` belongs to a company that is not his.
fn with_other() -> Case {
    let mut c = Case::new();
    let party = PartyId::parse(&format!("https://github.com/TTTSNB/harvest/id/e/{:032x}", 1)).expect("an id");
    c.owner(OTHER, Whose::Other(party), None);
    c.statement(OTHER, (2025, 5, 1), (2025, 7, 31));
    c.input.endings.push(("9999".to_owned(), account(OTHER)));
    c
}

/// His row stands as money he has to say something of.
fn asked(c: &Case, t: &TransactionId) {
    let l = ledger(&c.input);
    assert_eq!(places(&l, t), vec![Place::NotFiled]);
    assert!(matches!(l.notes(t)[..], [Note::OtherParty | Note::PerhapsOtherParty(_)]));
    let todo = l.todo(2025);
    let listed = todo.groups.iter().flat_map(|g| &g.charges).any(|x| x.0 == *t) || todo.held.contains(t);
    assert!(listed && !l.complete(2025).sorted);
}

/// An equal amount on another's account, with nothing printed or said, is "perhaps" only near.
#[test]
fn a_lone_transfer_is_doubted_only_by_an_equal_amount_a_few_days_off() {
    for (day, place, notes) in [(5, Place::NotFiled, vec![Note::PerhapsOtherParty(account(OTHER))]), (12, Place::Moved, vec![])] {
        let mut c = with_other();
        let load = c.row(PAYAPP, (2025, 6, 3), -8_000, Kind::Transfer, "Moved");
        c.row(OTHER, (2025, 6, day), 8_000, Kind::Paid, "SHOP ALDER");
        let l = ledger(&c.input);
        assert_eq!((places(&l, &load), l.notes(&load)), (vec![place], notes), "the {day}th");
    }
}

#[test]
fn a_load_from_anothers_account_is_asked_for() {
    let load = |c: &mut Case, text: &str| c.row(PAYAPP, (2025, 6, 3), -8_000, Kind::Transfer, text);
    // Its paper is there.
    let mut there = with_other();
    let app = load(&mut there, "Moved");
    let theirs = there.row(OTHER, (2025, 6, 4), 8_000, Kind::Paid, "PAYAPP TRANSFER");
    there.rule(&theirs, AlwaysUse::Transfer(vec![account(PAYAPP)]), (2025, 1, 1));
    asked(&there, &app);
    assert_eq!(places(&ledger(&there.input), &theirs), vec![Place::OtherBooks]);
    // It is only named.
    let mut named = with_other();
    let app_only = load(&mut named, "Added from x-9999");
    asked(&named, &app_only);
    assert_eq!(ledger(&named.input).notes(&app_only), vec![Note::OtherParty], "an ending names it");
    // He says the account is his: the money moved, and the change says so.
    let mut own = there.input.clone();
    own.answers.owned.push(owned(90, OTHER, Whose::Own(UsedFor::Both), None, None));
    let (before, after) = (ledger(&there.input), ledger(&own));
    assert_eq!(places(&after, &app), vec![Place::Moved]);
    let moved = |c: &Changed| matches!(&c.what, What::Place(Place::Moved, a, b) if a.0 == 0 && b.0 == 2);
    assert!(before.differs(&after).iter().any(moved));
}

#[test]
fn a_card_payment_from_anothers_account_is_asked_for() {
    let mut there = with_other();
    let paid = there.row(CHECK, (2025, 6, 5), -30_000, Kind::Payment, "PAYMENT RECEIVED");
    there.row(OTHER, (2025, 6, 6), 30_000, Kind::Paid, "CARDCO PAYMENT");
    asked(&there, &paid);
    let mut named = with_other();
    let only = named.row(CHECK, (2025, 6, 5), -30_000, Kind::Payment, "PAYMENT FROM x-9999");
    asked(&named, &only);
}

#[test]
fn a_payment_behind_the_app_from_anothers_account_counts_like_any_payment() {
    let through = |c: &mut Case| {
        let app = c.app_paid((2025, 6, 2), 5_000);
        edit(&mut c.input, &app, |r| r.through = Some("Town Bank x-9999".to_owned()));
        app
    };
    let mut there = with_other();
    let app = through(&mut there);
    let theirs = there.row(OTHER, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP PURCHASE");
    asked(&there, &app);
    assert_eq!(places(&ledger(&there.input), &theirs), vec![Place::OtherBooks]);
    let mut named = with_other();
    let only = through(&mut named);
    asked(&named, &only);
}

#[test]
fn anothers_row_takes_no_partner_from_his_own() {
    let mut c = with_other();
    let app = c.row(PAYAPP, (2025, 6, 3), -8_000, Kind::Transfer, "Moved");
    let bank = c.row(CHECK, (2025, 6, 4), 8_000, Kind::Paid, "PAYAPP TRANSFER");
    c.row(OTHER, (2025, 6, 4), 8_000, Kind::Paid, "PAYAPP TRANSFER");
    c.rule(&bank, AlwaysUse::Transfer(vec![account(PAYAPP)]), (2025, 1, 1));
    let l = ledger(&c.input);
    assert_eq!((places(&l, &app), places(&l, &bank), l.notes(&app)), (vec![Place::Moved], vec![Place::Moved], vec![]));
}

// ---- paid in part from the app's balance ----

#[test]
fn a_shop_of_the_same_amount_is_not_taken_for_a_payment_paid_in_part() {
    let mut c = Case::new();
    // Half from the balance, half from the bank; and a shop of the whole amount.
    let app = c.app_paid((2025, 6, 3), 2_500);
    let half = c.row(CHECK, (2025, 6, 3), 1_250, Kind::Paid, "PAYAPP PURCHASE");
    let shop = c.row(CHECK, (2025, 6, 6), 2_500, Kind::Paid, "SHOP BIRCH");
    let l = ledger(&c.input);
    assert_eq!(places(&l, &app), vec![Place::Held(Why::WhichPayment)]);
    assert_eq!(places(&l, &shop), vec![Place::Held(Why::WhichPayment)]);
    assert_eq!(places(&l, &half), vec![Place::NotFiled]);
}

/// Would fail if his word about one person he paid by Zelle spoke for everyone he pays by Zelle.
#[test]
fn a_payment_to_one_person_teaches_nothing_about_another() {
    let case = |text: &str| {
        let mut c = Case::new();
        let ed = c.app_paid((2025, 6, 2), 20_000);
        let bank = c.row(CHECK, (2025, 6, 2), 20_000, Kind::Paid, "ZELLE TO ED ELM");
        c.input.answers.same.push([ed, bank]);
        let list = c.app_paid((2025, 7, 1), 15_000);
        let near = c.row(CHECK, (2025, 7, 2), 15_000, Kind::Paid, text);
        c.row(CHECK, (2025, 7, 7), 15_000, Kind::Paid, "CHECK 1042");
        let l = ledger(&c.input);
        (places(&l, &list), places(&l, &near))
    };
    let which = vec![Place::Held(Why::WhichPayment)];
    assert_eq!(case("ZELLE TO CY CLOVER"), (which.clone(), which));
    assert_eq!(case("ZELLE TO ED ELM").1, vec![Place::Twin]);
}

// ---- row 8 asks what the shop usually is ----

#[test]
fn a_personal_card_does_not_file_a_shop_of_the_business_as_personal() {
    let mut c = Case::new();
    c.owner(OTHER, Whose::Own(UsedFor::Personal), None);
    let before = c.shop((2025, 5, 4), 4_000);
    file(&mut c.input, &before, cost());
    let new = c.row(OTHER, (2025, 6, 4), 4_500, Kind::Paid, "SHOP ALDER");
    let l = ledger(&c.input);
    assert_eq!((places(&l, &new), l.notes(&new)), (vec![Place::NotFiled], vec![Note::CardIsPersonal(category())]));
    // Filed both ways, the shop is not usually anything.
    let other = c.shop((2025, 5, 6), 4_000);
    file(&mut c.input, &other, filed(Use::Personal));
    let l = ledger(&c.input);
    assert_eq!((places(&l, &new), l.notes(&new)), (vec![Place::Personal], vec![]));
}

// ---- the list of work ----

#[test]
fn the_list_of_work_takes_the_money_first() {
    let mut c = Case::new();
    let paid = |c: &mut Case, day: u8, cents: i64, text: &str| c.row(CHECK, (2025, 6, day), cents, Kind::Paid, text);
    let alder = paid(&mut c, 2, 10_000, "SHOP ALDER");
    for (day, used) in [(3, Use::Business(category())), (4, Use::Personal)] {
        let t = paid(&mut c, day, 700, "SHOP BIRCH");
        file(&mut c.input, &t, filed(used));
    }
    // 300.00 over the two ways he filed it counts as 150.00.
    let birch = paid(&mut c, 5, 30_000, "SHOP BIRCH");
    let cedar = paid(&mut c, 6, 12_000, "SHOP CEDAR");
    for day in [7, 9] {
        let t = paid(&mut c, day, 700, "SHOP MAPLE");
        file(&mut c.input, &t, filed(Use::Personal));
    }
    let maple = paid(&mut c, 11, 90_000, "SHOP MAPLE");
    let check = paid(&mut c, 12, 2_000, "CHECK 101");
    let todo = ledger(&c.input).todo(2025);
    let of = |groups: &[Group]| groups.iter().map(|g| g.charges.clone()).collect::<Vec<_>>();
    assert_eq!(of(&todo.suggested), vec![vec![(maple, money(90_000))]]);
    assert_eq!(of(&todo.groups), vec![vec![(birch, money(30_000))], vec![(cedar, money(12_000))], vec![(alder, money(10_000))]]);
    assert_eq!(todo.suggested[0].suggestion, Suggestion::Usual { side: Side::Personal, times: 2 });
    assert_eq!(todo.checks, vec![check]);
    assert!(todo.own_return && todo.whose.is_empty() && todo.held.is_empty());
}

// ---- the list of work, each kind of question ----

#[test]
fn each_thing_not_known_has_its_own_question() {
    let mut c = Case::new();
    // An account and a card that nobody has said anything of.
    let stray = c.row(4, (2025, 6, 2), 1_000, Kind::Paid, "SHOP ALDER");
    let second = c.row(CHECK, (2025, 6, 3), 1_100, Kind::Purchase, "SHOP BIRCH");
    edit(&mut c.input, &second, |r| r.card = Some("4444".to_owned()));
    // An app payment through an account no paper names.
    let unsourced = c.app_paid((2025, 6, 5), 2_200);
    edit(&mut c.input, &unsourced, |r| r.through = Some("Nowhere Bank x-7777".to_owned()));
    // A row that names no one.
    let numbers = c.row(CHECK, (2025, 6, 20), 3_300, Kind::Paid, "12345");
    let todo = ledger(&c.input).todo(2025);
    assert_eq!(todo.whose, vec![(account(CHECK), Some("4444".to_owned())), (account(4), None)]);
    assert_eq!(todo.sources.len(), 1);
    assert_eq!((todo.sources[0].through.as_deref(), &todo.sources[0].charges), (Some("Nowhere Bank x-7777"), &vec![unsourced]));
    assert_eq!(todo.held, vec![numbers]);
    assert!(todo.groups.iter().any(|g| g.card.as_deref() == Some("4444")) && !todo.held.contains(&stray));
}

#[test]
fn a_bank_row_that_two_cards_fit_is_a_route() {
    let mut c = Case::new();
    for card in [4, 5] {
        c.owner(card, Whose::Own(UsedFor::Both), None);
        c.statement(card, (2025, 5, 1), (2025, 7, 31));
        c.row(card, (2025, 6, 3), -5_000, Kind::PaymentOrCredit, "PAYMENT THANK YOU");
    }
    let bank = c.row(CHECK, (2025, 6, 3), 5_000, Kind::Paid, "CARDCO PAYMENT");
    let todo = ledger(&c.input).todo(2025);
    assert_eq!(todo.routes.len(), 1);
    assert_eq!((&todo.routes[0].charges, &todo.routes[0].to), (&vec![bank], &vec![account(4), account(5)]));
    assert_eq!(todo.routes[0].account, account(CHECK));
}

#[test]
fn money_to_an_account_whose_paper_is_not_there_yet_is_on_the_way() {
    let mut c = Case::new();
    let bank = c.row(CHECK, (2025, 7, 30), 5_000, Kind::Paid, "PAYAPP TRANSFER");
    let before = ledger(&c.input);
    c.rule(&bank, AlwaysUse::Transfer(vec![account(PAYAPP)]), (2025, 1, 1));
    c.input.papers.retain(|p| p.account != account(PAYAPP));
    c.export(PAYAPP, (2025, 5, 1), (2025, 6, 30));
    let after = ledger(&c.input);
    assert_eq!(places(&after, &bank), vec![Place::Waiting(account(PAYAPP))]);
    let changed = before.differs(&after);
    // What is logged of a change or a year holds no amount but a place's count.
    for x in &changed {
        let text = format!("{x:?}");
        assert!(text.starts_with("Changed(") && (!text.contains("5000") || matches!(x.what, What::Place(..))), "{text}");
    }
    assert!(format!("{:?}", after.year(2025).expect("a year")).starts_with("Year("));
}

#[test]
fn a_rule_that_only_reaches_anothers_account_asks_what_the_money_was_for() {
    let mut c = with_other();
    let sent = c.row(CHECK, (2025, 6, 3), 5_000, Kind::Paid, "PAYAPP TRANSFER");
    c.rule(&sent, AlwaysUse::Transfer(vec![account(OTHER)]), (2025, 1, 1));
    asked(&c, &sent);
    // The same when his word, or a card of another's, names where an app payment was paid from.
    let mut c = with_other();
    let told = c.app_paid((2025, 6, 9), 700);
    edit(&mut c.input, &told, |r| r.through = Some("Nowhere Bank x-7777".to_owned()));
    c.input.answers.paid_from.push(links::PaidFrom {
        number: 60,
        about: Err(told.clone()),
        through: None,
        to: vec![account(OTHER)],
        not_from: vec![],
    });
    asked(&c, &told);
}

#[test]
fn a_shop_he_files_for_the_business_on_a_personal_account_is_not_filed() {
    let mut c = Case::new();
    let old = c.shop((2025, 5, 2), 1_000);
    c.rule(&old, business_rule(None), (2025, 1, 1));
    c.input.answers.owned.clear();
    c.owner(CHECK, Whose::Own(UsedFor::Personal), None);
    let shop = c.shop((2025, 6, 3), 2_000);
    let l = ledger(&c.input);
    assert_eq!((places(&l, &shop), l.notes(&shop)), (vec![Place::NotFiled], vec![Note::CardIsPersonal(category())]));
    // His own filings say the same as a rule.
    c.input.answers.rules.clear();
    file(&mut c.input, &old, cost());
    let l = ledger(&c.input);
    assert_eq!(l.notes(&shop), vec![Note::CardIsPersonal(category())]);
}

#[test]
fn always_set_aside_and_a_row_he_sent_back() {
    let mut c = Case::new();
    let shop = c.shop((2025, 6, 3), 2_000);
    c.rule(&shop, AlwaysUse::SetAside(None), (2025, 1, 1));
    assert_eq!(places(&ledger(&c.input), &shop), vec![Place::SetAside]);
    edit(&mut c.input, &shop, |r| r.sent_back = true);
    assert_eq!(places(&ledger(&c.input), &shop), vec![Place::NotFiled]);
}

#[test]
fn an_answer_about_a_charge_that_is_gone_is_told() {
    let mut c = Case::new();
    assert!(ledger(&c.input).stale().is_empty());
    c.input.stale.push((answer_id(5), charge_id(9)));
    assert_eq!(ledger(&c.input).stale(), [(answer_id(5), charge_id(9))]);
}


/// Would fail if money out and in that are not sorted were netted, or a business piece stood in
/// another headline figure than that of its category's kind.
#[test]
fn the_headline_figures_keep_the_kinds_and_the_directions_apart() {
    let category = |n: u32| CategoryId::parse(&format!("https://github.com/TTTSNB/harvest/id/c/{n:032x}")).expect("an id");
    let kind_of = |c: &CategoryId| match c {
        c if *c == category(1) => CategoryKind::Income,
        c if *c == category(2) => CategoryKind::Expense,
        _ => CategoryKind::NotCounted,
    };
    let mut input = Input::default();
    input.answers.owned = vec![owned(1, 0, Whose::Own(UsedFor::Both), None, None)];
    let amounts = [(1, -9_000), (1, 1_000), (2, 5_000), (2, -500), (3, 700), (3, -300), (0, 10_000), (0, -10_000)];
    for (n, (filed_in, cents)) in amounts.into_iter().enumerate() {
        let mut r = row(charge_id(n as u64 + 1), 0, (2025, 6, 1 + n as u8), cents, Kind::Paid, "SHOP ALDER");
        r.filing = (filed_in > 0).then(|| Filing::Whole(Use::Business(category(filed_in))));
        input.rows.insert(r.id.clone(), Arc::new(r));
    }
    let totals = ledger(&input).totals(2025, kind_of).expect("totals");
    assert_eq!((totals.income, totals.expenses), (money(8_000), money(4_500)));
    let apart = |o: OutIn| (o.count, o.out, o.into);
    assert_eq!(apart(totals.own_only), (2, money(700), money(300)));
    assert_eq!(apart(totals.open), (2, money(10_000), money(10_000)));
    assert_eq!(ledger(&input).totals(2024, kind_of).expect("totals").open.count, 0);
}

// ---- what "Both" and "Only personal" do to what he filed already ----

/// What he filed himself stays where he put it under either answer, and an answer of "only
/// personal" files nothing again. But with it the papers of the account are no longer asked for,
/// whatever he filed for the business on it: a business payment on a missing paper then stands
/// in the figures with the year reading "all papers are here".
#[test]
fn only_personal_leaves_what_he_filed_but_stops_asking_for_the_papers_of_the_account() {
    let run = |used: UsedFor| {
        let mut c = Case::new();
        c.owner(OTHER, Whose::Own(used), None);
        c.statement(OTHER, (2025, 6, 1), (2025, 6, 30));
        // A business payment of March, a month no paper of this account covers.
        let business_filed = c.row(OTHER, (2025, 3, 5), 4_000, Kind::Paid, "SHOP ALDER");
        file(&mut c.input, &business_filed, cost());
        let personal_filed = c.row(OTHER, (2025, 6, 5), 1_000, Kind::Paid, "SHOP BIRCH");
        file(&mut c.input, &personal_filed, filed(Use::Personal));
        let unfiled = c.row(OTHER, (2025, 6, 8), 2_000, Kind::Paid, "SHOP CEDAR");
        let l = ledger(&c.input);
        let done = l.complete(2025);
        let this = account(OTHER);
        let missing = done.open.iter().any(|o| matches!(o, Open::Missing(harvest_core::file::days::Missing::Days(a, ..) | harvest_core::file::days::Missing::Break(a, ..)) if *a == this));
        (
            [places(&l, &business_filed), places(&l, &personal_filed), places(&l, &unfiled)],
            total(&l, 2025, &business()),
            missing,
        )
    };
    let (both, business_total, asked_for_papers) = run(UsedFor::Both);
    assert_eq!(both, [vec![business()], vec![Place::Personal], vec![Place::NotFiled]]);
    assert_eq!((business_total, asked_for_papers), ((1, 4_000), true));
    let (only, business_total, asked_for_papers) = run(UsedFor::Personal);
    // What he filed stands; what he did not file is now personal by itself.
    assert_eq!(only, [vec![business()], vec![Place::Personal], vec![Place::Personal]]);
    assert_eq!(business_total, (1, 4_000), "his business payment still counts");
    assert!(!asked_for_papers, "but the March paper of the account is no longer asked for");
}
