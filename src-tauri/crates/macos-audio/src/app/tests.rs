use super::*;

#[test]
fn reads_the_login_item_status_without_changing_it() {
    let _ = login_item();
    assert!(!launched_as_login_item());
}

#[test]
fn decodes_login_item_status_codes() {
    assert_eq!(LoginItem::from_code(0), LoginItem::Off);
    assert_eq!(LoginItem::from_code(1), LoginItem::On);
    assert_eq!(LoginItem::from_code(2), LoginItem::NeedsApproval);
    assert_eq!(LoginItem::from_code(3), LoginItem::Off);
}

#[test]
fn frees_the_handler_when_tracking_does_not_start() {
    let handler_alive = std::rc::Rc::new(());
    let held = std::rc::Rc::clone(&handler_alive);

    let started = track_hover(std::ptr::null_mut(), move |_| {
        let _ = &held;
    });

    assert!(!started);
    assert_eq!(std::rc::Rc::strong_count(&handler_alive), 1);
}
