use super::*;

fn is_on(store: &Store) -> bool {
    store.switch(LET_AI_APPS_READ).unwrap()
}

#[test]
fn a_confirmed_owner_turns_access_on() {
    let store = Store::open_in_memory().unwrap();

    assert!(set_ai_access_in(&store, true, || OwnerCheck::Confirmed).unwrap());

    assert!(is_on(&store));
}

#[test]
fn access_stays_off_when_you_cancel() {
    let store = Store::open_in_memory().unwrap();

    assert!(!set_ai_access_in(&store, true, || OwnerCheck::Declined).unwrap());

    assert!(!is_on(&store));
}

#[test]
fn access_stays_off_without_a_mac_password() {
    let store = Store::open_in_memory().unwrap();

    let error = set_ai_access_in(&store, true, || OwnerCheck::Unavailable).unwrap_err();

    assert_eq!(error.kind, ErrorKind::Unavailable);
    assert!(!is_on(&store));
}

#[test]
fn turning_access_off_asks_nothing() {
    let store = Store::open_in_memory().unwrap();
    store.set_switch(LET_AI_APPS_READ, true).unwrap();

    assert!(!set_ai_access_in(&store, false, || panic!("asked the owner")).unwrap());

    assert!(!is_on(&store));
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
