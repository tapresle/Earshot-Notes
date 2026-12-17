use serde::Serialize;

use super::{CallApp, CallWindows};
use crate::store::{Store, StoreError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeakerNaming {
    pub enabled: bool,
    pub allowed: bool,
}

pub fn naming(
    store: &Store,
    windows: &impl CallWindows,
    app: CallApp,
) -> Result<SpeakerNaming, StoreError> {
    Ok(SpeakerNaming {
        enabled: store.switch(app.setting())?,
        allowed: windows.trusted(),
    })
}

pub fn set_naming(
    store: &Store,
    windows: &impl CallWindows,
    app: CallApp,
    enabled: bool,
) -> Result<SpeakerNaming, StoreError> {
    store.set_switch(app.setting(), enabled)?;
    crate::voices::job::names_changed(store)?;
    let allowed = if enabled {
        windows.trusted() || windows.request()
    } else {
        windows.trusted()
    };
    Ok(SpeakerNaming { enabled, allowed })
}
