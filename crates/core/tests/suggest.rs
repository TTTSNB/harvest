//! Suggesting business or personal, and the tax category, from past answers. Every shop here is invented.
use harvest_core::suggest::{Categories, FilingRule, Given, Past, PastCategory, Reason, Side, Source, Suggester, Suggestion, merchant_key};

const HARDWARE: Option<&str> = Some("MARLOW HARDWARE");
const CAFE: Option<&str> = Some("CORNER BEAN CAFE");
const PARCEL: Option<&str> = Some("PIXEL PARCEL CO");
const NOODLES: Option<&str> = Some("NOODLE LANTERN");

fn past(id: impl ToString, merchant: Option<&str>, business: bool, source: Source) -> Past {
    Past { id: id.to_string(), merchant: merchant.map(str::to_owned), business, source }
}

/// Labels from a workbook: `business` at the hardware shop, `personal` at the cafe; ids from "1".
fn workbook(business: usize, personal: usize) -> Vec<Past> {
    let labels = std::iter::repeat_n((HARDWARE, true), business).chain(std::iter::repeat_n((CAFE, false), personal));
    (1..).zip(labels).map(|(id, (merchant, business))| past(id, merchant, business, Source::Workbook)).collect()
}

/// 25 hardware, 25 cafe, then the parcel shop with 4 business and 3 personal; ids "1" to "57".
fn history() -> Vec<Past> {
    let parcel = (51..=57).map(|id| past(id, PARCEL, id <= 54, Source::Workbook));
    workbook(25, 25).into_iter().chain(parcel).collect()
}

fn learned() -> Suggester { Suggester::learn(history()).unwrap() }

/// `count` new charges at `merchant`, all answered the same way in the app.
fn answer_times(suggester: &mut Suggester, merchant: Option<&str>, business: bool, count: usize) {
    for i in 0..count { suggester.answer(&format!("{merchant:?} {business} {i}"), merchant, business, Given::Own); }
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
    for merchant in [PARCEL, NOODLES] {
        let before = suggester.suggest(merchant);
        suggester.answer("58", merchant, true, Given::Own);
        assert!(suggester.suggest(merchant).business > before.business);
        suggester.undo("58");
        assert_same(&suggester.suggest(merchant), &before);
    }
}

#[test]
fn an_answer_moves_the_merchant_at_once() {
    let mut suggester = learned();
    let before = suggester.suggest(PARCEL);
    suggester.answer("58", PARCEL, true, Given::Own);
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
    answered.answer("1", HARDWARE, false, Given::Own);
    check(answered);

    let own = past(1, HARDWARE, false, Source::Own);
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
    suggester.answer("58", NOODLES, true, Given::Own);
    let business = suggester.suggest(NOODLES);
    suggester.answer("58", NOODLES, false, Given::Own);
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
        let suggestion = suggester.suggest(merchant_key(text).as_deref());
        assert!(suggestion.business.is_finite(), "{text}: {suggestion:?}");
        let label = suggestion.label();
        let percent: u32 = label.split_once('%').unwrap().0.parse().unwrap();
        assert!((50..=99).contains(&percent), "{text}: {label}");
    }
}

#[test]
fn no_name_no_shared_record() {
    let mut suggester = learned();
    for id in ["58", "59", "60"] { suggester.answer(id, None, true, Given::Own); }
    let suggestion = suggester.suggest(None);
    assert_eq!((&suggestion.reason, suggestion.own_answers), (&Reason::New, 0));
    assert_eq!(suggestion.file_as(&FilingRule::proposed()), None);
}

/// Until he switches a side on, percentages are shown and nothing is filed.
#[test]
fn nothing_is_filed_until_a_side_is_switched_on() {
    let mut suggester = learned();
    answer_times(&mut suggester, HARDWARE, true, 5);
    answer_times(&mut suggester, CAFE, false, 5);
    let mut categories = categories();
    for id in ["25", "26", "27"] { categories.answer(id, HARDWARE, REPAIRS, Given::Own); }
    let filed = |rule: FilingRule| {
        let sides = [HARDWARE, CAFE].map(|shop| suggester.suggest(shop).file_as(&rule));
        (sides, categories.suggest(HARDWARE).unwrap().enough(&rule))
    };
    assert_eq!(filed(FilingRule::default()), ([None, None], false));
    assert_eq!(filed(FilingRule::proposed()), ([Some(Side::Business), Some(Side::Personal)], true));
    // Switched on, the other numbers are the proposed ones.
    let on = FilingRule { business: Some(0.95), personal: Some(0.95), ..FilingRule::default() };
    assert_eq!(on, FilingRule::proposed());
}

