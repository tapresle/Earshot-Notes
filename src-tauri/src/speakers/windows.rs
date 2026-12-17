use std::thread;
use std::time::Duration;

use macos_audio::{AxNode, TreeLimits};

use super::CallApp;

pub const TREE_SETTLE: Duration = Duration::from_secs(1);

pub trait CallWindows: Send + 'static {
    fn trusted(&self) -> bool;
    fn request(&self) -> bool;
    fn read(&self, app: CallApp) -> Option<Result<Vec<AxNode>, String>>;
    fn version(&self, app: CallApp) -> String;
    fn holds_microphone(&self, app: CallApp) -> bool;
    fn tree_shown(&self, app: CallApp) -> Option<bool>;
    fn show_tree(&self, app: CallApp, on: bool) -> bool;
    fn settle(&self);
}

pub struct MacCallWindows;

fn pid(app: CallApp) -> Option<i32> {
    macos_audio::running_app_pid(app.bundle_id())
}

impl CallWindows for MacCallWindows {
    fn trusted(&self) -> bool {
        macos_audio::accessibility_trusted()
    }

    fn request(&self) -> bool {
        macos_audio::request_accessibility()
    }

    fn read(&self, app: CallApp) -> Option<Result<Vec<AxNode>, String>> {
        pid(app).map(|pid| macos_audio::window_tree(pid, TreeLimits::default()))
    }

    fn version(&self, app: CallApp) -> String {
        pid(app).map(macos_audio::app_version).unwrap_or_default()
    }

    fn holds_microphone(&self, app: CallApp) -> bool {
        match macos_audio::mic_users() {
            Ok(users) => users
                .iter()
                .any(|user| user.bundle_id.starts_with(app.bundle_id())),
            Err(error) => {
                log::debug!("couldn't list the apps using the microphone: {error}");
                false
            }
        }
    }

    fn tree_shown(&self, app: CallApp) -> Option<bool> {
        pid(app).and_then(macos_audio::manual_accessibility)
    }

    fn show_tree(&self, app: CallApp, on: bool) -> bool {
        pid(app).is_some_and(|pid| macos_audio::set_manual_accessibility(pid, on))
    }

    fn settle(&self) {
        thread::sleep(TREE_SETTLE);
    }
}
