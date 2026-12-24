//! Random worlds of every kind of paper, filed, undone, redone, taken out and read again, each step
//! compared with what was invented. Every value is invented and every seed is fixed.
mod common;
use common::*;
use harvest_core::{
    model::{ids::*, *},
    read::{read_table, Kind, Proof, Reading},
};

/// Worlds of each sort.
const WORLDS: u64 = 10;
/// Steps in a world.
const STEPS: usize = 12;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// (month, day, cents, what it is) of every charge of 2025.
type Seen = Vec<(u8, u8, i64, &'static str)>;

fn actual(w: &World) -> Seen {
    let mut out: Seen = w
        .rows(2025)
        .iter()
        .map(|r| {
            let what = match r.kind {
                _ if r.held.is_some() => "held",
                Kind::Hold => "hold",
                Kind::Pending => "pending",
                Kind::Transfer => "transfer",
                k if k.asks() => "asks",
                _ => "other",
            };
            (r.date.month, r.date.day, r.amount.cents(), what)
        })
        .collect();
    out.sort_unstable();
    out
}

/// The figures of a list, as he is shown them.
fn word(r: &Reading) -> Listing {
    let sum = |sign: i64| money(r.lines().iter().map(|l| l.amount.value.cents() * sign).filter(|c| *c > 0).sum());
    let rows = r.lines().len() as u32;
    Listing { rows, out: sum(1), into: sum(-1), ends: [1, rows] }
}

#[derive(Clone, Copy)]
struct Tip {
    before: i64,
    after: i64,
    /// A pending row under the id of its final row; else a hold, under another id.
    pending: bool,
}

struct Drive {
    w: World,
    /// The charges that showed another amount before they were final: amounts no other row has.
    /// He says each time that the two are one charge.
    tips: Vec<Tip>,
    /// The pending rows about whose final charge he was asked in this filing, with nothing beside it.
    held: Vec<i64>,
    /// How often a tipped row was asked about.
    asked: usize,
    /// The account he names when he is asked: that of the first file.
    home: Option<AccountId>,
    /// How often he was asked whether two papers agree.
    disagreements: usize,
    /// How often a list was refused for want of his word.
    refused: usize,
}

impl Drive {
    /// Files with this word, answering every question with "a charge of its own".
    fn file(&mut self, n: u8, reading: &Reading, accepted: Option<Listing>) -> Result<Option<ClickId>, BuildError> {
        let mut account = Account::ByRule;
        let mut pairs: Vec<(Which, Pair)> = vec![];
        for _ in 0..4 {
            let name = format!("file-{n}");
            let intake = Intake { file: file(n, &name), reading, account: account.clone(), pairs: &pairs, accepted, click: None };
            match statement_change(&self.w.model, &intake, &mut Context { now: NOW, mint: &mut self.w.mint }) {
                Ok(built) => {
                    let built = built.expect("something new");
                    let click = built.click().cloned();
                    self.w.commit(built);
                    if self.home.is_none() {
                        self.home = self.w.model.documents().into_iter().find(|d| d.id == doc(n)).and_then(|d| d.account);
                    }
                    return Ok(click);
                }
                Err(BuildError::WhichAccount(found)) => account = Account::Existing(self.home.clone().unwrap_or_else(|| found[0].clone())),
                Err(BuildError::ReportDisagrees(asked)) => {
                    pairs = vec![];
                    // The only questions there may be are about a pending row and its final row of
                    // another amount under one id; a hold is another class and is never asked.
                    for (which, there) in asked {
                        let rows = self.w.rows(2025);
                        let of = |tx: &TransactionId| rows.iter().find(|r| r.id == *tx).map(|r| r.amount.cents());
                        let shown = |cents: i64| reading.lines().iter().any(|l| l.amount.value.cents() == cents);
                        let said = match &which {
                            // The final row is in the file: the pending charge is offered.
                            Which::Line(l) => {
                                let cents = reading.lines()[*l as usize - 1].amount.value.cents();
                                let tip = self.tips.iter().find(|t| t.pending && t.after == cents);
                                let same = tip.and_then(|t| there.iter().find(|tx| of(tx) == Some(t.before)));
                                // The pending row is in the file and the final charge is there: the
                                // row is offered beside that charge's own question. Saying "its own"
                                // of both leaves them to be joined afterwards.
                                let late = self.tips.iter().find(|t| t.pending && t.before == cents);
                                let offered = late.is_some_and(|t| there.iter().any(|tx| of(tx) == Some(t.after)));
                                same.map(|tx| Pair::With(tx.clone())).or_else(|| offered.then_some(Pair::Own))
                            }
                            // The pending row is in the file: of the final charge only "its own" can be said.
                            Which::Held(tx) => {
                                let tip = self.tips.iter().find(|t| t.pending && of(tx) == Some(t.after) && shown(t.before));
                                tip.map(|t| {
                                    self.held.push(t.before);
                                    Pair::Own
                                })
                            }
                        };
                        match &said {
                            Some(_) => self.asked += 1,
                            None => self.disagreements += 1,
                        }
                        let said = said.unwrap_or(Pair::Own);
                        pairs.push((which, said));
                    }
                }
                Err(BuildError::MayRepeat(asked)) => pairs = asked.into_iter().map(|(line, _)| (Which::Line(line), Pair::Own)).collect(),
                Err(e) => return Err(e),
            }
        }
        panic!("file {n} is asked without end");
    }

    /// A list that is not in is refused without his word, and with a word about other figures.
    fn refuses(&mut self, n: u8, reading: &Reading) {
        let seen = word(reading);
        for accepted in [None, Some(Listing { rows: seen.rows + 1, ..seen })] {
            let before = self.w.export();
            let done = self.file(n, reading, accepted).map(drop);
            assert!(matches!(done, Err(BuildError::NotProven(_))), "file {n} without his word: {done:?}");
            assert_eq!(self.w.export(), before, "nothing is written");
            self.refused += 1;
        }
    }

    /// Where the two rows of a tipped charge stand apart, he says they are one. Returns the
    /// pending rows it did that for.
    fn join(&mut self) -> Vec<i64> {
        let mut joined = vec![];
        for Tip { before, after, pending } in self.tips.clone() {
            for _ in 0..8 {
                let rows = self.w.rows(2025);
                let of = |cents| rows.iter().find(|r| r.amount.cents() == cents).map(|r| r.id.clone());
                let Some((early, late)) = of(before).zip(of(after)) else { break };
                let line = self.w.model.lines(&early).expect("its lines")[0].0.clone();
                self.w.answer(Decision::Pair(line, Pair::With(late)));
                if pending && !joined.contains(&before) {
                    joined.push(before);
                }
            }
        }
        joined
    }

    fn undo(&mut self, click: &ClickId) -> ClickId {
        let built = self.w.try_undo(Undo::Click(click)).expect("undoes");
        let undone = built.click().cloned().expect("a click");
        self.w.commit(built);
        undone
    }
}

#[derive(Default)]
struct Filed {
    on: bool,
    /// It was filed with no answer, so there is nothing to take back that would take it out.
    base: bool,
    /// What he can take back, the last first.
    clicks: Vec<ClickId>,
    undone: Vec<(ClickId, ClickId)>,
    removed: Option<ClickId>,
}

/// Returns how often he was asked about anything but a tipped row, how often about a tipped row,
/// and how often a list was refused.
fn drive(seed: u64, tips: Vec<Tip>, papers: &[Reading], truth: &dyn Fn(&[bool]) -> Seen) -> (usize, usize, usize) {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut d = Drive { w: World::new(), tips, home: None, held: vec![], asked: 0, disagreements: 0, refused: 0 };
    let mut state: Vec<Filed> = papers.iter().map(|_| Filed::default()).collect();
    let mut history = vec![];
    let mut version = harvest_core::read::VERSION;
    for _ in 0..STEPS {
        let i = r.below(papers.len() as u64) as usize;
        let (n, reading) = (i as u8 + 1, &papers[i]);
        let f = &mut state[i];
        let accepted = Some(word(reading));
        if let Some(removal) = f.removed.take() {
            history.push(format!("unremove{n}"));
            d.undo(&removal);
            f.on = true;
        } else if !f.on {
            // His word is not in force, whether it was never given or was taken back.
            if reading.proof() == Proof::Listed {
                history.push(format!("unsaid{n}"));
                d.refuses(n, reading);
            }
            if !f.undone.is_empty() && r.below(2) == 0 {
                history.push(format!("redo{n}"));
                let (undo, original) = f.undone.pop().expect("one");
                d.undo(&undo);
                f.clicks.push(original);
            } else {
                history.push(format!("file{n}"));
                let click = d.file(n, reading, accepted).unwrap_or_else(|e| panic!("seed {seed} after {history:?}: {e:?}"));
                f.base = click.is_none();
                f.clicks.extend(click);
                f.undone.clear();
            }
            f.on = true;
        } else {
            match r.below(10) {
                0..=3 => {
                    if let Some(top) = f.clicks.pop() {
                        history.push(format!("undo{n}"));
                        let undone = d.undo(&top);
                        f.undone.push((undone, top));
                        f.on = f.base || !f.clicks.is_empty();
                    } else {
                        history.push(format!("remove{n}"));
                        let built = remove_change(&d.w.model, &doc(n), None, &mut Context { now: NOW, mint: &mut d.w.mint }).expect("removes");
                        f.removed = built.click().cloned();
                        d.w.commit(built);
                        f.on = false;
                    }
                }
                4..=6 => {
                    history.push(format!("reread{n}"));
                    version += 1;
                    d.w.model.pretend_reader_version(version);
                    let click = d.file(n, reading, accepted).unwrap_or_else(|e| panic!("seed {seed} after {history:?}: {e:?}"));
                    f.clicks.extend(click);
                }
                _ => continue,
            }
        }
        // A filing asks about every pending row that meets its final row, so afterwards only those
        // stand apart of which he could say no more than "its own". A redo asks nothing.
        let filing = history.last().is_some_and(|h: &String| h.starts_with("file") || h.starts_with("reread"));
        let mut joined = d.join();
        let mut held = std::mem::take(&mut d.held);
        if filing {
            joined.sort_unstable();
            held.sort_unstable();
            held.dedup();
            assert_eq!(joined, held, "seed {seed} after {history:?}: a pending row met its final row unasked");
        }
        let on: Vec<bool> = state.iter().map(|f| f.on).collect();
        assert_eq!(actual(&d.w), truth(&on), "seed {seed} after {history:?}");
    }
    d.w.settle();
    (d.disagreements, d.asked, d.refused)
}

// ---- an app ----

#[derive(Clone, Copy)]
enum What {
    Paid,
    Transfer,
    /// Pending until this time.
    Pend(u64),
    /// A hold until this time, then a payment with another id.
    Auth(u64),
}

#[derive(Clone, Copy)]
struct Ev {
    day: u8,
    cents: i64,
    what: What,
    /// While it was not final the row showed this much less.
    tip: i64,
}

impl Ev {
    /// What a row of this form shows.
    fn shows(&self, form: &str) -> i64 {
        if form == "pending" || form == "hold" { self.cents - self.tip } else { self.cents }
    }
}

fn plain(cents: i64) -> String {
    format!("{}{}.{:02}", if cents < 0 { "-" } else { "" }, cents.abs() / 100, cents.abs() % 100)
}

fn form(e: &Ev, time: u64) -> &'static str {
    match e.what {
        What::Transfer => "transfer",
        What::Pend(t) if time < t => "pending",
        What::Auth(t) if time < t => "hold",
        _ => "asks",
    }
}

