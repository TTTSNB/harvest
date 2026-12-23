//! What he is asked, and what he answers, removes and takes back. What a question needs is not
//! stored: it is worked out by reading the document again.
use super::{engine::Intake, locked, read::{self, QUESTIONS}, write, Code, Failure};
use harvest_core::{
    model::{self, ids::{AccountId, ClickId, DocumentId, TransactionId}, Answer, BuildError, Current, Decision, Fact, Model, Pair, State, Undo, Which},
    read::{Date, Reading},
};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap}, panic::{catch_unwind, AssertUnwindSafe}, sync::{atomic::Ordering, Arc, Mutex}};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AccountChoice { pub id: String, pub ending: Option<String> }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Charge { pub id: String, pub date: String, pub amount: String }
/// A charge the question is about: a line of the file, or one already held.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Asked {
    pub line: Option<u32>,
    pub charge: Option<String>,
    pub date: String,
    pub amount: String,
    /// What it may be one with; "its own" is always an answer.
    pub may_be: Vec<Charge>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Question {
    /// The document, or for a held charge the charge.
    pub id: String,
    pub code: Code,
    pub name: String,
    pub other: Option<String>,
    pub ending: Option<String>,
    pub files: u32,
    pub accounts: Option<Vec<AccountChoice>>,
    pub lines: Option<Vec<Asked>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LineReply {
    pub line: Option<u32>,
    pub charge: Option<String>,
    /// The charge it is one with; none: a charge of its own.
    pub one: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    /// `new`, or an account.
    Account(String),
    /// This one replaces the other, or is left out.
    Replace(bool),
    Lines(Vec<LineReply>),
    /// For a held charge.
    One(Option<String>),
}

/// What an answer, a removal or an undo gives.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Done { Click { click: Option<String> }, Refused { code: Code } }

#[derive(Default)]
pub struct Questions {
    /// The readings of documents with a question: reading a file again costs time.
    pub(super) readings: Mutex<HashMap<[u8; 32], Arc<Reading>>>,
    /// The account he chose for a document that then asked something else.
    pub(super) chosen: Mutex<HashMap<[u8; 32], model::Account>>,
}

fn day(d: Date) -> String { format!("{:04}-{:02}-{:02}", d.year, d.month, d.day) }
fn code_of(name: &str) -> Option<Code> {
    Some(match name {
        "which-account" => Code::WhichAccount,
        "may-repeat" => Code::MayRepeat,
        "report-disagrees" => Code::ReportDisagrees,
        "replaces-statement" => Code::Replaces,
        "overlaps-statement" => Code::Overlaps,
        _ => return None,
    })
}
fn charge(m: &Model, t: &TransactionId) -> Option<Charge> {
    let (Ok(Current::Amount(amount)), Ok(Current::Date(date))) = (m.current(t, Fact::Amount), m.current(t, Fact::Date)) else { return None };
    Some(Charge { id: t.as_str().to_owned(), date: day(date), amount: amount.to_string() })
}
fn asks(state: &State) -> Option<(Code, Option<&DocumentId>)> {
    match state {
        State::Refused { name, against } if QUESTIONS.contains(&name.as_str()) => code_of(name).map(|c| (c, against.as_ref())),
        _ => None,
    }
}

/// How many questions there are: one for each layout and ending that asks for its account.
fn held_charges(m: &Model) -> Vec<(TransactionId, String)> {
    m.not_answered().into_iter().map(|t| {
        let name = m.lines(&t).ok().and_then(|l| l.first().map(|l| l.1.clone()));
        let name = name.and_then(|d| m.queue().into_iter().find(|q| q.id == d)).map_or_else(String::new, |q| q.name);
        (t, name)
    }).collect()
}

/// The sealed file of a document as the model is told of it.
struct Stored { name: String, bytes: u64 }

impl Intake {
    /// The reading of a stored document. `None` while the reader is stuck, or if it cannot be read.
    fn reading(&self, sha256: &[u8; 32]) -> Option<(Stored, Arc<Reading>)> {
        let sealed = self.shared.docs.get(sha256).ok()?;
        let stored = Stored { bytes: sealed.bytes.len() as u64, name: sealed.name.clone() };
        if let Some(reading) = locked(&self.questions.readings).get(sha256) {
            return Some((stored, Arc::clone(reading)));
        }
        // The PDF library takes one file at a time: behind a stuck one there is no waiting.
        if read::stuck(&self.shared) { return None; }
        let reading = catch_unwind(AssertUnwindSafe(|| {
            self.pages.pages(&sealed.bytes).ok().and_then(|p| harvest_core::read::read(&p).ok())
        })).ok().flatten().map(Arc::new)?;
        locked(&self.questions.readings).insert(*sha256, Arc::clone(&reading));
        Some((stored, reading))
    }

    /// Builds the filing of a document, writes nothing, and gives what stands in the way.
    fn stands_against(&self, sha256: [u8; 32], stored: &Stored, reading: &Arc<Reading>) -> Option<BuildError> {
        let account = locked(&self.questions.chosen).get(&sha256).cloned().unwrap_or(model::Account::ByRule);
        let (name, bytes, reading, now) = (stored.name.clone(), stored.bytes, Arc::clone(reading), self.shared.now());
        self.shared.desk.his(move |m| {
            let file = model::File { sha256, name: &name, bytes, media_type: "application/pdf", pages: None };
            let intake = model::Intake { file, reading: &reading, account, pairs: &[] };
            let mut mint = model::Random;
            model::statement_change(m, &intake, &mut model::Context { now: model::lit::Time(now), mint: &mut mint }).err()
        }).flatten()
    }

    /// Counts the questions again.
    pub fn recount(&self) {
        let found = self.shared.desk.his(|m| {
            let asking = m.queue().iter().filter(|d| asks(&d.state).is_some()).count();
            asking + m.not_answered().len()
        });
        if let Some(found) = found {
            locked(&self.counts).questions = u32::try_from(found).unwrap_or(u32::MAX);
        }
    }

    pub fn questions(&self) -> Vec<Question> {
        let Some((rows, held)) = self.shared.desk.his(|m| (m.queue(), held_charges(m))) else { return Vec::new() };
        let names: HashMap<&DocumentId, &str> = rows.iter().map(|r| (&r.id, r.name.as_str())).collect();
        let mut out: Vec<Question> = Vec::new();
        // One question for each layout and printed ending, put with the oldest document.
        let mut cards: BTreeMap<(&'static str, String), usize> = BTreeMap::new();
        for row in &rows {
            let Some((code, against)) = asks(&row.state) else { continue };
            let sha256 = row.id.sha256();
            let mut question = Question {
                id: row.id.as_str().to_owned(), code, name: row.name.clone(), ending: None, files: 1, accounts: None, lines: None,
                other: against.and_then(|d| names.get(d)).map(|n| (*n).to_owned()),
            };
            if let Some((stored, reading)) = self.reading(&sha256) {
                question.ending = reading.account().map(|a| a.value.clone());
                if code == Code::WhichAccount {
                    if let Some(ending) = &question.ending {
                        if let Some(at) = cards.get(&(reading.layout(), ending.clone())) {
                            out[*at].files += 1;
                            continue;
                        }
                        cards.insert((reading.layout(), ending.clone()), out.len());
                    }
                }
                match self.stands_against(sha256, &stored, &reading) {
                    Some(BuildError::WhichAccount(accounts)) => question.accounts = Some(self.choices(accounts)),
                    Some(BuildError::MayRepeat(lines)) => {
                        let lines = lines.into_iter().map(|(n, t)| (Which::Line(n), vec![t])).collect();
                        question.lines = Some(self.asked(&reading, lines));
                    }
                    Some(BuildError::ReportDisagrees(lines)) => question.lines = Some(self.asked(&reading, lines)),
                    // Nothing stands in the way now: the next round files it.
                    None => self.shared.changed.store(true, Ordering::Relaxed),
                    _ => {}
                }
            }
            out.push(question);
        }
        for (t, name) in held {
            let id = t.clone();
            let line = self.shared.desk.his(move |m| {
                let with = m.may_be_one_with(&id).ok()?;
                let own = charge(m, &id)?;
                Some(Asked { line: None, charge: Some(own.id), date: own.date, amount: own.amount, may_be: with.iter().filter_map(|t| charge(m, t)).collect() })
            }).flatten();
            let Some(line) = line else { continue };
            out.push(Question {
                id: t.as_str().to_owned(), code: Code::MayRepeat, name, other: None, ending: None, files: 1, accounts: None, lines: Some(vec![line]),
            });
        }
        out
    }

    fn choices(&self, accounts: Vec<AccountId>) -> Vec<AccountChoice> {
        self.shared.desk.his(move |m| {
            accounts.iter().map(|a| AccountChoice { id: a.as_str().to_owned(), ending: m.account_ending(a) }).collect()
        }).unwrap_or_default()
    }
    fn asked(&self, reading: &Arc<Reading>, lines: Vec<(Which, Vec<TransactionId>)>) -> Vec<Asked> {
        let reading = Arc::clone(reading);
        self.shared.desk.his(move |m| {
            lines.into_iter().filter_map(|(which, same)| {
                let may_be = same.iter().filter_map(|t| charge(m, t)).collect();
                Some(match which {
                    Which::Line(n) => {
                        let line = reading.lines().get((n as usize).checked_sub(1)?)?;
                        let date = line.made.as_ref().or(line.posted.as_ref()).map(|d| day(d.value)).unwrap_or_default();
                        Asked { line: Some(n), charge: None, date, amount: line.amount.value.to_string(), may_be }
                    }
                    Which::Held(t) => {
                        let own = charge(m, &t)?;
                        Asked { line: None, charge: Some(own.id), date: own.date, amount: own.amount, may_be }
                    }
                })
            }).collect()
        }).unwrap_or_default()
    }

    /// His change, committed; the questions are then worth another try.
    fn his_change(
        &self,
        build: impl Fn(&Model, &mut model::Context) -> Result<Option<model::Built>, BuildError> + Send + 'static,
    ) -> Result<Option<ClickId>, Failure> {
        let (commit, now) = (self.shared.commit, self.shared.now());
        let done = self.shared.desk.his(move |m| write(m, now, commit, build)).unwrap_or(Err(Failure::Broken))?;
        self.shared.changed.store(true, Ordering::Relaxed);
        self.recount();
        self.nudge();
        Ok(done.flatten())
    }
    fn finished(&self, done: Result<Option<ClickId>, Failure>) -> Done {
        match done {
            Ok(click) => Done::Click { click: click.map(|c| c.as_str().to_owned()) },
            Err(failure) => Done::Refused { code: match failure {
                Failure::Full => Code::DiskFull,
                Failure::Broken => {
                    self.shared.set_trouble(Some(Code::Io));
                    Code::Io
                }
                Failure::Rejected(_) => Code::Rule,
                Failure::Asked(BuildError::Replaces(_)) => Code::Replaces,
                Failure::Asked(BuildError::Overlaps(_) | BuildError::WouldConflict(_)) => Code::Overlaps,
                Failure::Asked(BuildError::WhichAccount(_)) => Code::WhichAccount,
                Failure::Asked(BuildError::MayRepeat(_)) => Code::MayRepeat,
                Failure::Asked(BuildError::ReportDisagrees(_)) => Code::ReportDisagrees,
                Failure::Asked(_) => Code::WrongState,
            } },
        }
    }

    pub fn answer(&self, id: &str, reply: Reply) -> Done {
        let wrong = Done::Refused { code: Code::WrongState };
        if let Some(held) = TransactionId::parse(id) {
            let Reply::One(one) = reply else { return wrong };
            let Ok(with) = one.map(|t| TransactionId::parse(&t).ok_or(())).transpose() else { return wrong };
            let done = self.his_change(move |m, cx| {
                let line = m.lines(&held).ok().and_then(|l| l.first().map(|l| l.0.clone())).ok_or(BuildError::Unknown)?;
                let said = with.clone().map_or(Pair::Own, Pair::With);
                model::answer_change(m, &[Answer { decision: Decision::Pair(line, said), reason: None }], cx).map(Some)
            });
            return self.finished(done);
        }
        let Some(document) = DocumentId::parse(id) else { return wrong };
        let sha256 = document.sha256();
        let Some((stored, reading)) = self.reading(&sha256) else {
            return Done::Refused { code: if read::stuck(&self.shared) { Code::ReaderStuck } else { Code::WrongState } };
        };
        let mut account = locked(&self.questions.chosen).get(&sha256).cloned().unwrap_or(model::Account::ByRule);
        let mut pairs = Vec::new();
        let mut other = None;
        match reply {
            Reply::Account(chosen) => account = match chosen.as_str() {
                "new" => model::Account::New,
                a => match AccountId::parse(a) {
                    Some(a) => model::Account::Existing(a),
                    None => return wrong,
                },
            },
            Reply::Replace(false) => {
                let done = self.his_change(move |m, cx| model::leave_out_change(m, &document, cx).map(Some));
                return self.finished(done);
            }
            Reply::Replace(true) => match self.stands_against(sha256, &stored, &reading) {
                Some(BuildError::Replaces(d) | BuildError::Overlaps(d) | BuildError::WouldConflict(d)) => other = Some(d),
                _ => return wrong,
            },
            Reply::Lines(lines) => {
                for line in lines {
                    let which = match (line.line, line.charge.as_deref().and_then(TransactionId::parse)) {
                        (Some(n), None) => Which::Line(n),
                        (None, Some(t)) => Which::Held(t),
                        _ => return wrong,
                    };
                    let Ok(with) = line.one.map(|t| TransactionId::parse(&t).ok_or(())).transpose() else { return wrong };
                    pairs.push((which, with.map_or(Pair::Own, Pair::With)));
                }
                // One answer says both: a held charge a line is one with needs none of its own.
                let joined: Vec<TransactionId> = pairs.iter().filter_map(|p| match &p.1 { Pair::With(t) => Some(t.clone()), Pair::Own => None }).collect();
                pairs.retain(|p| !matches!(&p.0, Which::Held(t) if joined.contains(t)));
            }
            Reply::One(_) => return wrong,
        }
        let chosen = account.clone();
        let done = self.his_change(move |m, cx| {
            let file = model::File { sha256, name: &stored.name, bytes: stored.bytes, media_type: "application/pdf", pages: None };
            let intake = model::Intake { file, reading: &reading, account: account.clone(), pairs: &pairs };
            match &other {
                Some(old) => model::replace_change(m, old, &intake, None, cx).map(Some),
                None => model::statement_change(m, &intake, cx),
            }
        });
        match &done {
            Ok(_) => { locked(&self.questions.chosen).remove(&sha256); }
            // His account stands; the file now asks something else, and the records say what.
            Err(Failure::Asked(e)) => {
                if chosen != model::Account::ByRule { locked(&self.questions.chosen).insert(sha256, chosen); }
                self.ask_instead(sha256, e);
            }
            Err(_) => {}
        }
        self.finished(done)
    }

    fn ask_instead(&self, sha256: [u8; 32], error: &BuildError) {
        use model::Refused as R;
        let why = match error {
            BuildError::MayRepeat(_) => R::MayRepeat,
            BuildError::ReportDisagrees(_) => R::ReportDisagrees,
            BuildError::Replaces(d) => R::Replaces(d.clone()),
            BuildError::Overlaps(d) | BuildError::WouldConflict(d) => R::Overlaps(d.clone()),
            _ => return,
        };
        let Some((stored, _)) = self.reading(&sha256) else { return };
        let _ = self.his_change(move |m, cx| {
            let file = model::File { sha256, name: &stored.name, bytes: stored.bytes, media_type: "application/pdf", pages: None };
            model::refused_change(m, &file, why.clone(), cx)
        });
    }

    pub fn remove_document(&self, id: &str) -> Done {
        let Some(document) = DocumentId::parse(id) else { return Done::Refused { code: Code::WrongState } };
        let done = self.his_change(move |m, cx| model::remove_change(m, &document, None, cx).map(Some));
        self.finished(done)
    }
    /// "Count again": takes back whatever keeps the file out.
    pub fn count_again(&self, id: &str) -> Done {
        let Some(document) = DocumentId::parse(id) else { return Done::Refused { code: Code::WrongState } };
        let done = self.his_change(move |m, cx| match m.document(&document) {
            Ok(State::Out(answer)) => model::undo_change(m, Undo::Answers(&[answer]), cx).map(Some),
            _ => Err(BuildError::NotIn),
        });
        self.finished(done)
    }
    pub fn undo(&self, click: &str) -> Done {
        let Some(click) = ClickId::parse(click) else { return Done::Refused { code: Code::WrongState } };
        let done = self.his_change(move |m, cx| model::undo_change(m, Undo::Click(&click), cx).map(Some));
        self.finished(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_refusals_that_ask_him_are_questions() {
        assert_eq!(code_of("overlaps-statement"), Some(Code::Overlaps));
        assert_eq!(code_of("locked"), None);
    }
}
