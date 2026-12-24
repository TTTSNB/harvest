//! What an update closes, and how it is opened again if nothing was installed.
use super::*;

#[derive(Default)]
pub struct Closed {
    /// Records or lock have been let go of.
    closed: bool,
    /// The records were open: they are told of once, and intake already has them.
    was_open: bool,
}

impl Session {
    /// Closes the records and keeps the lock. Answers their folder.
    pub fn close_for_update(&mut self) -> PathBuf {
        self.closed.closed = true;
        if self.books.take().is_some() {
            self.closed.was_open = true;
        }
        self.dir.clone()
    }

    /// The records, then the lock.
    pub fn let_go_for_update(&mut self) {
        self.close_for_update();
        self.vault = None;
    }

    pub fn reopen_after_update(&mut self) {
        let closed = std::mem::take(&mut self.closed);
        if !closed.closed {
            return;
        }
        // Records that were open have their intake already.
        let told = if closed.was_open { self.on_open.take() } else { None };
        self.start();
        if told.is_some() {
            self.on_open = told;
        }
    }
}