/// The running export of these events as they stood at `time`.
fn export(events: &[Ev], rows: &[usize], time: u64, ids: bool) -> Reading {
    let mut held = 900_000;
    let mut text = "Date,Time,TimeZone,Name,Type,Status,Currency,Amount,Balance,Transaction ID\n".to_owned();
    for n in rows {
        let e = &events[*n];
        let (name, kind, status, id) = match (e.what, form(e, time)) {
            (What::Transfer, _) => ("", "General Card Deposit", "Completed", 'T'),
            (What::Pend(_), "pending") => ("Invented Shop", "General Payment", "Pending", 'Q'),
            (What::Pend(_), _) => ("Invented Shop", "General Payment", "Completed", 'Q'),
            (What::Auth(_), "hold") => ("Invented Shop", "Account Hold for Open Authorization", "Completed", 'H'),
            (What::Auth(_), _) => ("Invented Shop", "General Payment", "Completed", 'C'),
            _ => ("Invented Shop", "General Payment", "Completed", 'P'),
        };
        let cents = e.shows(form(e, time));
        held -= cents;
        let id = if ids { format!("{id}{n}") } else { String::new() };
        text += &format!("03/{:02}/2025,09:00:00,PST,{name},{kind},{status},USD,{},{},{id}\n", e.day, plain(-cents), plain(held));
    }
    read_table(text.as_bytes()).expect("the invented export reads")
}

