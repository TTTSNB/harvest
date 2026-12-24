//! What his own filings say about a shop: a suggestion, and the learned rule. Nothing here files.
//!
//! Every list given in holds the filings of one merchant that he made himself: no filing by a rule,
//! and no charge without a merchant (a check).
use crate::{
    model::{ids::CategoryId, Filing, Offer, Use},
    money::Money,
    read::Date,
};
use std::collections::{BTreeMap, BTreeSet};

/// The learned rule needs so many filings, and so many of a second card.
const TIMES: u32 = 3;
/// A side passes with at least so many checked rows from so many merchants.
const ROWS: u32 = 150;
const SHOPS: u32 = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Side {
    Business(CategoryId),
    Personal,
}

/// A row of a past workbook: for suggestions only, and it brings no amount.
#[derive(Clone, PartialEq, Eq)]
pub struct Past {
    pub year: i32,
    pub text: String,
    pub side: Side,
}

/// A charge that asks what it was for.
#[derive(Clone)]
pub struct Seen {
    pub day: Date,
    /// Money that leaves is positive.
    pub amount: Money,
    /// A card ending that is not the account's own.
    pub card: Option<String>,
}

/// A charge he filed. One that he sent back stands here as `Filing::Review`.
#[derive(Clone)]
pub struct Filed {
    pub day: Date,
    pub amount: Money,
    pub card: Option<String>,
    pub filing: Filing,
    /// He accepted it from a suggestion.
    pub offered: Option<Offer>,
}

/// The side of a charge filed whole as business or personal.
fn side(filing: &Filing) -> Option<Side> {
    match filing {
        Filing::Whole(Use::Business(c)) => Some(Side::Business(c.clone())),
        Filing::Whole(Use::Personal) => Some(Side::Personal),
        _ => None,
    }
}

// ---- which way the money goes

/// Which way the money of a merchant's filings went: the learned rule and a suggestion cover no
/// other, but for a refund.
struct Direction {
    /// Money that goes out, and refunds of it; else money that comes in. Without any amount (past
    /// workbook rows alone): money that goes out.
    cost: bool,
    /// By day, each with the largest amount that went out up to then.
    out: Vec<(Date, u64)>,
}

impl Direction {
    fn of<'a>(filed: impl Iterator<Item = &'a Filed>) -> Self {
        let (mut out, mut came_in) = (Vec::new(), false);
        for f in filed {
            came_in |= f.amount < Money::ZERO;
            if f.amount > Money::ZERO {
                out.push((f.day, f.amount.cents().unsigned_abs()));
            }
        }
        out.sort_unstable();
        let mut most = 0;
        for o in &mut out {
            most = most.max(o.1);
            o.1 = most;
        }
        Direction { cost: !out.is_empty() || !came_in, out }
    }

    fn covers(&self, c: &Seen) -> bool {
        let size = c.amount.cents().unsigned_abs();
        if size == 0 {
            return false;
        }
        if c.amount > Money::ZERO {
            return self.cost;
        }
        if !self.cost {
            return true;
        }
        // A refund needs a charge at least as large, on an earlier day or the same.
        let before = self.out.partition_point(|o| o.0 <= c.day);
        before.checked_sub(1).is_some_and(|last| self.out[last].1 >= size)
    }
}

// ---- the learned rule

/// What the learned rule of a merchant rests on.
struct Basis<'a> {
    side: Side,
    direction: Direction,
    smallest: u64,
    largest: u64,
    cards: BTreeMap<&'a str, u32>,
}

impl<'a> Basis<'a> {
    fn of(filed: &[&'a Filed]) -> Option<Self> {
        if filed.len() < TIMES as usize {
            return None;
        }
        let first = side(&filed.first()?.filing)?;
        if !filed.iter().all(|f| side(&f.filing).as_ref() == Some(&first)) {
            return None;
        }
        let direction = Direction::of(filed.iter().copied());
        let same = filed.iter().filter(|f| f.amount != Money::ZERO && (f.amount > Money::ZERO) == direction.cost);
        let sizes = same.map(|f| f.amount.cents().unsigned_abs());
        let (smallest, largest) = (sizes.clone().min()?, sizes.max()?);
        let mut cards: BTreeMap<&str, u32> = BTreeMap::new();
        for card in filed.iter().filter_map(|f| f.card.as_deref()) {
            *cards.entry(card).or_default() += 1;
        }
        Some(Basis { side: first, direction, smallest, largest, cards })
    }

    fn takes(&self, c: &Seen) -> bool {
        let size = c.amount.cents().unsigned_abs();
        let in_range = size.saturating_mul(2) >= self.smallest && size <= self.largest.saturating_mul(2);
        let known_card = c.card.as_deref().is_none_or(|card| self.cards.get(card).is_some_and(|n| *n >= TIMES));
        in_range && known_card && self.direction.covers(c)
    }
}

/// Whether the learned rule fits a charge, and the side it says. The only place that says so. What
/// hangs on the merchant or the account (another company, a route, "ask me each time") is the
/// caller's to ask first.
pub fn fits(c: &Seen, of_merchant: &[Filed]) -> Option<Side> {
    let all: Vec<&Filed> = of_merchant.iter().collect();
    Basis::of(&all).filter(|b| b.takes(c)).map(|b| b.side)
}

// ---- how right it was

/// The checked rows of one side that the rule would have filed, and those it would have filed
/// wrongly; the same by merchants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub rows: u32,
    pub wrong: u32,
    pub shops: u32,
    pub shops_wrong: u32,
}

