use super::*;

#[test]
fn strips_sound_labels() {
    assert_eq!(strip_sound_labels(" [BLANK_AUDIO]"), "");
    assert_eq!(strip_sound_labels(" (clicking)"), "");
    assert_eq!(
        strip_sound_labels(" So the deploy (keyboard clicking) went out [MUSIC] fine."),
        "So the deploy went out fine."
    );
}

#[test]
fn keeps_text_without_labels() {
    assert_eq!(
        strip_sound_labels(" The webhook retries three times."),
        "The webhook retries three times."
    );
}

#[test]
fn drops_an_unclosed_label_to_the_end() {
    assert_eq!(strip_sound_labels(" Okay. [inaudible"), "Okay.");
}

#[test]
fn looks_for_the_library_in_the_app_bundle_first() {
    let exe = Path::new("/Applications/Earshot Notes.app/Contents/MacOS/earshot");
    let candidates = library_candidates(Some(exe));
    assert_eq!(
        candidates[0],
        Path::new("/Applications/Earshot Notes.app/Contents/Frameworks/libearshot_whisper.dylib")
    );
}
