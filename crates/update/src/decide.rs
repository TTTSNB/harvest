//! What to do with a signed release, and when to look again.
use crate::{signed::Release, state::State};
use semver::Version;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    UpToDate,
    Older,
    ByHand(Release),
    GaveUp(Release),
    Ready(Release),
}

/// A pure function: the first row that matches wins.
pub fn decide(running: &Version, state: &State, records_newer: bool, found: Release) -> Verdict {
    let version = &found.version;
    if version <= running {
        Verdict::UpToDate
    } else if state.newest.as_ref().is_some_and(|newest| version < newest) {
        Verdict::Older
    } else if state.taken_back.as_ref() == Some(version) && !records_newer {
        Verdict::UpToDate
    } else if state
        .failed
        .as_ref()
        .is_some_and(|(failed, count)| failed == version && *count >= 2)
    {
        Verdict::GaveUp(found)
    } else if *running < found.from {
        Verdict::ByHand(found)
    } else {
        Verdict::Ready(found)
    }
}

const HOUR: i64 = 60 * 60;

/// A day after a good check, an hour after a failed one; a last check in the future counts as due.
pub fn check_due(state: &State, now: i64) -> bool {
    let failed_last = state.check_failed >= state.checked;
    let (last, wait) = match (state.checked, state.check_failed) {
        (_, Some(failed)) if failed_last => (failed, HOUR),
        (Some(checked), _) => (checked, 24 * HOUR),
        _ => return true,
    };
    last > now || now.saturating_sub(last) >= wait
}
