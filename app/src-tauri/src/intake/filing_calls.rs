//! The filing commands (W2 part D). They go the way intake's own clicks go: one job on the thread
//! that holds the records, where a panic is one refused step, and after a change the same follow-up.
use super::{engine::Intake, locked, write, Code, Failure};
use crate::filing::{self, Call, Done, Look, Read};
use harvest_core::{
    file::ledger::Books,
    model::{self, ids::TransactionId},
};
use serde_json::{json, Value};
use std::{collections::BTreeSet, sync::{atomic::Ordering, Arc}};

fn value<T: serde::Serialize>(read: Result<T, filing::Code>) -> Value {
    // The answers are plain data: writing them cannot fail.
    serde_json::to_value(Read::from(read)).unwrap_or_default()
}

impl Intake {
    /// Carries out a changing command.
    pub fn call(&self, call: Call) -> Done {
        // His workbooks are not all read: what they say is not final, so nothing is stored of it yet.
        if matches!(call, Call::SayAgain { .. }) && self.shared.books_left.load(Ordering::Relaxed) > 0 {
            return filing::refused(filing::Code::ReadingBooks);
        }
        let (ask, year, seen) = call.asked();
        if let Some(year) = year {
            self.looking_at(year);
        }
        let now = self.shared.now();
        self.his_filing(move |books| filing::change(books, &ask, year, seen.as_deref(), now))
    }

    /// A job that may change the records, and what follows it.
    pub(super) fn his_filing(&self, job: impl FnOnce(&mut Books) -> Done + Send + 'static) -> Done {
        let done = self.shared.desk.his(job);
        match &done {
            Some(Done::Stored { .. }) => self.after_his_change(),
            Some(Done::Refused { code: filing::Code::Io, .. }) => self.shared.set_trouble(Some(Code::Io)),
            // Closed for an update: nothing was run.
            None if self.shared.desk.shut() => return filing::refused(filing::Code::Updating),
            // Nothing is known of what a stopped job did, so it is looked at as a change.
            None => self.after_his_change(),
            Some(_) => {}
        }
        done.unwrap_or_else(|| filing::refused(filing::Code::Fault))
    }

    /// He has looked at this year. His workbooks ask about it before they move anything of it, and go
    /// on asking if he looks at another. Any look that carries a year counts: asking is the safe side.
    pub(super) fn looking_at(&self, year: i32) {
        if locked(&self.shared.looked).insert(year) {
            self.shared.due_again.store(true, Ordering::SeqCst);
        }
    }

    /// Answers a reading command.
    pub fn look_up(&self, look: Look) -> Value {
        if let Look::Year { year } | Look::Todo { year } | Look::Transactions { year } | Look::Coverage { year } | Look::Would { year, .. } = &look {
            self.looking_at(*year);
        }
        let told = self.told();
        let (reading, looked) = (self.shared.books_left.load(Ordering::Relaxed), locked(&self.shared.looked).clone());
        let missing = super::locked(&self.shared.missing).clone();
        self.his_reading(move |books| match look {
            Look::Year { year } => value(filing::year(books, year)),
            Look::Todo { year } => value(filing::todo(books, year).map(|view| filing::with_told(books, view, told))),
            Look::Transactions { year } => value(filing::transactions(books, year)),
            Look::Coverage { year } => value(filing::coverage(books, year)),
            Look::Rules {} => value(filing::rules(books)),
            Look::Would { charge, used, year } => value(filing::would(books, &charge, &used, year)),
            Look::Answers {} => value(filing::answers(books)),
            Look::Years {} => value(Ok(filing::years(books))),
            Look::Certainty {} => value(Ok(filing::certainty(books))),
            Look::Past {} => value(filing::past(books, reading, &looked)),
            Look::PastYear { year } => value(filing::past_year(books, reading, &looked, year)),
            Look::Detail { charge } => value(filing::detail(books, &charge, &missing)),
        })
    }

