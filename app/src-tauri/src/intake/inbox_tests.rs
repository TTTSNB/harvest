//! T8 of `docs/specs/W4-release.md`: the inbox keeps out of OneDrive, as the exports do. A folder is "in a
//! cloud" by the one rule of `exporting::files::copied_by`; these tests only meet it by names (a folder
//! called `OneDrive`, one called `My Drive`), as the exports' tests do.
use super::{
    engine::{self, Chosen, Intake, Which},
    engine_tests::{engine as pdfium, put, records, states, tree, work},
    fixture::Home,
    settings::Folder,
    Code,
};
use std::{fs, path::{Path, PathBuf}, sync::Arc};

/// A folder in a OneDrive that is made, with the name of the inbox.
fn onedrive(home: &Home, below: &str) -> PathBuf {
    let path = home.dir.path().join("OneDrive").join(below);
    fs::create_dir_all(&path).expect("makes");
    path
}
fn plain(home: &Home, name: &str) -> PathBuf {
    let path = home.dir.path().join(name);
    fs::create_dir_all(&path).expect("makes");
    path
}
/// The intake of `home` with `inbox` as the place to make when none is chosen.
fn open_at(home: &Home, inbox: &Path) -> Arc<Intake> {
    let intake = Intake::open(Arc::new(home.shared()), &records(home), home.id, Some(inbox), Box::new(pdfium()), engine::on_disk());
    intake.start();
    intake
}
fn done(chosen: Chosen) -> engine::SettingsView {
    match chosen {
        Chosen::Done(view) => view,
        other => panic!("expected the folder to be used, got {other:?}"),
    }
}

/// Would fail if a folder in OneDrive were taken for the inbox without a question, or if the question
/// cost him what he has: nothing changes until he says yes, and then only the place.
#[test]
fn a_folder_in_onedrive_is_asked_about_and_used_only_when_he_says_so() {
    let home = Home::new();
    let intake = open_at(&home, &home.inbox());
    put(&home.inbox(), "first.txt", b"one");
    work(&home, &intake);
    let before = (intake.settings(), states(&home).len(), tree(&home.inbox()));
    let cloud = onedrive(&home, "Documents/HARVEST Inbox");
    put(&cloud, "second.txt", b"two");

    assert_eq!(intake.choose_checked(Which::Inbox, &cloud), Chosen::Asked("OneDrive"));
    assert_eq!((intake.settings(), states(&home).len(), tree(&home.inbox())), before, "asking changes nothing");
    assert!(!super::locked(&intake.shared.seen).folder(Folder::Inbox).is_empty(), "nor what was seen");

    let view = done(intake.choose_pending());
    assert_eq!(view.inbox, engine::label(&fs::canonicalize(&cloud).expect("there")));
    assert_eq!(view.inbox_cloud, Some("OneDrive"));
    assert_eq!(intake.settings(), view);
    work(&home, &intake);
    assert_eq!(states(&home).len(), 2, "the new folder is looked at");
    assert_eq!(fs::read(home.inbox().join("first.txt")).expect("still there"), b"one", "nothing of the old folder is moved");
    assert_eq!(intake.choose_pending(), Chosen::Refused(Code::WrongState), "a yes is used once");
    assert_eq!(open_at(&home, &home.inbox()).settings(), view, "and is kept");
}

/// Would fail if a question that he answered by choosing something else were still there to be said yes to.
#[test]
fn choosing_another_folder_forgets_the_question() {
    let home = Home::new();
    let intake = open_at(&home, &home.inbox());
    let cloud = onedrive(&home, "Documents/HARVEST Inbox");
    let before = intake.settings();
    assert_eq!(intake.choose_checked(Which::Inbox, &cloud), Chosen::Asked("OneDrive"));
    let other = plain(&home, "other inbox");
    let view = done(intake.choose_checked(Which::Inbox, &other));
    assert_eq!(view.inbox_cloud, None);
    assert_eq!(intake.choose_pending(), Chosen::Refused(Code::WrongState));
    assert_eq!(intake.settings().inbox, view.inbox);
    assert_ne!(view.inbox, before.inbox);
    // The question is also forgotten when something else was asked.
    assert_eq!(intake.choose_checked(Which::Inbox, &cloud), Chosen::Asked("OneDrive"));
    let backup = plain(&home, "stick");
    done(intake.choose_checked(Which::Backup, &backup));
    assert_eq!(intake.choose_pending(), Chosen::Refused(Code::WrongState));
}

