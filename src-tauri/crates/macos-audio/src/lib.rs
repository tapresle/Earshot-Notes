mod accessibility;
mod app;
mod c_strings;
mod microphone;
mod notifications;
mod permissions;
mod tap;

pub use accessibility::{
    AxNode, TreeLimits, accessibility_trusted, app_version, manual_accessibility, parse_tree,
    request_accessibility, running_app_pid, set_manual_accessibility, window_tree,
};
pub use app::{
    LoginItem, hide_dock_icon, launched_as_login_item, login_item, mouse_button_down, set_app_icon,
    set_login_item, show_dock_icon, track_hover,
};
pub use microphone::{MicUser, mic_users, process_app_name};
pub use notifications::{
    NotificationAnswers, NotificationPermission, NotifyError, ask, notification_permission,
    notification_settings, notify, remove_notification, request_notifications,
};
pub use permissions::{
    Permission, mic_permission, request_mic_access, request_system_audio_access,
    system_audio_permission,
};
pub use tap::{Format, OutputDeviceWatcher, SystemAudioTap};
