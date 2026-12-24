//! Suggesting business or personal, and the tax category, from past answers. Every shop here is invented.
use harvest_core::suggest::{Categories, FilingRule, Past, PastCategory, Reason, Side, Suggester, Suggestion};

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

const LINEN: &str = "TIDEWELL LINEN SUPPLY";
const REPAIRS: &str = "Repairs";
const SUPPLIES: &str = "Supplies";
const TRAVEL: &str = "Travel";
const LIST: [&str; 3] = [REPAIRS, SUPPLIES, TRAVEL];

fn past_category(id: impl ToString, text: &str, category: &'static str, own: bool) -> PastCategory<&'static str> {
    PastCategory { id: id.to_string(), text: text.to_owned(), category, own }
}

/// Labels from a workbook: `repairs` at the hardware shop, `supplies` at the linen shop; ids from "1".
fn category_workbook(repairs: usize, supplies: usize) -> Vec<PastCategory<&'static str>> {
    let labels = std::iter::repeat_n((HARDWARE, REPAIRS), repairs).chain(std::iter::repeat_n((LINEN, SUPPLIES), supplies));
    (1..).zip(labels).map(|(id, (text, category))| past_category(id, text, category, false)).collect()
}

fn categories() -> Categories<&'static str> { Categories::learn(&LIST, category_workbook(12, 12)).unwrap() }

/// The chances at each of these shops, bit for bit.
fn all_chances(categories: &Categories<&'static str>) -> Vec<Vec<(&'static str, u64)>> {
    [HARDWARE, LINEN, NOODLES, ""].map(|text| categories.chances(text).into_iter().map(|(c, chance)| (c, chance.to_bits())).collect()).into()
}

#[test]
fn chances_add_up_to_one() {
    let mut categories = categories();
    // The last answer has a category that is not in the list.
    for (id, category) in [("25", REPAIRS), ("26", SUPPLIES), ("27", "Postage")] { categories.answer(id, PARCEL, category); }
    for text in [HARDWARE, LINEN, PARCEL, NOODLES, "", "POS DEBIT 0042"] {
        let chances = categories.chances(text);
        assert_eq!(chances.len(), if text == PARCEL { 4 } else { 3 }, "{text}: {chances:?}");
        let sum: f64 = chances.iter().map(|(_, chance)| chance).sum();
        assert!((sum - 1.0).abs() <= 1e-12, "{text}: {chances:?}");
        assert!(chances.is_sorted_by(|one, next| one.1 >= next.1), "{text}: {chances:?}");
    }
}

#[test]
fn a_known_merchant_gets_its_category() {
    let categories = categories();
    for (text, category) in [(HARDWARE, REPAIRS), ("POS PURCHASE Marlow Hardware #204", REPAIRS), (LINEN, SUPPLIES)] {
        let suggestion = categories.suggest(text).unwrap();
        assert_eq!((suggestion.category, suggestion.answers, suggestion.total, suggestion.own_answers), (category, 12, 12, 0));
        assert!(suggestion.chance > 0.9, "{suggestion:?}");
        assert_eq!(categories.chances(text)[0], (category, suggestion.chance));
    }
}

#[test]
fn a_new_merchant_gets_none() {
    let mut categories = categories();
    assert_eq!(categories.suggest(NOODLES), None);
    categories.answer("25", NOODLES, REPAIRS);
    let suggestion = categories.suggest(NOODLES).unwrap();
    assert_eq!((suggestion.category, suggestion.answers, suggestion.total, suggestion.own_answers), (REPAIRS, 1, 1, 1));
    categories.undo("25");
    assert_eq!(categories.suggest(NOODLES), None);
}

#[test]
fn a_new_merchant_gets_none_however_common_a_category_is() {
    // One category has nearly the whole share.
    let mut rows = category_workbook(20, 0);
    rows.extend((21..60).map(|id| past_category(id, &format!("{}", 88_000 + id), REPAIRS, false)));
    let mut categories = Categories::learn(&[REPAIRS, SUPPLIES], rows).unwrap();
    assert!(categories.chances(NOODLES)[0].1 > 0.9);
    assert_eq!(categories.suggest(NOODLES), None);
    // Nor once his only answer there is taken back.
    categories.answer("60", NOODLES, REPAIRS);
    categories.undo("60");
    assert_eq!(categories.suggest(NOODLES), None);
}