/// Five exports of one app, each a run of rows (with ids) or of days, taken at some time.
fn app_world(seed: u64, ids: bool) -> (usize, usize, usize) {
    let mut r = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
    let mut events: Vec<Ev> = (0..8 + r.below(9))
        .map(|_| {
            let what = match r.below(20) {
                0..=7 => What::Paid,
                8..=10 => What::Transfer,
                11..=15 => What::Pend(1 + r.below(2)),
                _ => What::Auth(1 + r.below(2)),
            };
            Ev { day: 1 + r.below(8) as u8, cents: [500, 500, 999, -700, 1_250][r.below(5) as usize], what, tip: 0 }
        })
        .collect();
    events.sort_by_key(|e| e.day);
    // With ids, every other pending row or hold comes to another amount, one no other row has.
    let mut tips = vec![];
    for (n, e) in events.iter_mut().enumerate() {
        if ids && n % 2 == 0 && matches!(e.what, What::Pend(_) | What::Auth(_)) {
            (e.cents, e.tip) = (20_000 + 100 * n as i64, 50);
            tips.push(Tip { before: e.cents - e.tip, after: e.cents, pending: matches!(e.what, What::Pend(_)) });
        }
    }
    let (mut shown, mut papers) = (vec![], vec![]);
    for _ in 0..5 {
        let time = r.below(3);
        let rows: Vec<usize> = if ids {
            let (a, b) = (r.below(events.len() as u64) as usize, r.below(events.len() as u64) as usize);
            (a.min(b)..=a.max(b)).collect()
        } else {
            let (a, b) = (1 + r.below(8) as u8, 1 + r.below(8) as u8);
            (0..events.len()).filter(|n| (a.min(b)..=a.max(b)).contains(&events[*n].day)).collect()
        };
        if !rows.is_empty() {
            papers.push(export(&events, &rows, time, ids));
            shown.push((rows, time));
        }
    }
    let truth = |on: &[bool]| -> Seen {
        let mut out: Seen = vec![];
        for (n, e) in events.iter().enumerate() {
            let mut forms: Vec<&'static str> = shown.iter().zip(on).filter(|(s, on)| **on && s.0.contains(&n)).map(|(s, _)| form(e, s.1)).collect();
            forms.sort_unstable();
            forms.dedup();
            // A pending row and its final row are one charge; a hold and its payment are two, unless
            // he has said they are one.
            if (matches!(e.what, What::Pend(_)) || e.tip != 0) && forms.contains(&"asks") {
                forms = vec!["asks"];
            }
            out.extend(forms.into_iter().map(|f| (3, e.day, e.shows(f), f)));
        }
        out.sort_unstable();
        out
    };
    drive(seed, tips, &papers, &truth)
}

