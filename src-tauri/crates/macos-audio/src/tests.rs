use super::*;

#[test]
fn reads_microphone_permission_without_prompting() {
    let _ = mic_permission();
}

#[test]
fn reads_system_audio_permission_without_prompting() {
    assert!(
        system_audio_permission().is_some(),
        "TCC preflight is unavailable"
    );
}

#[test]
fn watches_and_stops_watching_the_output_device() {
    let watcher = OutputDeviceWatcher::start(|| {}).unwrap();
    drop(watcher);
}

#[test]
fn lists_the_apps_using_the_microphone_without_this_one() {
    let users = mic_users().unwrap();
    assert!(users.iter().all(|u| u.pid != std::process::id() as i32));
}

#[test]
fn notifies_nothing_outside_an_app_bundle_instead_of_crashing() {
    request_notifications();
    assert_eq!(
        notify("Recording Zoom call", "body"),
        Err(NotifyError::Unavailable)
    );
    assert_eq!(notification_settings(), None);
}

struct FakeProcess {
    root: std::path::PathBuf,
    child: std::process::Child,
}

impl FakeProcess {
    fn start(relative: &str) -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "macos-audio-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let executable = root.join(relative);
        std::fs::create_dir_all(executable.parent().unwrap()).unwrap();
        std::fs::copy("/bin/sleep", &executable).unwrap();
        let child = std::process::Command::new(&executable)
            .arg("30")
            .spawn()
            .unwrap();
        Self { root, child }
    }

    fn pid(&self) -> i32 {
        self.child.id() as i32
    }
}

impl Drop for FakeProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn names_a_helper_after_the_app_it_is_bundled_in() {
    let helper = FakeProcess::start(
        "Fake.app/Contents/Frameworks/Fake Helper.app/Contents/MacOS/Fake Helper",
    );
    assert_eq!(process_app_name(helper.pid()), "Fake");
}

#[test]
fn names_a_process_outside_any_app_after_its_executable() {
    let tool = FakeProcess::start("bin/fake-tool");
    assert_eq!(process_app_name(tool.pid()), "fake-tool");
}

#[test]
fn names_a_process_that_is_gone_as_nothing() {
    assert_eq!(process_app_name(i32::MAX), "");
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

#[test]
fn reads_a_c_string_up_to_its_nul() {
    assert_eq!(imp::text(b"Zoom\0stale"), "Zoom");
    assert_eq!(imp::text(&[0; 8]), "");
}

#[test]
fn reads_a_full_buffer_without_a_nul_instead_of_reading_past_it() {
    assert_eq!(imp::text(b"Zoom"), "Zoom");
}

#[test]
fn keeps_only_the_entries_that_fit_the_buffer() {
    let buffer = [1, 2, 3];
    assert_eq!(imp::written(&buffer, 2), [1, 2]);
    assert_eq!(imp::written(&buffer, 3), [1, 2, 3]);
    assert_eq!(imp::written(&buffer, 64), [1, 2, 3]);
    assert_eq!(imp::written(&buffer, -1), [0; 0]);
}

#[test]
fn drops_the_nuls_a_c_string_cannot_hold() {
    assert_eq!(c_text("Zo\0om").to_str().unwrap(), "Zoom");
}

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
fn decodes_native_status_codes() {
    assert_eq!(Permission::from_code(0), Permission::NotDetermined);
    assert_eq!(Permission::from_code(1), Permission::Restricted);
    assert_eq!(Permission::from_code(2), Permission::Denied);
    assert_eq!(Permission::from_code(3), Permission::Authorized);
    assert_eq!(Permission::from_code(99), Permission::NotDetermined);
}
