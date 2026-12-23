//! Whether the version that is starting is proved, and the way back while it is not.
use crate::state::{Kept, Note, Pending, State};
use semver::Version;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Started {
    Normal,
    First,
    Again { back: Kept },
    NotInstalled { wanted: Version },
    WentBack,
}

/// The installer known as his own, and the note, are of the version that runs, or of none.
fn forget_others(running: &Version, state: &mut State) {
    if state.own.as_ref().is_some_and(|k| k.version != *running) {
        state.own = None;
    }
    if state.note.as_ref().is_some_and(|n| n.version != *running) {
        state.note = None;
    }
}

/// Called first thing at each start. The update is unproved exactly while `state.pending` is
/// there afterwards.
pub fn on_start(running: &Version, state: &mut State) -> Started {
    let Some(mut pending) = state.pending.take() else {
        forget_others(running, state);
        return Started::Normal;
    };
    if *running == pending.to {
        let first = pending.starts == 0;
        pending.starts = pending.starts.saturating_add(1);
        let back = pending.back.clone();
        state.pending = Some(pending);
        return if first {
            Started::First
        } else {
            Started::Again { back }
        };
    }
    let back = pending.back;
    if back.version == *running {
        state.own = Some(back.clone());
    }
    forget_others(running, state);
    if pending.going_back && *running == back.version {
        state.newest = state.newest.take().max(Some(pending.to.clone()));
        state.taken_back = Some(pending.to);
        return Started::WentBack;
    }
    if *running != pending.from {
        return Started::Normal;
    }
    let count = match &state.failed {
        Some((version, count)) if *version == pending.to => count.saturating_add(1),
        _ => 1,
    };
    state.failed = Some((pending.to.clone(), count));
    // The version that runs was itself unproved: it stays so, with the same way back. This start
    // counts, so that the next one offers it.
    if *running != back.version {
        state.pending = Some(Pending {
            from: back.version.clone(),
            to: pending.from,
            back,
            screen: pending.screen,
            starts: 1,
            going_back: false,
        });
    }
    Started::NotInstalled { wanted: pending.to }
}

/// "No, try again": a going back that was chosen is dropped, so that the version that runs can be
/// proved after all.
pub fn try_again(state: &mut State) {
    if let Some(pending) = &mut state.pending {
        pending.going_back = false;
    }
}

/// The page has drawn itself on `screen`. True when that proves the version that runs, which is
/// then written down. With no pending update (also when its record was lost) only `open` does.
pub fn judge(running: &Version, screen: &str, state: &mut State) -> bool {
    let proved = match &state.pending {
        Some(p) => *running == p.to && !p.going_back && (screen == "open" || screen == p.screen),
        None => screen == "open" && state.proved.as_ref() != Some(running),
    };
    if proved {
        state.pending = None;
        state.proved = Some(running.clone());
    }
    proved
}

/// Marks the hand-over from `running` to `new`, before the installer is started. `back` keeps the
/// running version; an update started while unproved keeps the older way back instead, so that it
/// always leads to the last version that worked. Returns the way back that is now pending.
pub fn hand_over(
    state: &mut State,
    running: &Version,
    new: Kept,
    back: Kept,
    screen: &str,
    notes: &[String],
) -> Kept {
    let (back, screen) = match state.pending.take() {
        Some(older) => (older.back, older.screen),
        // A way back older than the version that runs means that this one was never seen to
        // work, and its screen is not known: only `open` will prove the next.
        None if back.version < *running => (back, "open".to_owned()),
        None => (back, screen.to_owned()),
    };
    state.newest = state.newest.take().max(Some(new.version.clone()));
    // Installed anew, it has to be seen to work anew.
    if state.proved.as_ref() == Some(&new.version) {
        state.proved = None;
    }
    state.note = Some(Note {
        version: new.version.clone(),
        notes: notes.to_vec(),
    });
    state.pending = Some(Pending {
        from: running.clone(),
        to: new.version.clone(),
        back: back.clone(),
        screen,
        starts: 0,
        going_back: false,
    });
    state.own = Some(new);
    back
}
