use super::*;

#[test]
fn notifies_nothing_outside_an_app_bundle_instead_of_crashing() {
    request_notifications();
    assert_eq!(
        notify("Recording Zoom call", "body"),
        Err(NotifyError::Unavailable)
    );
    assert_eq!(notification_settings(), None);
}

#[test]
fn asks_nothing_outside_an_app_bundle_instead_of_crashing() {
    assert_eq!(
        ask("call-1", "Record this Zoom call?", "body"),
        Err(NotifyError::Unavailable)
    );
    remove_notification("call-1");
    assert_eq!(
        notification_permission(),
        NotificationPermission::Unavailable
    );
}

#[test]
fn decodes_whether_macos_took_a_notification() {
    assert_eq!(NotifyError::check(1, String::new()), Ok(()));
    assert_eq!(
        NotifyError::check(0, String::new()),
        Err(NotifyError::Unavailable)
    );
    let refused = NotifyError::check(-1, "Notifications are not allowed".into());
    assert_eq!(
        refused,
        Err(NotifyError::Refused("Notifications are not allowed".into()))
    );
    assert_eq!(
        refused.unwrap_err().to_string(),
        "macOS refused the notification: Notifications are not allowed"
    );
}

#[test]
fn decodes_notification_permission_codes() {
    assert_eq!(
        NotificationPermission::from_code(-1),
        NotificationPermission::Unavailable
    );
    assert_eq!(
        NotificationPermission::from_code(0),
        NotificationPermission::NotAsked
    );
    assert_eq!(
        NotificationPermission::from_code(1),
        NotificationPermission::Denied
    );
    assert_eq!(
        NotificationPermission::from_code(2),
        NotificationPermission::Allowed
    );
}

#[test]
fn answers_reach_only_the_current_receiver() {
    use std::sync::{Arc, Mutex};
    let got = Arc::new(Mutex::new(Vec::new()));
    let receiver = |name: &'static str| {
        let got = Arc::clone(&got);
        move |id: &str, record: bool| got.lock().unwrap().push(format!("{name} {id} {record}"))
    };

    let first = NotificationAnswers::start(receiver("first"));
    answered("call-1", true);
    let second = NotificationAnswers::start(receiver("second"));
    answered("call-2", false);
    drop(first);
    answered("call-3", true);
    drop(second);
    answered("call-4", true);

    assert_eq!(
        *got.lock().unwrap(),
        [
            "first call-1 true",
            "second call-2 false",
            "second call-3 true"
        ]
    );
}
