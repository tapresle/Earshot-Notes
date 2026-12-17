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
