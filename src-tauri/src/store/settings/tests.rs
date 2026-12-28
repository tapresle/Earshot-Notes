use super::*;

#[test]
fn stores_replaces_and_clears_a_setting() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(store.setting(INPUT_DEVICE).unwrap(), None);

    store.set_setting(INPUT_DEVICE, Some("usb-mic")).unwrap();
    store.set_setting(INPUT_DEVICE, Some("headset")).unwrap();
    assert_eq!(
        store.setting(INPUT_DEVICE).unwrap().as_deref(),
        Some("headset")
    );

    store.set_setting(INPUT_DEVICE, None).unwrap();
    assert_eq!(store.setting(INPUT_DEVICE).unwrap(), None);
}

#[test]
fn switches_stay_off_until_turned_on() {
    let store = Store::open_in_memory().unwrap();
    for key in [
        KEEP_AUDIO,
        RECORD_NEW_MEETINGS,
        SUMMARIZE_ON_STOP,
        COLOR_SPEAKERS,
    ] {
        assert!(!store.switch(key).unwrap());

        store.set_switch(key, true).unwrap();
        assert!(store.switch(key).unwrap());

        store.set_switch(key, false).unwrap();
        assert!(!store.switch(key).unwrap());
        assert_eq!(store.setting(key).unwrap(), None);
    }
}

#[test]
fn stopping_when_a_call_ends_is_on_until_turned_off() {
    let store = Store::open_in_memory().unwrap();
    assert!(store.switch_on_by_default(STOP_WHEN_CALL_ENDS).unwrap());
    assert_eq!(store.setting(STOP_WHEN_CALL_ENDS).unwrap(), None);

    store
        .set_switch_on_by_default(STOP_WHEN_CALL_ENDS, false)
        .unwrap();
    assert!(!store.switch_on_by_default(STOP_WHEN_CALL_ENDS).unwrap());
    assert_eq!(
        store.setting(STOP_WHEN_CALL_ENDS).unwrap().as_deref(),
        Some(OFF)
    );

    store
        .set_switch_on_by_default(STOP_WHEN_CALL_ENDS, true)
        .unwrap();
    assert!(store.switch_on_by_default(STOP_WHEN_CALL_ENDS).unwrap());
    assert_eq!(store.setting(STOP_WHEN_CALL_ENDS).unwrap(), None);
}

#[test]
fn switches_are_independent() {
    let store = Store::open_in_memory().unwrap();
    store.set_switch(SUMMARIZE_ON_STOP, true).unwrap();

    assert!(store.switch(SUMMARIZE_ON_STOP).unwrap());
    assert!(!store.switch(RECORD_NEW_MEETINGS).unwrap());
}

#[test]
fn keeps_each_source_s_sensitivity_under_its_own_key() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(store.setting(sensitivity_key(Source::Me)).unwrap(), None);

    store
        .set_setting(sensitivity_key(Source::Me), Some("high"))
        .unwrap();
    store
        .set_setting(sensitivity_key(Source::Them), Some("low"))
        .unwrap();

    assert_eq!(
        store.setting(MIC_SENSITIVITY).unwrap().as_deref(),
        Some("high")
    );
    assert_eq!(
        store.setting(SYSTEM_SENSITIVITY).unwrap().as_deref(),
        Some("low")
    );
}
