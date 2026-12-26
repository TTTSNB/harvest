//! Merchant names, money between accounts and day coverage, on invented charges.
use harvest_core::{
    file::{
        days::{cover, Cover, Missing, Month, NoPaper, PaperDays},
        links::{settle, Alone, Charge, Link, PaidFrom, Relation, Said},
        merchant::{alike, carrier, common, is_check, key, Key},
    },
    model::{
        ids::{AccountId, TransactionId},
        Filing, Use,
    },
    money::Money,
    read::{Date, Kind},
};
use harvest_synth::household::{self as hh, household, Household, Meaning, Row, Speaks, Type};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod oracle;

const SEED: u64 = 4_100;

/// How many households a property tries; more through the environment.
fn households(usual: u64) -> u64 {
    std::env::var("HARVEST_HOUSEHOLDS").ok().and_then(|v| v.parse().ok()).unwrap_or(usual)
}

fn account(n: usize) -> AccountId {
    AccountId::parse(&format!("https://github.com/TTTSNB/harvest/id/a/{n:032x}")).expect("an account id")
}

fn charge_id(n: usize) -> TransactionId {
    TransactionId::parse(&format!("https://github.com/TTTSNB/harvest/id/t/{n:032x}")).expect("a charge id")
}

fn date(month: u8, day: u8) -> Date {
    Date { year: 2025, month, day }
}

fn cents(n: i64) -> Money {
    Money::from_cents(n)
}

// ---- F1: merchants

#[test]
fn keys_by_hand() {
    let table = [
        ("RIVER HARDWARE #0412 DOVER NH", Some("RIVER HARDWARE DOVER")),
        ("12/23 RIVER HARDWARE DOVER NH", Some("RIVER HARDWARE DOVER")),
        ("River Hardware 12/23/26 Dover NH", Some("RIVER HARDWARE DOVER")),
        ("12-23 PRAIRIE", Some("PRAIRIE")),
        ("BIGSHOP MKTPL*2K3AB19", Some("BIGSHOP MKTPL")),
        ("BIGSHOP MKTPL*ZZ81Q", Some("BIGSHOP MKTPL")),
        ("BIGSHOP MKTPL*QWERTYU", Some("BIGSHOP MKTPL * QWERTYU")),
        ("QX *CORNER CAFE", Some("QX * CORNER CAFE")),
        ("CORNER CAFE", Some("CORNER CAFE")),
        ("7-TWELVE 33121 SALEM MA", Some("7 TWELVE SALEM")),
        ("MOTEL 6 DOVER NH", Some("MOTEL 6 DOVER")),
        ("PRAIRIE 01/14", Some("PRAIRIE")),
        ("CO OP", Some("CO OP")),
        ("7-11 DOVER NH", Some("7 11 DOVER")),
        ("JOE'S DINER 603-555-0100 NH", Some("JOES DINER")),
        ("CHECK 1088", Some("CHECK")),
        ("CHECK 12", Some("CHECK 12")),
        ("12345", None),
        ("* &", None),
        ("ACH DEBIT 99812", None),
        ("ACH DEBIT 99812 RIVER POWER", Some("RIVER POWER")),
        ("ZELLE TO 6035550100", None),
        ("ZELLE TO JOHN SMITH", Some("JOHN SMITH")),
        ("POS PURCHASE 123456", None),
        ("PAYPAL *", None),
        ("PAYPAL *CORNER CAFE", Some("CORNER CAFE")),
        ("SMITH & CO", Some("SMITH & CO")),
        ("CAF\u{c9} ROMA", Some("CAFE ROMA")),
        ("CAFE\u{301} ROMA", Some("CAFE ROMA")),
        ("JOE\u{2018}S DINER", Some("JOES DINER")),
        // Each accented letter is its plain capital.
        ("\u{c5}ngstr\u{f6}m Lab", Some("ANGSTROM LAB")),
        ("FRAN\u{c7}OIS BAKERY DOVER NH", Some("FRANCOIS BAKERY DOVER")),
        ("TRATTORIA FORL\u{cc}", Some("TRATTORIA FORLI")),
        ("EL NI\u{d1}O TACOS", Some("EL NINO TACOS")),
        ("DVO\u{158}\u{c1}K MUSIC", Some("DVORAK MUSIC")),
        ("\u{160}KODA SERVICE", Some("SKODA SERVICE")),
        ("M\u{dc}LLER DAIRY", Some("MULLER DAIRY")),
        ("L\u{dd}DIA CRAFTS", Some("LYDIA CRAFTS")),
        ("\u{17b}UBR OUTFITTERS", Some("ZUBR OUTFITTERS")),
        ("", None),
    ];
    for (text, wanted) in table {
        assert_eq!(key(text).as_ref().map(Key::as_str), wanted, "{text}");
    }
    for text in ["CHECK 1088", "CHECK 12", "CHECK", "CHECK PAID 7", "CHECK NO 1002", "CHECK 1088 NH", "CHECK 12 NH"] {
        assert!(is_check(&key(text).unwrap()), "{text}");
    }
    assert_eq!(format!("{:?}", key("RIVER HARDWARE").unwrap()), "Key(..)", "no text in Debug");
    for text in ["CHECK CASHERS DOVER", "CHECKERS"] {
        assert!(!is_check(&key(text).unwrap()), "{text}");
    }
}

#[test]
fn a_carrier_is_who_the_text_begins_with() {
    for (text, wanted) in [
        ("PAYPAL *SHOP CEDAR", Some("PAYPAL")),
        ("ACH DEBIT 99812 VENMO 6035550100", Some("VENMO")),
        // It pays people and has no list of its own: the payee, or nobody.
        ("ZELLE TO JOHN SMITH", Some("JOHN SMITH")),
        ("ZELLE TO 6035550100", None),
        ("QX *CORNER CAFE", Some("QX")),
        ("PAYAPP PURCHASE 12/23", Some("PAYAPP PURCHASE")),
        ("SHOP CEDAR #12", Some("SHOP CEDAR")),
        ("12345", None),
    ] {
        assert_eq!(carrier(text).as_ref().map(Key::as_str), wanted, "{text}");
    }
}

#[test]
fn same_shop_is_offered_only_for_likely_pairs() {
    let k = |t: &str| key(t).unwrap();
    assert!(!alike(&k("ALDER BAKERY DOVER NH"), &k("BIRCH BOOKS DOVER NH"), &[]));
    assert!(alike(&k("RIVER HARDWARE DOVER"), &k("RIVER HARDWARE SALEM"), &[]));
    assert!(alike(&k("PRAIRIE"), &k("PRAIRIE SALEM"), &[]), "one word of six letters or more");
    assert!(alike(&k("PRAIRIE SALEM"), &k("PRAIRIE"), &[]), "either way round");
    assert!(!alike(&k("PRAIRIE DOVER"), &k("PRAIRIE SALEM"), &[]), "both say more, and differ");
    assert!(!alike(&k("RIVER"), &k("RIVER SALEM"), &[]), "five letters are not enough");
    // Who took the card is not who was paid.
    assert!(alike(&k("QX *CORNER CAFE"), &k("CORNER CAFE"), &[]));
    assert!(alike(&k("QX *CORNER CAFE"), &k("ZB *CORNER CAFE"), &[]), "a processor before a star on both sides");
    assert!(!alike(&k("QX *CORNER CAFE"), &k("QX *NOODLE LANTERN"), &[]));
    // Small words name nobody, and what follows them still has to agree.
    assert!(!alike(&k("FOOD AT NOODLE LANTERN"), &k("FOOD AT CORNER CAFE"), &[]));
    assert!(alike(&k("THE CORNER CAFE"), &k("CORNER CAFE OF DOVER"), &[]));
    assert!(!alike(&k("THE OF AND"), &k("A ON IN FOR"), &[]), "nothing left is no name");
    let opened: Vec<Key> = ["ALDER", "BIRCH", "CEDAR", "MAPLE", "ASPEN", "HAZEL", "ROWAN", "LARCH", "OLIVE", "PLANE"]
        .iter()
        .map(|s| k(&format!("PURCHASE AUTHORIZED ON 03/04 {s}")))
        .collect();
    assert!(!alike(&opened[0], &opened[1], &common(&opened)), "a bank's own opening words before ten shops");
    let shops = ["ALDER", "BIRCH", "CEDAR", "MAPLE", "ASPEN", "HAZEL", "ROWAN", "LARCH", "OLIVE", "PLANE"];
    let keys: Vec<Key> = shops.iter().map(|s| k(&format!("WEB ORDER AT 03/04 {s}"))).collect();
    let lead = common(&keys);
    assert!(!lead.is_empty());
    assert!(!alike(&keys[0], &keys[1], &lead));
    assert!(common(&keys[..9]).is_empty(), "nine keys are not enough");
    assert!(alike(&k("WEB ORDER AT RIVER HARDWARE DOVER"), &k("WEB ORDER AT RIVER HARDWARE SALEM"), &lead));
}

// ---- hand-made charges

fn charge(n: usize, on: usize, day: u8, amount: i64, kind: Kind) -> Charge {
    Charge {
        id: charge_id(n),
        account: account(on),
        day: Some(date(3, day)),
        printed: cents(amount),
        fee: None,
        kind,
        speaks: None,
        through: None,
        merchant: None,
        carrier: None,
        digits: vec![],
        filed: None,
        held: false,
        reference: None,
    }
}

/// A charge of account 9, the app, that says where its money came from or went.
fn load(n: usize, day: u8, amount: i64) -> Charge {
    Charge { speaks: Some(Relation::Load), ..charge(n, 9, day, amount, Kind::Transfer) }
}

