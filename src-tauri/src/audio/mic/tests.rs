use super::*;
use std::cell::Cell;

#[test]
fn uses_the_preferred_device_when_connected() {
    let warned = Cell::new(false);

    let device = resolve(
        Some("usb"),
        |id| Some(id.to_owned()),
        || Some("default".into()),
        || warned.set(true),
    );

    assert_eq!(device.unwrap(), "usb");
    assert!(!warned.get());
}

#[test]
fn falls_back_to_the_default_and_warns_when_the_preferred_device_is_missing() {
    let warned = Cell::new(false);

    let device = resolve(
        Some("usb"),
        |_| None::<String>,
        || Some("default".into()),
        || warned.set(true),
    );

    assert_eq!(device.unwrap(), "default");
    assert!(warned.get());
}

#[test]
fn uses_the_default_without_a_warning_when_nothing_is_chosen() {
    let warned = Cell::new(false);

    let device = resolve(
        None,
        |_| Some("never".to_owned()),
        || Some("default".into()),
        || warned.set(true),
    );

    assert_eq!(device.unwrap(), "default");
    assert!(!warned.get());
}

#[test]
fn reports_no_device_when_nothing_is_connected() {
    let result = resolve(None, |_| None::<String>, || None, || {});

    assert!(matches!(result, Err(CaptureError::NoDevice)));
}
