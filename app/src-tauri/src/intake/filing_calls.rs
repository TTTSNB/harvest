//! The filing commands (W2 part D). They go the way intake's own clicks go: one job on the thread
//! that holds the records, where a panic is one refused step, and after a change the same follow-up.
use super::{engine::Intake, Code};
use crate::filing::{self, Call, Done, Look, Read};
use harvest_core::file::ledger::Books;
use serde_json::{json, Value};

fn value<T: serde::Serialize>(read: Result<T, filing::Code>) -> Value {
    // The answers are plain data: writing them cannot fail.
    serde_json::to_value(Read::from(read)).unwrap_or_default()
}

impl Intake {
    /// Carries out a changing command.
    pub fn call(&self, call: Call) -> Done {
        let (ask, year, seen) = call.asked();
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

    /// Answers a reading command.
    pub fn look_up(&self, look: Look) -> Value {
        let told = self.told();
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
            Look::Detail { charge } => value(filing::detail(books, &charge, &missing)),
        })
    }

    pub(super) fn his_reading(&self, job: impl FnOnce(&mut Books) -> Value + Send + 'static) -> Value {
        let closed = || if self.shared.desk.shut() { "updating" } else { "fault" };
        self.shared.desk.his(job).unwrap_or_else(|| json!({ "code": closed() }))
    }
}