fn app_paid(n: usize, day: u8, amount: i64, through: &str) -> Charge {
    Charge { speaks: Some(Relation::Behind), through: Some(through.to_owned()), ..charge(n, 9, day, amount, Kind::Paid) }
}

/// A bank row of account 0 that pays merchant 1.
fn bank(n: usize, day: u8, amount: i64) -> Charge {
    let kind = if amount < 0 { Kind::Received } else { Kind::Paid };
    Charge { merchant: Some(1), carrier: Some(1), ..charge(n, 0, day, amount, kind) }
}

/// Every account 0 to 9 has a statement from January to June.
fn all_covered() -> Cover {
    let papers: Vec<PaperDays> = (0..10)
        .map(|n| PaperDays {
            account: account(n),
            export: false,
            opening: Some(date(1, 1)),
            first: date(1, 1),
            last: date(6, 30),
            balances: None,
        })
        .collect();
    cover(&papers, &[], &[], date(9, 1))
}

fn route(to: &[usize]) -> Said {
    let from = Date { year: 2000, month: 1, day: 1 };
    Said { routes: HashMap::from([(1, vec![(from, to.iter().map(|&n| account(n)).collect())])]), ..Said::default() }
}

fn pair(with: usize, relation: Relation, speaker: bool) -> Option<Link> {
    Some(Link::Pair { with: charge_id(with), relation, speaker })
}

fn run(charges: &[Charge], said: &Said) -> HashMap<TransactionId, Link> {
    let got = settle(charges, said, &all_covered());
    assert_eq!(got, oracle::settle(charges, said, &all_covered()), "the slow version agrees");
    got
}

/// The charges and answers of `run_taught`: he has once said which row at each bank was a payment
/// of the app, and the rows that teach it stand in May, numbered from 900.
fn taught_input(charges: &[Charge], said: &Said, app: usize, banks: &[usize]) -> (Vec<Charge>, Said) {
    let (mut charges, mut said) = (charges.to_vec(), said.clone());
    for &on in banks {
        let (s, t) = (900 + 2 * on, 901 + 2 * on);
        charges.push(Charge { account: account(app), day: Some(date(5, 2)), ..app_paid(s, 1, 7_777, "teach") });
        charges.push(Charge { account: account(on), day: Some(date(5, 3)), ..bank(t, 1, 7_777) });
        said.same.push([charge_id(s), charge_id(t)]);
    }
    (charges, said)
}

/// As `run`, after he has once said which row at each bank was a payment of the app.
fn run_taught(charges: &[Charge], said: &Said, app: usize, banks: &[usize]) -> HashMap<TransactionId, Link> {
    let (charges, said) = taught_input(charges, said, app, banks);
    run(&charges, &said)
}

/// `settle` alone, so that a test fails by its own lines; `agrees` then holds the slow version to it.
struct Fast(Vec<(Vec<Charge>, Said)>);

impl Fast {
    fn taught(&mut self, charges: &[Charge], said: &Said, app: usize, banks: &[usize]) -> HashMap<TransactionId, Link> {
        let (charges, said) = taught_input(charges, said, app, banks);
        let got = settle(&charges, &said, &all_covered());
        self.0.push((charges, said));
        got
    }

    fn agrees(self) {
        for (charges, said) in self.0 {
            run(&charges, &said);
        }
    }
}

fn of(got: &HashMap<TransactionId, Link>, n: usize) -> Option<Link> {
    got.get(&charge_id(n)).cloned()
}

fn open(got: &HashMap<TransactionId, Link>, n: usize) -> bool {
    matches!(of(got, n), Some(Link::Open(_)))
}

// ---- F2: links

#[test]
fn a_load_a_transfer_out_and_a_card_payment_move() {
    let got = run(&[load(1, 10, -5_000), bank(2, 11, 5_000)], &route(&[9]));
    assert_eq!(of(&got, 1), pair(2, Relation::Load, true));
    assert_eq!(of(&got, 2), pair(1, Relation::Load, false));
    let got = run(&[load(1, 10, 5_000), bank(2, 11, -5_000)], &route(&[9]));
    assert_eq!(of(&got, 2), pair(1, Relation::Load, false));
    let paid = Charge { speaks: Some(Relation::Card), ..charge(1, 2, 10, -5_000, Kind::Payment) };
    let got = run(&[paid.clone(), bank(2, 12, 5_000)], &route(&[2]));
    assert_eq!(of(&got, 1), pair(2, Relation::Card, true));
    let other_card = Charge { merchant: Some(1), ..charge(2, 3, 10, 5_000, Kind::BalanceTransfer) };
    assert_eq!(of(&run(&[paid, other_card], &route(&[2])), 2), pair(1, Relation::Card, false));
}

#[test]
fn a_payment_behind_the_app_has_one_twin_with_the_same_sign() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    for amount in [5_000, -5_000] {
        let got = run_taught(&[app_paid(1, 10, amount, "Town Bank x-1010"), bank(2, 11, amount)], &said, 9, &[0]);
        assert_eq!(of(&got, 1), pair(2, Relation::Behind, true));
        assert_eq!(of(&got, 2), pair(1, Relation::Behind, false));
    }
    // A pay-list row speaks without a word for the account: he names it once.
    let listed = Charge { speaks: Some(Relation::Behind), ..charge(1, 8, 10, 5_000, Kind::Paid) };
    assert_eq!(of(&run(&[listed.clone(), bank(2, 11, 5_000)], &said), 1), Some(Link::NoSource));
    let from = PaidFrom { number: 1, about: Ok(account(8)), through: None, to: vec![account(0)], not_from: vec![] };
    let said = Said { paid_from: vec![from], ..Said::default() };
    assert_eq!(of(&run_taught(&[listed, bank(2, 11, 5_000)], &said, 8, &[0]), 2), pair(1, Relation::Behind, false));
}

#[test]
fn evidence_ends_at_five_days_and_candidates_at_fifteen() {
    let speaker = load(1, 10, -5_000);
    assert_eq!(of(&run(&[speaker.clone(), bank(2, 15, 5_000)], &route(&[9])), 2), pair(1, Relation::Load, false));
    let got = run(&[speaker.clone(), bank(2, 16, 5_000)], &route(&[9]));
    assert!(open(&got, 1) && open(&got, 2), "six days: asked");
    assert!(open(&run(&[speaker.clone(), bank(2, 25, 5_000)], &route(&[9])), 2));
    let got = run(&[speaker.clone(), bank(2, 26, 5_000)], &route(&[9]));
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::Moved)));
    let got = run(&[speaker.clone(), bank(2, 11, 5_001)], &route(&[9]));
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::Moved)), "one cent off");
    // No route and no ending in the text: an equal amount alone proves nothing.
    let got = run(&[speaker.clone(), bank(2, 11, 5_000)], &Said::default());
    assert!(open(&got, 1) && open(&got, 2));
    // The ending of the speaker's account in the bank text is evidence.
    let said = Said { endings: vec![("9999".to_owned(), account(9))], ..Said::default() };
    let named = Charge { digits: vec!["9999".to_owned()], ..bank(2, 11, 5_000) };
    assert_eq!(of(&run(&[speaker, named], &said), 2), pair(1, Relation::Load, false));
}

#[test]
fn equal_amounts_pair_in_order_or_are_all_asked() {
    let four = [load(1, 3, -5_000), load(2, 8, -5_000), bank(3, 4, 5_000), bank(4, 9, 5_000)];
    let got = run(&four, &route(&[9]));
    assert_eq!(of(&got, 1), pair(3, Relation::Load, true));
    assert_eq!(of(&got, 2), pair(4, Relation::Load, true));
    let got = run(&[load(1, 3, -5_000), bank(3, 4, 5_000), bank(4, 5, 5_000)], &route(&[9]));
    assert_eq!(of(&got, 1), Some(Link::Open(vec![charge_id(3), charge_id(4)].into())));
    assert_eq!(of(&got, 3), Some(Link::Open(vec![charge_id(1)].into())));
    assert!(open(&got, 4));
}

#[test]
fn a_fee_inside_a_transfer_out_is_not_at_the_bank() {
    let out = Charge { fee: Some(cents(175)), ..load(1, 10, 10_000) };
    let got = run(&[out.clone(), bank(2, 11, -9_825)], &route(&[9]));
    assert_eq!(of(&got, 2), pair(1, Relation::Load, false));
    let got = run(&[out, bank(2, 11, -10_000)], &route(&[9]));
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::Moved)));
}

#[test]
fn a_payment_and_its_fee_row_are_one_speaker() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let part = |n, amount| Charge { reference: Some("R1".to_owned()), ..app_paid(n, 10, amount, "x-1010") };
    let got = run_taught(&[part(1, 5_000), part(2, 175), bank(3, 11, 5_175)], &said, 9, &[0]);
    assert_eq!(of(&got, 1), pair(3, Relation::Behind, true));
    assert_eq!(of(&got, 2), pair(3, Relation::Behind, true));
    assert_eq!(of(&got, 3), pair(1, Relation::Behind, false), "the larger row speaks for both");
    // A fee that equals its payment.
    let got = run_taught(&[part(1, 175), part(2, 175), bank(3, 11, 350)], &said, 9, &[0]);
    assert_eq!(of(&got, 2), pair(3, Relation::Behind, true));
}

