//! Suggesting business or personal from past answers. Every shop here is invented.
use harvest_core::suggest::{FilingRule, Past, Reason, Side, Suggester, Suggestion};

const HARDWARE: &str = "MARLOW HARDWARE";
const CAFE: &str = "CORNER BEAN CAFE";
const PARCEL: &str = "PIXEL PARCEL CO";
const NOODLES: &str = "NOODLE LANTERN";

fn past(id: impl ToString, text: &str, business: bool, own: bool) -> Past {
    Past { id: id.to_string(), text: text.to_owned(), business, own }
}

/// Labels from a workbook: `business` at the hardware shop, `personal` at the cafe; ids from "1".
fn workbook(business: usize, personal: usize) -> Vec<Past> {
    let labels = std::iter::repeat_n((HARDWARE, true), business).chain(std::iter::repeat_n((CAFE, false), personal));
    (1..).zip(labels).map(|(id, (text, business))| past(id, text, business, false)).collect()
}

/// 25 hardware, 25 cafe, then the parcel shop with 4 business and 3 personal; ids "1" to "57".
fn history() -> Vec<Past> {
    let parcel = (51..=57).map(|id| past(id, PARCEL, id <= 54, false));
    workbook(25, 25).into_iter().chain(parcel).collect()
}

fn learned() -> Suggester { Suggester::learn(history()).unwrap() }

/// `count` new charges at `text`, all answered the same way in the app.
fn answer_times(suggester: &mut Suggester, text: &str, business: bool, count: usize) {
    for i in 0..count { suggester.answer(&format!("{text} {business} {i}"), text, business); }
}

fn assert_same(got: &Suggestion, want: &Suggestion) {
    assert_eq!(got.business.to_bits(), want.business.to_bits(), "{got:?} is not {want:?}");
    assert_eq!(got, want);
}

#[test]
fn new_merchant_says_so() {
    let suggester = learned();
    let new = suggester.suggest(NOODLES);
    assert_eq!((&new.reason, new.own_answers), (&Reason::New, 0));
    assert_eq!(new.reason_text(), "New merchant");
    assert!(new.business > suggester.suggest(CAFE).business && new.business < suggester.suggest(HARDWARE).business, "{new:?}");
}

#[test]
fn his_record_is_the_reason() {
    let suggester = learned();
    let (cafe, parcel) = (suggester.suggest(CAFE), suggester.suggest(PARCEL));
    assert_eq!(cafe.reason_text(), "Personal 25 of 25 times");
    assert!(!cafe.answered_both_ways());
    assert_eq!(parcel.reason_text(), "Business 4 of 7 times");
    assert!(parcel.business > 0.5, "{parcel:?}");
    assert!(parcel.answered_both_ways());
}

#[test]
fn answer_then_undo_restores_the_percentage() {
    let mut suggester = learned();
    for text in [PARCEL, NOODLES] {
        let before = suggester.suggest(text);
        suggester.answer("58", text, true);
        assert!(suggester.suggest(text).business > before.business);
        suggester.undo("58");
        assert_same(&suggester.suggest(text), &before);
    }
}

#[test]
fn an_answer_moves_the_merchant_at_once() {
    let mut suggester = learned();
    let before = suggester.suggest(PARCEL);
    suggester.answer("58", PARCEL, true);
    let after = suggester.suggest(PARCEL);
    assert!(after.business > before.business, "{before:?}, {after:?}");
    assert_eq!(after.reason_text(), "Business 5 of 8 times");
}

#[test]
fn his_answer_replaces_the_workbook_label() {
    let check = |mut suggester: Suggester| {
        assert_eq!(suggester.suggest(HARDWARE).reason_text(), "Business 24 of 25 times");
        suggester.undo("1");
        assert_eq!(suggester.suggest(HARDWARE).reason_text(), "Business 25 of 25 times");
    };
    let mut answered = learned();
    answered.answer("1", HARDWARE, false);
    check(answered);

    let own = past(1, HARDWARE, false, true);
    let mut rows = history();
    rows.push(own.clone());
    check(Suggester::learn(rows).unwrap());
    let mut rows = history();
    rows.insert(0, own);
    check(Suggester::learn(rows).unwrap());
}