    pub(super) fn his_reading(&self, job: impl FnOnce(&mut Books) -> Value + Send + 'static) -> Value {
        let closed = || if self.shared.desk.shut() { "updating" } else { "fault" };
        self.shared.desk.his(job).unwrap_or_else(|| json!({ "code": closed() }))
    }
}

impl Intake {
    /// What his workbooks say of payments on a card he said is only personal (W2-workbooks, section 7),
    /// asked once nothing is left to read, and again only when the records, the labels or the years he has
    /// looked at have moved since. A year he has begun, or has looked at, is left to him: `past` asks. Any
    /// other year is put under "To sort" in one click for each year, each year a turn of its own, and he is told, with its Undo.
    /// `false`: there was nothing to do.
    pub(super) fn past_step(&self) -> bool {
        if !self.shared.due_again.swap(false, Ordering::SeqCst) {
            return false;
        }
        let (now, commit, shared) = (self.shared.now(), self.shared.commit, Arc::clone(&self.shared));
        let made = self.shared.desk.ask(move |books| {
            // Read here, where the records are held: a year he opened a moment ago is in it.
            let looked = locked(&shared.looked).clone();
            let (stamp, last) = (books.stamp(), *locked(&shared.due));
            // Before the page has asked for any year nothing is moved: he is about to see one.
            if looked.is_empty() || last == Some((stamp, looked.len())) {
                return None;
            }
            let (mut told, mut failure) = (Vec::new(), None);
            let due = match books.past_due(&BTreeSet::new()) {
                Ok(due) => due,
                Err(_) => {
                    failure = Some(Code::Io);
                    Vec::new()
                }
            };
            for due in due {
                if books.ledger().begun(due.year) || looked.contains(&due.year) {
                    continue;
                }
                let ids: Vec<TransactionId> = due.charges.iter().map(|c| c.0.clone()).collect();
                let document = books.ledger().workbook_of(&ids);
                match write(books, now, commit, |m, cx| model::past_due_change(m, &due.charges, cx).map(Some)) {
                    Ok(Some(click)) => {
                        let Ok(names) = filing::Names::of(books) else { continue };
                        told.push(filing::Told {
                            code: filing::Code::AlsoChanged,
                            why: filing::Cause::Workbook,
                            document: document.map(|d| d.as_str().to_owned()),
                            click: click.map(|c| c.as_str().to_owned()),
                            changes: filing::figures(books.last_changed(), &names),
                            because: None,
                            moved: Some(filing::Moved {
                                year: due.year,
                                count: u32::try_from(ids.len()).unwrap_or(u32::MAX),
                                charges: ids.iter().map(|t| t.as_str().to_owned()).collect(),
                            }),
                        });
                        // One year is one job, so that a click of his waits for one commit at most.
                        break;
                    }
                    // Nothing new to say of them, or closed for an update: they are not asked again before something changes.
                    Ok(None) | Err(Failure::Asked(_) | Failure::Rejected(_) | Failure::TooLarge | Failure::Shut) => {}
                    Err(Failure::Full) => {
                        failure = Some(Code::DiskFull);
                        break;
                    }
                    Err(Failure::Broken) => {
                        failure = Some(Code::Io);
                        break;
                    }
                }
            }
            Some((books.stamp(), looked.len(), told, failure))
        });
        let Some(Some((stamp, years, told, failure))) = made else { return false };
        if failure.is_some() {
            // Nothing was lost: it is tried again once the trouble has passed, if it does.
            self.shared.set_trouble(failure);
            self.shared.due_again.store(true, Ordering::SeqCst);
        } else if told.is_empty() {
            // Nothing left to move: not asked again before something changes. After a move the next
            // year, if there is one, is the next turn's.
            *locked(&self.shared.due) = Some((stamp, years));
        }
        let moved = !told.is_empty();
        for line in told {
            self.shared.tell(Some(line));
        }
        if moved {
            self.after_his_change();
        }
        moved
    }
}