#[test]
fn what_may_never_pair() {
    let speaker = load(1, 10, -5_000);
    let partner = bank(2, 11, 5_000);
    let no = [
        Charge { account: account(9), ..partner.clone() },
        Charge { day: None, ..partner.clone() },
        Charge { held: true, ..partner.clone() },
        Charge { kind: Kind::Hold, ..partner.clone() },
        Charge { kind: Kind::Pending, ..partner.clone() },
        Charge { kind: Kind::Fee, ..partner.clone() },
        Charge { through: Some("x".to_owned()), ..partner.clone() },
    ];
    for (i, silent) in no.into_iter().enumerate() {
        let got = run(&[speaker.clone(), silent], &route(&[9]));
        assert_eq!(of(&got, 1), Some(Link::Alone(Alone::Moved)), "case {i}");
    }
    let filed = Charge { kind: Kind::Pending, filed: Some(Filing::Whole(Use::Personal)), ..partner.clone() };
    assert_eq!(of(&run(&[speaker.clone(), filed], &route(&[9])), 2), pair(1, Relation::Load, false));
    let said = Said { not_same: vec![[charge_id(2), charge_id(1)]], ..route(&[9]) };
    let got = run(&[speaker.clone(), partner], &said);
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::Moved)));
    // His "same money" joins what days apart would not, and leaves the other to the search.
    let said = Said { same: vec![[charge_id(3), charge_id(1)]], ..route(&[9]) };
    let got = run(&[speaker, bank(2, 11, 5_000), Charge { day: Some(date(5, 1)), ..bank(3, 1, 5_000) }], &said);
    assert_eq!(of(&got, 1), pair(3, Relation::Load, true));
    assert!(!matches!(of(&got, 2), Some(Link::Pair { .. } | Link::Open(_))));
}

/// Spec section 5 step 2 as written settles the app payment with the other purchase, so that the
/// payment counts twice (app row and its late bank row) and the other purchase not at all.
#[test]
fn a_late_bank_row_beside_an_equal_purchase_is_asked() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let got = run(&[app_paid(1, 10, 4_000, "x-1010"), bank(2, 12, 4_000), bank(3, 18, 4_000)], &said);
    assert!(open(&got, 1) && open(&got, 2) && open(&got, 3));
}

/// The twin lies on a paper not added yet: an equal purchase must not stand in for it.
#[test]
fn an_equal_purchase_at_the_edge_of_the_papers_does_not_stand_in() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let paper = PaperDays {
        account: account(0),
        export: false,
        opening: Some(date(3, 1)),
        first: date(3, 1),
        last: date(3, 31),
        balances: None,
    };
    let short = cover(&[paper], &[], &[], date(9, 1));
    // The second: the days 5 either side are covered, but a bank row may come later than that.
    for (paid, bought) in [(30, 29), (21, 23)] {
        let got = settle(&[app_paid(1, paid, 4_000, "x-1010"), bank(2, bought, 4_000)], &said, &short);
        assert!(open(&got, 1) && open(&got, 2), "paid on {paid} March");
    }
    let teach = [
        Charge { day: Some(date(5, 2)), ..app_paid(8, 1, 7_777, "teach") },
        Charge { day: Some(date(5, 3)), ..bank(9, 1, 7_777) },
    ];
    let said = Said { same: vec![[charge_id(8), charge_id(9)]], ..said };
    let rows = [app_paid(1, 16, 4_000, "x-1010"), bank(2, 18, 4_000), teach[0].clone(), teach[1].clone()];
    let got = settle(&rows, &said, &short);
    assert_eq!(of(&got, 2), pair(1, Relation::Behind, false), "covered for the 15 days after");
}

/// The bank row of the first payment is 8 days late. It is dropped for both having better, but the
/// later payment is not settled: then the first may not be either.
#[test]
fn a_dropped_candidate_comes_back_when_one_side_of_it_stays_unpaired() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let app = |n, day| app_paid(n, day, 4_000, "x-1010");
    let rows = [app(1, 10), bank(2, 15, 4_000), bank(3, 18, 4_000), app(4, 21), bank(5, 23, 4_000)];
    let got = run(&rows, &said);
    assert!((1..=5).all(|n| open(&got, n)), "{got:?}");
}

/// An equal amount on a near day proves nothing until he has said what the app is called there.
#[test]
fn a_payment_behind_the_app_is_asked_until_its_bank_text_is_known() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let rows = [app_paid(1, 10, 5_000, "x-1010"), bank(2, 11, 5_000)];
    assert!(open(&run(&rows, &said), 1));
    assert_eq!(of(&run_taught(&rows, &said, 9, &[0]), 1), pair(2, Relation::Behind, true));
    // Once known, an equal amount under another text is still asked.
    let other = Charge { merchant: Some(2), carrier: Some(2), ..bank(2, 11, 5_000) };
    assert!(open(&run_taught(&[rows[0].clone(), other], &said, 9, &[0]), 1));
}

#[test]
fn a_smaller_row_that_may_be_a_part_holds_the_app_row() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let app = app_paid(1, 9, 2_500, "x-1010");
    let half = bank(2, 15, 1_250);
    // Nothing known: any smaller row.
    assert_eq!(of(&run(&[app.clone(), half.clone()], &said), 1), Some(Link::Open(vec![charge_id(2)].into())));
    assert_eq!(of(&run_taught(&[app.clone(), half], &said, 9, &[0]), 1), Some(Link::Open(vec![charge_id(2)].into())));
    // The text known, a row with another is no part of it.
    let shop = Charge { merchant: Some(2), carrier: Some(2), ..bank(3, 10, 1_250) };
    let got = run_taught(&[app, shop], &said, 9, &[0]);
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::NotShown(vec![account(0)]))));
}

/// The bank names who carried the money, then the shop: what he says of one shop holds for all.
#[test]
fn a_row_under_the_known_carrier_is_the_apps_and_a_nearer_one_is_asked() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let app = app_paid(1, 3, 2_500, "x-1010");
    // Cedar under the carrier on the 4th; Birch, bought at the counter, on the 5th.
    let cedar = Charge { merchant: Some(2), ..bank(2, 4, 2_500) };
    let birch = Charge { merchant: Some(3), carrier: Some(3), ..bank(3, 5, 2_500) };
    let got = run_taught(&[app.clone(), cedar.clone(), birch.clone()], &said, 9, &[0]);
    assert_eq!((of(&got, 1), of(&got, 3)), (pair(2, Relation::Behind, true), None));
    // A bank that prints no carrier: neither is the app's by its text, and both are asked.
    let plain = Charge { carrier: Some(2), ..cedar.clone() };
    let got = run_taught(&[app.clone(), plain, birch.clone()], &said, 9, &[0]);
    assert!(open(&got, 1) && open(&got, 2) && open(&got, 3));
    // A row under another text that fits the day as well or better is asked too.
    for day in [3, 4] {
        let other = Charge { day: Some(date(3, day)), ..birch.clone() };
        let got = run_taught(&[app.clone(), cedar.clone(), other], &said, 9, &[0]);
        assert!(open(&got, 1) && open(&got, 2) && open(&got, 3), "the {day}th");
    }
}

#[test]
fn a_full_pair_is_asked_when_a_smaller_row_stands_as_near() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let app = app_paid(1, 3, 2_500, "x-1010");
    let full = bank(2, 5, 2_500);
    // The part left after the app's balance, on the day itself.
    let got = run_taught(&[app.clone(), full.clone(), bank(3, 3, 1_250)], &said, 9, &[0]);
    assert!(open(&got, 1) && open(&got, 2));
    // A smaller row farther off than the partner is another payment's.
    let got = run_taught(&[app.clone(), full.clone(), bank(3, 9, 1_250)], &said, 9, &[0]);
    assert_eq!(of(&got, 1), pair(2, Relation::Behind, true));
    // His word on the pair stands.
    let mut told = said.clone();
    told.same.push([charge_id(1), charge_id(2)]);
    let got = run_taught(&[app, full, bank(3, 3, 1_250)], &told, 9, &[0]);
    assert_eq!(of(&got, 1), pair(2, Relation::Behind, true));
}

/// What a row is offered while it is held.
fn offered(got: &HashMap<TransactionId, Link>, n: usize) -> Vec<TransactionId> {
    let Some(Link::Open(list)) = of(got, n) else { panic!("row {n} is not held: {:?}", of(got, n)) };
    let mut list = list.to_vec();
    list.sort();
    list
}

/// Two payments of 50.00 and 100.00 within days, each half from the app's balance: the part of the
/// larger (rows 4) equals the whole of the smaller (row 3 is its part). Under the taught carrier the
/// 50.00 pair by amount alone must not stand, for it may be the part of the 100.00.
#[test]
fn a_part_is_not_taken_for_the_whole_of_another_payment() {
    let mut fast = Fast(vec![]);
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    // 1: 50.00 app, 3: its part, 25.00; 2: 100.00 app, 4: its part, 50.00.
    let rows = [app_paid(1, 16, 5_000, "x-1010"), app_paid(2, 17, 10_000, "x-1010"), bank(3, 24, 2_500), bank(4, 19, 5_000)];
    let got = fast.taught(&rows, &said, 9, &[0]);
    assert!(open(&got, 1), "the 50.00 app row is asked: {:?}", of(&got, 1));
    assert_ne!(of(&got, 1), pair(4, Relation::Behind, true));
    assert_ne!(of(&got, 4), pair(1, Relation::Behind, false));
    assert_eq!(offered(&got, 1), vec![charge_id(3), charge_id(4)]);
    // The 100.00 is offered only the free row: offering it the contested 50.00 row too, to say the
    // truth in one go, holds 14.08 in 100 rows once taught, over the ceiling of 14.
    assert_eq!(offered(&got, 2), vec![charge_id(3)]);
    // The truth in one go: each part with its payment.
    let mut told = said.clone();
    told.same = vec![[charge_id(1), charge_id(3)], [charge_id(2), charge_id(4)]];
    let got = fast.taught(&rows, &told, 9, &[0]);
    assert_eq!((of(&got, 1), of(&got, 2)), (pair(3, Relation::Behind, true), pair(4, Relation::Behind, true)));
    // The small one first: the 100.00 is then offered the row that is left.
    let mut first = said.clone();
    first.same = vec![[charge_id(1), charge_id(3)]];
    let got = fast.taught(&rows, &first, 9, &[0]);
    assert_eq!(of(&got, 1), pair(3, Relation::Behind, true));
    assert_eq!(offered(&got, 2), vec![charge_id(4)]);
    // The large one first: the 50.00 is then asked about the part that is left.
    let mut large = said.clone();
    large.same = vec![[charge_id(2), charge_id(4)]];
    let got = fast.taught(&rows, &large, 9, &[0]);
    assert_eq!(of(&got, 2), pair(4, Relation::Behind, true));
    assert_eq!(offered(&got, 1), vec![charge_id(3)]);
    fast.agrees();
}

