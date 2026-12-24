//! C1 and F20 for the filing answers: what the page is told, written by the real types to the file
//! the page is tested with. `HARVEST_WRITE_CONTRACT=1` rewrites it.
use super::*;
use std::{fs, path::Path};

fn text(t: &str) -> String { t.to_owned() }

fn shown(n: u8) -> Shown {
    Shown {
        id: format!("urn:harvest:txn/{n}"),
        date: text("2025-03-04"),
        amount: text("12.50"),
        account: text("urn:harvest:account/1"),
        text: Some(text("INVENTED SHOP")),
    }
}

fn category_place() -> PlaceRef {
    PlaceRef { kind: "business", id: Some(text("urn:harvest:category/1")), name: Some(text("Supplies")), why: None }
}

fn change(year: i32) -> Change {
    let sum = |count, amount| Sum { count, amount: text(amount) };
    Change { year, place: category_place(), before: sum(3, "1210.00"), after: sum(4, "1250.00") }
}

fn item(code: Code) -> Item {
    Item { account: Some(text("urn:harvest:account/1")), charges: vec![shown(1)], ..Item::new(code) }
}

fn samples() -> serde_json::Value {
    let year = YearView {
        year: 2025,
        places: vec![
            PlaceSum { place: category_place(), count: 3, amount: text("1210.00") },
            PlaceSum {
                place: PlaceRef { kind: "held", id: Some(text("urn:harvest:account/1")), name: Some(text("Card 4417")), why: Some("not_shown") },
                count: 1,
                amount: text("50.00"),
            },
            PlaceSum { place: PlaceRef { kind: "not_filed", ..PlaceRef::default() }, count: 2, amount: text("-3.10") },
        ],
        you_and_business: text("500.00"),
        on_the_way: text("0.00"),
        share: Some(72),
        papers: false,
        sorted: false,
        open: vec![OpenRef {
            kind: "days",
            account: Some(text("urn:harvest:account/1")),
            from: Some(text("2025-08-01")),
            to: Some(text("2025-08-31")),
            ..OpenRef::default()
        }],
        categories: vec![CategoryRef { id: text("urn:harvest:category/1"), name: text("Supplies"), kind: "expense" }],
        accounts: vec![AccountRef {
            id: text("urn:harvest:account/1"),
            name: Some(text("Card 4417")),
            ending: Some(text("4417")),
            layout: Some(text("two-date-card")),
        }],
    };
    let suggestion = Suggest { kind: "usual", used: Some("business"), category: Some(text("urn:harvest:category/1")), times: Some(3), ways: vec![] };
    let mixed = Suggest { kind: "mixed", used: None, category: None, times: None, ways: vec![WayRef { used: "personal", category: None, times: 5 }] };
    let todo = TodoView {
        year: 2025,
        first: vec![
            item(Code::WhoseAccount),
            Item { ending: Some(text("8820")), ..item(Code::WhoseCard) },
            Item::new(Code::OwnReturn),
            Item { ending: Some(text("5678")), ..item(Code::WhichSource) },
            Item { accounts: vec![text("urn:harvest:account/2")], ..item(Code::Route) },
        ],
        suggested: vec![GroupView { charges: vec![shown(1)], card: None, suggestion: suggestion.clone() }],
        groups: vec![GroupView { charges: vec![shown(2)], card: Some(text("8820")), suggestion: mixed }],
        then: vec![
            item(Code::PayOrMoved),
            Item { others: vec![shown(2)], ..item(Code::WhichPayment) },
            Item { others: vec![shown(2)], ..item(Code::FiledTwice) },
            item(Code::FiledButMoved),
            item(Code::NotMine),
            item(Code::NotShown),
            item(Code::WaitingPaper),
            item(Code::NoPaper),
            Item { rules: vec![text("urn:harvest:answer/1"), text("urn:harvest:answer/2")], ..item(Code::RulesDiffer) },
            item(Code::Payee),
            item(Code::Held),
        ],
        also_changed: vec![Told {
            code: Code::AlsoChanged,
            document: text("urn:harvest:document/01"),
            click: None,
            changes: vec![change(2024)],
        }],
    };
    let transactions = vec![TxView {
        charge: shown(1),
        card: None,
        payee: Some(text("Invented Person")),
        pieces: vec![Piece {
            place: category_place(),
            amount: text("12.50"),
            step: "always",
            partner: None,
            answer: Some(text("urn:harvest:answer/1")),
            times: None,
        }],
        notes: vec![NoteRef { kind: "above_limit", rules: vec![text("urn:harvest:answer/1")], category: None }],
        suggestion,
        offers_always: true,
    }];
    let coverage = Coverage {
        year: 2025,
        accounts: vec![Months { account: text("urn:harvest:account/1"), months: vec!["covered", "part", "gap", "not_expected", "later"] }],
        missing: vec![OpenRef {
            kind: "break",
            account: Some(text("urn:harvest:account/1")),
            from: Some(text("2025-03-20")),
            to: Some(text("2025-04-22")),
            ..OpenRef::default()
        }],
        list_ends: vec![ListEnd { code: Code::ListEnds, account: text("urn:harvest:account/1"), day: text("2025-12-20") }],
        said: vec![
            Said { code: Code::NoMorePapers, account: text("urn:harvest:account/1"), from: text("2025-01-01"), to: Some(text("2025-01-31")) },
            Said { code: Code::Closed, account: text("urn:harvest:account/2"), from: text("2025-06-01"), to: None },
        ],
    };
    let rules = vec![RuleView {
        answer: text("urn:harvest:answer/1"),
        charge: text("urn:harvest:txn/1"),
        text: Some(text("INVENTED SHOP")),
        used: "business",
        category: Some(text("urn:harvest:category/1")),
        up_to: Some(text("25.00")),
        since: text("2025-01-01"),
        to: vec![],
        filed: vec![YearSum { year: 2025, count: 14, amount: text("612.40") }],
        otherwise: 1,
    }];
    let would = Would {
        years: vec![YearSum { year: 2025, count: 14, amount: text("612.40") }],
        offered: true,
        same_shop: vec![Item { account: None, others: vec![shown(2)], ..item(Code::SameShop) }],
    };
    let done = vec![
        Done::Stored { click: Some(text("urn:harvest:click/1")), changed: vec![change(2025)], id: None },
        Done::Stored { click: None, changed: vec![], id: Some(text("urn:harvest:category/1")) },
        Done::Also { code: Code::AlsoChanges, changes: vec![change(2024)], seen: text("0123456789abcdef") },
        Done::Refused { code: Code::SplitZero, charge: Some(text("urn:harvest:txn/1")) },
    ];
    let why = [
        Code::NotThere, Code::NameTaken, Code::NotEqual, Code::SameOne, Code::TwoPayments, Code::DaysReversed, Code::ReasonNeeded, Code::SplitSum,
        Code::OutOfRange, Code::NotOffered, Code::RuleThere, Code::NotStored, Code::WrongState, Code::DiskFull, Code::Io,
    ];
    let empty: Read<YearView> = Read::Code { code: Code::EmptyYear };
    serde_json::json!({
        "year": year, "todo": todo, "transactions": transactions, "coverage": coverage, "rules": rules, "would": would,
        "done": done, "refused": why.map(refused), "empty": empty,
    })
}

