use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager};

use super::{list_found_models, spawn_model_worker, spawn_transcription, watch_speakers};
use crate::call_detection::{self, CallWatch};
use crate::commands::recording::Transcription;
use crate::models;
use crate::recording::Recorder;
use crate::recordings::Recordings;
use crate::speakers::SpeakerNames;
use crate::store::Store;
use crate::store::settings::RECOVERY_KEY_SAVED;
use crate::vault::open::open;
use crate::vault::set_aside::RECORDINGS_DIR;
use crate::vault::state::{Status, Vault};
use crate::{events, overlay, transcribe, tray, voices, window};

pub(crate) struct OpenedAtLogin(pub bool);

pub(crate) fn open_meetings(app: &AppHandle) {
    show_status(app, Status::Opening);
    let handle = app.clone();
    let spawned = std::thread::Builder::new()
        .name("open-meetings".into())
        .spawn(move || open_and_start(&handle));
    if let Err(error) = spawned {
        log::error!("couldn't start opening the meetings: {error}");
        show_stop(
            app,
            Status::Failed {
                message: error.to_string(),
            },
        );
    }
}

fn open_and_start(app: &AppHandle) {
    let vault = app.state::<Arc<Vault>>();
    let on_converting = || {
        log::info!("encrypting the meeting database");
        show_status(app, Status::Encrypting);
    };
    let opened = {
        let _change = vault.change_alone();
        open(&vault.place, &on_converting)
    };
    match opened {
        Ok(store) => {
            let handle = app.clone();
            let started = app.run_on_main_thread(move || start(&handle, Arc::new(store)));
            if let Err(error) = started {
                log::error!("couldn't start the app after opening the meetings: {error}");
            }
        }
        Err(error) => {
            log::error!("couldn't open the meetings: {error}");
            show_stop(app, Status::from(&error));
        }
    }
}

fn show_stop(app: &AppHandle, status: Status) {
    show_status(app, status);
    window::show(app);
}

pub(crate) fn show_status(app: &AppHandle, status: Status) {
    app.state::<Arc<Vault>>().set(status.clone());
    if let Err(error) = app.emit(events::VAULT_CHANGED, status) {
        log::warn!("couldn't tell the UI that the database status changed: {error}");
    }
}

fn start(app: &AppHandle, store: Arc<Store>) {
    match store.close_interrupted_recordings() {
        Ok(0) => {}
        Ok(n) => log::info!("closed {n} recordings interrupted by the last exit"),
        Err(error) => log::error!("couldn't close interrupted recordings: {error}"),
    }
    let now_ms = jiff::Timestamp::now().as_millisecond();
    voices::job::delete_expired(&store, now_ms, now_ms);
    if let Err(error) = voices::cleanup::spawn(store.clone()) {
        log::error!("couldn't start the hourly voiceprint cleanup: {error}");
    }

    let place = &app.state::<Arc<Vault>>().place;
    let names = Arc::new(SpeakerNames::default());
    let worker = match app.path().resource_dir() {
        Ok(resources) => spawn_transcription(
            app,
            store.clone(),
            names.clone(),
            transcribe::whistle::bundled_model(&resources),
            models::voices::voice_model_path(&place.models_dir()),
        ),
        Err(error) => Err(error.to_string()),
    };
    if let Ok(worker) = &worker {
        match models::transcription::selected_engine(&store, &place.models_dir()) {
            Ok(engine) => worker.preload(&engine),
            Err(error) => log::error!("couldn't read the transcription model: {error}"),
        }
    }
    let show_window = must_show_window(
        app.state::<OpenedAtLogin>().0,
        must_save_recovery_key(&store),
    );

    app.manage(Arc::new(spawn_model_worker(app, store.clone())));
    app.manage(store.clone());
    app.manage(Arc::new(Recorder::with_levels(overlay::level_sink(app))));
    app.manage(Arc::new(Recordings::new(place.dir.join(RECORDINGS_DIR))));
    app.manage(Arc::new(Transcription(worker)));
    let downloads = models::manager::Downloads::default();
    list_found_models(app, store, downloads.clone());
    app.manage(downloads);
    app.manage(Arc::new(models::imports::Imports::default()));
    app.manage(CallWatch::default());
    watch_speakers(app, names);
    overlay::create(app);
    if let Err(error) = call_detection::sync(app) {
        log::error!("couldn't watch for calls: {error}");
    }

    tray::allow_recording(app);
    show_status(app, Status::Ready);
    if show_window {
        window::show(app);
    }
}

fn must_show_window(opened_at_login: bool, must_save_recovery_key: bool) -> bool {
    opened_at_login && must_save_recovery_key
}

fn must_save_recovery_key(store: &Store) -> bool {
    store
        .switch(RECOVERY_KEY_SAVED)
        .map(|saved| !saved)
        .unwrap_or_else(|error| {
            log::error!("couldn't read whether the recovery key is saved: {error}");
            true
        })
}

#[cfg(test)]
mod tests;