/// The result of a row with a held list sorted, to compare runs.
fn norm(got: &HashMap<TransactionId, Link>, n: usize) -> Option<Link> {
    match of(got, n) {
        Some(Link::Open(list)) => {
            let mut list = list.to_vec();
            list.sort();
            Some(Link::Open(list.into()))
        }
        other => other,
    }
}

/// X, 2X and 4X: the 200.00 is too far from the 50.00 pair's bank row to rival it, but it rivals the
/// 100.00 pair, whose 50.00 part is then the whole of the smallest. The rivals grow: the 100.00 is one.
fn chain() -> Vec<Charge> {
    vec![
        app_paid(1, 1, 20_000, "x-1010"),
        app_paid(2, 12, 10_000, "x-1010"),
        app_paid(3, 18, 5_000, "x-1010"),
        bank(4, 9, 10_000),
        bank(5, 20, 5_000),
        bank(6, 26, 2_500),
    ]
}

#[test]
fn a_chain_of_parts_is_asked_to_its_end() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let mut fast = Fast(vec![]);
    let got = fast.taught(&chain(), &said, 9, &[0]);
    assert!(open(&got, 2), "the 100.00 is asked: {:?}", of(&got, 2));
    assert!(open(&got, 3), "the 50.00 is asked: {:?}", of(&got, 3));
    assert_eq!(offered(&got, 3), vec![charge_id(5), charge_id(6)]);
    let want: Vec<_> = (1..=6).map(|n| norm(&got, n)).collect();
    // The same in any order of the rows.
    for seed in 1..=12 {
        let mut rows = chain();
        shuffle(&mut rows, seed);
        let got = fast.taught(&rows, &said, 9, &[0]);
        assert_eq!((1..=6).map(|n| norm(&got, n)).collect::<Vec<_>>(), want, "order {seed}");
    }
    // His word on the 100.00 pair ends the chain there: the 200.00 is 19 days from the 50.00's bank row.
    let mut told = said.clone();
    told.same.push([charge_id(2), charge_id(4)]);
    let got = fast.taught(&chain(), &told, 9, &[0]);
    assert_eq!((of(&got, 2), of(&got, 3)), (pair(4, Relation::Behind, true), pair(5, Relation::Behind, true)));
    fast.agrees();
}

/// A payment that is itself in an open cluster is a rival too, and a third payment does not
/// hide the hole.
#[test]
fn a_rival_in_an_open_cluster_counts() {
    let mut fast = Fast(vec![]);
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    // Two 100.00 app rows and one bank row of 100.00: their cluster is open; the 50.00 pair is asked.
    let rows = [
        app_paid(1, 16, 5_000, "x-1010"),
        app_paid(2, 17, 10_000, "x-1010"),
        app_paid(5, 17, 10_000, "x-1010"),
        bank(3, 24, 2_500),
        bank(4, 19, 5_000),
        bank(6, 18, 10_000),
    ];
    let got = fast.taught(&rows, &said, 9, &[0]);
    assert!(open(&got, 2) && open(&got, 5), "the equal payments are asked");
    assert!(open(&got, 1), "the 50.00 is asked: {:?}", of(&got, 1));
    assert_ne!(of(&got, 1), pair(4, Relation::Behind, true));
    fast.agrees();
}

/// "It was paid another way" about the 100.00 is his word, and then it has no bank row to
/// rival: the 50.00 pair stands, and so does the 25.00 row that is 8 days off. That is 175.00 for
/// payments of 150.00 and nothing is shown, as with any false word (W2-filing.md section 5); what
/// the mend gives is that he is first asked.
#[test]
fn a_false_word_about_the_larger_is_his_own() {
    let mut fast = Fast(vec![]);
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let rows = [app_paid(1, 16, 5_000, "x-1010"), app_paid(2, 17, 10_000, "x-1010"), bank(3, 24, 2_500), bank(4, 19, 5_000)];
    // Before his word both are asked.
    let got = fast.taught(&rows, &said, 9, &[0]);
    assert!(open(&got, 1) && open(&got, 2));
    let mut other = said;
    other.paid_from.push(PaidFrom { number: 77, about: Err(charge_id(2)), through: None, to: vec![], not_from: (0..10).map(account).collect() });
    let got = fast.taught(&rows, &other, 9, &[0]);
    assert_eq!((of(&got, 1), of(&got, 2), of(&got, 3)), (pair(4, Relation::Behind, true), None, None));
    fast.agrees();
}

// ---- F3: sources and routes

#[test]
fn a_route_holds_from_its_first_day_until_the_next() {
    let from = |day: u8, to: &[usize]| (date(3, day), to.iter().map(|&n| account(n)).collect::<Vec<_>>());
    let said = Said { routes: HashMap::from([(1, vec![from(10, &[9]), from(20, &[])])]), ..Said::default() };
    let got = run(&[bank(1, 9, 5_000), bank(2, 10, 5_000), bank(3, 20, 5_000)], &said);
    assert!(of(&got, 1).is_none(), "the day before");
    assert_eq!(of(&got, 2), Some(Link::Alone(Alone::NotShown(vec![account(9)]))));
    assert!(of(&got, 3).is_none(), "a later rule with no route ends it");
}

#[test]
fn an_unknown_source_holds_every_row_with_its_word_until_answered() {
    let rows = [
        app_paid(1, 5, 4_000, "Card x-5678"),
        app_paid(2, 20, 7_000, "Card x-5678"),
        bank(3, 6, 4_000),
    ];
    let got = run(&rows, &Said::default());
    assert_eq!(of(&got, 1), Some(Link::NoSource));
    assert_eq!(of(&got, 2), Some(Link::NoSource));
    assert_eq!(of(&got, 3), None, "the bank row is an ordinary charge until he answers");
    let answer = |to: &[usize], not: &[usize]| PaidFrom {
        number: 1,
        about: Ok(account(9)),
        through: Some("Card x-5678".to_owned()),
        to: to.iter().map(|&n| account(n)).collect(),
        not_from: not.iter().map(|&n| account(n)).collect(),
    };
    let said = Said { paid_from: vec![answer(&[0], &[])], ..Said::default() };
    let got = run_taught(&rows, &said, 9, &[0]);
    assert_eq!(of(&got, 3), pair(1, Relation::Behind, false));
    assert_eq!(of(&got, 2), Some(Link::Alone(Alone::NotShown(vec![account(0)]))));
    // "None of these": the rows count.
    let none = Said { paid_from: vec![answer(&[], &[0, 1])], ..Said::default() };
    let got = run(&rows, &none);
    assert_eq!((of(&got, 1), of(&got, 2)), (None, None));
    // A new account with an equal amount: asked again. Without one: not.
    let mut more = rows.to_vec();
    more.push(Charge { account: account(4), ..bank(4, 9, 1_234) });
    assert_eq!(of(&run(&more, &none), 1), None);
    more.push(Charge { account: account(4), ..bank(5, 6, 4_000) });
    let got = run(&more, &none);
    assert_eq!((of(&got, 1), of(&got, 2)), (Some(Link::NoSource), Some(Link::NoSource)));
    // His word about one payment wins over the one about the account.
    let one = PaidFrom { number: 1, about: Err(charge_id(2)), through: None, to: vec![], not_from: vec![account(0)] };
    let said = Said { paid_from: vec![answer(&[0], &[]), one], ..Said::default() };
    assert_eq!(of(&run(&rows, &said), 2), None);
}

#[test]
fn digits_that_fit_two_accounts_are_asked() {
    let endings = vec![("5678".to_owned(), account(0)), ("5678".to_owned(), account(4))];
    let rows = [app_paid(1, 5, 4_000, "Card x-5678"), bank(2, 6, 4_000)];
    let got = run(&rows, &Said { endings, ..Said::default() });
    assert_eq!(of(&got, 1), Some(Link::NoSource));
}

#[test]
fn a_source_that_is_not_covered_counts_until_the_paper_comes() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let got = settle(&[app_paid(1, 10, 5_000, "x-1010")], &said, &Cover::default());
    assert_eq!(of(&got, 1), None);
    let got = run(&[app_paid(1, 10, 5_000, "x-1010")], &said);
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::NotShown(vec![account(0)]))), "covered: its paper should show it");
}