/// The two lines have the same first three words, and `merchant_key` reads one name in them.
#[test]
fn two_payees_named_apart_never_share_answers() {
    let (alder, birch) = ("ZELLE PAYMENT TO JOHN ALDER", "ZELLE PAYMENT TO JOHN BIRCH");
    assert_eq!(merchant_key(alder), merchant_key(birch));
    let mut suggester = learned();
    let new = suggester.suggest(Some(birch));
    answer_times(&mut suggester, Some(alder), true, 5);
    assert_eq!(suggester.suggest(Some(alder)).file_as(&FilingRule::proposed()), Some(Side::Business));
    assert_same(&suggester.suggest(Some(birch)), &new);
    assert_eq!((&new.reason, new.file_as(&FilingRule::proposed())), (&Reason::New, None));

    let mut categories = categories();
    for id in ["25", "26", "27"] { categories.answer(id, Some(alder), REPAIRS, Given::Own); }
    assert_eq!(categories.suggest(Some(alder)).unwrap().total, 3);
    assert_eq!(categories.suggest(Some(birch)), None);
    assert_eq!(categories.chances(Some(alder))[0].0, REPAIRS);
    assert_ne!(categories.chances(Some(alder)), categories.chances(Some(birch)));
    assert_eq!(categories.chances(Some(birch)), categories.chances(NOODLES));
}

/// Two lines that he said are the same shop: the caller gives both the one name.
#[test]
fn two_texts_named_alike_share_their_answers() {
    let (shop, web) = ("NOODLE LANTERN 0042", "NLANTERN ONLINE ORDER");
    assert_ne!(merchant_key(shop), merchant_key(web));
    let joined = |text: &str| if [shop, web].contains(&text) { NOODLES } else { None };
    let mut suggester = learned();
    for (id, text) in [("58", shop), ("59", web)] { suggester.answer(id, joined(text), true, Given::Own); }
    let answered = suggester.suggest(joined(web));
    assert_eq!((&answered.reason, answered.own_answers), (&Reason::Before { business: 2, total: 2 }, 2));
    // The same when learned again.
    let rows = history().into_iter().chain([past(58, joined(shop), true, Source::Own), past(59, joined(web), true, Source::Own)]);
    assert_eq!(Suggester::learn(rows).unwrap().suggest(NOODLES).reason, answered.reason);

    let mut categories = categories();
    for (id, text) in [("25", shop), ("26", web)] { categories.answer(id, joined(text), TRAVEL, Given::Own); }
    assert_eq!(categories.suggest(joined(shop)).map(|s| (s.category, s.answers, s.total)), Some((TRAVEL, 2, 2)));
}

/// A name is taken as it is given: nothing in the module reads it as the text of a charge.
#[test]
fn a_name_is_not_read_as_text() {
    let mut suggester = learned();
    for merchant in ["Marlow Hardware", "MARLOW HARDWARE #204", "0042", "POS DEBIT"].map(Some) {
        assert_eq!(suggester.suggest(merchant).reason, Reason::New, "{merchant:?}");
        suggester.answer("58", merchant, true, Given::Own);
        assert_eq!(suggester.suggest(merchant).reason, Reason::Before { business: 1, total: 1 }, "{merchant:?}");
        suggester.undo("58");
    }
}

#[test]
fn charges_without_a_merchant_share_nothing() {
    let mut rows = history();
    rows.extend([past("a", None, true, Source::Own), past("b", None, true, Source::Own)]);
    let mut suggester = Suggester::learn(rows).unwrap();
    let before = [None, HARDWARE, NOODLES].map(|merchant| suggester.suggest(merchant));
    assert_eq!((&before[0].reason, before[0].own_answers), (&Reason::New, 0));
    // Two more without one, a workbook charge that turns out to have none, and all of it taken back.
    for id in ["58", "59", "1"] { suggester.answer(id, None, false, Given::Own); }
    assert_same(&suggester.suggest(None), &before[0]);
    assert_eq!(suggester.suggest(HARDWARE).reason_text(), "Business 24 of 24 times");
    for id in ["1", "59", "58"] { suggester.undo(id); }
    for (merchant, want) in [None, HARDWARE, NOODLES].into_iter().zip(&before) { assert_same(&suggester.suggest(merchant), want); }

    let mut categories = categories();
    let before = all_chances(&categories);
    for id in ["25", "26", "1"] { categories.answer(id, None, TRAVEL, Given::Own); }
    assert_eq!(categories.suggest(None), None);
    assert_eq!(categories.suggest(HARDWARE).unwrap().total, 11);
    for id in ["1", "26", "25"] { categories.undo(id); }
    assert_eq!(all_chances(&categories), before);
}

