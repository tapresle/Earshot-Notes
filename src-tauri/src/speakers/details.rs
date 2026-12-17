use super::{CallApp, CallWindows, redact};
use crate::store::{Store, StoreError};

#[derive(Debug, thiserror::Error)]
pub enum DetailsError {
    #[error("turn on {} first", .0.setting_label())]
    Off(CallApp),
    #[error("allow Earshot Notes in System Settings > Privacy & Security > Accessibility first")]
    NotAllowed,
    #[error("{} isn't open, so open {} and try again", .0.name(), .0.call())]
    NotRunning(CallApp),
    #[error("couldn't read the windows of {}: {}", .0.name(), .1)]
    Unreadable(CallApp, String),
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub fn window_details(
    store: &Store,
    windows: &impl CallWindows,
    app: CallApp,
) -> Result<String, DetailsError> {
    if !store.switch(app.setting())? {
        return Err(DetailsError::Off(app));
    }
    if !windows.trusted() {
        return Err(DetailsError::NotAllowed);
    }
    let turned_on =
        app.needs_tree() && windows.tree_shown(app) != Some(true) && windows.show_tree(app, true);
    if turned_on {
        windows.settle();
    }
    let nodes = windows.read(app);
    if turned_on {
        windows.show_tree(app, false);
    }
    let nodes = nodes
        .ok_or(DetailsError::NotRunning(app))?
        .map_err(|error| DetailsError::Unreadable(app, error))?;
    Ok(redact::redact(&nodes, app.name(), &windows.version(app)))
}
