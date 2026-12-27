use rusqlite::Connection;

use super::super::testing::Mac;
use super::*;
use crate::store::encrypted;
use crate::store::settings::LET_AI_APPS_READ;
use crate::vault::keeper::KeyKeeper;
use crate::vault::testing::{key, unencrypted_database};

fn set_schema(mac: &Mac, change: i64) {
    let conn = encrypted::connect(&mac.folder().join(DATABASE_FILE), &key(1)).unwrap();
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    conn.pragma_update(None, "user_version", version + change)
        .unwrap();
}

#[test]
fn access_is_off_until_you_turn_it_on() {
    let mac = Mac::new();
    let app = mac.open_the_app();
    assert!(matches!(mac.access().open().err(), Some(AccessError::Off)));

    app.set_switch(LET_AI_APPS_READ, true).unwrap();
    mac.keeper.allow_ai_apps(true).unwrap();

    assert!(mac.access().open().is_ok());
}

#[test]
fn a_connected_app_loses_access_when_you_turn_it_off() {
    let (mac, app) = Mac::with_access_on();
    let connected = mac.access();
    assert!(connected.open().is_ok());

    app.set_switch(LET_AI_APPS_READ, false).unwrap();

    assert!(matches!(connected.open().err(), Some(AccessError::Off)));
}

#[test]
fn an_old_copy_of_the_database_does_not_turn_access_on_again() {
    let (mac, app) = Mac::with_access_on();
    drop(app);
    let database = mac.folder().join(DATABASE_FILE);
    let old_copy = mac.folder().join("old-copy.db");
    std::fs::copy(&database, &old_copy).unwrap();
    mac.open_the_app()
        .set_switch(LET_AI_APPS_READ, false)
        .unwrap();
    mac.keeper.allow_ai_apps(false).unwrap();

    std::fs::copy(&old_copy, &database).unwrap();

    assert!(mac.open_the_app().switch(LET_AI_APPS_READ).unwrap());
    assert!(matches!(mac.access().open().err(), Some(AccessError::Off)));
}

#[test]
fn a_permission_without_the_setting_does_not_open_a_new_database() {
    let mac = Mac::new();
    mac.open_the_app();

    mac.keeper.allow_ai_apps(true).unwrap();

    assert!(matches!(mac.access().open().err(), Some(AccessError::Off)));
}

#[test]
fn a_missing_database_is_not_created() {
    let mac = Mac::new();

    assert!(matches!(
        mac.access().open().err(),
        Some(AccessError::NoDatabase)
    ));

    assert_eq!(std::fs::read_dir(mac.folder()).unwrap().count(), 0);
}

#[test]
fn an_unencrypted_database_waits_for_the_app() {
    let mac = Mac::new();
    drop(unencrypted_database(&mac.folder().join(DATABASE_FILE)));

    assert!(matches!(
        mac.access().open().err(),
        Some(AccessError::NeedsTheApp)
    ));

    let start = std::fs::read(mac.folder().join(DATABASE_FILE)).unwrap();
    assert!(start.starts_with(b"SQLite format 3\0"));
}

#[test]
fn a_database_from_a_newer_app_needs_a_restart() {
    let (mac, _app) = Mac::with_access_on();
    set_schema(&mac, 1);

    assert!(matches!(
        mac.access().open().err(),
        Some(AccessError::NeedsARestart)
    ));
}

#[test]
fn a_database_from_an_older_app_is_not_migrated() {
    let (mac, _app) = Mac::with_access_on();
    set_schema(&mac, -1);

    assert!(matches!(
        mac.access().open().err(),
        Some(AccessError::NeedsTheApp)
    ));
    assert!(matches!(
        mac.access().open().err(),
        Some(AccessError::NeedsTheApp)
    ));
}

#[test]
fn a_missing_or_wrong_key_means_locked_and_makes_no_key() {
    let (mac, _app) = Mac::with_access_on();
    mac.keeper.delete(&KeySlot::Current).unwrap();

    assert!(matches!(
        mac.access().open().err(),
        Some(AccessError::Locked)
    ));
    assert!(mac.keeper.read(&KeySlot::Current).unwrap().is_none());

    mac.keeper.save(&KeySlot::Current, &key(2)).unwrap();
    assert!(matches!(
        mac.access().open().err(),
        Some(AccessError::Locked)
    ));
}

#[test]
fn a_keychain_error_that_passes_is_not_locked() {
    let (mac, _app) = Mac::with_access_on();
    mac.keeper.fail_with(Some(-25308));

    let error = mac.access().open().err().unwrap();

    assert!(matches!(error, AccessError::Key(_)));
    assert!(error.to_string().contains("-25308"));
}

#[test]
fn a_damaged_database_says_to_open_the_app() {
    let (mac, app) = Mac::with_access_on();
    drop(app);
    let conn: Connection = encrypted::connect(&mac.folder().join(DATABASE_FILE), &key(1)).unwrap();
    conn.execute_batch("DROP TABLE settings").unwrap();

    assert!(matches!(
        mac.access().open().err(),
        Some(AccessError::Unreadable)
    ));
}
