//! W3-screens task 5 (A7) on invented records: how sure HARVEST must be before it files by itself.
//! In this version it files nothing by itself, so the setting is only stored and shown.
use super::{
    tests::{category, charge, code, file, june, shop, used, NOW},
    *,
};
use harvest_core::file::ledger::Books;

fn set(books: &mut Books, at_least: u8) -> Done { change(books, &Ask::Certainty { at_least }, Some(2025), None, NOW) }

fn click_of(done: Done) -> String {
    match done {
        Done::Stored { click: Some(click), .. } => click,
        other => panic!("{other:?}"),
    }
}

fn june_with_history() -> crate::intake::fixture::Home {
    june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS"), shop(1_300, (2025, 6, 9), "PRAIRIE GAS"), shop(700, (2025, 6, 3), "COPPER MARKET")])
}

/// Would fail if the setting did not start at 90, or HARVEST said it may file from history.
#[test]
fn it_is_ninety_at_first_and_harvest_may_not_start() {
    june_with_history().look(|books| {
        assert_eq!(certainty(books), Certainty { at_least: 90, may_start: false });
        assert_eq!(serde_json::to_value(certainty(books)).expect("json"), serde_json::json!({ "at_least": 90, "may_start": false }));
    });
}

/// Would fail if one choice of the four were not kept, 100 did not read as "never", or any choice
/// let a payment be filed from history: the ledger has nothing learned whatever he chooses.
#[test]
fn each_choice_is_kept_and_none_files_anything() {
    june_with_history().look(|books| {
        let supplies = category(books, "Supplies");
        let account = books.ledger().rows(2025)[0].account.as_str().to_owned();
        let own = Owns { account, card: None, choice: "both".to_owned(), name: None };
        assert_eq!(code(&change(books, &Ask::Own { accounts: vec![own] }, Some(2025), None, NOW)), None);
        // His own history: a shop filed many times the same way is what "learned" would use.
        assert_eq!(code(&change(books, &file(&charge(books, 1_250), used("business", Some(&supplies))), Some(2025), None, NOW)), None);
        let open = |books: &Books| books.ledger().rows(2025).iter().filter(|r| r.filing.is_none()).count();
        let before = open(books);
        for at_least in [95, 99, 100, 90] {
            click_of(set(books, at_least));
            assert_eq!(certainty(books).at_least, at_least);
            assert_eq!(books.ledger().answers().certainty, at_least);
            assert!(books.ledger().learned(2025).is_empty(), "{at_least}: nothing is filed from history");
            assert_eq!(open(books), before, "{at_least}");
        }
    });
}

/// Would fail if a number between the choices, or beyond them, were stored.
#[test]
fn a_number_that_is_not_one_of_the_four_is_refused() {
    june_with_history().look(|books| {
        click_of(set(books, 95));
        let records = books.records().len();
        for wrong in [0, 1, 89, 91, 94, 96, 98, 101, 255] {
            assert_eq!(code(&set(books, wrong)), Some(Code::NotPossible), "{wrong}");
        }
        assert_eq!((books.records().len(), certainty(books).at_least), (records, 95), "nothing is stored");
    });
}

/// Would fail if two settings stood side by side (the suggest module reads one), or an undo took
/// back more or less than its click.
#[test]
fn there_is_one_setting_and_one_click_undoes_one_change() {
    june_with_history().look(|books| {
        let first = click_of(set(books, 95));
        let second = click_of(set(books, 100));
        assert_eq!(certainty(books).at_least, 100);
        // The newer takes the place of the older, and it is no line of "What you told HARVEST".
        assert_eq!(books.ledger().answers().certainty, 100);
        assert!(answers(books).expect("answers").iter().all(|s| s.kind != "certainty"));
        click_of(change(books, &Ask::Undo { click: second }, Some(2025), None, NOW));
        assert_eq!(certainty(books).at_least, 95);
        click_of(change(books, &Ask::Undo { click: first }, Some(2025), None, NOW));
        assert_eq!(certainty(books).at_least, 90);
    });
}

/// Would fail if the setting went another way than every click: it names its year as the others do,
/// a begun year is asked about before it is stored (D24) wherever a figure of it would move, and
/// the read command is no changing one. Nothing moves yet, so the begun year is told nothing.
#[test]
fn the_setting_goes_the_way_of_every_click() {
    june_with_history().look(|books| {
        // 2025 is begun; he is sorting another year.
        let filed = file(&charge(books, 700), used("personal", None));
        assert_eq!(code(&change(books, &filed, Some(2025), None, NOW)), None);
        assert!(books.ledger().begun(2025));
        let (ask, year, seen) = Call::SetCertainty { at_least: 99, on: Sorting { year: 2024, seen: None } }.asked();
        assert_eq!((ask.clone(), year, seen), (Ask::Certainty { at_least: 99 }, Some(2024), None));
        let built = harvest_core::model::answer_change(
            books,
            &[harvest_core::model::Answer { decision: harvest_core::model::Decision::Certainty(99), reason: None }],
            &mut harvest_core::model::Context { now: harvest_core::model::lit::Time(NOW), mint: &mut harvest_core::model::Random },
        )
        .expect("builds");
        // The same look ahead as every click: no figure of a begun year moves, so nothing is asked.
        assert_eq!(asks_first(books, &built, Some(2024), None), Ok(None));
        let Done::Stored { changed, .. } = change(books, &ask, year, None, NOW) else { panic!("stored") };
        assert!(changed.is_empty(), "{changed:?}");
        assert_eq!(certainty(books).at_least, 99);
    });
}
