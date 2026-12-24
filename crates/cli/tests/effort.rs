//! The effort figures, on a list and answers written by hand and by the generator (F19).
use harvest_cli::effort::{count, read, BadLine, Charge, Figures, Filed, Group, Line, List, Way};
use harvest_core::read::Date;
use harvest_synth::household::{household, Meaning, LABELS};

fn charge(day: u8, cents: i64, text: &str) -> Charge {
    Charge { day: Date { year: 2025, month: 3, day }, cents, account: "Checking".to_owned(), text: text.to_owned() }
}

fn way(filed: Filed, category: &str) -> Way {
    Way { filed, category: category.to_owned() }
}

fn group(charges: &[Charge]) -> Group {
    Group { charges: charges.to_vec(), usual: None }
}

const FILE: &str = "2025-03-01\t5000\tChecking\tALDER\tbusiness\tSupplies\n\
2025-03-02\t3000\tChecking\tALDER\tpersonal\t\n\
2025-03-03\t1500\tChecking\tBIRCH\tbusiness\tRepairs\n\
2025-03-04\t-10000\tChecking\tMOVE\tmoved\t\n\
2025-03-05\t500\tChecking\tCEDAR\tnot-again\t\n\
2025-03-06\t100\tChecking\tNOBODY\tpersonal\t\n\
2024-03-06\t100\tChecking\tOLD\tpersonal\t\n";

fn alder() -> Group {
    group(&[charge(1, 5_000, "ALDER"), charge(2, 3_000, "ALDER")])
}

#[test]
fn the_file_is_read_line_by_line() {
    let lines = read(FILE).unwrap();
    assert_eq!(lines.len(), 7);
    assert_eq!(lines[3], Line { charge: charge(4, -10_000, "MOVE"), way: way(Filed::Moved, "") });
    let windows = format!("\u{feff}{}", FILE.replace('\n', "\r\n"));
    assert_eq!(read(&windows), Ok(lines));
    for bad in [
        "2025-3-01\t1\ta\tb\tpersonal\t",
        "2025-13-01\t1\ta\tb\tpersonal\t",
        "2025-03-01\t1.50\ta\tb\tpersonal\t",
        "2025-03-01\t1\ta\tb\tmine\t",
        "2025-03-01\t1\ta\tb\tpersonal",
    ] {
        let text = format!("{}{bad}\n", FILE);
        assert_eq!(read(&text), Err(BadLine(8)), "{bad}");
    }
    assert_eq!(BadLine(8).to_string(), "line 8 of the answers file is not in its form");
}

#[test]
fn a_group_filed_two_ways_is_two_decisions_and_it_stops_at_90() {
    // 200.00 to sort, of which 100.00 moved. MOVE first: 100.00 leaves the share, 0 of 100.00.
    // ALDER: 50.00, then 30.00: 80%. BIRCH: 95%, and CEDAR is not asked.
    let list = List {
        questions: vec![],
        groups: vec![
            group(&[charge(4, -10_000, "MOVE")]),
            alder(),
            group(&[charge(3, 1_500, "BIRCH")]),
            group(&[charge(5, 500, "CEDAR")]),
        ],
    };
    let figures = count(&list, &read(FILE).unwrap(), 2025);
    let wanted = Figures { decisions: 4, clicks: 4, after: [95, 95, 95], held: 0, answers_for_held: 0, without_charge: 1 };
    assert_eq!(figures, wanted);
}

#[test]
fn the_accepted_list_is_one_click_and_a_decision_for_each_merchant() {
    // BIRCH and CEDAR are accepted at once: 20.00 of 100.00. The suggestion for ALDER is wrong for
    // one of its two charges, so ALDER is filed by hand: 70%, then 100%.
    let usual = |charges: Group, filed, category| Group { usual: Some(way(filed, category)), ..charges };
    let list = List {
        questions: vec![3, 0],
        groups: vec![
            usual(alder(), Filed::Business, "Supplies"),
            usual(group(&[charge(3, 1_500, "BIRCH")]), Filed::Business, "Repairs"),
            usual(group(&[charge(5, 500, "CEDAR")]), Filed::NotAgain, ""),
        ],
    };
    let figures = count(&list, &read(FILE).unwrap(), 2025);
    // Two questions, the list, two ways of ALDER. MOVE and NOBODY have no charge.
    let wanted = Figures { decisions: 6, clicks: 5, after: [100, 100, 100], held: 3, answers_for_held: 1, without_charge: 2 };
    assert_eq!(figures, wanted);
}

#[test]
fn the_share_is_told_after_10_25_and_50() {
    // 60 charges of 1.00, each its own merchant: 54 decisions sort 90%.
    let charges: Vec<Charge> = (0..60).map(|i| charge(1, 100, &format!("SHOP {i}"))).collect();
    let lines: Vec<Line> =
        charges.iter().map(|c| Line { charge: c.clone(), way: way(Filed::Personal, "") }).collect();
    let list = List { questions: vec![], groups: charges.chunks(1).map(group).collect() };
    let figures = count(&list, &lines, 2025);
    assert_eq!((figures.decisions, figures.clicks), (54, 54));
    assert_eq!(figures.after, [16, 41, 83]);
}

#[test]
fn a_charge_without_a_row_stays_unsorted() {
    let list = List { questions: vec![], groups: vec![group(&[charge(9, 100, "UNKNOWN")])] };
    let figures = count(&list, &[], 2025);
    assert_eq!(figures, Figures::default());
}

#[test]
fn the_file_of_a_household_is_read_and_the_output_says_only_counts() {
    let h = household(11, 2025, 3, 1);
    let lines = read(&h.answers_file()).unwrap();
    assert_eq!(lines.len(), h.rows.len());
    // Each row is a charge, and each its own group, in the order of the generator.
    let charges: Vec<Charge> = h
        .rows
        .iter()
        .map(|r| Charge {
            day: Date { year: r.day.0, month: r.day.1, day: r.day.2 },
            cents: r.cents,
            account: LABELS[r.account].to_owned(),
            text: r.text.clone(),
        })
        .collect();
    let list = List { questions: vec![2], groups: charges.chunks(1).map(group).collect() };
    // From the truth: moved money leaves the share; the rest is sorted row by row.
    let mut total: i64 = h.rows.iter().map(|r| r.cents.abs()).sum();
    let (mut sorted, mut decisions) = (0i64, 1);
    for r in &h.rows {
        if sorted * 100 >= total * 90 {
            break;
        }
        match h.events[r.event].meaning {
            Meaning::Real => sorted += r.cents.abs(),
            Meaning::Moved | Meaning::Own => total -= r.cents.abs(),
        }
        decisions += 1;
    }
    let figures = count(&list, &lines, 2025);
    assert_eq!((figures.decisions, figures.clicks, figures.held), (decisions, decisions, 2));
    assert_eq!(figures.without_charge, 0);
    let fewer = List { questions: vec![], groups: charges[1..].chunks(1).map(group).collect() };
    assert_eq!(count(&fewer, &lines, 2025).without_charge, 1);

    let out = figures.report();
    let names: Vec<&str> = out.lines().filter_map(|l| l.split(' ').next()).collect();
    assert_eq!(
        names,
        [
            "decisions",
            "clicks",
            "share-after-10",
            "share-after-25",
            "share-after-50",
            "held",
            "answers-for-held",
            "rows-without-a-charge",
        ]
    );
    assert!(out.lines().all(|l| l.split(' ').nth(1).is_some_and(|n| n.parse::<u32>().is_ok())));
}
