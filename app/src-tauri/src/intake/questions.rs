//! What he is asked, and what he answers, removes and takes back. What a question needs is not
//! stored: it is worked out by reading the document again.
use super::{engine::Intake, locked, read::{self, QUESTIONS}, write, Code, Failure};
use harvest_core::{
    docs::DocError,
    model::{self, ids::{AccountId, ClickId, DocumentId, TransactionId}, Answer, BuildError, Current, Decision, Fact, Model, Pair, Queued, State, Undo, Which},
    read::{Date, Reading},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{atomic::{AtomicBool, Ordering}, Arc, Condvar, Mutex, PoisonError},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AccountChoice {
    pub id: String,
    pub ending: Option<String>,
    /// The layout of the account's newest paper.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The name the papers print for the account. No layout read so far keeps one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The first and last day of its papers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Charge {
    pub id: String,
    pub date: String,
    pub amount: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
/// A charge the question is about: a line of the file, or one already held.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Asked {
    pub line: Option<u32>,
    pub charge: Option<String>,
    pub date: String,
    pub amount: String,
    /// The description printed on the paper, to tell two charges of one amount apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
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
    /// Stands for the question as it was shown: an answer sends it back.
    pub ask: String,
    /// The document `other` names.
    #[serde(skip)]
    pub other_id: Option<String>,
}

/// What stands for a question: what an answer would act on. The number of files is not part of
/// it, so that an intake that goes on does not make every answer late.
fn token(q: &Question) -> String {
    let said = serde_json::to_vec(&(q.code, &q.id, &q.other_id, &q.ending, &q.accounts, &q.lines)).unwrap_or_default();
    Sha256::digest(&said).iter().take(8).map(|b| format!("{b:02x}")).collect()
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
pub enum Done {
    Click { click: Option<String> },
    /// The question is no longer the one he answered; nothing was written.
    Changed { code: Code, question: Box<Question> },
    Refused { code: Code },
}

/// What a question needs of a stored file.
#[derive(Clone)]
pub struct Known {
    name: String,
    bytes: u64,
    /// `None`: it cannot be read.
    reading: Option<Arc<Reading>>,
}
#[cfg(test)]
impl Known {
    pub fn of(name: &str, bytes: u64, reading: Reading) -> Known { Known { name: name.to_owned(), bytes, reading: Some(Arc::new(reading)) } }
}

pub struct Questions {
    /// The readings of documents with a question. Only the reader thread makes them.
    pub(super) readings: Mutex<HashMap<[u8; 32], Known>>,
    /// The readings asked of the reader thread.
    wanted: Mutex<VecDeque<[u8; 32]>>,
    served: Condvar,
    /// How long a command waits for the reader thread.
    pub(super) patience: Mutex<Duration>,
    /// The reader thread runs. Without it, as in a test of one turn, the caller serves itself.
    pub(super) threaded: AtomicBool,
    /// The account he chose for a document that then asked something else.
    pub(super) chosen: Mutex<HashMap<[u8; 32], model::Account>>,
}
impl Default for Questions {
    fn default() -> Self {
        Questions {
            readings: Mutex::default(), wanted: Mutex::default(), served: Condvar::new(),
            patience: Mutex::new(Duration::from_secs(5)), threaded: AtomicBool::new(false), chosen: Mutex::default(),
        }
    }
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
    Some(Charge { id: t.as_str().to_owned(), date: day(date), amount: amount.to_string(), text: m.charge_text(t) })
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

impl Intake {
    /// Asks the reader thread for the readings not yet made, and waits a little for them. No
    /// command calls the PDF library: behind a read that hangs it would wait for ever.
    fn fetch(&self, wanted: &[[u8; 32]]) {
        let missing: Vec<[u8; 32]> = {
            let known = locked(&self.questions.readings);
            wanted.iter().filter(|d| !known.contains_key(*d)).copied().collect()
        };
        if missing.is_empty() || read::stuck(&self.shared) { return; }
        {
            let mut queue = locked(&self.questions.wanted);
            for document in &missing {
                if !queue.contains(document) { queue.push_back(*document); }
            }
        }
        if !self.questions.threaded.load(Ordering::SeqCst) {
            while self.serve() {}
            return;
        }
        self.nudge();
        let deadline = Instant::now() + *locked(&self.questions.patience);
        let mut known = locked(&self.questions.readings);
        while missing.iter().any(|d| !known.contains_key(d)) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() { break; }
            known = self.questions.served.wait_timeout(known, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// The reader thread's part: one reading that was asked for. `false`: none was.
    pub(super) fn serve(&self) -> bool {
        let Some(sha256) = locked(&self.questions.wanted).pop_front() else { return false };
        if locked(&self.questions.readings).contains_key(&sha256) { return true; }
        let sealed = match self.shared.docs.get(&sha256) {
            Ok(sealed) => sealed,
            Err(e) => {
                if matches!(e, DocError::Missing | DocError::Damaged) { locked(&self.shared.missing).insert(sha256); }
                return true;
            }
        };
        let reading = if self.pages.works() {
            // A read that hangs is seen as any other.
            *locked(&self.shared.reading) = Some(read::InHand::begun(sha256, self.shared.now()));
            let reading = catch_unwind(AssertUnwindSafe(|| {
                self.pages.pages(&sealed.bytes).ok().and_then(|p| harvest_core::read::read(&p).ok())
            })).ok().flatten().map(Arc::new);
            *locked(&self.shared.reading) = None;
            reading
        } else {
            None
        };
        let known = Known { name: sealed.name, bytes: sealed.bytes.len() as u64, reading };
        locked(&self.questions.readings).insert(sha256, known);
        self.questions.served.notify_all();
        true
    }

    fn known(&self, sha256: &[u8; 32]) -> Option<Known> { locked(&self.questions.readings).get(sha256).cloned() }

    /// Builds the filing of a document, writes nothing, and gives what stands in the way.
    fn stands_against(&self, sha256: [u8; 32], known: &Known) -> Option<Option<BuildError>> {
        let account = locked(&self.questions.chosen).get(&sha256).cloned().unwrap_or(model::Account::ByRule);
        let (name, bytes, reading, now) = (known.name.clone(), known.bytes, Arc::clone(known.reading.as_ref()?), self.shared.now());
        self.shared.desk.his(move |m| {
            let file = model::File { sha256, name: &name, bytes, media_type: "application/pdf", pages: None };
            let intake = model::Intake { file, reading: &reading, account, pairs: &[], accepted: None, click: None };
            let mut mint = model::Random;
            model::statement_change(m, &intake, &mut model::Context { now: model::lit::Time(now), mint: &mut mint }).err()
        })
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

    /// The question one document asks, from what the reader thread has made of it.
    fn question_of(&self, row: &Queued, names: &HashMap<DocumentId, String>) -> Option<Question> {
        let (code, against) = asks(&row.state)?;
        let mut question = Question {
            id: row.id.as_str().to_owned(), code, name: row.name.clone(), ending: None, files: 1, accounts: None, lines: None,
            other: None, other_id: None, ask: String::new(),
        };
        let mut other = against.cloned();
        let sha256 = row.id.sha256();
        match self.known(&sha256) {
            None if !locked(&self.shared.missing).contains(&sha256) => question.code = Code::StillReading,
            Some(known) => {
                question.ending = known.reading.as_ref().and_then(|r| r.account()).map(|a| a.value.clone());
                match (self.stands_against(sha256, &known), known.reading.as_ref()) {
                    (Some(Some(BuildError::WhichAccount(accounts))), _) => question.accounts = Some(self.choices(accounts)),
                    (Some(Some(BuildError::MayRepeat(lines))), Some(reading)) => {
                        let lines = lines.into_iter().map(|(n, t)| (Which::Line(n), vec![t])).collect();
                        question.lines = Some(self.asked(reading, lines));
                    }
                    (Some(Some(BuildError::ReportDisagrees(lines))), Some(reading)) => question.lines = Some(self.asked(reading, lines)),
                    // What it stands against now, which is what "replace" would act on.
                    (Some(Some(BuildError::Replaces(d) | BuildError::Overlaps(d) | BuildError::WouldConflict(d))), _) => other = Some(d),
                    // Nothing stands in the way now: the next round files it.
                    (Some(None), _) => self.shared.changed.store(true, Ordering::Relaxed),
                    _ => {}
                }
            }
            None => {}
        }
        if matches!(question.code, Code::Replaces | Code::Overlaps) {
            question.other = other.as_ref().and_then(|d| names.get(d).cloned());
            question.other_id = other.map(|d| d.as_str().to_owned());
        }
        question.ask = token(&question);
        Some(question)
    }

    /// The question about a charge that is held until he answers.
    fn held_question(&self, t: &TransactionId, name: String) -> Option<Question> {
        let id = t.clone();
        let line = self.shared.desk.his(move |m| {
            let with = m.may_be_one_with(&id).ok()?;
            let own = charge(m, &id)?;
            let mut may_be: Vec<Charge> = with.iter().filter_map(|t| charge(m, t)).collect();
            may_be.sort_by(|a, b| a.id.cmp(&b.id));
            Some(Asked { line: None, charge: Some(own.id), date: own.date, amount: own.amount, text: own.text, may_be })
        }).flatten()?;
        let mut question = Question {
            id: t.as_str().to_owned(), code: Code::MayRepeat, name, other: None, ending: None, files: 1, accounts: None,
            lines: Some(vec![line]), ask: String::new(), other_id: None,
        };
        question.ask = token(&question);
        Some(question)
    }

    pub fn questions(&self) -> Vec<Question> {
        let Some((rows, held)) = self.shared.desk.his(|m| (m.queue(), held_charges(m))) else { return Vec::new() };
        let asking: Vec<[u8; 32]> = rows.iter().filter(|r| asks(&r.state).is_some()).map(|r| r.id.sha256()).collect();
        self.fetch(&asking);
        let names: HashMap<DocumentId, String> = rows.iter().map(|r| (r.id.clone(), r.name.clone())).collect();
        let mut out: Vec<Question> = Vec::new();
        // One question for each layout and printed ending, put with the oldest document.
        let mut cards: BTreeMap<(&'static str, String), usize> = BTreeMap::new();
        for row in &rows {
            if let Some((Code::WhichAccount, _)) = asks(&row.state) {
                let card = self.known(&row.id.sha256()).and_then(|k| k.reading)
                    .and_then(|r| r.account().map(|a| (r.layout(), a.value.clone())));
                if let Some(card) = card {
                    if let Some(at) = cards.get(&card) {
                        out[*at].files += 1;
                        continue;
                    }
                    cards.insert(card, out.len());
                }
            }
            if let Some(question) = self.question_of(row, &names) { out.push(question); }
        }
        for (t, name) in held {
            if let Some(question) = self.held_question(&t, name) { out.push(question); }
        }
        out
    }

    fn choices(&self, accounts: Vec<AccountId>) -> Vec<AccountChoice> {
        self.shared.desk.his(move |m| {
            let mut out: Vec<AccountChoice> = accounts.iter().map(|a| {
                let papers = m.account_papers(a);
                AccountChoice {
                    id: a.as_str().to_owned(),
                    ending: m.account_ending(a),
                    kind: papers.as_ref().map(|p| p.kind.clone()),
                    name: None,
                    from: papers.as_ref().map(|p| day(p.from)),
                    to: papers.as_ref().map(|p| day(p.to)),
                }
            }).collect();
            out.sort_by(|a, b| a.id.cmp(&b.id));
            out
        }).unwrap_or_default()
    }
    fn asked(&self, reading: &Arc<Reading>, lines: Vec<(Which, Vec<TransactionId>)>) -> Vec<Asked> {
        let reading = Arc::clone(reading);
        self.shared.desk.his(move |m| {
            let mut out: Vec<Asked> = lines.into_iter().filter_map(|(which, same)| {
                let mut may_be: Vec<Charge> = same.iter().filter_map(|t| charge(m, t)).collect();
                may_be.sort_by(|a, b| a.id.cmp(&b.id));
                Some(match which {
                    Which::Line(n) => {
                        let line = reading.lines().get((n as usize).checked_sub(1)?)?;
                        let date = line.made.as_ref().or(line.posted.as_ref()).map(|d| day(d.value)).unwrap_or_default();
                        let rows: Vec<&str> = line.description.iter().map(|d| d.value.as_str()).collect();
                        let text = (!rows.is_empty()).then(|| rows.join(" "));
                        Asked { line: Some(n), charge: None, date, amount: line.amount.value.to_string(), text, may_be }
                    }
                    Which::Held(t) => {
                        let own = charge(m, &t)?;
                        Asked { line: None, charge: Some(own.id), date: own.date, amount: own.amount, text: own.text, may_be }
                    }
                })
            }).collect();
            // In one order, so that the same question has the same token.
            out.sort_by(|a, b| (a.line, &a.charge).cmp(&(b.line, &b.charge)));
            out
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

    /// His answer to the question `ask` stands for. If the question is another one by now,
    /// nothing is written and he is given the new one.
    pub fn answer(&self, id: &str, ask: &str, reply: Reply) -> Done {
        let wrong = Done::Refused { code: Code::WrongState };
        let changed = |question: Question| Done::Changed { code: Code::QuestionChanged, question: Box::new(question) };
        if let Some(held) = TransactionId::parse(id) {
            let t = held.clone();
            let asked = self.shared.desk.his(move |m| m.not_answered().contains(&t)) == Some(true);
            let name = self.shared.desk.his(|m| held_charges(m)).and_then(|all| all.into_iter().find(|h| h.0 == held).map(|h| h.1));
            let Some(question) = asked.then(|| self.held_question(&held, name.unwrap_or_default())).flatten() else { return wrong };
            if question.ask != ask { return changed(question); }
            let Reply::One(one) = reply else { return wrong };
            let Ok(with) = one.map(|t| TransactionId::parse(&t).ok_or(())).transpose() else { return wrong };
            let done = self.his_change(move |m, cx| {
                if !m.not_answered().contains(&held) { return Err(BuildError::Unknown); }
                let line = m.lines(&held).ok().and_then(|l| l.first().map(|l| l.0.clone())).ok_or(BuildError::Unknown)?;
                let said = with.clone().map_or(Pair::Own, Pair::With);
                model::answer_change(m, &[Answer { decision: Decision::Pair(line, said), reason: None }], cx).map(Some)
            });
            return self.finished(done);
        }
        let Some(document) = DocumentId::parse(id) else { return wrong };
        let sha256 = document.sha256();
        let Some(rows) = self.shared.desk.his(|m| m.queue()) else { return wrong };
        let Some(row) = rows.iter().find(|r| r.id == document) else { return wrong };
        if asks(&row.state).is_none() { return wrong; }
        self.fetch(&[sha256]);
        let names: HashMap<DocumentId, String> = rows.iter().map(|r| (r.id.clone(), r.name.clone())).collect();
        let Some(question) = self.question_of(row, &names) else { return wrong };
        if question.code == Code::StillReading {
            return Done::Refused { code: if read::stuck(&self.shared) { Code::ReaderStuck } else { Code::StillReading } };
        }
        if question.ask != ask { return changed(question); }
        // The answer must be one to the kind of question that is asked.
        let fits = matches!(
            (&reply, question.code),
            (Reply::Account(_), Code::WhichAccount)
                | (Reply::Replace(_), Code::Replaces | Code::Overlaps)
                | (Reply::Lines(_), Code::MayRepeat | Code::ReportDisagrees)
        );
        if !fits { return wrong; }
        let was = row.state.clone();
        let Some(Known { name, bytes, reading }) = self.known(&sha256) else { return wrong };
        if reply == Reply::Replace(false) {
            let done = self.his_change(move |m, cx| {
                if m.document(&document).ok().as_ref() != Some(&was) { return Err(BuildError::Unknown); }
                model::leave_out_change(m, &document, cx).map(Some)
            });
            return self.finished(done);
        }
        let Some(reading) = reading else { return wrong };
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
            Reply::Replace(_) => match question.other_id.as_deref().and_then(DocumentId::parse) {
                Some(old) => other = Some(old),
                None => return wrong,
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
            // Checked again where nothing can come between.
            if m.document(&document).ok().as_ref() != Some(&was) { return Err(BuildError::Unknown); }
            let file = model::File { sha256, name: &name, bytes, media_type: "application/pdf", pages: None };
            let intake = model::Intake { file, reading: &reading, account: account.clone(), pairs: &pairs, accepted: None, click: None };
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
        let Some(known) = self.known(&sha256) else { return };
        let _ = self.his_change(move |m, cx| {
            let file = model::File { sha256, name: &known.name, bytes: known.bytes, media_type: "application/pdf", pages: None };
            model::refused_change(m, &file, why.clone(), cx)
        });
    }

    pub fn remove_document(&self, id: &str) -> Done {
        let Some(document) = DocumentId::parse(id) else { return Done::Refused { code: Code::WrongState } };
        let done = self.his_change(move |m, cx| model::remove_change(m, &document, None, cx).map(Some));
        self.finished(done)
    }
    /// "Count again": takes back whatever keeps the file out. Where that would take another file
    /// out, such as a newer copy of it, he is first asked which of the two counts; `ask` is then
    /// that question's, sent back when he chose this one.
    pub fn count_again(&self, id: &str, ask: Option<&str>) -> Done {
        let wrong = Done::Refused { code: Code::WrongState };
        let Some(document) = DocumentId::parse(id) else { return wrong };
        let d = document.clone();
        let Some(Some((answer, rival, rows))) = self.shared.desk.his(move |m| {
            let Ok(State::Out(answer)) = m.document(&d) else { return None };
            Some((answer, m.rival(&d).ok()?, m.queue()))
        }) else { return wrong };
        if let Some(other) = &rival {
            let name = |id: &DocumentId| rows.iter().find(|r| r.id == *id).map(|r| r.name.clone()).unwrap_or_default();
            let mut question = Question {
                id: id.to_owned(), code: Code::Replaces, name: name(&document), other: Some(name(other)), ending: None, files: 1,
                accounts: None, lines: None, ask: String::new(), other_id: Some(other.as_str().to_owned()),
            };
            question.ask = token(&question);
            if ask != Some(question.ask.as_str()) {
                let code = if ask.is_some() { Code::QuestionChanged } else { Code::Replaces };
                return Done::Changed { code, question: Box::new(question) };
            }
        }
        let done = self.his_change(move |m, cx| {
            // Checked again where nothing can come between.
            if m.document(&document) != Ok(State::Out(answer.clone())) || m.rival(&document).ok().as_ref() != Some(&rival) {
                return Err(BuildError::Unknown);
            }
            model::undo_change(m, Undo::Answers(std::slice::from_ref(&answer)), cx).map(Some)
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