// ---- a card ----

fn card_list(rows: &[((u8, u8), i64)]) -> Reading {
    let mut text = "Transaction Date,Post Date,Description,Category,Type,Amount,Memo\n".to_owned();
    for ((m, d), cents) in rows {
        text += &format!("{m:02}/{d:02}/2025,{m:02}/{d:02}/2025,PRAIRIE GAS,Gas,Sale,{},\n", plain(-cents));
    }
    read_table(text.as_bytes()).expect("the invented list reads")
}

/// Two statements, the yearly report and two of the card's lists over random days, with equal
/// amounts on equal days.
fn card_world(seed: u64) -> (usize, usize, usize) {
    let mut r = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) | 1);
    // Day 0 is 21 May; 61 days to 20 July.
    let day = |n: u64| -> (u8, u8) {
        match n {
            0..=10 => (5, 21 + n as u8),
            11..=40 => (6, n as u8 - 10),
            _ => (7, n as u8 - 40),
        }
    };
    let mut events: Vec<(u64, i64)> = (0..6 + r.below(9)).map(|_| (r.below(61), [500, 500, 999, 1_250, 4_000][r.below(5) as usize])).collect();
    events.sort_unstable();
    let full = |n: u64| (2025, day(n).0, day(n).1);
    let (mut covers, mut papers): (Vec<Vec<usize>>, Vec<Reading>) = (vec![], vec![]);
    for (june, opening, closing) in [(true, (2025, 5, 21), (2025, 6, 20)), (false, (2025, 6, 21), (2025, 7, 20))] {
        let rows: Vec<usize> = (0..events.len()).filter(|i| (events[*i].0 <= 30) == june).collect();
        if !rows.is_empty() {
            papers.push(card("1111", Some(opening), closing, &rows.iter().map(|i| on(events[*i].1, full(events[*i].0))).collect::<Vec<_>>()));
            covers.push(rows);
        }
    }
    papers.push(report("1111", 2025, &events.iter().map(|e| made(e.1, full(e.0))).collect::<Vec<_>>()));
    covers.push((0..events.len()).collect());
    for _ in 0..2 {
        let (a, b) = (r.below(61), r.below(61));
        let rows: Vec<usize> = (0..events.len()).filter(|i| (a.min(b)..=a.max(b)).contains(&events[*i].0)).collect();
        if !rows.is_empty() {
            papers.push(card_list(&rows.iter().map(|i| (day(events[*i].0), events[*i].1)).collect::<Vec<_>>()));
            covers.push(rows);
        }
    }
    let truth = |on: &[bool]| -> Seen {
        let mut out: Seen = events
            .iter()
            .enumerate()
            .filter(|(n, _)| covers.iter().zip(on).any(|(c, on)| *on && c.contains(n)))
            .map(|(_, e)| (day(e.0).0, day(e.0).1, e.1, "asks"))
            .collect();
        out.sort_unstable();
        out
    };
    drive(seed, vec![], &papers, &truth)
}

#[test]
fn an_app_with_ids_counts_what_happened() {
    let mut tipped = 0;
    for seed in 0..WORLDS {
        let (other, asked, _) = app_world(seed, true);
        assert_eq!(other, 0, "seed {seed} asks about something else than a tipped row");
        tipped += asked;
    }
    assert!(tipped > 0, "no tipped row was ever asked about");
}

/// Without ids a question can come where nothing is in doubt (spec, open points): only the counts
/// are held to the truth here.
#[test]
fn an_app_without_ids_counts_what_happened() {
    for seed in 0..WORLDS {
        app_world(seed, false);
    }
}

#[test]
fn a_card_counts_what_happened_and_no_list_without_his_word() {
    let mut refused = 0;
    for seed in 0..WORLDS {
        let (other, asked, unsaid) = card_world(seed);
        assert_eq!((other, asked), (0, 0), "seed {seed} asks");
        refused += unsaid;
    }
    assert!(refused >= WORLDS as usize, "too few lists were tried without his word: {refused}");
}