#[test]
fn a_category_under_half_is_not_suggested() {
    let mut categories = categories();
    for (id, category) in [("25", REPAIRS), ("26", SUPPLIES), ("27", TRAVEL)] { categories.answer(id, PARCEL, category); }
    assert_eq!(categories.suggest(PARCEL), None);
    categories.answer("28", PARCEL, TRAVEL);
    assert_eq!(categories.suggest(PARCEL), None, "{:?}", categories.chances(PARCEL));
    for id in ["29", "30"] { categories.answer(id, PARCEL, TRAVEL); }
    let suggestion = categories.suggest(PARCEL).unwrap();
    assert_eq!((suggestion.category, suggestion.answers, suggestion.total), (TRAVEL, 4, 6));
}

#[test]
fn ties_are_in_order_of_the_category() {
    // Both categories have the same share and, at the parcel shop, the same answers: exactly half each.
    let mut categories = Categories::learn(&[SUPPLIES, REPAIRS], category_workbook(12, 12)).unwrap();
    categories.answer("25", PARCEL, SUPPLIES);
    categories.answer("26", PARCEL, REPAIRS);
    assert_eq!(categories.chances(PARCEL), [(REPAIRS, 0.5), (SUPPLIES, 0.5)]);
    assert_eq!(categories.suggest(PARCEL).unwrap().category, REPAIRS);
}

#[test]
fn equal_shares_are_equal_whatever_the_merchants() {
    // Each category has 1, 2 and 4 of 7 answers at 20 shops each, so rounding must not tell them apart.
    let shops = (0..60).map(|i| (format!("{}", 88_000 + i), [[1, 2, 4], [2, 4, 1], [4, 1, 2]][i % 3]));
    let rows = shops.flat_map(|(text, counts)| LIST.into_iter().zip(counts).flat_map(move |(category, count)| {
        let text = text.clone();
        (0..count).map(move |i| past_category(format!("{text} {category} {i}"), &text, category, false))
    }));
    let chances = Categories::learn(&LIST, rows).unwrap().chances(NOODLES);
    assert_eq!(chances.iter().map(|(category, _)| *category).collect::<Vec<_>>(), LIST, "{chances:?}");
    assert!(chances.iter().all(|(_, chance)| *chance == chances[0].1), "{chances:?}");
}

#[test]
fn two_categories_never_enough() {
    let mut categories = categories();
    for (id, category) in [("25", REPAIRS), ("26", REPAIRS), ("27", REPAIRS)] { categories.answer(id, HARDWARE, category); }
    assert!(categories.suggest(HARDWARE).unwrap().enough(&FilingRule::default()));
    categories.answer("28", HARDWARE, SUPPLIES);
    let suggestion = categories.suggest(HARDWARE).unwrap();
    assert_eq!((suggestion.category, suggestion.answers, suggestion.total), (REPAIRS, 15, 16));
    for business in [0.95, 0.5] {
        assert!(!suggestion.enough(&FilingRule { business: Some(business), ..FilingRule::default() }), "{business}");
    }
}

#[test]
fn enough_needs_his_own_answers() {
    let mut categories = categories();
    let enough = |categories: &Categories<_>| categories.suggest(HARDWARE).unwrap().enough(&FilingRule::default());
    assert!(!enough(&categories));
    categories.answer("25", HARDWARE, REPAIRS);
    assert!(!enough(&categories));
    categories.answer("26", HARDWARE, REPAIRS);
    assert!(enough(&categories));
}

#[test]
fn undo_restores_the_category() {
    let mut categories = categories();
    let before = all_chances(&categories);
    // Charge 1 has a workbook label; the others are new, one with a category that is not in the list.
    for (id, text, category) in [("1", HARDWARE, SUPPLIES), ("25", HARDWARE, TRAVEL), ("26", NOODLES, REPAIRS), ("27", LINEN, "Postage")] {
        categories.answer(id, text, category);
        assert_ne!(all_chances(&categories), before, "{id}");
        categories.undo(id);
        assert_eq!(all_chances(&categories), before, "{id}");
    }
    categories.undo("1");
    assert_eq!(all_chances(&categories), before);
}

#[test]
fn a_category_changed_twice_undoes_in_steps() {
    let mut categories = categories();
    categories.answer("25", NOODLES, REPAIRS);
    let repairs = all_chances(&categories);
    categories.answer("25", NOODLES, SUPPLIES);
    let suggestion = categories.suggest(NOODLES).unwrap();
    assert_eq!((suggestion.category, suggestion.answers, suggestion.total), (SUPPLIES, 1, 1));
    categories.undo("25");
    assert_eq!(all_chances(&categories), repairs);
}

