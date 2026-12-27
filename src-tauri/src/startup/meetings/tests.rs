use super::*;

#[test]
fn a_start_at_login_shows_the_window_only_to_save_the_recovery_key() {
    assert!(must_show_window(true, true));
    assert!(!must_show_window(true, false));
}

#[test]
fn a_normal_start_already_shows_the_window() {
    assert!(!must_show_window(false, true));
    assert!(!must_show_window(false, false));
}
