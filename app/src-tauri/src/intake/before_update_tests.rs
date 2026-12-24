//! The backup before an update: made at once, also while intake rests.
use super::{engine::{self, Intake, Which}, engine_tests::engine, fixture::Home, Code};
use std::{sync::Arc, time::Duration};

/// Would fail if the backup waited for a turn that a resting intake never takes.
#[test]
fn the_backup_before_an_update_is_made_while_intake_rests() {
    let home = Home::new();
    let records = home.dir.path().join("records");
    let intake = Intake::open(Arc::new(home.shared()), &records, home.id, Some(&home.inbox()), Box::new(engine()), engine::on_disk());
    assert_eq!(intake.backup_before_update(), Err(Code::BackupNone));
    let place = tempfile::tempdir().expect("a folder");
    intake.choose(Which::Backup, place.path()).expect("a place");
    assert!(intake.rest(Duration::from_secs(5)));
    assert_eq!(intake.backup_before_update(), Ok(()));
    assert_eq!(intake.status().backup.code, Code::BackupGood);
    drop(place);
    assert_eq!(intake.backup_before_update(), Err(Code::BackupPlaceMissing));
}
