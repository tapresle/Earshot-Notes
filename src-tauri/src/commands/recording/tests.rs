use super::*;

#[test]
fn tells_the_window_about_the_mute_in_the_shape_it_reads() {
    let window: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/shared/recording-muted.json"
    ))
    .unwrap();

    let payload = serde_json::to_value(RecordingMuted {
        meeting_id: window["meetingId"].as_i64().unwrap(),
        muted: window["muted"].as_bool().unwrap(),
    })
    .unwrap();

    assert_eq!(payload, window);
}
