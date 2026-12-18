use tauri::{AppHandle, Manager, Runtime, Window};

pub const MAIN: &str = "main";

pub fn show<R: Runtime>(app: &AppHandle<R>) {
    on_main_thread(app, macos_audio::show_dock_icon);
    restore_dev_icon();
    let Some(window) = app.get_webview_window(MAIN) else {
        log::error!("the main window is missing");
        return;
    };
    let result = window
        .show()
        .and_then(|()| window.unminimize())
        .and_then(|()| window.set_focus());
    if let Err(error) = result {
        log::warn!("couldn't show the window: {error}");
    }
}

#[cfg(dev)]
fn restore_dev_icon() {
    if let Err(error) = macos_audio::set_app_icon(include_bytes!("../icons/icon.png")) {
        log::warn!("couldn't set the development Dock icon: {error}");
    }
}

#[cfg(not(dev))]
fn restore_dev_icon() {}

pub fn hide<R: Runtime>(window: &Window<R>) {
    if let Err(error) = window.hide() {
        log::warn!("couldn't hide the window: {error}");
    }
    hide_dock_icon(window.app_handle());
}

pub fn hide_dock_icon<R: Runtime>(app: &AppHandle<R>) {
    on_main_thread(app, macos_audio::hide_dock_icon);
}

fn on_main_thread<R: Runtime>(app: &AppHandle<R>, work: fn()) {
    if let Err(error) = app.run_on_main_thread(work) {
        log::warn!("couldn't change the Dock icon: {error}");
    }
}