#[test]
fn order_of_history_does_not_matter() {
    let forwards = learned();
    let backwards = Suggester::learn(history().into_iter().rev()).unwrap();
    for merchant in [HARDWARE, CAFE, PARCEL, NOODLES] {
        let (one, other) = (forwards.suggest(merchant).business, backwards.suggest(merchant).business);
        assert!((one - other).abs() <= 1e-12, "{merchant:?}: {one}, {other}");
    }
}

#[test]
fn workbook_answers_alone_never_file() {
    let mut suggester = learned();
    assert_eq!(suggester.suggest(HARDWARE).file_as(&FilingRule::proposed()), None);
    answer_times(&mut suggester, HARDWARE, true, 2);
    assert_eq!(suggester.suggest(HARDWARE).file_as(&FilingRule::proposed()), Some(Side::Business));
}

#[test]
fn accepted_suggestions_alone_never_file() {
    let mut suggester = learned();
    for id in ["58", "59"] { suggester.answer(id, HARDWARE, true, Given::Accepted); }
    let accepted = suggester.suggest(HARDWARE);
    assert_eq!((&accepted.reason, accepted.own_answers), (&Reason::Before { business: 27, total: 27 }, 0));
    assert_eq!(accepted.file_as(&FilingRule::proposed()), None);
    let rows = history().into_iter().chain(["58", "59"].map(|id| past(id, HARDWARE, true, Source::Accepted)));
    let again = Suggester::learn(rows).unwrap().suggest(HARDWARE);
    assert_eq!((again.reason, again.own_answers), (accepted.reason, 0));

    answer_times(&mut suggester, HARDWARE, true, 1);
    assert_eq!(suggester.suggest(HARDWARE).file_as(&FilingRule::proposed()), None);
    answer_times(&mut suggester, HARDWARE, true, 2);
    assert_eq!(suggester.suggest(HARDWARE).file_as(&FilingRule::proposed()), Some(Side::Business));
}

#[test]
fn an_accepted_suggestion_is_one_of_the_answers_needed() {
    let filed = |accepted: u32| {
        let mut suggester = learned();
        for i in 0..accepted { suggester.answer(&format!("accepted {i}"), NOODLES, true, Given::Accepted); }
        let before = suggester.suggest(NOODLES).business;
        answer_times(&mut suggester, NOODLES, true, 2);
        // The chance is not what decides here.
        let suggestion = suggester.suggest(NOODLES);
        assert!(suggestion.business > before);
        suggestion.file_as(&FilingRule { business: Some(0.5), max_below: 1.0, ..FilingRule::proposed() })
    };
    assert_eq!((filed(0), filed(1)), (None, Some(Side::Business)));
}

#[test]
fn undoing_an_accepted_suggestion_brings_back_what_it_replaced() {
    let mut suggester = learned();
    let counts = |suggester: &Suggester| { let s = suggester.suggest(HARDWARE); (s.reason_text(), s.own_answers) };
    // Charge 1 has a workbook label. He accepts a suggestion, answers himself, and accepts one again.
    let mut before = vec![suggester.suggest(HARDWARE)];
    for (given, business, text, own) in [
        (Given::Accepted, false, "Business 24 of 25 times", 0), (Given::Own, true, "Business 25 of 25 times", 1),
        (Given::Accepted, true, "Business 25 of 25 times", 0),
    ] {
        suggester.answer("1", HARDWARE, business, given);
        assert_eq!(counts(&suggester), (text.to_owned(), own), "{given:?}");
        before.push(suggester.suggest(HARDWARE));
    }
    before.pop();
    while let Some(want) = before.pop() {
        suggester.undo("1");
        assert_same(&suggester.suggest(HARDWARE), &want);
    }
    // Through learn, too, an accepted suggestion replaces the workbook's label, whichever row comes first.
    for at in [0, 57] {
        let mut rows = history();
        rows.insert(at, past(1, HARDWARE, false, Source::Accepted));
        let mut suggester = Suggester::learn(rows).unwrap();
        assert_eq!(counts(&suggester), ("Business 24 of 25 times".to_owned(), 0), "{at}");
        suggester.undo("1");
        assert_eq!(counts(&suggester), ("Business 25 of 25 times".to_owned(), 0), "{at}");
    }
}

