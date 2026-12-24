use super::*;

#[test]
fn maps_a_missing_meeting_to_not_found() {
    let error = CommandError::from(StoreError::MeetingNotFound(7));

    assert_eq!(
        error.kind,
        ErrorKind::NotFound {
            missing: Missing::Meeting
        }
    );
    assert_eq!(error.message, "meeting 7 doesn't exist");
}

#[test]
fn maps_a_missing_transcript_line_to_not_found() {
    let error = CommandError::from(StoreError::SegmentNotFound(4));

    assert_eq!(
        serde_json::to_value(error).unwrap(),
        serde_json::json!({
            "kind": "notFound",
            "missing": "transcriptLine",
            "message": "transcript line 4 doesn't exist",
        })
    );
}

#[test]
fn maps_a_missing_model_to_not_found() {
    let error = CommandError::from(StoreError::ModelNotFound("local-abc".into()));

    assert_eq!(
        error.kind,
        ErrorKind::NotFound {
            missing: Missing::Model
        }
    );
    assert_eq!(error.message, "model local-abc doesn't exist");
}

#[test]
fn maps_a_mute_with_nothing_recording_to_conflict() {
    let error = CommandError::from(NotRecording);

    assert_eq!(error.kind, ErrorKind::Conflict);
    assert_eq!(error.message, "nothing is recording");
}

#[test]
fn maps_recording_errors_to_kinds() {
    let conflict = CommandError::from(RecordingError::AlreadyRecording(3));
    let unavailable =
        CommandError::from(RecordingError::TranscriptionUnavailable("no model".into()));
    let missing = CommandError::from(RecordingError::Store(StoreError::MeetingNotFound(4)));

    assert_eq!(conflict.kind, ErrorKind::Conflict);
    assert_eq!(unavailable.kind, ErrorKind::Unavailable);
    assert_eq!(
        missing.kind,
        ErrorKind::NotFound {
            missing: Missing::Meeting
        }
    );
}

#[test]
fn runs_blocking_work_off_the_calling_thread() {
    let caller = std::thread::current().id();

    let (worker, value) =
        tauri::async_runtime::block_on(blocking(|| Ok((std::thread::current().id(), 7)))).unwrap();

    assert_ne!(worker, caller);
    assert_eq!(value, 7);
}

#[test]
fn passes_errors_from_blocking_work_through() {
    let error = tauri::async_runtime::block_on(blocking::<()>(|| {
        Err(StoreError::MeetingNotFound(3).into())
    }))
    .unwrap_err();

    assert_eq!(
        error.kind,
        ErrorKind::NotFound {
            missing: Missing::Meeting
        }
    );
}

#[test]
fn reports_a_panic_in_blocking_work_as_internal() {
    let error = tauri::async_runtime::block_on(blocking::<()>(|| panic!("boom"))).unwrap_err();

    assert_eq!(error.kind, ErrorKind::Internal);
}

#[test]
fn serializes_in_the_shape_the_ui_expects() {
    let error = CommandError::from(StoreError::MeetingNotFound(7));

    assert_eq!(
        serde_json::to_value(error).unwrap(),
        serde_json::json!({
            "kind": "notFound",
            "missing": "meeting",
            "message": "meeting 7 doesn't exist",
        })
    );
    assert_eq!(
        serde_json::to_value(CommandError {
            kind: ErrorKind::Conflict,
            message: "busy".into(),
        })
        .unwrap(),
        serde_json::json!({ "kind": "conflict", "message": "busy" })
    );
}
