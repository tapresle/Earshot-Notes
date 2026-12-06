use std::sync::Arc;

use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::speakers::{self, CallApp, DetailsError, MacCallWindows, SpeakerNaming};
use crate::store::Store;

impl From<DetailsError> for CommandError {
    fn from(error: DetailsError) -> Self {
        let message = error.to_string();
        let kind = match error {
            DetailsError::Store(store) => return store.into(),
            DetailsError::Off(_)
            | DetailsError::NotAllowed
            | DetailsError::NotRunning(_)
            | DetailsError::Unreadable(..) => ErrorKind::Unavailable,
        };
        Self { kind, message }
    }
}

#[tauri::command]
pub async fn speaker_naming(
    store: State<'_, Arc<Store>>,
    app: CallApp,
) -> CommandResult<SpeakerNaming> {
    let store = Arc::clone(&store);
    blocking(move || Ok(speakers::naming(&store, &MacCallWindows, app)?)).await
}

#[tauri::command]
pub async fn set_speaker_naming(
    store: State<'_, Arc<Store>>,
    app: CallApp,
    enabled: bool,
) -> CommandResult<SpeakerNaming> {
    let store = Arc::clone(&store);
    blocking(move || Ok(speakers::set_naming(&store, &MacCallWindows, app, enabled)?)).await
}

#[tauri::command]
pub async fn call_window_details(
    store: State<'_, Arc<Store>>,
    app: CallApp,
) -> CommandResult<String> {
    let store = Arc::clone(&store);
    blocking(move || Ok(speakers::window_details(&store, &MacCallWindows, app)?)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_why_window_details_are_unavailable() {
        let error = CommandError::from(DetailsError::NotRunning(CallApp::Slack));

        assert_eq!(error.kind, ErrorKind::Unavailable);
        assert_eq!(
            error.message,
            "Slack isn't open, so open a Slack huddle and try again"
        );
    }
}
