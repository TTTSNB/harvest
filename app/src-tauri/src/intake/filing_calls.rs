//! The filing commands (W2 part D). They go the way intake's own clicks go: one job on the thread
//! that holds the records, where a panic is one refused step, and after a change the same follow-up.
use super::{engine::Intake, locked, write, Code, Failure};
use crate::filing::{self, Call, Done, Look, Read};
use harvest_core::{
    file::ledger::Books,
    model::{self, ids::TransactionId},
};
use serde_json::{json, Value};
use std::{collections::BTreeSet, sync::atomic::Ordering};

fn value<T: serde::Serialize>(read: Result<T, filing::Code>) -> Value {
    // The answers are plain data: writing them cannot fail.
    serde_json::to_value(Read::from(read)).unwrap_or_default()
}

impl Intake {
    /// Carries out a changing command.
    pub fn call(&self, call: Call) -> Done {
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

    /// The year at the top of the page is this one. His workbooks ask about it before they move anything of it.
    pub(super) fn looking_at(&self, year: i32) {
        if self.shared.top.swap(year, Ordering::SeqCst) != year {
            self.shared.due_again.store(true, Ordering::SeqCst);
        }
    }

    fn top(&self) -> Option<i32> {
        Some(self.shared.top.load(Ordering::SeqCst)).filter(|y| *y != 0)
    }

    /// Answers a reading command.
    pub fn look_up(&self, look: Look) -> Value {
        if let Look::Year { year } | Look::Todo { year } | Look::Transactions { year } | Look::Coverage { year } | Look::Would { year, .. } = &look {
            self.looking_at(*year);
        }
        let told = self.told();
        let (reading, top) = (self.shared.books_left.load(Ordering::Relaxed), self.top());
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
            Look::Past {} => value(filing::past(books, reading, top)),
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
    /// asked once nothing is left to read, and again only when the records, the labels or the year at
    /// the top have moved since. A year he has begun, or looks at, is left to him: `past` asks. Any
    /// other year is put under "To sort" in one click for each year, and he is told, with its Undo.
    /// `false`: there was nothing to do.
    pub(super) fn past_step(&self) -> bool {
        if !self.shared.due_again.swap(false, Ordering::SeqCst) {
            return false;
        }
        let (top, last) = (self.top(), *locked(&self.shared.due));
        let (now, commit) = (self.shared.now(), self.shared.commit);
        let made = self.shared.desk.ask(move |books| {
            let stamp = books.stamp();
            if last == Some((stamp, top)) {
                return None;
            }
            let (mut told, mut failure) = (Vec::new(), None);
            for due in books.past_due(&BTreeSet::new()).unwrap_or_default() {
                if books.ledger().begun(due.year) || Some(due.year) == top {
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
                    }
                    // Nothing new to say of them, or closed for an update: they are not asked again before something changes.
                    Ok(None) | Err(Failure::Asked(_) | Failure::Rejected(_) | Failure::TooLarge | Failure::Shut) => {}
                    Err(Failure::Full) => failure = Some(Code::DiskFull),
                    Err(Failure::Broken) => failure = Some(Code::Io),
                }
            }
            Some((books.stamp(), told, failure))
        });
        let Some(Some((stamp, told, failure))) = made else { return false };
        if failure.is_some() {
            // Nothing was lost: it is tried again once the trouble has passed, if it does.
            self.shared.set_trouble(failure);
            self.shared.due_again.store(true, Ordering::SeqCst);
        } else {
            *locked(&self.shared.due) = Some((stamp, top));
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
