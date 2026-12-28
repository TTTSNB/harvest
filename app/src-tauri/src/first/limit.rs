//! Google's drive can hang. A call that touches it runs on a thread of its own, with a limit; one that
//! does not return is left alone.
use std::{sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError}, thread, time::{Duration, Instant}};

/// How long looking at Google's drive may take.
pub const LOOKING: Duration = Duration::from_secs(5);
/// How long making the folders in it may take.
pub const MAKING: Duration = Duration::from_secs(15);
/// After this a call that never returned no longer keeps the next one away.
const STALE: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq)]
pub enum Outcome<T> {
    Done(T),
    /// No answer within the limit.
    Hung,
    /// An earlier call has not returned yet.
    Refused,
}

/// Lets one call at a time through. While an earlier call has not returned, a new one is refused, until
/// it returns or 60 seconds have passed.
pub struct Gate {
    now: Box<dyn Fn() -> Duration + Send + Sync>,
    /// The call that is out: its number, and when it began.
    held: Arc<Mutex<Held>>,
}

#[derive(Default)]
struct Held {
    last: u64,
    out: Option<(u64, Duration)>,
}

fn locked(held: &Mutex<Held>) -> MutexGuard<'_, Held> { held.lock().unwrap_or_else(PoisonError::into_inner) }

/// Lets go of the call when its thread ends, also by a panic. A call that began later is left alone.
struct Release {
    held: Arc<Mutex<Held>>,
    call: u64,
}

impl Drop for Release {
    fn drop(&mut self) {
        let mut held = locked(&self.held);
        if held.out.is_some_and(|(call, _)| call == self.call) { held.out = None; }
    }
}

impl Default for Gate {
    fn default() -> Gate {
        let start = Instant::now();
        Gate::with_clock(move || start.elapsed())
    }
}

impl Gate {
    /// `now` is the time since some start, for a clock that is handed in.
    pub fn with_clock(now: impl Fn() -> Duration + Send + Sync + 'static) -> Gate {
        Gate { now: Box::new(now), held: Arc::default() }
    }

    /// Runs `job` on a thread of its own and waits `limit` for it. A job that does not return is left alone.
    pub fn run<T: Send + 'static>(&self, limit: Duration, job: impl FnOnce() -> T + Send + 'static) -> Outcome<T> {
        let call = {
            let mut held = locked(&self.held);
            let now = (self.now)();
            if held.out.is_some_and(|(_, since)| now.saturating_sub(since) < STALE) { return Outcome::Refused; }
            held.last += 1;
            held.out = Some((held.last, now));
            held.last
        };
        let release = Release { held: Arc::clone(&self.held), call };
        let (send, receive) = mpsc::channel();
        let began = thread::Builder::new().spawn(move || {
            let answer = job();
            // Let go first: whoever has the answer may ask again at once.
            drop(release);
            let _ = send.send(answer);
        });
        match began {
            Ok(_) => receive.recv_timeout(limit).map_or(Outcome::Hung, Outcome::Done),
            Err(_) => Outcome::Hung,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::{AtomicU64, Ordering}, Condvar};

    const SHORT: Duration = Duration::from_millis(100);

    fn clock() -> (Arc<AtomicU64>, Gate) {
        let seconds = Arc::new(AtomicU64::new(0));
        let read = Arc::clone(&seconds);
        (seconds, Gate::with_clock(move || Duration::from_secs(read.load(Ordering::SeqCst))))
    }

    /// A job that waits until the test lets it go.
    fn stuck(open: &Arc<(Mutex<bool>, Condvar)>) -> impl FnOnce() -> u8 + Send + 'static {
        let open = Arc::clone(open);
        move || {
            let mut go = open.0.lock().unwrap();
            while !*go { go = open.1.wait(go).unwrap(); }
            1
        }
    }

    fn let_go(open: &Arc<(Mutex<bool>, Condvar)>) {
        *open.0.lock().unwrap() = true;
        open.1.notify_all();
    }

    fn until_allowed(gate: &Gate) {
        let ends = Instant::now() + Duration::from_secs(5);
        while gate.run(SHORT, || ()) == Outcome::Refused {
            assert!(Instant::now() < ends, "the gate was never let go");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn an_answer_in_time_is_given_and_the_next_call_is_allowed_at_once() {
        let gate = Gate::default();
        assert_eq!(gate.run(Duration::from_secs(5), || 7), Outcome::Done(7));
        assert_eq!(gate.run(Duration::from_secs(5), || 8), Outcome::Done(8));
    }

    #[test]
    fn a_job_that_panics_gives_no_answer_and_lets_go() {
        let gate = Gate::default();
        assert_eq!(gate.run(Duration::from_secs(5), || -> u8 { panic!("a stand-in that fails") }), Outcome::Hung);
        until_allowed(&gate);
    }

    /// Would fail if an old call that returns late let go of the call that began after the 60 seconds.
    #[test]
    fn a_late_return_does_not_let_go_of_a_newer_call() {
        let (seconds, gate) = clock();
        let (old, new) = (Arc::new((Mutex::new(false), Condvar::new())), Arc::new((Mutex::new(false), Condvar::new())));
        assert_eq!(gate.run(SHORT, stuck(&old)), Outcome::Hung);
        seconds.store(60, Ordering::SeqCst);
        assert_eq!(gate.run(SHORT, stuck(&new)), Outcome::Hung);
        let_go(&old);
        thread::sleep(Duration::from_millis(200));
        assert_eq!(gate.run(SHORT, || 0), Outcome::Refused, "the new call is still out");
        let_go(&new);
        until_allowed(&gate);
    }
}