impl Record {
    /// Tries the rule on one merchant, for one side. A checked row is one he filed or sent back
    /// himself, not from a suggestion; each is tried with his filings of other years only.
    pub fn add(&mut self, of_merchant: &[Filed], business: bool) {
        let years: BTreeSet<i32> = of_merchant.iter().map(|f| f.day.year).collect();
        let (mut rows, mut wrong) = (0, 0);
        for year in years {
            let others: Vec<&Filed> = of_merchant.iter().filter(|f| f.day.year != year).collect();
            let Some(basis) = Basis::of(&others).filter(|b| matches!(b.side, Side::Business(_)) == business) else {
                continue;
            };
            for f in of_merchant.iter().filter(|f| f.day.year == year && f.offered.is_none()) {
                // A split, set aside, moved or sent back: not what the rule would have said.
                if basis.takes(&Seen { day: f.day, amount: f.amount, card: f.card.clone() }) {
                    rows += 1;
                    wrong += u32::from(side(&f.filing).as_ref() != Some(&basis.side));
                }
            }
        }
        self.rows += rows;
        self.wrong += wrong;
        self.shops += u32::from(rows > 0);
        self.shops_wrong += u32::from(wrong > 0);
    }

    /// Whether this side may file by itself, when he wants to be sure to `at_least` in 100.
    pub fn passes(&self, at_least: u8) -> bool {
        self.shops >= SHOPS && wrong_allowed(self.rows, at_least).is_some_and(|most| self.wrong <= most)
    }
}

/// How many of `rows` may be wrong for the exact one-sided 95% lower bound (Clopper-Pearson) to
/// stay at `at_least` in 100 or above. `None`: the side does not pass, as under 150 rows or with a
/// limit of 100 ("never"). Past the end of the table its last share is kept, which allows fewer
/// than the exact sums would.
pub fn wrong_allowed(rows: u32, at_least: u8) -> Option<u32> {
    let first: &[u16] = match at_least {
        90 => &FIRST_90,
        95 => &FIRST_95,
        99 => &FIRST_99,
        _ => return None,
    };
    if rows < ROWS {
        return None;
    }
    let within = rows.min(TABLE_ROWS);
    let allowed = first.partition_point(|n| u32::from(*n) <= within).checked_sub(1)? as u64;
    let scaled = if rows > TABLE_ROWS { allowed * u64::from(rows) / u64::from(TABLE_ROWS) } else { allowed };
    u32::try_from(scaled).ok()
}