#[test]
fn his_own_answer_after_an_accepted_one_is_his_own() {
    let mut suggester = learned();
    suggester.answer("58", NOODLES, true, Given::Accepted);
    assert_eq!(suggester.suggest(NOODLES).own_answers, 0);
    suggester.answer("58", NOODLES, true, Given::Own);
    let suggestion = suggester.suggest(NOODLES);
    assert_eq!((&suggestion.reason, suggestion.own_answers), (&Reason::Before { business: 1, total: 1 }, 1));
    let rows = history().into_iter().chain([past(58, NOODLES, true, Source::Accepted), past(58, NOODLES, true, Source::Own)]);
    assert_eq!(Suggester::learn(rows).unwrap().suggest(NOODLES).own_answers, 1);
}

#[test]
fn both_sides_file() {
    let mut suggester = learned();
    answer_times(&mut suggester, CAFE, false, 2);
    assert_eq!(suggester.suggest(CAFE).file_as(&FilingRule::proposed()), Some(Side::Personal));
}

#[test]
fn answered_both_ways_never_files() {
    let mut suggester = learned();
    let half = FilingRule { business: Some(0.5), personal: Some(0.5), ..FilingRule::proposed() };
    answer_times(&mut suggester, PARCEL, true, 2);
    assert_eq!(suggester.suggest(PARCEL).file_as(&half), None);

    answer_times(&mut suggester, HARDWARE, true, 2);
    assert_eq!(suggester.suggest(HARDWARE).file_as(&FilingRule::proposed()), Some(Side::Business));
    answer_times(&mut suggester, HARDWARE, false, 1);
    assert_eq!(suggester.suggest(HARDWARE).file_as(&FilingRule::proposed()), None);
}

#[test]
fn a_new_merchant_files_once_it_reaches_the_cutoff() {
    let mut suggester = learned();
    let filed: Vec<Option<Side>> = (1..=10)
        .map(|count| {
            suggester.answer(&format!("noodles {count}"), NOODLES, true, Given::Own);
            suggester.suggest(NOODLES).file_as(&FilingRule::proposed())
        })
        .collect();
    let first = filed.iter().position(Option::is_some).unwrap();
    assert!(first >= 2, "{filed:?}");
    assert!(filed[first..].iter().all(|side| *side == Some(Side::Business)), "{filed:?}");
}

#[test]
fn no_answer_of_his_own_never_files() {
    let suggester = learned();
    let lax = FilingRule { business: Some(0.5), personal: Some(0.5), min_answers: 0, min_own: 0, ..FilingRule::proposed() };
    for merchant in [NOODLES, HARDWARE] { assert_eq!(suggester.suggest(merchant).file_as(&lax), None, "{merchant:?}"); }
}

#[test]
fn a_likely_low_rate_never_files() {
    let mut suggester = learned();
    answer_times(&mut suggester, HARDWARE, true, 2);
    let never = FilingRule { max_below: 0.0, ..FilingRule::proposed() };
    assert_eq!(suggester.suggest(HARDWARE).file_as(&never), None);
}

#[test]
fn a_likely_low_rate_files_a_new_merchant_later() {
    // A cutoff of 90%, as at 95% the other conditions already settle it: with 3 answers alike and a chance of 95%,
    // a rate under 90% is always less likely than the 20% that is allowed.
    let rule = |max_below| FilingRule { business: Some(0.90), personal: Some(0.90), max_below, ..FilingRule::proposed() };
    for (business, side) in [(true, Side::Business), (false, Side::Personal)] {
        // `max_below` 1.0: a likely low rate holds nothing back.
        for (max_below, first) in [(0.10, 4), (1.0, 3)] {
            let mut suggester = learned();
            let filed: Vec<Option<Side>> = (1..=5)
                .map(|count| {
                    suggester.answer(&format!("noodles {count}"), NOODLES, business, Given::Own);
                    suggester.suggest(NOODLES).file_as(&rule(max_below))
                })
                .collect();
            let want: Vec<Option<Side>> = (1..=5).map(|count| (count >= first).then_some(side)).collect();
            assert_eq!(filed, want, "{side:?}, {max_below}");
        }
    }
}