#[test]
fn his_category_replaces_the_workbook_label() {
    let own = past_category(1, HARDWARE, SUPPLIES, true);
    let (mut last, mut first) = (category_workbook(12, 12), category_workbook(12, 12));
    last.push(own.clone());
    first.insert(0, own);
    let mut answered = categories();
    answered.answer("1", HARDWARE, SUPPLIES);
    for mut categories in [answered, Categories::learn(&LIST, last).unwrap(), Categories::learn(&LIST, first).unwrap()] {
        let counts = |categories: &Categories<_>| categories.suggest(HARDWARE).map(|s| (s.category, s.answers, s.total, s.own_answers));
        assert_eq!(counts(&categories), Some((REPAIRS, 11, 12, 1)));
        categories.undo("1");
        assert_eq!(counts(&categories), Some((REPAIRS, 12, 12, 0)));
    }
}

#[test]
fn answers_elsewhere_do_not_move_the_shares() {
    let mut categories = categories();
    let before = all_chances(&categories);
    for id in 100..130 { categories.answer(&id.to_string(), PARCEL, if id % 2 == 0 { TRAVEL } else { REPAIRS }); }
    assert_eq!(all_chances(&categories), before);
}

#[test]
fn too_few_answers_give_nothing() {
    assert!(Categories::learn(&LIST, category_workbook(10, 9)).is_none());
    assert!(Categories::learn(&LIST, []).is_none());
    assert!(Categories::learn(&LIST, category_workbook(10, 10)).is_some());
    // Two labels on one charge are one answer; a charge without a readable name counts like any other.
    let mut rows = category_workbook(10, 9);
    rows.push(past_category(1, HARDWARE, SUPPLIES, true));
    assert!(Categories::learn(&LIST, rows.clone()).is_none());
    rows.push(past_category("no name", "", SUPPLIES, false));
    assert!(Categories::learn(&LIST, rows).is_some());
}

#[test]
fn a_category_missing_from_the_list_counts_as_listed() {
    let listed = categories();
    let mut unlisted = Categories::learn(&[TRAVEL, TRAVEL], category_workbook(12, 12)).unwrap();
    assert_eq!(all_chances(&unlisted), all_chances(&listed));
    // Known from a label that his own answer replaced: undo brings it back with its share.
    let mut rows = category_workbook(12, 12);
    rows.extend([past_category(25, NOODLES, "Postage", false), past_category(25, NOODLES, REPAIRS, true)]);
    let mut replaced = Categories::learn(&LIST, rows).unwrap();
    assert_eq!(replaced.chances(HARDWARE).len(), 4);
    replaced.undo("25");
    assert_eq!(replaced.suggest(NOODLES).unwrap().category, "Postage");
    // New since: suggested where he gave it, and nowhere else.
    for id in ["26", "27", "28", "29", "30"] { unlisted.answer(id, NOODLES, "Postage"); }
    let suggestion = unlisted.suggest(NOODLES).unwrap();
    assert_eq!((suggestion.category, suggestion.answers), ("Postage", 5));
    assert!(suggestion.enough(&FilingRule::default()), "{suggestion:?}");
    assert_eq!(unlisted.chances(HARDWARE), listed.chances(HARDWARE));
}

#[test]
fn a_charge_without_a_name_gets_no_category() {
    let mut categories = categories();
    for id in ["25", "26", "27"] { categories.answer(id, "", REPAIRS); }
    assert_eq!(categories.suggest(""), None);
}

#[test]
fn order_of_category_history_does_not_matter() {
    let mut rows = category_workbook(12, 12);
    rows.extend((25..60).map(|id| past_category(id, &format!("{}", 88_000 + id % 7), LIST[id % 3], false)));
    let forwards = Categories::learn(&LIST, rows.clone()).unwrap();
    let backwards = Categories::learn(&LIST, rows.into_iter().rev()).unwrap();
    for text in [HARDWARE, LINEN, NOODLES, "88001"] {
        for (one, other) in forwards.chances(text).iter().zip(backwards.chances(text)) {
            assert!(one.0 == other.0 && (one.1 - other.1).abs() <= 1e-12, "{text}: {one:?}, {other:?}");
        }
    }
}
