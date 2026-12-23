//! Counting right, wrong and none, and settling which engine wins.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Right,
    Wrong,
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Read {
    pub receipt: u32,
    pub turn: u16,
    pub total_found: Option<String>,
    pub date_found: Option<String>,
    pub total: Outcome,
    pub date: Outcome,
    /// The true total appears somewhere in the text.
    pub seen: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub right: u32,
    pub wrong: u32,
    pub none: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scores {
    pub total: Tally,
    pub date: Tally,
    pub seen: u32,
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub key: String,
    pub reads: Vec<Read>,
    pub qualifies: bool,
    /// Tools to install plus fixes needed.
    pub effort: u32,
    pub size: u64,
    pub seconds: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    pub winner: Option<String>,
    pub tie_group: Vec<String>,
}

pub fn outcome<T: PartialEq>(truth: &T, found: Option<&T>) -> Outcome {
    match found {
        Some(f) if f == truth => Outcome::Right,
        Some(_) => Outcome::Wrong,
        None => Outcome::None,
    }
}

fn add(tally: &mut Tally, o: Outcome) {
    match o {
        Outcome::Right => tally.right += 1,
        Outcome::Wrong => tally.wrong += 1,
        Outcome::None => tally.none += 1,
    }
}

pub fn scores(reads: &[Read], turn: Option<u16>) -> Scores {
    let mut s = Scores::default();
    for r in reads.iter().filter(|r| turn.is_none_or(|t| r.turn == t)) {
        add(&mut s.total, r.total);
        add(&mut s.date, r.date);
        s.seen += u32::from(r.seen);
    }
    s
}

pub const TURNS: [u16; 4] = [0, 90, 180, 270];

/// The reasons an engine cannot win; empty when it can.
pub fn disqualified(mac: &[Read], windows: &[Read]) -> Vec<String> {
    let mut why = Vec::new();
    if windows.is_empty() {
        why.push("no Windows readings".to_owned());
    }
    let machines: Vec<&[Read]> = [mac, windows].into_iter().filter(|m| !m.is_empty()).collect();
    if mac.is_empty() {
        why.push("no Mac readings".to_owned());
    }
    for turn in TURNS {
        let weak = machines.iter().any(|m| {
            let t = scores(m, Some(turn)).total;
            t.right * 10 < (t.right + t.wrong + t.none) * 9 || t.right == 0
        });
        if weak {
            why.push(format!("turn {turn}: total right on under 90% of pictures"));
        }
    }
    if machines.iter().any(|m| scores(m, None).total.wrong as usize * 50 > m.len()) {
        why.push("total wrong on over 2% of pictures".to_owned());
    }
    if !mac.is_empty() && !windows.is_empty() {
        let other: BTreeMap<(u32, u16), &Read> = windows.iter().map(|r| ((r.receipt, r.turn), r)).collect();
        let same = mac
            .iter()
            .filter(|r| other.get(&(r.receipt, r.turn)).is_some_and(|o| o.total_found == r.total_found && o.date_found == r.date_found))
            .count();
        if same * 100 < mac.len() * 99 {
            why.push("Mac and Windows agree on under 99% of pictures".to_owned());
        }
    }
    why
}

/// One number per receipt, in receipt order: the share of its readings that `hit`.
fn per_receipt(reads: &[Read], hit: fn(&Read) -> bool) -> Vec<f64> {
    let mut by: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
    for r in reads {
        let e = by.entry(r.receipt).or_default();
        e.0 += u32::from(hit(r));
        e.1 += 1;
    }
    by.values().map(|(h, n)| f64::from(*h) / f64::from(*n)).collect()
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// Whether `a` is above `b` for certain: the 95% bootstrap interval of their difference, over
/// receipts, lies wholly over zero.
pub fn clearly_above(a: &[f64], b: &[f64], seed: u64) -> bool {
    let diff: Vec<f64> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    let n = diff.len() as u64;
    if n == 0 {
        return false;
    }
    let mut state = seed;
    let mut draw = move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n) as usize
    };
    let mut means: Vec<f64> = (0..10_000).map(|_| (0..n).map(|_| diff[draw()]).sum::<f64>() / n as f64).collect();
    means.sort_by(f64::total_cmp);
    means[means.len() / 40] > 1e-12
}

pub fn decide(candidates: &[Candidate], seed: u64) -> Verdict {
    let mut group: Vec<&Candidate> = candidates.iter().filter(|c| c.qualifies).collect();
    group.sort_by(|a, b| a.key.cmp(&b.key));
    let right = |c: &Candidate| per_receipt(&c.reads, |r| r.total == Outcome::Right);
    let wrong = |c: &Candidate| per_receipt(&c.reads, |r| r.total == Outcome::Wrong);
    let date = |c: &Candidate| per_receipt(&c.reads, |r| r.date == Outcome::Right);

    let Some(best) = group.iter().map(|c| right(c)).max_by(|a, b| mean(a).total_cmp(&mean(b))) else {
        return Verdict::default();
    };
    group.retain(|c| !clearly_above(&best, &right(c), seed));
    let tie_group = group.iter().map(|c| c.key.clone()).collect();

    let fewest = group.iter().map(|c| wrong(c)).min_by(|a, b| mean(a).total_cmp(&mean(b))).unwrap();
    group.retain(|c| !clearly_above(&wrong(c), &fewest, seed));
    let dated = group.iter().map(|c| date(c)).max_by(|a, b| mean(a).total_cmp(&mean(b))).unwrap();
    group.retain(|c| !clearly_above(&dated, &date(c), seed));

    group.sort_by(|a, b| a.effort.cmp(&b.effort).then(a.size.cmp(&b.size)).then(a.seconds.total_cmp(&b.seconds)));
    Verdict { winner: group.first().map(|c| c.key.clone()), tie_group }
}
