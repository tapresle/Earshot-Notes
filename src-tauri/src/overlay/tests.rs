use super::*;

#[test]
fn shows_while_recording_by_default() {
    let store = Store::open_in_memory().unwrap();

    assert!(wanted(&store, true).unwrap());
}

#[test]
fn hides_while_not_recording() {
    let store = Store::open_in_memory().unwrap();

    assert!(!wanted(&store, false).unwrap());
}

#[test]
fn hides_while_recording_when_the_setting_is_off() {
    let store = Store::open_in_memory().unwrap();
    store
        .set_switch_on_by_default(SHOW_RECORDING_OVERLAY, false)
        .unwrap();

    assert!(!wanted(&store, true).unwrap());
}

#[test]
fn tells_the_window_where_the_stop_button_goes_in_the_shape_it_reads() {
    let window: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../tests/fixtures/shared/overlay-hover.json"
    ))
    .unwrap();

    let sent = [
        (Grow::Down, true),
        (Grow::Up, true),
        (Grow::Down, false),
        (Grow::Up, false),
    ]
    .map(|(grow, shown)| serde_json::to_value(OverlayHover::new(grow, shown)).unwrap());

    assert_eq!(sent.to_vec(), window);
}
