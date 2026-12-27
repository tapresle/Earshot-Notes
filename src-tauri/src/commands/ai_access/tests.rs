use super::*;
use crate::store::encrypted;
use crate::vault::keeper::testing::FakeKeeper;
use crate::vault::testing::key;

fn is_on(store: &Store, keeper: &FakeKeeper) -> (bool, bool) {
    (
        store.switch(LET_AI_APPS_READ).unwrap(),
        keeper.allows_ai_apps().unwrap(),
    )
}

fn mac() -> (Store, FakeKeeper) {
    (Store::open_in_memory().unwrap(), FakeKeeper::default())
}

fn mac_with_access_on() -> (Store, FakeKeeper) {
    let (store, keeper) = mac();
    store.set_switch(LET_AI_APPS_READ, true).unwrap();
    keeper.allow_ai_apps(true).unwrap();
    (store, keeper)
}

#[test]
fn a_confirmed_owner_turns_access_on() {
    let (store, keeper) = mac();

    assert!(set_ai_access_in(&store, &keeper, true, || OwnerCheck::Confirmed).unwrap());

    assert_eq!(is_on(&store, &keeper), (true, true));
}

#[test]
fn access_stays_off_when_you_cancel() {
    let (store, keeper) = mac();

    assert!(!set_ai_access_in(&store, &keeper, true, || OwnerCheck::Declined).unwrap());

    assert_eq!(is_on(&store, &keeper), (false, false));
}

#[test]
fn access_stays_off_without_a_mac_password() {
    let (store, keeper) = mac();

    let error = set_ai_access_in(&store, &keeper, true, || OwnerCheck::Unavailable).unwrap_err();

    assert_eq!(error.kind, ErrorKind::Unavailable);
    assert_eq!(is_on(&store, &keeper), (false, false));
}

#[test]
fn turning_access_off_asks_nothing() {
    let (store, keeper) = mac_with_access_on();

    assert!(!set_ai_access_in(&store, &keeper, false, || panic!("asked the owner")).unwrap());

    assert_eq!(is_on(&store, &keeper), (false, false));
}

#[test]
fn a_keychain_error_never_leaves_access_on() {
    let (store, keeper) = mac();
    keeper.fail_with(Some(-25308));
    assert!(set_ai_access_in(&store, &keeper, true, || OwnerCheck::Confirmed).is_err());
    assert!(!store.switch(LET_AI_APPS_READ).unwrap());

    let (store, keeper) = mac_with_access_on();
    keeper.fail_with(Some(-25308));
    assert!(set_ai_access_in(&store, &keeper, false, || panic!("asked the owner")).is_err());
    assert!(!store.switch(LET_AI_APPS_READ).unwrap());
}

#[test]
fn a_database_that_cannot_be_written_never_leaves_access_on() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("earshot.db");
    let store = Store::open(&file, &key(1)).unwrap();
    let keeper = FakeKeeper::default();
    store.set_switch(LET_AI_APPS_READ, true).unwrap();
    keeper.allow_ai_apps(true).unwrap();
    encrypted::connect(&file, &key(1))
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER no_writes BEFORE DELETE ON settings
             BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
        )
        .unwrap();

    assert!(set_ai_access_in(&store, &keeper, false, || panic!("asked the owner")).is_err());

    assert_eq!(is_on(&store, &keeper), (true, false));
}

#[test]
fn a_permission_that_an_error_left_behind_is_removed_when_settings_open() {
    let (store, keeper) = mac_with_access_on();
    keeper.fail_with(Some(-25308));
    set_ai_access_in(&store, &keeper, false, || panic!("asked the owner")).unwrap_err();
    keeper.fail_with(None);
    assert_eq!(is_on(&store, &keeper), (false, true));

    assert!(!lets_ai_apps_read(&store, &keeper).unwrap());

    assert_eq!(is_on(&store, &keeper), (false, false));
}

#[test]
fn settings_show_access_as_on_only_with_the_setting_and_the_permission() {
    let (store, keeper) = mac_with_access_on();
    assert!(lets_ai_apps_read(&store, &keeper).unwrap());

    keeper.allow_ai_apps(false).unwrap();
    assert!(!lets_ai_apps_read(&store, &keeper).unwrap());

    let (store, keeper) = mac();
    keeper.allow_ai_apps(true).unwrap();
    assert!(!lets_ai_apps_read(&store, &keeper).unwrap());
}

#[test]
fn the_setup_values_show_only_while_access_is_on() {
    let installed = Path::new("/Applications/Earshot Notes.app/Contents/MacOS/earshot");
    let temporary = Path::new("/private/var/folders/x/AppTranslocation/1/d/earshot");
    let sent = |on, program| serde_json::to_value(access_for(on, program)).unwrap();

    assert_eq!(
        sent(false, installed),
        serde_json::json!({ "state": "off" })
    );
    assert_eq!(
        sent(true, temporary),
        serde_json::json!({ "state": "onFromTemporaryFolder" })
    );
    let on = sent(true, installed);
    assert_eq!(on["state"], "on");
    for field in [
        "program",
        "argument",
        "prompt",
        "jsonConfiguration",
        "claudeCodeCommand",
    ] {
        assert!(on["setup"][field].is_string(), "{field}");
    }
}