/// Cards 2 and 3 are paid from the bank under one text.
#[test]
fn two_cards_under_one_text_settle_after_one_answer() {
    let mut rows = Vec::new();
    for i in 0..12usize {
        let day = 2 + 2 * i as u8;
        let amount = 10_000 + 100 * i as i64;
        let card = Charge { speaks: Some(Relation::Card), ..charge(2 * i, 2 + i % 2, day, -amount, Kind::Payment) };
        rows.push(card);
        rows.push(bank(2 * i + 1, day, amount));
    }
    let got = run(&rows, &route(&[2, 3]));
    for i in 0..12 {
        assert_eq!(of(&got, 2 * i), pair(2 * i + 1, Relation::Card, true));
    }
    // An equal amount to both cards in one week: four held, one question.
    let both = |n, on, day| Charge { speaks: Some(Relation::Card), ..charge(n, on, day, -50_000, Kind::Payment) };
    let week = [both(1, 2, 10), both(2, 3, 11), bank(3, 10, 50_000), bank(4, 11, 50_000)];
    let got = run(&week, &route(&[2, 3]));
    assert!((1..=4).all(|n| open(&got, n)));
    // A plumber paid the same amount in a week with one card payment.
    let plumber = Charge { merchant: Some(2), ..bank(5, 12, 50_000) };
    let got = run(&[both(1, 2, 10), bank(3, 10, 50_000), plumber], &route(&[2, 3]));
    assert_eq!((of(&got, 3), of(&got, 5)), (pair(1, Relation::Card, false), None));
}

#[test]
fn a_routed_payment_without_a_partner_says_why() {
    let row = bank(1, 10, 5_000);
    let got = run(std::slice::from_ref(&row), &route(&[2, 3]));
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::NotShown(vec![account(2), account(3)]))));
    let got = settle(std::slice::from_ref(&row), &route(&[2]), &Cover::default());
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::NoPaper(vec![account(2)]))), "no paper at all");
    let paper = PaperDays {
        account: account(2),
        export: false,
        opening: Some(date(1, 1)),
        first: date(1, 1),
        last: date(1, 31),
        balances: None,
    };
    let waiting = cover(std::slice::from_ref(&paper), &[], &[], date(3, 20));
    let got = settle(std::slice::from_ref(&row), &route(&[2]), &waiting);
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::Waiting(vec![account(2)]))));
    let none = NoPaper { account: account(2), from: date(2, 1), to: None };
    let closed = cover(&[paper], &[none], &[], date(3, 20));
    let got = settle(&[row], &route(&[2]), &closed);
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::NoPaper(vec![account(2)]))));
}

// ---- what the review found

#[test]
fn days_only_assumed_beside_a_list_prove_nothing() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let soon = Date { year: 2026, month: 1, day: 8 };
    let c = cover(&[list(0, date(1, 3), date(12, 20), [0, 100])], &[], &[], soon);
    assert_eq!(c.month(&account(0), 2025, 12), Month::Covered, "the calendar may assume them");
    assert!(c.around(&account(0), date(12, 15)) && !c.around(&account(0), date(12, 16)));
    let rows = [
        Charge { day: Some(date(12, 12)), ..app_paid(1, 1, 4_000, "x-1010") },
        Charge { day: Some(date(12, 10)), ..bank(2, 1, 4_000) },
    ];
    let got = settle(&rows, &said, &c);
    assert!(open(&got, 1) && open(&got, 2));
    let late = Charge { day: Some(date(12, 22)), ..app_paid(1, 1, 4_000, "x-1010") };
    assert_eq!(of(&settle(&[late], &said, &c), 1), None, "the list cannot show it: it counts");
    // A statement that prints no opening day and has none before it: only its rows are sure.
    let lone = PaperDays { first: date(3, 20), ..statement(0, None, date(3, 31), [0, 0]) };
    let c = cover(&[lone], &[], &[], date(5, 1));
    assert_eq!(c.month(&account(0), 2025, 3), Month::Covered);
    assert!(!c.around(&account(0), date(3, 15)) && c.around(&account(0), date(3, 26)));
}

#[test]
fn an_ending_is_four_to_six_digits() {
    let rows = [app_paid(1, 10, 4_000, "x-551010"), bank(2, 11, 4_000)];
    for (ending, known) in [("", false), ("0", false), ("10", false), ("010", false), ("1010", true), ("51010", true), ("551010", true), ("0551010", false)] {
        let said = Said { endings: vec![(ending.to_owned(), account(0))], ..Said::default() };
        assert_eq!(of(&run(&rows, &said), 1) != Some(Link::NoSource), known, "{ending}");
    }
    let said = Said { endings: vec![("10".to_owned(), account(0))], ..Said::default() };
    assert_eq!(of(&run(&[app_paid(1, 10, 4_000, "x-10")], &said), 1), Some(Link::NoSource));
    // In a bank text: the same lengths, and the ending of one account only.
    let speaker = load(1, 10, -5_000);
    let text = |word: &str| Charge { digits: vec![word.to_owned()], ..bank(2, 11, 5_000) };
    for (ending, word) in [("123", "XX123"), ("1234567", "1234567"), ("9999", "XX9998")] {
        let said = Said { endings: vec![(ending.to_owned(), account(9))], ..Said::default() };
        assert!(open(&run(&[speaker.clone(), text(word)], &said), 2), "{word}");
    }
    let one = Said { endings: vec![("9999".to_owned(), account(9))], ..Said::default() };
    assert_eq!(of(&run(&[speaker.clone(), text("XX9999")], &one), 2), pair(1, Relation::Load, false));
    let two = Said { endings: vec![("9999".to_owned(), account(9)), ("9999".to_owned(), account(12))], ..Said::default() };
    assert!(open(&run(&[speaker, text("9999")], &two), 2));
}

#[test]
fn a_later_answer_about_one_word_replaces_the_earlier() {
    let answer = |number, to: &[usize], not: &[usize]| PaidFrom {
        number,
        about: Ok(account(9)),
        through: Some("x-7777".to_owned()),
        to: to.iter().map(|&n| account(n)).collect(),
        not_from: not.iter().map(|&n| account(n)).collect(),
    };
    let other = Charge { account: account(1), ..bank(3, 11, 4_000) };
    let rows = [app_paid(1, 10, 4_000, "x-7777"), bank(2, 11, 4_000), other];
    for answers in [vec![answer(1, &[0], &[]), answer(2, &[1], &[0])], vec![answer(2, &[1], &[0]), answer(1, &[0], &[])]] {
        let got = run_taught(&rows, &Said { paid_from: answers, ..Said::default() }, 9, &[1]);
        assert_eq!(of(&got, 1), pair(3, Relation::Behind, true));
        assert_eq!(of(&got, 2), None);
    }
    // A later answer that does not name an account leaves what was said of it.
    let got = run(&rows, &Said { paid_from: vec![answer(1, &[0], &[]), answer(2, &[1], &[])], ..Said::default() });
    assert!(open(&got, 1), "both accounts, and a row on each");
}

/// Two accounts of one known source on the silent side are not paired in order.
#[test]
fn rows_on_two_possible_accounts_are_asked() {
    let both = PaidFrom { number: 1, about: Ok(account(9)), through: Some("x".to_owned()), to: vec![account(0), account(1)], not_from: vec![] };
    let other = Charge { account: account(1), ..bank(4, 21, 4_000) };
    let rows = [app_paid(1, 10, 4_000, "x"), app_paid(2, 20, 4_000, "x"), bank(3, 11, 4_000), other];
    let got = run_taught(&rows, &Said { paid_from: vec![both.clone()], ..Said::default() }, 9, &[0, 1]);
    assert_eq!(of(&got, 1), pair(3, Relation::Behind, true));
    let close = [app_paid(1, 10, 4_000, "x"), app_paid(2, 11, 4_000, "x"), bank(3, 11, 4_000), Charge { account: account(1), ..bank(4, 12, 4_000) }];
    let got = run(&close, &Said { paid_from: vec![both], ..Said::default() });
    assert!((1..=4).all(|n| open(&got, n)));
}

#[test]
fn same_money_is_taken_only_as_far_as_it_can_be() {
    let said = |same: &[[usize; 2]]| Said {
        endings: vec![("1010".to_owned(), account(0))],
        same: same.iter().map(|p| p.map(charge_id)).collect(),
        ..Said::default()
    };
    let far = |n, amount| Charge { day: Some(date(5, 1)), ..bank(n, 1, amount) };
    let rows = [app_paid(1, 10, 4_000, "x-1010"), far(2, 4_000)];
    // One about a charge that is gone is no answer.
    assert_eq!(of(&run(&rows, &said(&[[1, 77], [1, 2]])), 2), pair(1, Relation::Behind, false));
    // Two about one charge give neither.
    let three = [rows[0].clone(), far(2, 4_000), far(3, 4_000)];
    let got = run(&three, &said(&[[1, 2], [1, 3]]));
    assert!(!matches!(of(&got, 1), Some(Link::Pair { .. })));
    // A larger or an opposite bank row is not it; nor a hold, a held charge or one of its own account.
    for row in [far(2, 4_001), far(2, -4_000), Charge { kind: Kind::Hold, ..far(2, 4_000) }, Charge { held: true, ..far(2, 4_000) }, Charge { account: account(9), ..far(2, 4_000) }] {
        let got = run(&[rows[0].clone(), row], &said(&[[1, 2]]));
        assert!(!matches!(of(&got, 1), Some(Link::Pair { .. })));
    }
    // Nor do two opposite or unequal amounts of a load make a pair.
    let got = run(&[load(1, 10, -5_000), far(2, 4_000)], &said(&[[1, 2]]));
    assert_eq!(of(&got, 1), Some(Link::Alone(Alone::Moved)), "a part is only of a payment behind the app");
}

