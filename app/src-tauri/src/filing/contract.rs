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
        filed: None,
        notes: Vec::new(),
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
        open_sum: OutIn { count: 3, out: text("46.90"), into: text("3.10") },
        income: text("2400.00"),
        expenses: text("1210.00"),
        exported: Some(text("2026-02-20")),
        own_only: OutIn { count: 1, out: text("8.00"), into: text("0.00") },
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
    let halves = FiledAs {
        used: "split",
        category: None,
        parts: vec![FiledPart { used: "personal", category: None, amount: text("6.25") }],
    };
    let business = FiledAs { used: "business", category: Some(text("urn:harvest:category/1")), parts: vec![] };
    let todo = TodoView {
        year: 2025,
        app_names: vec![AppName {
            code: Code::AppName,
            app: text("urn:harvest:account/2"),
            account: text("urn:harvest:account/1"),
            carrier: text("PAYAPP"),
            example: vec![shown(1), shown(2)],
            pairs: vec![[shown(1), shown(2)]],
            frees: 14,
        }],
        first: vec![
            Item { per_year: vec![YearCount { year: 2024, count: 1_188 }, YearCount { year: 2025, count: 1_204 }], ..item(Code::WhoseAccount) },
            Item { ending: Some(text("8820")), per_year: vec![YearCount { year: 2025, count: 31 }], ..item(Code::WhoseCard) },
            Item::new(Code::OwnReturn),
            Item { ending: Some(text("5678")), ..item(Code::WhichSource) },
            Item { accounts: vec![text("urn:harvest:account/2")], pairs: vec![vec![shown(1), shown(2)]], ..item(Code::Route) },
        ],
        suggested: vec![GroupView { charges: vec![shown(1)], card: None, suggestion: suggestion.clone() }],
        groups: vec![GroupView {
            // The other party is named by the payment's own words: no `code`, no account.
            charges: vec![Shown { notes: vec![NoteRef { kind: "other_party", rules: vec![], category: None, code: None, account: None }], ..shown(2) }],
            card: Some(text("8820")),
            suggestion: mixed,
        }],
        then: vec![
            item(Code::PayOrMoved),
            Item { others: vec![shown(2)], ..item(Code::WhichPayment) },
            Item {
                charges: vec![Shown { filed: Some(business), ..shown(1) }],
                others: vec![Shown { filed: Some(halves), ..shown(2) }],
                ..item(Code::FiledTwice)
            },
            item(Code::FiledButMoved),
            item(Code::NotMine),
            Item { parts: vec![shown(3)], by_rule: true, ..item(Code::NotShown) },
            item(Code::WaitingPaper),
            item(Code::NoPaper),
            Item { rules: vec![text("urn:harvest:answer/1"), text("urn:harvest:answer/2")], ..item(Code::RulesDiffer) },
            item(Code::Payee),
            Item { why: Some("split_differs"), ..item(Code::Held) },
            item(Code::NoName),
            Item { document: Some(text("urn:harvest:document/01")), ..item(Code::FileQuestion) },
            Item { year: Some(2024), others: vec![shown(2)], ..item(Code::WaitingAnswer) },
        ],
        also_changed: vec![
            Told {
                code: Code::AlsoChanged,
                why: Cause::File,
                document: Some(text("urn:harvest:document/01")),
                click: None,
                changes: vec![change(2024)],
                because: None,
                moved: None,
            },
            Told {
                code: Code::AlsoChanged,
                why: Cause::Workbook,
                document: Some(text("urn:harvest:document/02")),
                click: Some(text("urn:harvest:click/2")),
                changes: vec![change(2022)],
                because: None,
                moved: Some(Moved { year: 2022, count: 4, charges: vec![text("urn:harvest:txn/1")] }),
            },
            Told {
                code: Code::AlsoChanged,
                why: Cause::Account,
                document: None,
                click: None,
                changes: vec![change(2025)],
                because: Some(Because { account: text("urn:harvest:account/1"), other: text("urn:harvest:account/2"), count: 12 }),
                moved: None,
            },
        ],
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
        notes: vec![
            NoteRef { kind: "above_limit", rules: vec![text("urn:harvest:answer/1")], category: None, code: None, account: None },
            NoteRef {
                kind: "other_party",
                rules: vec![],
                category: None,
                code: Some(Code::OtherPartyPerhaps),
                account: Some(text("urn:harvest:account/2")),
            },
        ],
        suggestion,
        offers_always: true,
    }];
    let on_page = |page, r#box| Some(At::Page { page, r#box });
    let detail = DetailView {
        tx: TxView { notes: vec![], ..transactions[0].clone() },
        printed: Printed { amount: text("12.50"), date: Some(text("2025-03-04")) },
        files: vec![
            OnFile {
                document: text("urn:harvest:document/01"),
                name: text("march.pdf"),
                there: true,
                pages: Some(3),
                whole: on_page(2, [3600, 20_000, 57_000, 21_000]),
                amount: text("12.50"),
                amount_at: on_page(2, [52_000, 20_000, 57_000, 21_000]),
                date: Some(text("2025-03-04")),
                date_at: on_page(2, [3600, 20_000, 7200, 21_000]),
                read: Some(86_400),
            },
            OnFile {
                document: text("urn:harvest:document/02"),
                name: text("list.csv"),
                there: false,
                pages: None,
                whole: Some(At::Cell { row: 88, column: 1 }),
                amount: text("12.50"),
                amount_at: Some(At::Cell { row: 88, column: 3 }),
                date: None,
                date_at: None,
                read: Some(172_800),
            },
        ],
        history: vec![
            Answered {
                answer: text("urn:harvest:answer/2"),
                kind: "amount",
                at: Some(259_200),
                reason: Some(text("misread")),
                filed: None,
                amount: Some(text("12.50")),
                date: None,
                other: None,
                gone: None,
                holds: true,
            },
            Answered {
                answer: text("urn:harvest:answer/1"),
                kind: "filed",
                at: Some(216_000),
                reason: None,
                filed: Some(FiledAs { used: "personal", category: None, parts: vec![] }),
                amount: None,
                date: None,
                other: None,
                gone: Some(Some(230_400)),
                holds: false,
            },
            Answered {
                answer: text("urn:harvest:answer/3"),
                kind: "same_money",
                at: Some(172_800),
                reason: None,
                filed: None,
                amount: None,
                date: Some(text("2025-03-05")),
                other: Some(shown(2)),
                gone: None,
                holds: true,
            },
        ],
    };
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
    let rule = RuleView {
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
        then: Some(Then { used: "business", category: Some(text("urn:harvest:category/2")), since: text("2024-01-01"), to: vec![], up_to: Some("40.00".to_owned()) }),
    };
    // The earlier rule of the same shop, which takes over once the later one is removed.
    let earlier = RuleView {
        answer: text("urn:harvest:answer/2"),
        since: text("2024-01-01"),
        category: Some(text("urn:harvest:category/2")),
        filed: vec![],
        otherwise: 0,
        then: None,
        ..rule.clone()
    };
    let rules = vec![rule, earlier];
    let would = Would {
        years: vec![YearSum { year: 2025, count: 14, amount: text("612.40") }],
        offered: true,
        same_shop: vec![Item { account: None, others: vec![shown(2)], ..item(Code::SameShop) }],
        replaces: Some(Replaced { used: "business", category: Some(text("urn:harvest:category/1")) }),
    };
    let done = vec![
        Done::Stored { click: Some(text("urn:harvest:click/1")), changed: vec![change(2025)], id: None },
        Done::Stored { click: None, changed: vec![], id: Some(text("urn:harvest:category/1")) },
        Done::Also {
            code: Code::AlsoChanges,
            changes: vec![
                change(2024),
                // What a change of a category's kind moves.
                Change {
                    year: 2024,
                    place: PlaceRef { kind: "expenses", ..PlaceRef::default() },
                    before: Sum { count: 0, amount: text("0.00") },
                    after: Sum { count: 0, amount: text("1210.00") },
                },
            ],
            seen: text("0123456789abcdef"),
        },
        Done::Refused { code: Code::SplitZero, charge: Some(text("urn:harvest:txn/1")) },
        Done::Two {
            code: Code::TwoOfAYear,
            only_in: vec![OnlyIn { document: text("urn:harvest:document/02"), year: 2021, rows: 0 }, OnlyIn { document: text("urn:harvest:document/03"), year: 2021, rows: 17 }],
        },
    ];
    let why = [
        Code::NotThere, Code::NameTaken, Code::NotEqual, Code::SameOne, Code::TwoPayments, Code::DaysReversed, Code::ReasonNeeded, Code::SplitSum,
        Code::OutOfRange, Code::NotOffered, Code::RuleThere, Code::NotStored, Code::WrongState, Code::DiskFull, Code::Io,
        Code::NameBlank, Code::NameLong, Code::PayeeLong, Code::ReasonLong, Code::NotOnePayment, Code::SuggestionChanged, Code::YearOutOfRange, Code::ReadingBooks,
        Code::NotPossible, Code::Fault, Code::Updating, Code::CountedElsewhere, Code::ZeroAmount, Code::Turned, Code::DayNotPossible,
    ];
    // One answer of every kind, in the shape the core sends it (`the_answers_of_the_contract_have_the_shapes_the_core_sends`).
    let click = |n: u8| Some(format!("urn:harvest:click/{n}"));
    let one = |n: u8, kind: &'static str| SaidView { answer: format!("urn:harvest:answer/{n}"), kind, click: click(n), ..SaidView::default() };
    let pair = |n: u8, kind: &'static str| SaidView { charges: vec![shown(1), Shown { account: text("urn:harvest:account/2"), ..shown(2) }], ..one(n, kind) };
    let said = vec![
        SaidView {
            account: Some(text("urn:harvest:account/1")),
            card: Some(text("8820")),
            choice: Some("other"),
            name: Some(text("Invented Holdings")),
            from: Some(text("2025-01-01")),
            per_year: vec![YearCount { year: 2025, count: 31 }],
            ..one(1, "owner")
        },
        SaidView { account: Some(text("urn:harvest:account/1")), choice: Some("business"), per_year: vec![YearCount { year: 2025, count: 212 }], ..one(2, "owner") },
        SaidView { choice: Some("yes"), ..one(3, "own_return") },
        SaidView { choice: Some("no"), ..one(4, "own_return") },
        // For the whole app: it names the app's account, and no payment.
        SaidView { account: Some(text("urn:harvest:account/2")), to: vec![text("urn:harvest:account/1")], ..one(5, "paid_from") },
        // For one payment: it names that payment, and no account.
        SaidView { charges: vec![shown(1)], to: vec![text("urn:harvest:account/1")], ..one(6, "paid_from") },
        pair(7, "same_money"),
        pair(8, "not_same"),
        pair(9, "join"),
        pair(10, "not_joined"),
        SaidView { account: Some(text("urn:harvest:account/1")), from: Some(text("2025-07-01")), until: Some(text("2025-07-31")), ..one(11, "no_statement") },
        SaidView { account: Some(text("urn:harvest:account/1")), from: Some(text("2025-09-21")), ..one(12, "no_statement") },
        // A rule: the payment it was made on.
        SaidView { charges: vec![shown(1)], ..one(13, "rule") },
    ];
    let past = PastView {
        reading: 1,
        books: vec![
            BookLine {
                document: text("urn:harvest:document/02"),
                name: text("costs 2021.xlsx"),
                added: 172_800,
                year: None,
                proposed: Some(2021),
                dates_say: Some(2020),
                proposed_from: Some("name"),
                rows: 300,
                not_used: vec![
                    NotUsed { sheet: text("Overview"), why: "summary" },
                    NotUsed { sheet: text("Totals"), why: "no_totals" },
                    NotUsed { sheet: text("Blank"), why: "no_amounts" },
                    NotUsed { sheet: text("Old"), why: "hidden" },
                ],
                in_use: false,
                not_mine: false,
            },
            BookLine {
                document: text("urn:harvest:document/03"),
                name: text("costs 2020.xlsx"),
                added: 259_200,
                year: Some(2020),
                proposed: None,
                dates_say: None,
                proposed_from: None,
                rows: 0,
                not_used: vec![],
                in_use: true,
                not_mine: false,
            },
            BookLine {
                document: text("urn:harvest:document/04"),
                name: text("notes.xlsx"),
                added: 345_600,
                year: None,
                proposed: None,
                dates_say: None,
                proposed_from: None,
                rows: 0,
                not_used: vec![],
                in_use: false,
                not_mine: true,
            },
        ],
        headings: vec![
            HeadingLine {
                heading: text("POTTERY"),
                name: text("Pottery"),
                years: vec![2020, 2021],
                rows: 300,
                shops: vec![text("Cedar Clay Supply"), text("Moon Tea")],
                proposed: Some(Proposal::Category { category: text("urn:harvest:category/1") }),
                said: None,
            },
            HeadingLine {
                heading: text("MATERIALS"),
                name: text("Materials"),
                years: vec![2020],
                rows: 40,
                shops: vec![],
                proposed: Some(Proposal::As { r#as: text("POTTERY") }),
                said: None,
            },
            HeadingLine {
                heading: text("STUDIORENT"),
                name: text("Studio rent"),
                years: vec![2021],
                rows: 12,
                shops: vec![text("Old Landlord")],
                proposed: Some(Proposal::New { new: text("Studio rent") }),
                said: None,
            },
            HeadingLine { heading: text("KILNFEES"), name: text("Kiln fees"), years: vec![2021], rows: 3, shops: vec![], proposed: None, said: None },
            // What he has answered follows the questions.
            HeadingLine {
                heading: text("FARES"),
                name: text("Fares"),
                years: vec![2020],
                rows: 5,
                shops: vec![text("Bus")],
                proposed: None,
                said: Some(HeadingSays::NoCost { no_cost: true }),
            },
            HeadingLine {
                heading: text("RENT"),
                name: text("Rent"),
                years: vec![],
                rows: 0,
                shops: vec![],
                proposed: None,
                said: Some(HeadingSays::Category { category: text("urn:harvest:category/1") }),
            },
        ],
        again: vec![Again { year: 2024, count: 2 }],
    };
    let past_year = Some(AgainYear { year: 2024, charges: vec![text("urn:harvest:txn/1"), text("urn:harvest:txn/2")], changes: vec![change(2024)], seen: text("0123456789abcdef") });
    let empty: Read<YearView> = Read::Code { code: Code::EmptyYear };
    serde_json::json!({
        "year": year, "todo": todo, "transactions": transactions, "coverage": coverage, "rules": rules, "would": would,
        "done": done, "refused": why.map(refused), "empty": empty, "answers": said, "years": [2024, 2025], "detail": detail,
        "certainty": Certainty { at_least: 90, may_start: false }, "past": past, "past_year": past_year,
    })
}

#[test]
fn c1_f20_the_filing_contract_is_what_the_real_types_serialise_with_each_code_once() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract/filing.json");
    let made = serde_json::to_string_pretty(&samples()).expect("serialises") + "\n";
    for part in ["/Users", "C:", "\\\\", "Error"] {
        assert!(!made.contains(part), "the contract holds {part}");
    }
    // Every code of the enum: the source is the list.
    let body = include_str!("mod.rs").split("pub enum Code {").nth(1).and_then(|rest| rest.split("\n}").next()).expect("the enum");
    let lines = body.lines().map(|l| l.split("//").next().unwrap_or_default());
    let names = lines.flat_map(|l| l.split(',')).map(str::trim).filter(|n| !n.is_empty());
    for name in names {
        let snake: String = name
            .char_indices()
            .flat_map(|(at, c)| (c.is_ascii_uppercase() && at > 0).then_some('_').into_iter().chain([c.to_ascii_lowercase()]))
            .collect();
        // A line of what also changed is there once for each cause the app sends.
        let times = if snake == "also_changed" { 3 } else { 1 };
        assert_eq!(made.matches(&format!("\"code\": \"{snake}\"")).count(), times, "{snake}");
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

/// The other direction: what the page sends, as `sent.test.ts` holds it to the page's own calls.
/// A name the page spells otherwise is lost in reading it, so it is not written back.
#[test]
fn c1_what_the_page_sends_is_what_the_commands_read() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract/filing_sent.json");
    let samples: Vec<serde_json::Value> = serde_json::from_str(&fs::read_to_string(path).expect("the samples")).expect("json");
    let mut names = std::collections::BTreeSet::new();
    for sample in &samples {
        let back = match serde_json::from_value::<Call>(sample.clone()) {
            Ok(call) => {
                let sorted = sample["args"].get("on").is_some();
                assert_eq!(call.clone().asked().1.is_some(), sorted, "{sample}");
                serde_json::to_value(call)
            }
            Err(_) => serde_json::to_value(serde_json::from_value::<Look>(sample.clone()).unwrap_or_else(|e| panic!("{sample}: {e}"))),
        };
        assert_eq!(&back.expect("writes"), sample);
        names.insert(sample["cmd"].as_str().expect("a name").to_owned());
    }
    let all = "accept always answers category category_kind certainty choose_books correct coverage detail file join no_statement not_same own own_return paid_from past past_year rename rules \
        same_money say_again set_certainty set_headings split take_back that_payment todo transactions would year years";
    assert_eq!(names.iter().map(String::as_str).collect::<Vec<_>>(), all.split_whitespace().collect::<Vec<_>>());
}
