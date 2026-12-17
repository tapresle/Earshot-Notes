use super::*;

#[test]
fn speech_sensitivity_defaults_to_normal_and_keeps_what_is_set() {
    let store = Store::open_in_memory().unwrap();
    store
        .set_setting(sensitivity_key(Source::Them), Some("unknown"))
        .unwrap();
    assert_eq!(
        serde_json::to_value(speech_sensitivity_in(&store).unwrap()).unwrap(),
        serde_json::json!({ "me": "normal", "them": "normal" })
    );

    set_speech_sensitivity_in(&store, Source::Me, Sensitivity::High).unwrap();
    set_speech_sensitivity_in(&store, Source::Them, Sensitivity::Low).unwrap();

    assert_eq!(
        speech_sensitivity_in(&store).unwrap(),
        SpeechSensitivity {
            me: Sensitivity::High,
            them: Sensitivity::Low,
        }
    );
}

#[test]
fn refuses_an_unknown_sensitivity_level_from_the_ui() {
    assert_eq!(
        serde_json::from_value::<Sensitivity>(serde_json::json!("high")).unwrap(),
        Sensitivity::High
    );
    assert!(serde_json::from_value::<Sensitivity>(serde_json::json!("max")).is_err());
    assert_eq!(
        serde_json::from_value::<Source>(serde_json::json!("them")).unwrap(),
        Source::Them
    );
}

#[test]
fn reports_opening_at_login_from_the_macos_status() {
    let off = LaunchAtLogin::from(LoginItem::Off);
    assert_eq!(
        (off.enabled, off.needs_approval, off.available),
        (false, false, true)
    );
    let on = LaunchAtLogin::from(LoginItem::On);
    assert_eq!(
        (on.enabled, on.needs_approval, on.available),
        (true, false, true)
    );
    let pending = LaunchAtLogin::from(LoginItem::NeedsApproval);
    assert_eq!(
        (pending.enabled, pending.needs_approval, pending.available),
        (true, true, true)
    );
    let unavailable = LaunchAtLogin::from(LoginItem::Unavailable);
    assert_eq!((unavailable.enabled, unavailable.available), (false, false));
    assert_eq!(
        serde_json::to_value(pending).unwrap(),
        serde_json::json!({ "enabled": true, "needsApproval": true, "available": true })
    );
}
