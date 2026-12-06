use std::sync::Arc;

use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::speakers::{self, DetailsError, ZoomSpeakers, ZoomWindow};
use crate::store::Store;

impl From<DetailsError> for CommandError {
    fn from(error: DetailsError) -> Self {
        let message = error.to_string();
        let kind = match error {
            DetailsError::Store(store) => return store.into(),
            DetailsError::Off
            | DetailsError::NotAllowed
            | DetailsError::NotRunning
            | DetailsError::Unreadable(_) => ErrorKind::Unavailable,
        };
        Self { kind, message }
    }
}

#[tauri::command]
pub async fn zoom_speakers(store: State<'_, Arc<Store>>) -> CommandResult<ZoomSpeakers> {
    let store = Arc::clone(&store);
    blocking(move || Ok(speakers::zoom_speakers(&store, &ZoomWindow)?)).await
}

#[tauri::command]
pub async fn set_zoom_speakers(
    store: State<'_, Arc<Store>>,
    enabled: bool,
) -> CommandResult<ZoomSpeakers> {
    let store = Arc::clone(&store);
    blocking(move || Ok(speakers::set_zoom_speakers(&store, &ZoomWindow, enabled)?)).await
}

#[tauri::command]
pub async fn zoom_window_details(store: State<'_, Arc<Store>>) -> CommandResult<String> {
    let store = Arc::clone(&store);
    blocking(move || Ok(speakers::window_details(&store, &ZoomWindow)?)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_why_window_details_are_unavailable() {
        let error = CommandError::from(DetailsError::NotRunning);

        assert_eq!(error.kind, ErrorKind::Unavailable);
        assert_eq!(
            error.message,
            "Zoom isn't open, so open a Zoom meeting and try again"
        );
    }
}
