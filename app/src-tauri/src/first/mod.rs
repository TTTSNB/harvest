//! The first start: what HARVEST can tell of Google's app, and the one press that makes his two folders
//! (docs/specs/W5-first-start.md, sections 4 to 6). Everything that touches the drive runs through a `Gate`, with a limit,
//! and the settings are changed only on this side of it.
pub mod limit;
pub mod look;
pub mod make;
pub mod windows;

use crate::{first_commands::{Looked, Used}, intake::{engine::Intake, Code}};
use limit::{Gate, Outcome};
use std::path::PathBuf;
use look::{Google, State};
use make::{Disk, Stopped};
use std::{sync::{atomic::{AtomicBool, Ordering}, Arc}, time::Duration};

/// The one page of Google that HARVEST opens: "Use Google Drive for desktop", with the download and the steps.
#[cfg(any(windows, test))]
pub const GOOGLE_PAGE: &str = "https://support.google.com/drive/answer/10838124";

/// How long a PC that has just shown its drive is given to fill it, before a second look must say the same.
const SETTLE: Duration = Duration::from_secs(3);

/// The limits of the calls that touch the drive.
#[derive(Clone, Copy)]
struct Limits { looking: Duration, making: Duration, settle: Duration }

/// Google's app and his Drive, as the first start reaches them: one press at a time.
pub struct Drive {
    google: Arc<dyn Google>,
    disk: Arc<dyn Disk>,
    looks: Gate,
    makes: Gate,
    busy: Arc<AtomicBool>,
    limits: Limits,
}

/// Lets go of the press when it ends, also by a panic.
struct Taken(Arc<AtomicBool>);

impl Drop for Taken {
    fn drop(&mut self) { self.0.store(false, Ordering::SeqCst); }
}

impl Drive {
    pub fn new(google: Arc<dyn Google>, disk: Arc<dyn Disk>) -> Drive {
        let limits = Limits { looking: limit::LOOKING, making: limit::MAKING, settle: SETTLE };
        Drive { google, disk, looks: Gate::default(), makes: Gate::default(), busy: Arc::default(), limits }
    }

    fn take(&self) -> Option<Taken> {
        self.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).ok().map(|_| Taken(Arc::clone(&self.busy)))
    }

    /// One look. While a press is at work: `working`.
    pub fn look(&self) -> Looked {
        let Some(_taken) = self.take() else { return Looked::Working };
        Self::said(&self.state())
    }

    /// A look that has no answer yet (an earlier one still hangs) is "not ready".
    fn state(&self) -> State { look::look(&self.google, &self.looks, self.limits.looking).unwrap_or(State::NotReady) }

    /// "Ready" must be seen twice, a moment apart, at the same root, before anything is made.
    fn ready(&self) -> Result<PathBuf, Looked> {
        let State::Ready(root) = self.state() else { return Err(Self::said(&self.state())) };
        std::thread::sleep(self.limits.settle);
        match self.state() {
            State::Ready(again) if again == root => Ok(root),
            other => Err(if matches!(other, State::Ready(_)) { Looked::NotReady } else { Self::said(&other) }),
        }
    }

    fn said(state: &State) -> Looked {
        match state {
            State::Ready(_) => Looked::Ready,
            State::Several => Looked::Several,
            State::NotRecognised => Looked::NotRecognised,
            State::Missing => Looked::Missing,
            State::NotReady => Looked::NotReady,
        }
    }

    /// 5.4: the press of "Use my Google Drive". `anyway`: he said yes to the backup of another sheet.
    pub fn use_drive(&self, intake: &Intake, anyway: bool) -> Used {
        let Some(_taken) = self.take() else { return Used::State { state: Looked::Working } };
        let root = match self.ready() {
            Ok(root) => root,
            Err(state) => return Used::State { state },
        };
        let plan = intake.drive_plan();
        if plan.backup_set { return refused(Code::WrongState); }
        let (disk, my_drive) = (Arc::clone(&self.disk), root.join("My Drive"));
        let made = self.makes.run(self.limits.making, move || make::prepare(disk.as_ref(), &my_drive, &plan, anyway));
        let prepared = match made {
            Outcome::Done(Ok(prepared)) => prepared,
            Outcome::Done(Err(Stopped { code, about })) => return Used::Refused { code, about },
            Outcome::Hung | Outcome::Refused => return refused(Code::DriveNoAnswer),
        };
        match intake.use_places(prepared.papers, prepared.backup) {
            Ok(()) => {
                intake.backup_now();
                Used::Done
            }
            Err(code) => refused(code),
        }
    }
}

fn refused(code: Code) -> Used { Used::Refused { code, about: None } }

#[cfg(test)]
mod use_tests;
