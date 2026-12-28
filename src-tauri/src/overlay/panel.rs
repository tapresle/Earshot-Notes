use tauri::{AppHandle, LogicalSize, Size, WebviewUrl};
use tauri_nspanel::{CollectionBehavior, PanelBuilder, PanelLevel, StyleMask, tauri_panel};

use super::LABEL;
use super::shape::PANEL;

tauri_panel! {
    panel!(OverlayPanel {
        config: {
            can_become_key_window: false,
            can_become_main_window: false,
            is_floating_panel: true
        }
    })
}

pub(super) fn build_panel(app: &AppHandle) -> tauri::Result<()> {
    PanelBuilder::<_, OverlayPanel>::new(app, LABEL)
        .url(WebviewUrl::App("overlay.html".into()))
        .title("Earshot Notes recording")
        .size(Size::Logical(LogicalSize::new(
            PANEL.width.into(),
            PANEL.height.into(),
        )))
        .level(PanelLevel::Status)
        .floating(true)
        .hides_on_deactivate(false)
        .has_shadow(false)
        .transparent(true)
        .collection_behavior(
            CollectionBehavior::new()
                .can_join_all_spaces()
                .full_screen_auxiliary()
                .stationary(),
        )
        .add_style_mask(StyleMask::empty().nonactivating_panel())
        .with_window(|window| {
            window
                .visible(false)
                .focused(false)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .resizable(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .accept_first_mouse(true)
                .content_protected(true)
        })
        .build()?;
    Ok(())
}