#[test]
fn settings_switch_each_side_off() {
    let mut suggester = learned();
    answer_times(&mut suggester, HARDWARE, true, 2);
    answer_times(&mut suggester, CAFE, false, 2);
    let filed = |rule: FilingRule| [HARDWARE, CAFE].map(|merchant| suggester.suggest(merchant).file_as(&rule));
    assert_eq!(filed(FilingRule { business: None, ..FilingRule::proposed() }), [None, Some(Side::Personal)]);
    assert_eq!(filed(FilingRule { personal: None, ..FilingRule::proposed() }), [Some(Side::Business), None]);
    assert_eq!(filed(FilingRule { min_own: 3, ..FilingRule::proposed() }), [None, None]);
}

#[test]
fn never_files_against_his_answers() {
    let mut suggester = learned();
    answer_times(&mut suggester, HARDWARE, true, 2);
    answer_times(&mut suggester, CAFE, false, 2);
    // Settings that let any chance through.
    let any = FilingRule { business: Some(0.0), personal: Some(0.0), floor: 0.0, max_below: 1.0, ..FilingRule::proposed() };
    assert_eq!(suggester.suggest(HARDWARE).file_as(&any), Some(Side::Business));
    assert_eq!(suggester.suggest(CAFE).file_as(&any), Some(Side::Personal));
    assert_eq!(suggester.suggest(CAFE).file_as(&FilingRule { personal: None, ..any }), None);
}

#[test]
fn a_tie_names_the_side_of_the_label() {
    // 20 charges at one shop of this side, and at four shops of the other: the account leans that other way.
    for (one_shop, side) in [(true, "Personal"), (false, "Business")] {
        let spread = (20..40).map(|i| past(i, [CAFE, HARDWARE, PARCEL, Some("88231")][i % 4], !one_shop, Source::Workbook));
        let rows = (0..20).map(|i| past(i, Some("88204"), one_shop, Source::Workbook)).chain(spread);
        let mut suggester = Suggester::learn(rows).unwrap();
        answer_times(&mut suggester, NOODLES, true, 1);
        answer_times(&mut suggester, NOODLES, false, 1);
        let suggestion = suggester.suggest(NOODLES);
        assert_eq!((suggestion.label(), suggestion.reason_text()), (format!("50% likely {side}"), format!("{side} 1 of 2 times")));
    }
}