#[test]
fn an_answer_changed_twice_undoes_in_steps() {
    let mut suggester = learned();
    let new = suggester.suggest(NOODLES);
    suggester.answer("58", NOODLES, true);
    let business = suggester.suggest(NOODLES);
    suggester.answer("58", NOODLES, false);
    assert_eq!(suggester.suggest(NOODLES).reason_text(), "Personal 1 of 1 times");
    suggester.undo("58");
    assert_same(&suggester.suggest(NOODLES), &business);
    suggester.undo("58");
    assert_same(&suggester.suggest(NOODLES), &new);
}

#[test]
fn too_little_history_gives_nothing() {
    assert!(Suggester::learn(workbook(19, 25)).is_none());
    assert!(Suggester::learn([]).is_none());
}

#[test]
fn odd_text_still_gets_a_percentage() {
    let suggester = learned();
    for text in ["", "88231", "面馆"] {
        let suggestion = suggester.suggest(text);
        assert!(suggestion.business.is_finite(), "{text}: {suggestion:?}");
        let label = suggestion.label();
        let percent: u32 = label.split_once('%').unwrap().0.parse().unwrap();
        assert!((50..=99).contains(&percent), "{text}: {label}");
    }
}

#[test]
fn no_name_no_shared_record() {
    let mut suggester = learned();
    for id in ["58", "59", "60"] { suggester.answer(id, "", true); }
    let suggestion = suggester.suggest("");
    assert_eq!((&suggestion.reason, suggestion.own_answers), (&Reason::New, 0));
    assert_eq!(suggestion.file_as(&FilingRule::default()), None);
}

#[test]
fn order_of_history_does_not_matter() {
    let forwards = learned();
    let backwards = Suggester::learn(history().into_iter().rev()).unwrap();
    for text in [HARDWARE, CAFE, PARCEL, NOODLES] {
        let (one, other) = (forwards.suggest(text).business, backwards.suggest(text).business);
        assert!((one - other).abs() <= 1e-12, "{text}: {one}, {other}");
    }
}

#[test]
fn workbook_answers_alone_never_file() {
    let mut suggester = learned();
    assert_eq!(suggester.suggest(HARDWARE).file_as(&FilingRule::default()), None);
    answer_times(&mut suggester, HARDWARE, true, 2);
    assert_eq!(suggester.suggest(HARDWARE).file_as(&FilingRule::default()), Some(Side::Business));
}

#[test]
fn both_sides_file() {
    let mut suggester = learned();
    answer_times(&mut suggester, CAFE, false, 2);
    assert_eq!(suggester.suggest(CAFE).file_as(&FilingRule::default()), Some(Side::Personal));
}

#[test]
fn answered_both_ways_never_files() {
    let mut suggester = learned();
    let half = FilingRule { business: Some(0.5), personal: Some(0.5), ..FilingRule::default() };
    answer_times(&mut suggester, PARCEL, true, 2);
    assert_eq!(suggester.suggest(PARCEL).file_as(&half), None);

    answer_times(&mut suggester, HARDWARE, true, 2);
    assert_eq!(suggester.suggest(HARDWARE).file_as(&FilingRule::default()), Some(Side::Business));
    answer_times(&mut suggester, HARDWARE, false, 1);
    assert_eq!(suggester.suggest(HARDWARE).file_as(&FilingRule::default()), None);
}

#[test]
fn a_new_merchant_files_once_it_reaches_the_cutoff() {
    let mut suggester = learned();
    let filed: Vec<Option<Side>> = (1..=10)
        .map(|count| {
            suggester.answer(&format!("noodles {count}"), NOODLES, true);
            suggester.suggest(NOODLES).file_as(&FilingRule::default())
        })
        .collect();
    let first = filed.iter().position(Option::is_some).unwrap();
    assert!(first >= 2, "{filed:?}");
    assert!(filed[first..].iter().all(|side| *side == Some(Side::Business)), "{filed:?}");
}

#[test]
fn no_answer_of_his_own_never_files() {
    let suggester = learned();
    let lax = FilingRule { business: Some(0.5), personal: Some(0.5), min_answers: 0, min_own: 0, ..FilingRule::default() };
    for text in [NOODLES, HARDWARE] { assert_eq!(suggester.suggest(text).file_as(&lax), None, "{text}"); }
}

