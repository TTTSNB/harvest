//! F6, Part A: `settle` and `cover` on 12,000 charges. Release build, started by hand.
use harvest_core::{
    file::{
        days::{cover, PaperDays},
        links::{settle, Charge, Relation, Said},
    },
    model::ids::{AccountId, TransactionId},
    money::Money,
    read::{Date, Kind},
};
use harvest_synth::household::{household, Day, Speaks, Type, CARD_TEXT, ENDINGS};
use std::time::{Duration, Instant};

fn account(n: usize) -> AccountId {
    AccountId::parse(&format!("https://github.com/TTTSNB/harvest/id/a/{n:032x}")).unwrap()
}

fn date((year, month, day): Day) -> Date {
    Date { year, month, day }
}

#[test]
#[ignore = "a timing: run in release"]
fn settle_and_cover_within_budget() {
    // Four years, busy enough for 12,000 charges.
    let h = (1..).map(|scale| household(1, 2022, 48, scale)).find(|h| h.rows.len() >= 12_000).unwrap();
    let charges: Vec<Charge> = h
        .rows
        .iter()
        .enumerate()
        .map(|(n, r)| Charge {
            id: TransactionId::parse(&format!("https://github.com/TTTSNB/harvest/id/t/{n:032x}")).unwrap(),
            account: account(r.account),
            day: Some(date(r.day)),
            printed: Money::from_cents(r.cents),
            fee: r.fee.map(Money::from_cents),
            kind: match r.kind {
                Type::Paid => Kind::Paid,
                Type::Received => Kind::Received,
                Type::Purchase => Kind::Purchase,
                Type::Payment => Kind::Payment,
                Type::Credit => Kind::Credit,
                Type::Transfer => Kind::Transfer,
            },
            speaks: r.speaks.map(|s| match s {
                Speaks::Load => Relation::Load,
                Speaks::Card => Relation::Card,
                Speaks::Behind => Relation::Behind,
            }),
            through: r.through.clone(),
            merchant: (r.text == CARD_TEXT).then_some(0),
            digits: vec![],
            filed: None,
            held: false,
            reference: r.reference.clone(),
        })
        .collect();
    let papers: Vec<PaperDays> = h
        .papers
        .iter()
        .map(|p| PaperDays {
            account: account(p.account),
            export: p.export,
            opening: p.opening.map(date),
            first: date(p.first),
            last: date(p.last),
            balances: p.balances.map(|b| b.map(Money::from_cents)),
        })
        .collect();
    let said = Said {
        endings: ENDINGS.iter().enumerate().filter_map(|(n, e)| e.map(|e| (e.to_owned(), account(n)))).collect(),
        routes: [(0, vec![account(1), account(2)])].into(),
        ..Said::default()
    };
    let mut times: Vec<Duration> = (0..20)
        .map(|_| {
            let start = Instant::now();
            let covered = cover(&papers, &[], &[], Date { year: 2026, month: 3, day: 1 });
            let links = settle(&charges, &said, &covered);
            let took = start.elapsed();
            assert!(!links.is_empty());
            took
        })
        .collect();
    times.sort();
    println!("{} charges: 95th percentile {:?}", charges.len(), times[18]);
    assert!(times[18] <= Duration::from_millis(15), "{:?}", times[18]);
}