/// Would fail if the question reached the other three places: the Drive folder he lets HARVEST read is
/// another thing, and the backup and the exports have their own rules.
#[test]
fn only_the_inbox_is_asked() {
    let home = Home::new();
    let intake = open_at(&home, &home.inbox());
    let watched = onedrive(&home, "Documents/Watched");
    let view = done(intake.choose_checked(Which::Watched, &watched));
    assert_eq!(view.watched, Some(engine::label(&fs::canonicalize(&watched).expect("there"))));
    assert_eq!(view.inbox_cloud, None, "the inbox is not where the Drive folder is");
    done(intake.choose_checked(Which::Backup, &onedrive(&home, "Documents/Backup")));
    done(intake.choose_checked(Which::Exports, &onedrive(&home, "Documents/Exports")));
}

/// Would fail if he were asked about a folder that cannot be used at all, or that HARVEST already uses.
#[test]
fn a_folder_that_is_not_possible_is_refused_before_he_is_asked() {
    let home = Home::new();
    let intake = open_at(&home, &home.inbox());
    let watched = onedrive(&home, "Documents/Watched");
    done(intake.choose_checked(Which::Watched, &watched));
    let inside = watched.join("below");
    fs::create_dir(&inside).expect("makes");
    assert_eq!(intake.choose_checked(Which::Inbox, &inside), Chosen::Refused(Code::PlaceOverlap));
    assert_eq!(intake.choose_checked(Which::Inbox, &home.dir.path().join("OneDrive/nowhere")), Chosen::Refused(Code::PlaceUnusable));
    assert_eq!(intake.choose_pending(), Chosen::Refused(Code::WrongState), "nothing was kept");
}

/// Would fail if Google's folder were not known to the rule for the inbox, or if the folder HARVEST reads
/// were asked about itself.
#[test]
fn a_folder_that_googles_app_copies_is_asked_about_too_and_the_watched_one_is_not() {
    let home = Home::new();
    let intake = open_at(&home, &home.inbox());
    let watched = plain(&home, "My Drive/HARVEST");
    let sibling = plain(&home, "My Drive/Taxes");
    done(intake.choose_checked(Which::Watched, &watched));
    assert_eq!(intake.choose_checked(Which::Inbox, &sibling), Chosen::Asked("Google Drive"));
    assert_eq!(done(intake.choose_pending()).inbox_cloud, Some("Google Drive"));
    done(intake.choose_checked(Which::Watched, &watched));
}

/// Would fail if an inbox that is in OneDrive already were moved, left unsaid, or lost on the way: it
/// stays where it is, with its files, and Settings is told who copies it.
#[test]
fn an_inbox_that_lies_in_onedrive_already_stays_and_is_said() {
    let home = Home::new();
    let cloud = onedrive(&home, "Documents/HARVEST Inbox");
    put(&cloud, "statement.txt", b"an invented statement");
    let intake = open_at(&home, &cloud);
    let view = intake.settings();
    assert_eq!(view.inbox_cloud, Some("OneDrive"));
    assert_eq!(view.inbox, engine::label(&fs::canonicalize(&cloud).expect("there")));
    let before = tree(&cloud);
    work(&home, &intake);
    assert_eq!(states(&home).len(), 1, "it is read where it is");
    assert!(tree(&cloud) == before, "nothing of his is moved");
    // A later start with the rule saying "his user folder" leaves it alone.
    let reopened = open_at(&home, &plain(&home, "me/HARVEST Inbox"));
    assert_eq!(reopened.settings(), view);
    let text = serde_json::to_string(&view).expect("serialises");
    assert!(text.contains("\"inbox_cloud\":\"OneDrive\"") && !text.contains(home.dir.path().to_str().expect("text")), "{text}");
    // And an inbox that is not, says nothing.
    assert_eq!(open_at(&Home::new(), &plain(&home, "me")).settings().inbox_cloud, None);
}

/// Windows moves Documents into OneDrive when OneDrive is switched on for it. HARVEST then watches the old
/// place only, so he is told, and nothing is lost, recreated or watched anew (W4-release T8, point 5).
mod when_documents_moves_later {
    use super::*;