#[test]
fn a_likely_low_rate_never_files() {
    let mut suggester = learned();
    answer_times(&mut suggester, HARDWARE, true, 2);
    let never = FilingRule { max_below: 0.0, ..FilingRule::default() };
    assert_eq!(suggester.suggest(HARDWARE).file_as(&never), None);
}

#[test]
fn settings_switch_each_side_off() {
    let mut suggester = learned();
    answer_times(&mut suggester, HARDWARE, true, 2);
    answer_times(&mut suggester, CAFE, false, 2);
    let filed = |rule: FilingRule| [HARDWARE, CAFE].map(|text| suggester.suggest(text).file_as(&rule));
    assert_eq!(filed(FilingRule { business: None, ..FilingRule::default() }), [None, Some(Side::Personal)]);
    assert_eq!(filed(FilingRule { personal: None, ..FilingRule::default() }), [Some(Side::Business), None]);
    assert_eq!(filed(FilingRule { min_own: 3, ..FilingRule::default() }), [None, None]);
}

#[test]
fn never_files_against_his_answers() {
    let mut suggester = learned();
    answer_times(&mut suggester, HARDWARE, true, 2);
    answer_times(&mut suggester, CAFE, false, 2);
    // Settings that let any chance through.
    let any = FilingRule { business: Some(0.0), personal: Some(0.0), floor: 0.0, max_below: 1.0, ..FilingRule::default() };
    assert_eq!(suggester.suggest(HARDWARE).file_as(&any), Some(Side::Business));
    assert_eq!(suggester.suggest(CAFE).file_as(&any), Some(Side::Personal));
    assert_eq!(suggester.suggest(CAFE).file_as(&FilingRule { personal: None, ..any }), None);
}

#[test]
fn a_tie_names_business() {
    let mut suggester = learned();
    answer_times(&mut suggester, NOODLES, true, 1);
    answer_times(&mut suggester, NOODLES, false, 1);
    assert_eq!(suggester.suggest(NOODLES).reason_text(), "Business 1 of 2 times");
}

#[test]
fn the_latest_workbook_label_counts() {
    let mut rows = history();
    rows.push(past(1, HARDWARE, false, false));
    assert_eq!(Suggester::learn(rows).unwrap().suggest(HARDWARE).reason_text(), "Business 24 of 25 times");
}

#[test]
fn undo_without_an_answer_of_his_own_changes_nothing() {
    let mut suggester = learned();
    let before = suggester.suggest(HARDWARE);
    for id in ["1", "1", "no such charge"] {
        suggester.undo(id);
        assert_same(&suggester.suggest(HARDWARE), &before);
    }
}

#[test]
fn an_answer_counts_at_the_shop_it_was_given_for() {
    let mut suggester = learned();
    suggester.answer("58", NOODLES, true);
    let before = [NOODLES, CAFE].map(|text| suggester.suggest(text));
    // The same charge, answered again once its text reads differently.
    suggester.answer("58", CAFE, false);
    assert_eq!(suggester.suggest(NOODLES).reason, Reason::New);
    assert_eq!(suggester.suggest(CAFE).reason_text(), "Personal 26 of 26 times");
    suggester.undo("58");
    for want in before.iter().zip([NOODLES, CAFE]) { assert_same(&suggester.suggest(want.1), want.0); }
}

#[test]
fn twenty_answers_on_each_side_are_enough() {
    assert!(Suggester::learn(workbook(20, 20)).is_some());
    assert!(Suggester::learn(workbook(25, 19)).is_none());
    // A charge without a readable name counts like any other.
    for (business, personal) in [(19, 20), (20, 19)] {
        let mut rows = workbook(business, personal);
        rows.push(past("no name", "", business < personal, false));
        assert!(Suggester::learn(rows).is_some(), "{business}, {personal}");
    }
}

#[test]
fn answers_elsewhere_do_not_move_a_new_merchant() {
    let mut suggester = learned();
    let before = suggester.suggest(NOODLES).business;
    answer_times(&mut suggester, PARCEL, true, 30);
    let after = suggester.suggest(NOODLES).business;
    assert!((after - before).abs() <= 1e-12, "{before}, {after}");
}
