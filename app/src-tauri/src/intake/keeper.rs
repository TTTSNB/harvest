//! The one-place box between the page's text and the disk (W3 A9). The window's thread only puts a
//! text in; one thread writes the latest one, so that a disk or a scanner never stops the window.
use super::locked;
use std::{
    sync::{Arc, Condvar, Mutex, PoisonError},
    time::Duration,
};

/// The pause between two tries while someone waits for the box to be empty.
const SOON: Duration = Duration::from_millis(100);

#[derive(Default)]
struct State {
    /// The latest text that is not on disk. It stays here until it is.
    text: Option<Arc<str>>,
    /// How many were put in: what was written may have been overtaken meanwhile.
    puts: u64,
    writing: bool,
    /// The records folder is not to be written to.
    held: bool,
    /// Those waiting in `drain` now, and how many ever asked.
    waiting: u32,
    asked: u64,
    gone: bool,
}

#[derive(Default)]
struct Inner {
    state: Mutex<State>,
    changed: Condvar,
}

pub struct PageBox(Arc<Inner>);

impl PageBox {
    /// `write` answers whether the text is on disk; after `false` it is tried again, `again` later.
    pub fn new(write: impl Fn(&str) -> bool + Send + 'static, again: Duration) -> PageBox {
        let inner = Arc::<Inner>::default();
        let theirs = Arc::clone(&inner);
        std::thread::spawn(move || writer(&theirs, write, again));
        PageBox(inner)
    }

    /// Never waits for the disk. A text still waiting is replaced.
    pub fn put(&self, text: &str) {
        let mut state = locked(&self.0.state);
        state.text = Some(text.into());
        state.puts += 1;
        self.0.changed.notify_all();
    }

    /// The text that is not on disk yet, if there is one.
    pub fn waiting(&self) -> Option<String> {
        locked(&self.0.state).text.as_deref().map(str::to_owned)
    }

    /// Has the box written out, waiting no longer than `wait`. `true`: nothing is left to write.
    pub fn drain(&self, wait: Duration) -> bool {
        let mut state = locked(&self.0.state);
        if !state.held {
            state.waiting += 1;
            state.asked += 1;
            self.0.changed.notify_all();
            let left = |s: &mut State| !s.held && (s.text.is_some() || s.writing);
            state = self.0.changed.wait_timeout_while(state, wait, left).unwrap_or_else(PoisonError::into_inner).0;
            state.waiting -= 1;
        }
        state.text.is_none() && !state.writing
    }

    /// No write is begun from now on, and the one in hand is waited for, no longer than `wait`.
    /// `true`: none is in hand. What is put in meanwhile stays until `resume`.
    pub fn hold(&self, wait: Duration) -> bool {
        let mut state = locked(&self.0.state);
        state.held = true;
        self.0.changed.notify_all();
        let state = self.0.changed.wait_timeout_while(state, wait, |s| s.writing).unwrap_or_else(PoisonError::into_inner).0;
        !state.writing
    }

    pub fn resume(&self) {
        locked(&self.0.state).held = false;
        self.0.changed.notify_all();
    }
}

impl Drop for PageBox {
    fn drop(&mut self) {
        locked(&self.0.state).gone = true;
        self.0.changed.notify_all();
    }
}

fn writer(inner: &Inner, write: impl Fn(&str) -> bool, again: Duration) {
    let idle = |s: &mut State| !s.gone && (s.held || s.text.is_none());
    let mut state = locked(&inner.state);
    loop {
        state = inner.changed.wait_while(state, idle).unwrap_or_else(PoisonError::into_inner);
        if state.gone { return; }
        let Some(text) = state.text.clone() else { continue };
        let puts = state.puts;
        state.writing = true;
        drop(state);
        let written = write(&text);
        state = locked(&inner.state);
        state.writing = false;
        if written && state.puts == puts { state.text = None; }
        inner.changed.notify_all();
        if !written {
            // A new text does not shorten the pause; someone who begins to wait for the box does.
            let (pause, asked) = (if state.waiting > 0 { SOON } else { again }, state.asked);
            let rest = |s: &mut State| !s.gone && s.asked == asked;
            state = inner.changed.wait_timeout_while(state, pause, rest).unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}