#[test]
fn c1_f20_the_filing_contract_is_what_the_real_types_serialise_with_each_code_once() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract/filing.json");
    let made = serde_json::to_string_pretty(&samples()).expect("serialises") + "\n";
    for part in ["/Users", "C:", "\\\\", "Error"] {
        assert!(!made.contains(part), "the contract holds {part}");
    }
    // Every code of the enum, once: the source is the list.
    let body = include_str!("mod.rs").split("pub enum Code {").nth(1).and_then(|rest| rest.split("\n}").next()).expect("the enum");
    let lines = body.lines().map(|l| l.split("//").next().unwrap_or_default());
    let names = lines.flat_map(|l| l.split(',')).map(str::trim).filter(|n| !n.is_empty());
    for name in names {
        let snake: String = name
            .char_indices()
            .flat_map(|(at, c)| (c.is_ascii_uppercase() && at > 0).then_some('_').into_iter().chain([c.to_ascii_lowercase()]))
            .collect();
        assert_eq!(made.matches(&format!("\"code\": \"{snake}\"")).count(), 1, "{snake}");
    }
    if std::env::var_os("HARVEST_WRITE_CONTRACT").is_some_and(|v| v == "1") {
        fs::write(&path, &made).expect("writes the contract");
    }
    assert_eq!(fs::read_to_string(&path).unwrap_or_default(), made, "filing.json differs from what the real types serialise");
}

#[test]
fn f20_of_the_words_for_an_account_only_an_ending_leaves() {
    // Would fail if the word itself, or a run longer than an ending, went to the page.
    assert_eq!(ending_of("Invented Bank x-123456789012 XX5678").as_deref(), Some("5678"));
    assert_eq!(ending_of("Invented Bank 123456789012"), None);
    assert_eq!(ending_of("Visa Debit"), None);
}
