use super::*;

#[test]
fn shows_while_recording_by_default() {
    let store = Store::open_in_memory().unwrap();

    assert!(wanted(&store, true).unwrap());
}

#[test]
fn hides_while_not_recording() {
    let store = Store::open_in_memory().unwrap();

    assert!(!wanted(&store, false).unwrap());
}

#[test]
fn hides_while_recording_when_the_setting_is_off() {
    let store = Store::open_in_memory().unwrap();
    store
        .set_switch_on_by_default(SHOW_RECORDING_OVERLAY, false)
        .unwrap();

    assert!(!wanted(&store, true).unwrap());
}
