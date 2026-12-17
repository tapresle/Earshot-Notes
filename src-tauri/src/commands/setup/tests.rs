use super::*;

#[test]
fn links_only_to_privacy_panes() {
    for pane in [
        PrivacyPane::Microphone,
        PrivacyPane::SystemAudio,
        PrivacyPane::Accessibility,
    ] {
        assert!(
            pane.url()
                .starts_with("x-apple.systempreferences:com.apple.preference.security?Privacy_")
        );
    }
}

#[test]
fn rejects_unknown_panes() {
    assert!(serde_json::from_str::<PrivacyPane>("\"https://example.com\"").is_err());
    assert!(matches!(
        serde_json::from_str::<PrivacyPane>("\"systemAudio\"").unwrap(),
        PrivacyPane::SystemAudio
    ));
}