/// "Part of it was paid from the app's own balance": the app row counts in full, the bank row is
/// its twin. The same for a fee taken from the balance.
#[test]
fn a_payment_split_over_balance_and_bank_counts_once_by_his_word() {
    let endings = vec![("1010".to_owned(), account(0))];
    let rows = [app_paid(1, 10, 8_000, "x-1010"), bank(2, 11, 5_000)];
    let mut said = Said { endings, ..Said::default() };
    let got = run(&rows, &said);
    // The smaller row may be the part: he is asked.
    assert_eq!((of(&got, 1), of(&got, 2)), (Some(Link::Open(vec![charge_id(2)].into())), None));
    said.same = vec![[charge_id(2), charge_id(1)]];
    let got = run(&rows, &said);
    assert_eq!(of(&got, 1), pair(2, Relation::Behind, true));
    assert_eq!(of(&got, 2), pair(1, Relation::Behind, false));
    // Not on an account that cannot be the source.
    let elsewhere = Charge { account: account(1), ..bank(2, 11, 5_000) };
    assert_eq!(of(&run(&[rows[0].clone(), elsewhere], &said), 2), None);
    let part = |n, amount| Charge { reference: Some("R1".to_owned()), ..app_paid(n, 10, amount, "x-1010") };
    let got = run(&[part(1, 5_000), part(3, 150), bank(2, 11, 5_000)], &said);
    assert_eq!(of(&got, 3), pair(2, Relation::Behind, true));
}

/// A card list may not say whether money back is a refund or his payment.
#[test]
fn a_refund_without_the_cards_payment_row_is_not_money_moved() {
    let refund = Charge { speaks: Some(Relation::Card), ..charge(1, 4, 10, -20_000, Kind::PaymentOrCredit) };
    let rows = [refund, bank(2, 11, 20_000)];
    let paper = |last| [statement(4, Some(date(2, 1)), last, [0, 0]), statement(0, Some(date(1, 1)), date(6, 30), [0, 0])];
    let got = settle(&rows, &route(&[4]), &cover(&paper(date(3, 20)), &[], &[], date(9, 1)));
    assert!(open(&got, 1) && open(&got, 2), "his payment may be on the next statement");
    let got = settle(&rows, &route(&[4]), &cover(&paper(date(3, 31)), &[], &[], date(9, 1)));
    assert_eq!(of(&got, 2), pair(1, Relation::Card, false));
    // The card says which row is the payment, and that bank row went to another card: the refund
    // must not take this one.
    let said_to = |n: usize, on: usize, day: u8| Charge { speaks: Some(Relation::Card), ..charge(n, on, day, -20_000, Kind::Payment) };
    let week = [
        Charge { speaks: Some(Relation::Card), ..charge(1, 4, 10, -20_000, Kind::PaymentOrCredit) },
        said_to(3, 4, 7),
        bank(2, 10, 20_000),
        bank(4, 5, 20_000),
    ];
    let got = run(&week, &route(&[4]));
    assert!(!matches!(of(&got, 1), Some(Link::Pair { .. })), "the refund is not moved");
}

#[test]
fn no_amount_stops_the_program() {
    for amount in [i64::MIN, i64::MAX] {
        let card = Charge { speaks: Some(Relation::Card), ..charge(1, 4, 10, amount, Kind::Payment) };
        let out = Charge { fee: Some(cents(amount)), ..load(2, 10, i64::MAX) };
        let part = |n| Charge { reference: Some("R".to_owned()), ..app_paid(n, 10, amount, "x-1010") };
        let got = run(&[card, out, part(3), part(4), bank(5, 10, 1)], &route(&[4, 9]));
        assert_eq!(of(&got, 1), Some(Link::Alone(Alone::Moved)));
    }
}

/// Speed is timed in `ledger_speed`; here only that nothing is dropped.
#[test]
fn thousands_of_equal_amounts_are_all_asked() {
    let said = Said { endings: vec![("1010".to_owned(), account(0))], ..Said::default() };
    let day = |i: usize| 1 + (i % 28) as u8;
    let rows: Vec<Charge> = (0..3_000)
        .flat_map(|i| [app_paid(2 * i, day(i), 5_000, "x-1010"), bank(2 * i + 1, day(i * 7), 5_000)])
        .collect();
    let got = settle(&rows, &said, &all_covered());
    assert_eq!(got.len(), 6_000);
    let Some(Link::Open(others)) = of(&got, 0) else { panic!("open") };
    assert_eq!(others.len(), 3_000);
}

// ---- F5: coverage

fn statement(on: usize, opening: Option<Date>, last: Date, balances: [i64; 2]) -> PaperDays {
    PaperDays {
        account: account(on),
        export: false,
        opening,
        first: opening.unwrap_or(last),
        last,
        balances: Some(balances.map(cents)),
    }
}

fn list(on: usize, first: Date, last: Date, balances: [i64; 2]) -> PaperDays {
    PaperDays { account: account(on), export: true, opening: None, first, last, balances: Some(balances.map(cents)) }
}

fn months(c: &Cover, on: usize, year: i32) -> Vec<Month> {
    (1..=12).map(|m| c.month(&account(on), year, m)).collect()
}

fn gaps(c: &Cover, year: i32) -> Vec<Missing> {
    c.missing(year).into_iter().filter(|m| matches!(m, Missing::Days(..))).collect()
}

#[test]
fn a_statement_covers_from_its_opening_or_from_the_one_before() {
    let papers = [
        statement(0, Some(date(1, 1)), date(1, 31), [0, 100]),
        statement(0, None, date(2, 28), [100, 100]),
        statement(0, None, date(4, 30), [100, 100]),
    ];
    let c = cover(&papers, &[], &[], date(5, 12));
    // March is missing; April's statement, with no neighbour, reaches 28 days back.
    assert_eq!(gaps(&c, 2025), vec![Missing::Days(account(0), date(3, 1), date(4, 1))]);
    assert_eq!(c.month(&account(0), 2025, 2), Month::Covered);
    assert_eq!(c.month(&account(0), 2025, 3), Month::Gap);
    assert_eq!(c.month(&account(0), 2025, 4), Month::Part);
    assert_eq!(c.month(&account(0), 2025, 6), Month::Later);
    assert_eq!(c.month(&account(0), 2024, 12), Month::NotExpected);
    assert!(c.around(&account(0), date(1, 6)) && c.around(&account(0), date(2, 23)));
    assert!(!c.around(&account(0), date(1, 5)) && !c.around(&account(0), date(2, 24)));
}

#[test]
fn nothing_is_missing_before_it_can_have_been_printed() {
    let papers = [statement(0, Some(date(10, 14)), date(11, 13), [0, 100])];
    assert_eq!(gaps(&cover(&papers, &[], &[], date(12, 10)), 2025), vec![]);
    let c = cover(&papers, &[], &[], date(12, 24));
    assert_eq!(gaps(&c, 2025), vec![Missing::Days(account(0), date(11, 14), date(12, 13))]);
    // December is covered by the statement that closes in January.
    let papers = [
        statement(0, Some(date(10, 14)), date(11, 13), [0, 100]),
        statement(0, Some(date(11, 14)), Date { year: 2026, month: 1, day: 13 }, [100, 100]),
    ];
    let c = cover(&papers, &[], &[], Date { year: 2026, month: 2, day: 1 });
    assert_eq!(c.month(&account(0), 2025, 12), Month::Covered);
}

#[test]
fn a_first_balance_means_the_account_is_older() {
    let papers = [statement(0, Some(date(3, 1)), date(3, 31), [500, 500])];
    let c = cover(&papers, &[], &[], date(4, 12));
    assert_eq!(gaps(&c, 2025), vec![Missing::Days(account(0), date(1, 1), date(2, 28))]);
    let papers = [statement(0, Some(date(3, 1)), date(3, 31), [0, 500])];
    assert_eq!(gaps(&cover(&papers, &[], &[], date(4, 12)), 2025), vec![]);
}

#[test]
fn balances_that_do_not_chain_are_a_break() {
    let papers = [
        statement(0, Some(date(1, 1)), date(1, 31), [0, 100]),
        statement(0, Some(date(2, 1)), date(2, 28), [999, 100]),
    ];
    let c = cover(&papers, &[], &[], date(3, 12));
    assert_eq!(c.missing(2025), vec![Missing::Break(account(0), date(1, 31), date(2, 1))]);
}

#[test]
fn statements_that_are_not_neighbours_are_no_break() {
    let month = |m: u8, last: u8, b| statement(0, Some(date(m, 1)), date(m, last), b);
    let twice = [month(1, 31, [0, 100]), month(1, 31, [0, 100])];
    let closed = NoPaper { account: account(0), from: date(2, 1), to: None };
    assert_eq!(cover(&twice, &[closed], &[], date(9, 1)).missing(2025), vec![]);
    let year = statement(0, Some(date(1, 1)), date(12, 31), [0, 900]);
    let beside = [month(1, 31, [0, 100]), month(2, 28, [100, 150]), year];
    let later = Date { year: 2026, month: 3, day: 1 };
    let breaks = cover(&beside, &[], &[], later).missing(2025).into_iter().filter(|m| matches!(m, Missing::Break(..))).count();
    assert_eq!(breaks, 0);
    // The month after the year's end chains to December, not to the yearly statement beside it.
    let january = Date { year: 2026, month: 1, day: 1 };
    let next = statement(0, Some(january), Date { year: 2026, month: 1, day: 31 }, [150, 200]);
    let year = statement(0, Some(date(1, 1)), date(12, 31), [0, 900]);
    let c = cover(&[month(12, 31, [100, 150]), year, next], &[], &[], later);
    assert!(!c.missing(2026).iter().any(|m| matches!(m, Missing::Break(..))));
}

#[test]
fn lists_that_chain_cover_the_days_between() {
    let chain = [list(0, date(1, 3), date(2, 2), [0, 100]), list(0, date(4, 20), date(6, 29), [100, 300])];
    assert_eq!(gaps(&cover(&chain, &[], &[], date(7, 8)), 2025), vec![]);
    let broken = [list(0, date(1, 3), date(2, 2), [0, 100]), list(0, date(4, 20), date(6, 29), [700, 900])];
    let c = cover(&broken, &[], &[], date(7, 8));
    assert_eq!(gaps(&c, 2025), vec![Missing::Days(account(0), date(2, 3), date(4, 19))]);
}