    struct Moved {
        home: Home,
        old: PathBuf,
        new: PathBuf,
        intake: Arc<Intake>,
    }
    /// An inbox made in Documents, with a file taken in, and then Documents is in OneDrive.
    fn moved() -> Moved {
        let home = Home::new();
        let old = plain(&home, "Documents/HARVEST Inbox");
        put(&old, "statement.txt", b"an invented statement");
        let intake = open_at(&home, &old);
        work(&home, &intake);
        assert_eq!(states(&home).len(), 1);
        let new = home.dir.path().join("OneDrive/Documents/HARVEST Inbox");
        intake.set_documents_inbox(new.clone());
        Moved { home, old, new, intake }
    }

    /// Would fail if he were told nothing, or told only that a folder is missing, or if anything were
    /// forgotten or made again at the old place.
    #[test]
    fn the_old_place_is_gone() {
        let m = moved();
        fs::create_dir_all(m.new.parent().expect("a parent")).expect("makes");
        fs::rename(&m.old, &m.new).expect("moves");
        m.intake.look_now();
        work(&m.home, &m.intake);
        assert_eq!(m.intake.status().inbox.state, Code::FolderMissing);
        assert_eq!(m.intake.settings().code, Some(Code::InboxMoved));
        assert_eq!(m.intake.status().pause, Some(Code::InboxMoved), "Documents says it too");
        assert!(!m.old.exists(), "HARVEST makes nothing at the old place");
        assert!(!super::super::locked(&m.intake.shared.seen).folder(Folder::Inbox).is_empty(), "nothing is forgotten");
        assert_eq!(states(&m.home).len(), 1, "the stored file is as it was");
        assert_eq!(fs::read(m.new.join("statement.txt")).expect("moved with Documents"), b"an invented statement");
        // His way out: choosing the folder again. It is in OneDrive, so he is asked, and nothing is read twice.
        assert_eq!(m.intake.choose_checked(Which::Inbox, &m.new), Chosen::Asked("OneDrive"));
        let view = done(m.intake.choose_pending());
        assert_eq!((view.code, view.inbox_cloud), (None, Some("OneDrive")), "{view:?}");
        assert_eq!(m.intake.status().pause, None);
        work(&m.home, &m.intake);
        assert_eq!(states(&m.home).len(), 1, "the same file is the same document");
    }

    /// Would fail if a new folder that Windows made were watched, or if he were not told that it is not.
    #[test]
    fn the_old_place_and_the_new_one_both_are_there() {
        let m = moved();
        plain(&m.home, "OneDrive/Documents");
        fs::create_dir_all(&m.new).expect("makes");
        put(&m.new, "later.txt", b"saved in the new Documents");
        m.intake.look_now();
        work(&m.home, &m.intake);
        assert_eq!(m.intake.settings().code, Some(Code::InboxMoved));
        assert_eq!(m.intake.status().pause, Some(Code::InboxMoved));
        assert_eq!(states(&m.home).len(), 1, "no new watching: what is saved in the new folder is not taken");
        assert_eq!(m.intake.status().inbox.state, Code::Watching, "the old one is still watched");
        assert_eq!(fs::read(m.new.join("later.txt")).expect("still there"), b"saved in the new Documents");
        let text = serde_json::to_string(&m.intake.settings()).expect("serialises");
        assert!(!text.contains(m.home.dir.path().to_str().expect("text")), "{text}");
    }

    /// Would fail if the notice came without a move: an inbox that was never in Documents, one that is where
    /// Documents is, and Documents that is not in a cloud.
    #[test]
    fn nothing_is_said_where_nothing_moved() {
        let m = moved();
        // Documents is not in a cloud.
        m.intake.set_documents_inbox(plain(&m.home, "Documents2/HARVEST Inbox"));
        assert_eq!((m.intake.settings().code, m.intake.status().pause), (None, None));
        // The inbox is in the user folder, as the rule puts it where Documents is in OneDrive.
        let home = Home::new();
        let intake = open_at(&home, &plain(&home, "me/HARVEST Inbox"));
        intake.set_documents_inbox(home.dir.path().join("OneDrive/Documents/HARVEST Inbox"));
        assert_eq!(intake.settings().code, None);
        // The inbox is the one in Documents, which lies in OneDrive: said as such, not as a move.
        let home = Home::new();
        let cloud = onedrive(&home, "Documents/HARVEST Inbox");
        let intake = open_at(&home, &cloud);
        intake.set_documents_inbox(cloud);
        let view = intake.settings();
        assert_eq!((view.code, view.inbox_cloud, intake.status().pause), (None, Some("OneDrive"), None));
    }
}
