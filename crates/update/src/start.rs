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

/// Called first thing at each start. The update is unproved exactly while `state.pending` is
/// there afterwards.
pub fn on_start(running: &Version, state: &mut State) -> Started {
    // The installer known as his own is that of the version that runs, or of none.
    let own = |state: &mut State, back: &Kept| {
        if back.version == *running {
            state.own = Some(back.clone());
        } else if state.own.as_ref().is_some_and(|k| k.version != *running) {
            state.own = None;
        }
        if state.note.as_ref().is_some_and(|n| n.version != *running) {
            state.note = None;
        }
    };
    let Some(mut pending) = state.pending.take() else {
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
    own(state, &back);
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

/// The page has drawn itself on `screen`. True when that proves the update.
pub fn judge(running: &Version, screen: &str, state: &mut State) -> bool {
    let proved = state.pending.as_ref().is_some_and(|p| {
        *running == p.to && !p.going_back && (screen == "open" || screen == p.screen)
    });
    if proved {
        state.pending = None;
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
        None => (back, screen.to_owned()),
    };
    state.newest = state.newest.take().max(Some(new.version.clone()));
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
