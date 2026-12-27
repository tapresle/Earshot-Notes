use std::path::Path;
use std::sync::Arc;

use macos_audio::{OwnerCheck, confirm_owner};
use serde::Serialize;
use tauri::State;

use super::{CommandError, CommandResult, ErrorKind, blocking};
use crate::mcp::setup::{Setup, runs_from_a_temporary_folder};
use crate::store::Store;
use crate::store::settings::LET_AI_APPS_READ;

const TURN_ON_REASON: &str = "let AI apps read your meetings";

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum AiAccess {
    Off,
    OnFromTemporaryFolder,
    On { setup: Setup },
}

fn set_ai_access_in(
    store: &Store,
    enabled: bool,
    confirm: impl FnOnce() -> OwnerCheck,
) -> CommandResult<bool> {
    if enabled {
        match confirm() {
            OwnerCheck::Confirmed => {}
            OwnerCheck::Declined => return Ok(store.switch(LET_AI_APPS_READ)?),
            OwnerCheck::Unavailable => return Err(no_mac_password()),
        }
    }
    store.set_switch(LET_AI_APPS_READ, enabled)?;
    log::info!(
        "access for AI apps turned {}",
        if enabled { "on" } else { "off" }
    );
    Ok(enabled)
}

fn no_mac_password() -> CommandError {
    CommandError {
        kind: ErrorKind::Unavailable,
        message: "set a password for your Mac account to let AI apps read your meetings".into(),
    }
}

fn access_for(on: bool, program: &Path) -> AiAccess {
    if !on {
        AiAccess::Off
    } else if runs_from_a_temporary_folder(program) {
        AiAccess::OnFromTemporaryFolder
    } else {
        AiAccess::On {
            setup: Setup::new(&program.to_string_lossy()),
        }
    }
}

fn describe(on: bool) -> CommandResult<AiAccess> {
    let program = std::env::current_exe().map_err(|error| CommandError {
        kind: ErrorKind::Internal,
        message: format!("couldn't find where Earshot Notes is installed: {error}"),
    })?;
    Ok(access_for(on, &program))
}

#[tauri::command]
pub async fn ai_access(store: State<'_, Arc<Store>>) -> CommandResult<AiAccess> {
    let store = Arc::clone(&store);
    blocking(move || describe(store.switch(LET_AI_APPS_READ)?)).await
}

#[tauri::command]
pub async fn set_ai_access(store: State<'_, Arc<Store>>, enabled: bool) -> CommandResult<AiAccess> {
    let store = Arc::clone(&store);
    blocking(move || {
        describe(set_ai_access_in(&store, enabled, || {
            confirm_owner(TURN_ON_REASON)
        })?)
    })
    .await
}

#[cfg(test)]
mod tests;
