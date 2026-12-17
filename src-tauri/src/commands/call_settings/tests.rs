use super::*;

#[test]
fn a_call_asks_first_until_you_choose_otherwise() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(call_start_in(&store).unwrap(), CallStart::Ask);

    store
        .set_setting(CALL_START, Some(CallStart::Record.as_setting()))
        .unwrap();

    assert_eq!(call_start_in(&store).unwrap(), CallStart::Record);
    assert_eq!(
        serde_json::to_value(CallStart::Record).unwrap(),
        serde_json::json!("record")
    );
    assert_eq!(
        serde_json::from_value::<CallStart>(serde_json::json!("ask")).unwrap(),
        CallStart::Ask
    );
}

#[test]
fn names_notification_permission_for_the_page() {
    assert_eq!(
        serde_json::to_value(NotificationPermission::from(
            MacNotificationPermission::NotAsked
        ))
        .unwrap(),
        serde_json::json!("notAsked")
    );
    assert_eq!(
        serde_json::to_value(NotificationPermission::from(
            MacNotificationPermission::Denied
        ))
        .unwrap(),
        serde_json::json!("denied")
    );
}
