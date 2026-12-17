use super::*;

#[test]
fn names_the_app_in_the_system_audio_permission_message() {
    assert!(
        CaptureError::SystemAudioPermissionDenied
            .to_string()
            .contains("Turn on Earshot Notes in System Settings")
    );
}

#[test]
fn passes_mono_through() {
    assert_eq!(downmix(&[0.1, 0.2], 1), vec![0.1, 0.2]);
}

#[test]
fn averages_stereo_frames() {
    assert_eq!(
        downmix(&[1.0, 0.0, 0.5, 0.5, -1.0, 1.0], 2),
        vec![0.5, 0.5, 0.0]
    );
}

#[test]
fn drops_an_incomplete_trailing_frame() {
    assert_eq!(downmix(&[1.0, 1.0, 1.0], 2), vec![1.0]);
}