#[test]
fn the_latest_workbook_label_counts() {
    let mut rows = history();
    rows.push(past(1, HARDWARE, false, Source::Workbook));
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
    suggester.answer("58", NOODLES, true, Given::Own);
    let before = [NOODLES, CAFE].map(|merchant| suggester.suggest(merchant));
    // The same charge, answered again once its shop is known by another name.
    suggester.answer("58", CAFE, false, Given::Own);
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
        rows.push(past("no name", None, business < personal, Source::Workbook));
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

const LINEN: Option<&str> = Some("TIDEWELL LINEN SUPPLY");
const REPAIRS: &str = "Repairs";
const SUPPLIES: &str = "Supplies";
const TRAVEL: &str = "Travel";
const LIST: [&str; 3] = [REPAIRS, SUPPLIES, TRAVEL];

fn past_category(id: impl ToString, merchant: Option<&str>, category: &'static str, source: Source) -> PastCategory<&'static str> {
    PastCategory { id: id.to_string(), merchant: merchant.map(str::to_owned), category, source }
}

/// Labels from a workbook: `repairs` at the hardware shop, `supplies` at the linen shop; ids from "1".
fn category_workbook(repairs: usize, supplies: usize) -> Vec<PastCategory<&'static str>> {
    let labels = std::iter::repeat_n((HARDWARE, REPAIRS), repairs).chain(std::iter::repeat_n((LINEN, SUPPLIES), supplies));
    (1..).zip(labels).map(|(id, (merchant, category))| past_category(id, merchant, category, Source::Workbook)).collect()
}

fn categories() -> Categories<&'static str> { Categories::learn(&LIST, category_workbook(12, 12)).unwrap() }

/// The chances at each of these shops, bit for bit.
fn all_chances(categories: &Categories<&'static str>) -> Vec<Vec<(&'static str, u64)>> {
    [HARDWARE, LINEN, NOODLES, None].map(|merchant| categories.chances(merchant).into_iter().map(|(c, chance)| (c, chance.to_bits())).collect()).into()
}

#[test]
fn chances_add_up_to_one() {
    let mut categories = categories();
    // The last answer has a category that is not in the list.
    for (id, category) in [("25", REPAIRS), ("26", SUPPLIES), ("27", "Postage")] { categories.answer(id, PARCEL, category, Given::Own); }
    for merchant in [HARDWARE, LINEN, PARCEL, NOODLES, None] {
        let chances = categories.chances(merchant);
        assert_eq!(chances.len(), if merchant == PARCEL { 4 } else { 3 }, "{merchant:?}: {chances:?}");
        let sum: f64 = chances.iter().map(|(_, chance)| chance).sum();
        assert!((sum - 1.0).abs() <= 1e-12, "{merchant:?}: {chances:?}");
        assert!(chances.is_sorted_by(|one, next| one.1 >= next.1), "{merchant:?}: {chances:?}");
    }
}

#[test]
fn a_known_merchant_gets_its_category() {
    let categories = categories();
    for (merchant, category) in [(HARDWARE, REPAIRS), (merchant_key("POS PURCHASE Marlow Hardware #204").as_deref(), REPAIRS), (LINEN, SUPPLIES)] {
        let suggestion = categories.suggest(merchant).unwrap();
        assert_eq!((suggestion.category, suggestion.answers, suggestion.total, suggestion.own_answers), (category, 12, 12, 0));
        assert!(suggestion.chance > 0.9, "{suggestion:?}");
        assert_eq!(categories.chances(merchant)[0], (category, suggestion.chance));
    }
}

#[test]
fn a_category_never_shows_100() {
    // The only category there is: a business charge is in it with certainty.
    let only = Categories::learn(&[REPAIRS], category_workbook(20, 0)).unwrap().suggest(HARDWARE).unwrap();
    assert_eq!((only.chance, only.label().as_str()), (1.0, "99%"));
    let one_of_three = categories().suggest(HARDWARE).unwrap();
    assert!((one_of_three.answers, one_of_three.total) == (12, 12) && one_of_three.chance > 0.995, "{one_of_three:?}");
    assert_eq!(one_of_three.label(), "99%");
}

#[test]
fn a_new_merchant_gets_none() {
    let mut categories = categories();
    assert_eq!(categories.suggest(NOODLES), None);
    categories.answer("25", NOODLES, REPAIRS, Given::Own);
    let suggestion = categories.suggest(NOODLES).unwrap();
    assert_eq!((suggestion.category, suggestion.answers, suggestion.total, suggestion.own_answers), (REPAIRS, 1, 1, 1));
    categories.undo("25");
    assert_eq!(categories.suggest(NOODLES), None);
}

#[test]
fn a_new_merchant_gets_none_however_common_a_category_is() {
    // One category has nearly the whole share.
    let mut rows = category_workbook(20, 0);
    rows.extend((21..60).map(|id| past_category(id, Some(&format!("{}", 88_000 + id)), REPAIRS, Source::Workbook)));
    let mut categories = Categories::learn(&[REPAIRS, SUPPLIES], rows).unwrap();
    assert!(categories.chances(NOODLES)[0].1 > 0.9);
    assert_eq!(categories.suggest(NOODLES), None);
    // Nor once his only answer there is taken back.
    categories.answer("60", NOODLES, REPAIRS, Given::Own);
    categories.undo("60");
    assert_eq!(categories.suggest(NOODLES), None);
}

#[test]
fn a_category_under_half_is_not_suggested() {
    let mut categories = categories();
    for (id, category) in [("25", REPAIRS), ("26", SUPPLIES), ("27", TRAVEL)] { categories.answer(id, PARCEL, category, Given::Own); }
    assert_eq!(categories.suggest(PARCEL), None);
    categories.answer("28", PARCEL, TRAVEL, Given::Own);
    assert_eq!(categories.suggest(PARCEL), None, "{:?}", categories.chances(PARCEL));
    for id in ["29", "30"] { categories.answer(id, PARCEL, TRAVEL, Given::Own); }
    let suggestion = categories.suggest(PARCEL).unwrap();
    assert_eq!((suggestion.category, suggestion.answers, suggestion.total), (TRAVEL, 4, 6));
}

#[test]
fn ties_are_in_order_of_the_category() {
    // Both categories have the same share and, at the parcel shop, the same answers: exactly half each.
    let mut categories = Categories::learn(&[SUPPLIES, REPAIRS], category_workbook(12, 12)).unwrap();
    categories.answer("25", PARCEL, SUPPLIES, Given::Own);
    categories.answer("26", PARCEL, REPAIRS, Given::Own);
    assert_eq!(categories.chances(PARCEL), [(REPAIRS, 0.5), (SUPPLIES, 0.5)]);
    assert_eq!(categories.suggest(PARCEL).unwrap().category, REPAIRS);
}

#[test]
fn equal_shares_are_equal_whatever_the_merchants() {
    // Each category has 1, 2 and 4 of 7 answers at 20 shops each, so rounding must not tell them apart.
    let shops = (0..60).map(|i| (format!("{}", 88_000 + i), [[1, 2, 4], [2, 4, 1], [4, 1, 2]][i % 3]));
    let rows = shops.flat_map(|(text, counts)| LIST.into_iter().zip(counts).flat_map(move |(category, count)| {
        let text = text.clone();
        (0..count).map(move |i| past_category(format!("{text} {category} {i}"), Some(&text), category, Source::Workbook))
    }));
    let chances = Categories::learn(&LIST, rows).unwrap().chances(NOODLES);
    assert_eq!(chances.iter().map(|(category, _)| *category).collect::<Vec<_>>(), LIST, "{chances:?}");
    assert!(chances.iter().all(|(_, chance)| *chance == chances[0].1), "{chances:?}");
}

#[test]
fn two_categories_never_enough() {
    let mut categories = categories();
    for (id, category) in [("25", REPAIRS), ("26", REPAIRS), ("27", REPAIRS)] { categories.answer(id, HARDWARE, category, Given::Own); }
    assert!(categories.suggest(HARDWARE).unwrap().enough(&FilingRule::proposed()));
    categories.answer("28", HARDWARE, SUPPLIES, Given::Own);
    let suggestion = categories.suggest(HARDWARE).unwrap();
    assert_eq!((suggestion.category, suggestion.answers, suggestion.total), (REPAIRS, 15, 16));
    for business in [0.95, 0.5] {
        assert!(!suggestion.enough(&FilingRule { business: Some(business), ..FilingRule::proposed() }), "{business}");
    }
}

#[test]
fn enough_needs_his_own_answers() {
    let mut categories = categories();
    let enough = |categories: &Categories<_>| categories.suggest(HARDWARE).unwrap().enough(&FilingRule::proposed());
    assert!(!enough(&categories));
    categories.answer("25", HARDWARE, REPAIRS, Given::Own);
    assert!(!enough(&categories));
    categories.answer("26", HARDWARE, REPAIRS, Given::Own);
    assert!(enough(&categories));
}

#[test]
fn an_accepted_category_counts_but_is_not_his_own() {
    let mut categories = categories();
    let counts = |categories: &Categories<_>| categories.suggest(HARDWARE).map(|s| (s.answers, s.total, s.own_answers, s.enough(&FilingRule::proposed())));
    for id in ["25", "26"] { categories.answer(id, HARDWARE, REPAIRS, Given::Accepted); }
    assert_eq!(counts(&categories), Some((14, 14, 0, false)));
    let rows = category_workbook(12, 12).into_iter().chain(["25", "26"].map(|id| past_category(id, HARDWARE, REPAIRS, Source::Accepted)));
    assert_eq!(counts(&Categories::learn(&LIST, rows).unwrap()), Some((14, 14, 0, false)));
    // The same two charges, answered by himself.
    for id in ["25", "26"] { categories.answer(id, HARDWARE, REPAIRS, Given::Own); }
    assert_eq!(counts(&categories), Some((14, 14, 2, true)));
    for id in ["25", "26"] { categories.undo(id); }
    assert_eq!(counts(&categories), Some((14, 14, 0, false)));
    // On a charge with a workbook label: undo brings that back.
    let before = all_chances(&categories);
    categories.answer("1", HARDWARE, SUPPLIES, Given::Accepted);
    assert_eq!(counts(&categories), Some((13, 14, 0, false)));
    categories.undo("1");
    assert_eq!(all_chances(&categories), before);
}

#[test]
fn undo_restores_the_category() {
    let mut categories = categories();
    let before = all_chances(&categories);
    // Charge 1 has a workbook label; the others are new, one with a category that is not in the list.
    for (id, merchant, category) in [("1", HARDWARE, SUPPLIES), ("25", HARDWARE, TRAVEL), ("26", NOODLES, REPAIRS), ("27", LINEN, "Postage")] {
        categories.answer(id, merchant, category, Given::Own);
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
    categories.answer("25", NOODLES, REPAIRS, Given::Own);
    let repairs = all_chances(&categories);
    categories.answer("25", NOODLES, SUPPLIES, Given::Own);
    let suggestion = categories.suggest(NOODLES).unwrap();
    assert_eq!((suggestion.category, suggestion.answers, suggestion.total), (SUPPLIES, 1, 1));
    categories.undo("25");
    assert_eq!(all_chances(&categories), repairs);
}

#[test]
fn his_category_replaces_the_workbook_label() {
    let own = past_category(1, HARDWARE, SUPPLIES, Source::Own);
    let (mut last, mut first) = (category_workbook(12, 12), category_workbook(12, 12));
    last.push(own.clone());
    first.insert(0, own);
    let mut answered = categories();
    answered.answer("1", HARDWARE, SUPPLIES, Given::Own);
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
    for id in 100..130 { categories.answer(&id.to_string(), PARCEL, if id % 2 == 0 { TRAVEL } else { REPAIRS }, Given::Own); }
    assert_eq!(all_chances(&categories), before);
}

#[test]
fn too_few_answers_give_nothing() {
    assert!(Categories::learn(&LIST, category_workbook(10, 9)).is_none());
    assert!(Categories::learn(&LIST, []).is_none());
    assert!(Categories::learn(&LIST, category_workbook(10, 10)).is_some());
    // Two labels on one charge are one answer; a charge without a readable name counts like any other.
    let mut rows = category_workbook(10, 9);
    rows.push(past_category(1, HARDWARE, SUPPLIES, Source::Own));
    assert!(Categories::learn(&LIST, rows.clone()).is_none());
    rows.push(past_category("no name", None, SUPPLIES, Source::Workbook));
    assert!(Categories::learn(&LIST, rows).is_some());
}

#[test]
fn a_category_missing_from_the_list_counts_as_listed() {
    let listed = categories();
    let mut unlisted = Categories::learn(&[TRAVEL, TRAVEL], category_workbook(12, 12)).unwrap();
    assert_eq!(all_chances(&unlisted), all_chances(&listed));
    // Known from a label that his own answer replaced: undo brings it back with its share.
    let mut rows = category_workbook(12, 12);
    rows.extend([past_category(25, NOODLES, "Postage", Source::Workbook), past_category(25, NOODLES, REPAIRS, Source::Own)]);
    let mut replaced = Categories::learn(&LIST, rows).unwrap();
    assert_eq!(replaced.chances(HARDWARE).len(), 4);
    replaced.undo("25");
    assert_eq!(replaced.suggest(NOODLES).unwrap().category, "Postage");
    // New since: suggested where he gave it, and nowhere else.
    for id in ["26", "27", "28", "29", "30"] { unlisted.answer(id, NOODLES, "Postage", Given::Own); }
    let suggestion = unlisted.suggest(NOODLES).unwrap();
    assert_eq!((suggestion.category, suggestion.answers), ("Postage", 5));
    assert!(suggestion.enough(&FilingRule::proposed()), "{suggestion:?}");
    assert_eq!(unlisted.chances(HARDWARE), listed.chances(HARDWARE));
}

#[test]
fn a_charge_without_a_name_gets_no_category() {
    let mut categories = categories();
    for id in ["25", "26", "27"] { categories.answer(id, None, REPAIRS, Given::Own); }
    assert_eq!(categories.suggest(None), None);
}

#[test]
fn order_of_category_history_does_not_matter() {
    let mut rows = category_workbook(12, 12);
    rows.extend((25..60).map(|id| past_category(id, Some(&format!("{}", 88_000 + id % 7)), LIST[id % 3], Source::Workbook)));
    let forwards = Categories::learn(&LIST, rows.clone()).unwrap();
    let backwards = Categories::learn(&LIST, rows.into_iter().rev()).unwrap();
    for merchant in [HARDWARE, LINEN, NOODLES, Some("88001")] {
        for (one, other) in forwards.chances(merchant).iter().zip(backwards.chances(merchant)) {
            assert!(one.0 == other.0 && (one.1 - other.1).abs() <= 1e-12, "{merchant:?}: {one:?}, {other:?}");
        }
    }
}
