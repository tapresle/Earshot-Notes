use super::*;
use crate::store::ModelSource;

fn record(id: &str) -> ModelRecord {
    ModelRecord {
        id: id.into(),
        display_name: "Model".into(),
        file_path: "/models/m.gguf".into(),
        size_bytes: 1,
        sha256: "abc".into(),
        source: ModelSource::Import,
        source_url: None,
        version: None,
        min_runtime: None,
        added_at: 0,
    }
}

#[test]
fn installed_models_carry_their_hugging_face_source_when_known() {
    let known = InstalledModel {
        hugging_face: models::known_by_id("qwen3.5-9b-q4_k_m").map(Into::into),
        model: record("qwen3.5-9b-q4_k_m"),
    };
    let imported = InstalledModel {
        hugging_face: models::known_by_id("local-abc").map(Into::into),
        model: record("local-abc"),
    };

    let known = serde_json::to_value(known).unwrap();
    assert_eq!(known["displayName"], "Model");
    assert_eq!(
        known["huggingFace"],
        serde_json::json!({
            "repo": "unsloth/Qwen3.5-9B-GGUF",
            "quantization": "Q4_K_M",
            "revision": "99a1b2185534379e6e8b5ec869da25d3e7b3f73c",
        })
    );
    assert_eq!(
        serde_json::to_value(imported).unwrap()["huggingFace"],
        serde_json::Value::Null
    );
}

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

#[test]
fn sends_the_summary_instructions_in_the_shape_the_ui_reads() {
    let value = serde_json::to_value(SummaryInstructions::with(Some("Mine.".into()))).unwrap();

    assert_eq!(value["default"], DEFAULT_INSTRUCTIONS);
    assert_eq!(value["rules"], READING_RULES);
    assert_eq!(value["custom"], "Mine.");
    assert_eq!(value["maxChars"], 6000);
    assert_eq!(
        serde_json::to_value(SummaryInstructions::with(None)).unwrap()["custom"],
        serde_json::Value::Null
    );
}

#[test]
fn refuses_long_summary_instructions_as_invalid_input() {
    let error = CommandError::from(instructions::SaveError::TooLong);

    assert_eq!(error.kind, ErrorKind::Invalid);
    assert_eq!(
        error.message,
        "summary instructions can be at most 6,000 characters"
    );
}

#[test]
fn keeps_the_model_loaded_five_minutes_until_you_choose_otherwise() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(
        keep_model_loaded_in(&store).unwrap(),
        KeepLoaded::FiveMinutes
    );

    store
        .set_setting(KEEP_MODEL_LOADED, Some(KeepLoaded::Always.as_setting()))
        .unwrap();

    assert_eq!(keep_model_loaded_in(&store).unwrap(), KeepLoaded::Always);
    assert_eq!(
        serde_json::to_value(KeepLoaded::FifteenMinutes).unwrap(),
        serde_json::json!("fifteenMinutes")
    );
}

#[test]
fn a_call_asks_first_until_you_choose_otherwise() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(call_start_in(&store).unwrap(), CallStart::Ask);

    store
        .set_setting(CALL_START, Some(CallStart::Record.as_setting()))
        .unwrap();

    assert_eq!(call_start_in(&store).unwrap(), CallStart::Record);
    assert_eq!(
        serde_json::to_value(CallStart::Record).unwrap(),
        serde_json::json!("record")
    );
    assert_eq!(
        serde_json::from_value::<CallStart>(serde_json::json!("ask")).unwrap(),
        CallStart::Ask
    );
}

#[test]
fn names_notification_permission_for_the_page() {
    assert_eq!(
        serde_json::to_value(NotificationPermission::from(
            MacNotificationPermission::NotAsked
        ))
        .unwrap(),
        serde_json::json!("notAsked")
    );
    assert_eq!(
        serde_json::to_value(NotificationPermission::from(
            MacNotificationPermission::Denied
        ))
        .unwrap(),
        serde_json::json!("denied")
    );
}
