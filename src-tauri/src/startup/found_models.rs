use std::sync::Arc;

use tauri::AppHandle;

use crate::commands::models::{model_event_sink, models_dir};
use crate::models::KNOWN_MODELS;
use crate::models::manager::Downloads;
use crate::store::Store;
use crate::vault::found_models::list_found;

pub(super) fn list_found_models(app: &AppHandle, store: Arc<Store>, downloads: Downloads) {
    let (models_dir, on_event) = (models_dir(app), model_event_sink(app));
    let spawned = std::thread::Builder::new()
        .name("check-found-models".into())
        .spawn(move || {
            if let Err(error) = list_found(KNOWN_MODELS, &store, &models_dir, &downloads, on_event)
            {
                log::error!("couldn't check the found model files: {error}");
            }
        });
    if let Err(error) = spawned {
        log::error!("couldn't start checking the found model files: {error}");
    }
}
