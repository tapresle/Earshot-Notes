use super::*;

#[test]
fn reads_a_c_string_up_to_its_nul() {
    assert_eq!(text(b"Zoom\0stale"), "Zoom");
    assert_eq!(text(&[0; 8]), "");
}

#[test]
fn reads_a_full_buffer_without_a_nul_instead_of_reading_past_it() {
    assert_eq!(text(b"Zoom"), "Zoom");
}

#[test]
fn keeps_only_the_entries_that_fit_the_buffer() {
    let buffer = [1, 2, 3];
    assert_eq!(written(&buffer, 2), [1, 2]);
    assert_eq!(written(&buffer, 3), [1, 2, 3]);
    assert_eq!(written(&buffer, 64), [1, 2, 3]);
    assert_eq!(written(&buffer, -1), [0; 0]);
}

#[test]
fn drops_the_nuls_a_c_string_cannot_hold() {
    assert_eq!(c_text("Zo\0om").to_str().unwrap(), "Zoom");
}
