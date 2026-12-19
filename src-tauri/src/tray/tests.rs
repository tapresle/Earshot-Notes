use super::*;

fn problem(source: Source, message: &str) -> SourceProblem {
    SourceProblem {
        source,
        message: message.into(),
    }
}

#[test]
fn sends_the_meeting_to_open_in_the_shape_the_window_reads() {
    let window: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/shared/meeting-open.json"
    ))
    .unwrap();
    let meeting_id = window["meetingId"].as_i64().unwrap();

    let payload = serde_json::to_value(MeetingOpen { meeting_id }).unwrap();

    assert_eq!(payload, window);
}

#[test]
fn writes_each_fragment_as_the_window_does() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../tests/fixtures/shared/sentence.json")).unwrap();

    for case in cases {
        let fragment = case["fragment"].as_str().unwrap();
        assert_eq!(
            sentence(fragment),
            case["sentence"].as_str().unwrap(),
            "{fragment:?}"
        );
    }
}

#[test]
fn offers_to_start_when_idle() {
    assert_eq!(
        view(&Status::Idle),
        View {
            status: "Not recording".into(),
            detail: None,
            toggle: "Start recording",
            recording: false,
        }
    );
}

#[test]
fn offers_to_stop_and_shows_the_recording_icon_while_recording() {
    let both = view(&Status::Recording {
        missing: vec![],
        muted: false,
    });
    assert_eq!(
        (
            both.status.as_str(),
            both.detail,
            both.toggle,
            both.recording
        ),
        ("Recording", None, "Stop recording", true)
    );
}

#[test]
fn says_which_side_is_missing_and_why() {
    let without_system = view(&Status::Recording {
        missing: vec![problem(
            Source::Them,
            "system audio recording is off, so only your side is transcribed",
        )],
        muted: false,
    });
    assert_eq!(without_system.status, "Recording your microphone only");
    assert_eq!(
        without_system.detail.as_deref(),
        Some("System audio recording is off, so only your side is transcribed.")
    );
    let without_mic = view(&Status::Recording {
        missing: vec![problem(Source::Me, "no microphone is available")],
        muted: false,
    });
    assert_eq!(without_mic.status, "Recording system audio only");
    assert_eq!(
        without_mic.detail.as_deref(),
        Some("No microphone is available.")
    );
}

#[test]
fn explains_a_failed_start_and_offers_to_try_again() {
    let failed = view(&Status::Failed("microphone access is off".into()));
    assert_eq!(failed.status, "Couldn't start recording");
    assert_eq!(failed.detail.as_deref(), Some("Microphone access is off."));
    assert_eq!(
        (failed.toggle, failed.recording),
        ("Start recording", false)
    );
}

#[test]
fn says_the_microphone_is_muted_while_muted() {
    let muted = view(&Status::Recording {
        missing: vec![],
        muted: true,
    });

    assert_eq!(
        muted.status,
        "Recording. Your microphone is muted in Earshot Notes"
    );
    assert!(muted.recording);
}

#[test]
fn keeps_the_reason_a_side_is_missing_while_muted() {
    let muted = view(&Status::Recording {
        missing: vec![problem(Source::Them, "no system audio")],
        muted: true,
    });

    assert_eq!(
        muted.status,
        "Recording. Your microphone is muted in Earshot Notes"
    );
    assert_eq!(muted.detail.as_deref(), Some("No system audio."));
}

#[test]
fn a_mute_changes_only_a_recording_status() {
    let recording = Status::Recording {
        missing: vec![problem(Source::Them, "no system audio")],
        muted: false,
    };

    assert_eq!(
        recording.with_mute(true),
        Status::Recording {
            missing: vec![problem(Source::Them, "no system audio")],
            muted: true,
        }
    );
    assert_eq!(Status::Idle.with_mute(true), Status::Idle);
    assert_eq!(
        Status::Failed("x".into()).with_mute(true),
        Status::Failed("x".into())
    );
}