/// The days that are only assumed begin the day after the last row, so a list asks about the year or the
/// years that those days lie in, never about days that no year has left.
#[test]
fn a_list_is_asked_about_in_the_year_of_the_days_it_assumes() {
    let new_year = |day| Date { year: 2026, month: 1, day };
    // Ends on 31 December: the days assumed are all in 2026, and no day of 2025 is left to ask about.
    let c = cover(&[list(0, date(1, 3), date(12, 31), [0, 100])], &[], &[], new_year(15));
    assert_eq!(c.list_ends(2025), vec![], "no day of 2025 follows 31 December");
    assert_eq!(c.list_ends(2026), vec![(account(0), date(12, 31))], "the days that follow are of 2026");
    // Ends on 25 December and the assumed days run into January: both years are asked.
    let c = cover(&[list(0, date(1, 3), date(12, 25), [0, 100])], &[], &[], new_year(12));
    assert_eq!((c.list_ends(2025), c.list_ends(2026)), (vec![(account(0), date(12, 25))], vec![(account(0), date(12, 25))]));
    // Ends on 25 December and the assumed days stop within December: 2025 only.
    let c = cover(&[list(0, date(1, 3), date(12, 25), [0, 100])], &[], &[], new_year(8));
    assert_eq!((c.list_ends(2025), c.list_ends(2026)), (vec![(account(0), date(12, 25))], vec![]));
    // His answer, "No, nothing more", settles every year at once.
    let no_more = NoPaper { account: account(0), from: date(12, 26), to: None };
    let c = cover(&[list(0, date(1, 3), date(12, 25), [0, 100])], &[no_more], &[], new_year(12));
    assert_eq!((c.list_ends(2025), c.list_ends(2026)), (vec![], vec![]));
}

#[test]
fn a_list_that_ends_early_is_noted_up_to_ten_days_and_a_gap_beyond() {
    // Today less 10 days is 29 December: nine days after the last row, which count.
    let soon = Date { year: 2026, month: 1, day: 8 };
    let c = cover(&[list(0, date(1, 3), date(12, 20), [0, 100])], &[], &[], soon);
    assert_eq!(c.month(&account(0), 2025, 12), Month::Covered);
    assert_eq!(c.list_ends(2025), vec![(account(0), date(12, 20))]);
    let today = Date { year: 2026, month: 1, day: 15 };
    let papers = [list(0, date(1, 3), date(11, 28), [0, 100])];
    let c = cover(&papers, &[], &[], today);
    assert_eq!(c.month(&account(0), 2025, 12), Month::Gap);
    assert_eq!(c.list_ends(2025), vec![]);
    let no_more = NoPaper { account: account(0), from: date(11, 29), to: Some(date(12, 31)) };
    let c = cover(&papers, &[no_more], &[], today);
    assert_eq!(c.month(&account(0), 2025, 12), Month::NotExpected);
    assert!(!c.around(&account(0), date(11, 28)), "excused days are not covered");
}

#[test]
fn a_closed_account_expects_nothing_and_a_named_one_its_payments() {
    let papers = [statement(0, Some(date(1, 1)), date(1, 31), [0, 0])];
    let closed = NoPaper { account: account(0), from: date(2, 1), to: None };
    let c = cover(&papers, &[closed], &[], date(9, 1));
    assert_eq!(gaps(&c, 2025), vec![]);
    assert_eq!(c.month(&account(0), 2025, 1), Month::Covered);
    assert!(months(&c, 0, 2025)[1..].iter().all(|m| *m == Month::NotExpected));
    let named = [(account(6), [date(2, 10), date(4, 10)])];
    let c = cover(&[], &[], &named, date(9, 1));
    assert_eq!(gaps(&c, 2025), vec![Missing::Days(account(6), date(2, 10), date(4, 10))]);
    assert_eq!(c.month(&account(6), 2025, 5), Month::NotExpected);
}

// ---- F4 and the properties over households

fn day_of((year, month, day): hh::Day) -> Date {
    Date { year, month, day }
}

fn kind_of(t: Type) -> Kind {
    match t {
        Type::Paid => Kind::Paid,
        Type::Received => Kind::Received,
        Type::Purchase => Kind::Purchase,
        Type::Payment => Kind::Payment,
        Type::Credit => Kind::Credit,
        Type::Transfer => Kind::Transfer,
        Type::PaymentOrCredit => Kind::PaymentOrCredit,
    }
}

/// The first three are the ones a route can be said of.
const TEXTS: [&str; 9] = [
    hh::CARD_TEXT, hh::APP_TEXT, hh::LOAN_TEXT, "PAYAPP PURCHASE", "PAYLIST DEBIT", "SHOP ALDER", "SHOP BIRCH",
    "SHOP CEDAR", "SHOP MAPLE",
];

/// A number for a carrier, the same for the same words.
fn number_of(words: &str) -> u32 {
    words.bytes().fold(2_166_136_261, |h, b| (h ^ u32::from(b)).wrapping_mul(16_777_619))
}

fn charge_of(n: usize, r: &Row) -> Charge {
    Charge {
        id: charge_id(n),
        account: account(r.account),
        day: Some(day_of(r.day)),
        printed: cents(r.cents),
        fee: r.fee.map(cents),
        kind: kind_of(r.kind),
        speaks: r.speaks.map(|s| match s {
            Speaks::Load => Relation::Load,
            Speaks::Card => Relation::Card,
            Speaks::Behind => Relation::Behind,
        }),
        through: r.through.clone(),
        merchant: TEXTS.iter().position(|t| *t == r.text).map(|i| i as u32),
        carrier: carrier(&r.text).map(|c| number_of(c.as_str())),
        digits: vec![],
        filed: None,
        held: false,
        reference: r.reference.clone(),
    }
}

fn charges_of(h: &Household) -> Vec<Charge> {
    h.rows.iter().enumerate().map(|(n, r)| charge_of(n, r)).collect()
}

fn cover_of(h: &Household) -> Cover {
    let papers: Vec<PaperDays> = h
        .papers
        .iter()
        .map(|p| PaperDays {
            account: account(p.account),
            export: p.export,
            opening: p.opening.map(day_of),
            first: day_of(p.first),
            last: day_of(p.last),
            balances: p.balances.map(|b| b.map(cents)),
        })
        .collect();
    // Looked at soon after the last row, so the days beside a list are assumed covered.
    let last = h.rows.iter().map(|r| r.day).max().map_or(date(12, 31), day_of);
    let soon = if last.month < 12 { Date { month: last.month + 1, day: 12, ..last } } else { Date { year: last.year + 1, month: 1, day: 12 } };
    cover(&papers, &[], &[], soon)
}

/// What he answers. The papers' own endings are always there.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Answers {
    Nothing,
    Sources,
    Routes,
    All,
}

fn said_of(answers: Answers) -> Said {
    let mut said = Said::default();
    for (n, ending) in hh::ENDINGS.iter().enumerate() {
        said.endings.extend(ending.map(|e| (e.to_owned(), account(n))));
    }
    said.endings.push((hh::SECOND_CARD.to_owned(), account(hh::CARD_A)));
    // Endings too short to name anything.
    said.endings.extend([(String::new(), account(hh::SAVINGS)), ("10".to_owned(), account(hh::CARD_B))]);
    if matches!(answers, Answers::Sources | Answers::All) {
        for (on, through) in [(hh::APP, Some(hh::DEBIT_WORD)), (hh::PAY_LIST, None)] {
            said.paid_from.push(PaidFrom {
                number: 1,
                about: Ok(account(on)),
                through: through.map(str::to_owned),
                to: vec![account(hh::CHECKING)],
                not_from: vec![],
            });
        }
    }
    if matches!(answers, Answers::Routes | Answers::All) {
        let to = [vec![hh::CARD_A, hh::CARD_B], vec![hh::APP], vec![hh::LOAN]];
        let from = Date { year: 2000, month: 1, day: 1 };
        said.routes = to.into_iter().enumerate().map(|(m, v)| (m as u32, vec![(from, v.into_iter().map(account).collect())])).collect();
    }
    said
}

const ALL_ANSWERS: [Answers; 4] = [Answers::Nothing, Answers::Sources, Answers::Routes, Answers::All];