/// The tables reach this many rows. `FIRST_L[w]` is the fewest rows of which `w` may be wrong at a
/// limit of L in 100; a test makes them again by exact sums.
const TABLE_ROWS: u32 = 2_000;
#[rustfmt::skip]
const FIRST_90: [u16; 178] = [
    29, 46, 61, 76, 89, 103, 116, 129, 142, 154, 167, 179, 191, 203, 215, 227,
    239, 251, 263, 275, 286, 298, 310, 321, 333, 345, 356, 368, 379, 391, 402, 413,
    425, 436, 447, 459, 470, 481, 493, 504, 515, 526, 537, 549, 560, 571, 582, 593,
    604, 615, 627, 638, 649, 660, 671, 682, 693, 704, 715, 726, 737, 748, 759, 770,
    781, 792, 803, 814, 825, 836, 847, 858, 869, 879, 890, 901, 912, 923, 934, 945,
    956, 966, 977, 988, 999, 1010, 1021, 1032, 1042, 1053, 1064, 1075, 1086, 1096, 1107, 1118,
    1129, 1140, 1150, 1161, 1172, 1183, 1194, 1204, 1215, 1226, 1237, 1247, 1258, 1269, 1280, 1290,
    1301, 1312, 1323, 1333, 1344, 1355, 1365, 1376, 1387, 1398, 1408, 1419, 1430, 1440, 1451, 1462,
    1472, 1483, 1494, 1505, 1515, 1526, 1537, 1547, 1558, 1569, 1579, 1590, 1601, 1611, 1622, 1632,
    1643, 1654, 1664, 1675, 1686, 1696, 1707, 1718, 1728, 1739, 1750, 1760, 1771, 1781, 1792, 1803,
    1813, 1824, 1834, 1845, 1856, 1866, 1877, 1888, 1898, 1909, 1919, 1930, 1941, 1951, 1962, 1972,
    1983, 1993,
];
#[rustfmt::skip]
const FIRST_95: [u16; 84] = [
    59, 93, 124, 153, 181, 208, 234, 260, 286, 311, 336, 361, 386, 410, 434, 458,
    482, 506, 530, 554, 577, 601, 624, 647, 671, 694, 717, 740, 763, 786, 809, 832,
    855, 877, 900, 923, 945, 968, 991, 1013, 1036, 1058, 1081, 1103, 1126, 1148, 1170, 1193,
    1215, 1237, 1260, 1282, 1304, 1326, 1348, 1371, 1393, 1415, 1437, 1459, 1481, 1503, 1525, 1547,
    1569, 1591, 1613, 1635, 1657, 1679, 1701, 1723, 1745, 1766, 1788, 1810, 1832, 1854, 1876, 1897,
    1919, 1941, 1963, 1985,
];
#[rustfmt::skip]
const FIRST_99: [u16; 13] = [
    299, 473, 628, 773, 913, 1049, 1182, 1312, 1441, 1568, 1693, 1818, 1941,
];

// ---- suggestions

/// A way he has filed a shop.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    Business(CategoryId),
    Personal,
    SetAside,
    Split,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Suggestion {
    /// "Filed 3 times under Supplies, never otherwise." Ticked in the list.
    Usual { side: Side, times: u32 },
    /// "Last time: Supplies." Not ticked.
    Once { side: Side },
    /// Nothing is suggested: what he did instead, the most often first.
    NoSuggestion(Vec<(Way, u32)>),
    New,
}

impl Suggestion {
    /// The sort to store when he accepts it.
    pub fn offer(&self) -> Option<Offer> {
        match self {
            Suggestion::Usual { .. } => Some(Offer::Usual),
            Suggestion::Once { .. } => Some(Offer::Once),
            Suggestion::NoSuggestion(_) | Suggestion::New => None,
        }
    }
}

/// Money that only moved, and a charge sent back, say nothing about what a shop is.
fn way(filing: &Filing) -> Option<Way> {
    match filing {
        Filing::Whole(Use::Business(c)) => Some(Way::Business(c.clone())),
        Filing::Whole(Use::Personal) => Some(Way::Personal),
        Filing::Whole(Use::SetAside) => Some(Way::SetAside),
        Filing::Whole(Use::Transfer) | Filing::Review => None,
        Filing::Split(_) => Some(Way::Split),
    }
}

/// What his filings and past workbooks suggest for a charge of this merchant, all years: nothing
/// for money that goes the other way than his filings. A
/// percentage from elsewhere is asked first (D23); this is what is left where it says nothing.
pub fn suggested(c: &Seen, of_merchant: &[Filed], past: &[Past]) -> Suggestion {
    let mut ways: BTreeMap<Way, u32> = BTreeMap::new();
    let filed = of_merchant.iter().filter_map(|f| way(&f.filing));
    let rows = past.iter().map(|p| match &p.side {
        Side::Business(c) => Way::Business(c.clone()),
        Side::Personal => Way::Personal,
    });
    for w in filed.chain(rows) {
        *ways.entry(w).or_default() += 1;
    }
    let mut ways: Vec<(Way, u32)> = ways.into_iter().collect();
    ways.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let alike = match ways.as_slice() {
        [] => return Suggestion::New,
        [(Way::Business(c), times)] => Some((Side::Business(c.clone()), *times)),
        [(Way::Personal, times)] => Some((Side::Personal, *times)),
        _ => None,
    };
    let direction = Direction::of(of_merchant.iter().filter(|f| way(&f.filing).is_some()));
    match alike.filter(|_| direction.covers(c)) {
        Some((side, 1)) => Suggestion::Once { side },
        Some((side, times)) => Suggestion::Usual { side, times },
        None => Suggestion::NoSuggestion(ways),
    }
}
