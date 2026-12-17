use super::*;

#[test]
fn reads_microphone_permission_without_prompting() {
    let _ = mic_permission();
}

#[test]
fn reads_system_audio_permission_without_prompting() {
    assert!(
        system_audio_permission().is_some(),
        "TCC preflight is unavailable"
    );
}

#[test]
fn decodes_native_status_codes() {
    assert_eq!(Permission::from_code(0), Permission::NotDetermined);
    assert_eq!(Permission::from_code(1), Permission::Restricted);
    assert_eq!(Permission::from_code(2), Permission::Denied);
    assert_eq!(Permission::from_code(3), Permission::Authorized);
    assert_eq!(Permission::from_code(99), Permission::NotDetermined);
}