/// Who was paid, from which account, the year and the amount.
type Payment = (&'static str, usize, i32, i64);

/// Files every row that is not held, moved or a twin as a cost, and compares each with its own
/// truth: no payment counts twice, and none is hidden that is not held or shown as waiting.
///
/// Two payments are told apart by who was paid, from which account, the year and the amount.
/// Payments alike in all four may change places: no total he sees can differ. So may the twins of
/// two app rows that both stand, since a twin counts nowhere.
fn careless(h: &Household, links: &HashMap<TransactionId, Link>) -> Result<(), String> {
    // For each such payment: cents counted; payments on the papers; of those, with a row held or waiting.
    let mut classes: BTreeMap<Payment, (i64, i64, i64)> = BTreeMap::new();
    for (e, event) in h.events.iter().enumerate() {
        let rows: Vec<(usize, &Row)> = h.rows.iter().enumerate().filter(|(_, r)| r.event == e).collect();
        let speaks = rows.iter().any(|(_, r)| r.speaks.is_some());
        let mut counted = 0;
        let mut shown = false;
        for (n, r) in &rows {
            match links.get(&charge_id(*n)) {
                None => counted += r.cents,
                Some(Link::Pair { relation: Relation::Behind, speaker: true, .. }) => counted += r.cents,
                Some(Link::Pair { .. } | Link::Alone(Alone::Moved)) => {}
                Some(_) => shown = true,
            }
        }
        // Without the row that names it, a payment is what its bank row shows.
        let amount = if speaks { event.cents } else { rows.iter().map(|(_, r)| r.cents).sum() };
        match event.meaning {
            // He files each side as moved.
            Meaning::Own => {}
            // A row whose other side is on a paper as a transfer must not count. Alone on its
            // silent side, nothing says what it is.
            Meaning::Moved if !speaks => {}
            Meaning::Moved => {
                if counted != 0 {
                    return Err(format!("event {e}: money that moved counts {counted}"));
                }
            }
            Meaning::Real if rows.is_empty() => {}
            Meaning::Real => {
                let year = rows[0].1.day.0;
                let c = classes.entry((event.payee, event.from, year, amount)).or_default();
                c.0 += counted;
                c.1 += 1;
                c.2 += i64::from(shown);
            }
        }
    }
    for (key, (counted, payments, shown)) in classes {
        let (sign, amount) = (key.3.signum(), key.3.abs());
        if counted * sign > payments * amount {
            return Err(format!("{key:?}: counted {counted} for {payments} payments: twice"));
        }
        if counted * sign < (payments - shown) * amount {
            return Err(format!("{key:?}: counted {counted} for {payments} payments, {shown} shown: hidden"));
        }
    }
    Ok(())
}

fn parts(h: &Household) -> Vec<[TransactionId; 2]> {
    h.split_payments().iter().map(|&(app, bank)| [charge_id(app), charge_id(bank)]).collect()
}

fn check(h: &Household, answers: Answers, what: &str) {
    // Whatever else he answers, he has said which payments were paid partly from the balance:
    // nothing else can count those once.
    let mut said = said_of(answers);
    said.same = parts(h);
    let links = settle(&charges_of(h), &said, &cover_of(h));
    if let Err(why) = careless(h, &links) {
        panic!("{what}, {answers:?}: {why}");
    }
}

#[test]
fn no_payment_counts_twice_and_none_is_hidden() {
    let mut paired = 0;
    for seed in SEED..SEED + households(200) {
        let h = household(seed, 2025, 3, 1);
        for answers in ALL_ANSWERS {
            check(&h, answers, &format!("household {seed}"));
        }
        let links = settle(&charges_of(&h), &said_of(Answers::All), &cover_of(&h));
        paired += links.values().filter(|l| matches!(l, Link::Pair { speaker: true, .. })).count();
    }
    assert!(paired > 0, "nothing was matched, so nothing was tried");
}

/// After "part of it was paid from the app's own balance" for every split payment.
#[test]
fn nor_after_part_from_the_balance() {
    let mut split = 0;
    for seed in SEED..SEED + households(100) {
        let h = household(seed, 2025, 3, 1);
        let mut said = said_of(Answers::All);
        said.same = parts(&h);
        let links = settle(&charges_of(&h), &said, &cover_of(&h));
        if let Err(why) = careless(&h, &links) {
            panic!("household {seed}: {why}");
        }
        split += said.same.iter().filter(|p| matches!(links.get(&p[0]), Some(Link::Pair { .. }))).count();
    }
    assert!(split > 0);
}

#[test]
fn nor_with_any_paper_left_out() {
    let mut held = 0;
    for seed in SEED..SEED + households(60) {
        let h = household(seed, 2025, 3, 1);
        for paper in 0..h.papers.len() {
            let less = h.without(paper);
            for answers in [Answers::Routes, Answers::All] {
                check(&less, answers, &format!("household {seed} without paper {paper}"));
            }
            held += settle(&charges_of(&less), &said_of(Answers::All), &cover_of(&less)).len();
            // The same with the bank downloaded as lists, looked at later.
            check(&less.as_lists(), Answers::All, &format!("household {seed} as lists without paper {paper}"));
        }
    }
    assert!(held > 0);
}

/// With fees (the household has them) and with "none of these" for a debit card whose bank is
/// truly not among the accounts.
#[test]
fn nor_after_none_of_these() {
    let mut counted = 0;
    for seed in SEED..SEED + households(100) {
        let mut h = household(seed, 2025, 3, 1);
        // Take the debit card's bank rows away: its bank is not one of these accounts.
        let debit: BTreeSet<usize> =
            h.rows.iter().filter(|r| r.through.as_deref() == Some(hh::DEBIT_WORD)).map(|r| r.event).collect();
        h.rows.retain(|r| !(r.account == hh::CHECKING && debit.contains(&r.event)));
        let mut said = said_of(Answers::Routes);
        said.paid_from = said_of(Answers::All).paid_from;
        said.paid_from[0].to = vec![];
        said.paid_from[0].not_from = (0..7).map(account).collect();
        said.same = parts(&h);
        let links = settle(&charges_of(&h), &said, &cover_of(&h));
        if let Err(why) = careless(&h, &links) {
            panic!("household {seed}: {why}");
        }
        counted += h
            .rows
            .iter()
            .enumerate()
            .filter(|(n, r)| r.through.as_deref() == Some(hh::DEBIT_WORD) && !links.contains_key(&charge_id(*n)))
            .count();
    }
    assert!(counted > 0, "rows of a bank that is not here count");
}

/// What he filed before the other papers came does not change what is linked.
#[test]
fn filings_made_before_the_papers_came_change_nothing() {
    let mut linked = 0;
    for seed in SEED..SEED + households(200) {
        let h = household(seed, 2025, 3, 1);
        let (charges, cover) = (charges_of(&h), cover_of(&h));
        let mut filed = charges.clone();
        for (n, c) in filed.iter_mut().enumerate() {
            if (n as u64 ^ seed).count_ones().is_multiple_of(2) {
                c.filed = Some(Filing::Whole(Use::Personal));
            }
        }
        let said = said_of(Answers::All);
        let got = settle(&filed, &said, &cover);
        assert_eq!(got, settle(&charges, &said, &cover), "household {seed}");
        linked += got.len();
    }
    assert!(linked > 0);
}

fn shuffle<T>(items: &mut [T], seed: u64) {
    let mut x = seed | 1;
    for i in (1..items.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        items.swap(i, (x % (i as u64 + 1)) as usize);
    }
}

#[test]
fn any_order_gives_the_same() {
    let mut linked = 0;
    for seed in SEED..SEED + households(500) {
        let h = household(seed, 2025, 2, 1);
        let (mut charges, cover) = (charges_of(&h), cover_of(&h));
        let mut said = said_of(ALL_ANSWERS[(seed % 4) as usize]);
        // Some answers about single charges.
        let n = charges.len() as u64;
        said.same = vec![[charge_id((seed % n) as usize), charge_id((seed * 7 % n) as usize)]];
        said.not_same = (0..3).map(|i| [charge_id((seed * (i + 3) % n) as usize), charge_id((seed * (i + 11) % n) as usize)]).collect();
        let first = settle(&charges, &said, &cover);
        shuffle(&mut charges, seed);
        shuffle(&mut said.endings, seed + 1);
        shuffle(&mut said.paid_from, seed + 2);
        shuffle(&mut said.not_same, seed + 3);
        for pair in &mut said.same {
            pair.reverse();
        }
        assert_eq!(first, settle(&charges, &said, &cover), "household {seed}");
        linked += first.len();
    }
    assert!(linked > 0);
}

#[test]
fn the_slow_version_agrees_on_households() {
    for seed in SEED..SEED + households(40) {
        let h = household(seed, 2025, 2, 1);
        for answers in ALL_ANSWERS {
            let (charges, said, cover) = (charges_of(&h), said_of(answers), cover_of(&h));
            assert_eq!(settle(&charges, &said, &cover), oracle::settle(&charges, &said, &cover), "household {seed}, {answers:?}");
        }
    }
}

fn orders(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![vec![]];
    }
    let mut out = Vec::new();
    for rest in orders(n - 1) {
        for at in 0..n {
            let mut next = rest.clone();
            next.insert(at, n - 1);
            out.push(next);
        }
    }
    out
}

/// If any full pairing within five days exists, the one in order of day is one.
#[test]
fn the_pairing_in_order_of_day_is_full_whenever_any_is() {
    let mut full = 0;
    for seed in 0..households(500) {
        let mut x = SEED + seed;
        let mut next = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        let side = 1 + next(5) as usize;
        let speakers: Vec<u8> = (0..side).map(|_| 1 + next(14) as u8).collect();
        let silent: Vec<u8> = (0..side).map(|_| 1 + next(14) as u8).collect();
        let fits = |order: &Vec<usize>| order.iter().enumerate().all(|(i, &j)| speakers[i].abs_diff(silent[j]) <= 5);
        let any = orders(side).iter().any(fits);
        let mut rows: Vec<Charge> = speakers.iter().enumerate().map(|(i, &d)| load(i, d, -5_000)).collect();
        rows.extend(silent.iter().enumerate().map(|(i, &d)| bank(side + i, d, 5_000)));
        let got = settle(&rows, &route(&[9]), &all_covered());
        if got.values().all(|l| matches!(l, Link::Pair { .. })) && !got.is_empty() {
            assert!(any);
            full += 1;
        }
        // One cluster, every candidate with evidence, and a full pairing: it settles.
        let close = speakers.iter().all(|&a| silent.iter().all(|&b| a.abs_diff(b) <= 5));
        if close {
            assert_eq!(got.len(), 2 * side, "seed {seed}");
            assert!(got.values().all(|l| matches!(l, Link::Pair { .. })), "seed {seed}");
        }
    }
    assert!(full > 0);
}
