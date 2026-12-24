//! The box of the page's text, with a disk that the test holds: no test here waits on a clock for
//! something to happen, only for something not to.
use super::keeper::PageBox;
use std::{
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};

const LONG: Duration = Duration::from_secs(10);
const HOUR: Duration = Duration::from_secs(3_600);
const SHORT: Duration = Duration::from_millis(100);

/// A box whose every write says what it writes and then waits for the test's word on it.
fn held() -> (PageBox, Receiver<String>, Sender<bool>) {
    let (writes, written) = mpsc::channel();
    let (word, words) = mpsc::channel::<bool>();
    let write = move |text: &str| {
        let _ = writes.send(text.to_owned());
        words.recv().unwrap_or(false)
    };
    (PageBox::new(write, HOUR), written, word)
}
#[track_caller]
fn next(written: &Receiver<String>) -> String {
    let found = written.recv_timeout(LONG);
    assert!(found.is_ok(), "nothing was written");
    found.unwrap_or_default()
}

#[test]
fn what_arrives_while_one_is_written_is_written_next_and_only_the_latest() {
    let (page, written, word) = held();
    page.put("first");
    assert_eq!(next(&written), "first");
    page.put("second");
    page.put("third");
    assert_eq!(page.waiting().as_deref(), Some("third"));
    word.send(true).expect("written");
    assert_eq!(next(&written), "third", "the second was overtaken");
    assert_eq!(page.waiting().as_deref(), Some("third"), "not yet on disk");
    word.send(true).expect("written");
    assert!(page.drain(LONG));
    assert_eq!(page.waiting(), None);
}

#[test]
fn a_held_file_is_waited_for_no_longer_than_asked() {
    let (page, written, word) = held();
    page.put("typed");
    assert_eq!(next(&written), "typed");
    assert!(!page.drain(SHORT), "the scanner still has it");
    assert_eq!(page.waiting().as_deref(), Some("typed"));
    word.send(true).expect("let go");
    assert!(page.drain(LONG));
}

#[test]
fn a_write_that_fails_keeps_the_text_and_is_tried_again_without_spinning() {
    let (page, written, word) = held();
    page.put("typed");
    assert_eq!(next(&written), "typed");
    word.send(false).expect("fails");
    assert!(written.recv_timeout(SHORT).is_err(), "tried again at once");
    assert_eq!(page.waiting().as_deref(), Some("typed"));
    // A closing window does not sit out the pause.
    std::thread::scope(|scope| {
        let drained = scope.spawn(|| page.drain(LONG));
        assert_eq!(next(&written), "typed");
        word.send(false).expect("fails again");
        assert_eq!(next(&written), "typed", "and goes on trying while it waits");
        word.send(true).expect("written");
        assert!(drained.join().expect("drains"));
    });
    assert_eq!(page.waiting(), None);
}

#[test]
fn a_box_that_is_held_finishes_the_write_in_hand_and_starts_none() {
    let (page, written, word) = held();
    page.put("before");
    assert_eq!(next(&written), "before");
    assert!(!page.hold(SHORT), "one is still in hand");
    page.put("after");
    word.send(true).expect("written");
    assert!(page.hold(LONG));
    assert!(written.recv_timeout(SHORT).is_err(), "written after the folder was given up");
    assert!(!page.drain(LONG), "nothing is written while held, and nothing is waited for");
    assert_eq!(page.waiting().as_deref(), Some("after"));
    page.resume();
    assert_eq!(next(&written), "after");
    word.send(true).expect("written");
    assert!(page.drain(LONG));
}

#[test]
fn a_box_that_is_gone_ends_its_writer() {
    let (page, written, _word) = held();
    drop(page);
    assert_eq!(written.recv_timeout(LONG), Err(mpsc::RecvTimeoutError::Disconnected));
}
