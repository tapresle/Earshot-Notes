use crate::store::settings::{GROUP_SPEAKERS, NAME_SLACK_SPEAKERS, NAME_ZOOM_SPEAKERS};
use crate::store::{Store, StoreError};

use super::DEFAULT_THRESHOLD;
use super::cluster::average_linkage;
use super::labels::label_groups;

pub const EMBEDDINGS_KEPT_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupingSetting {
    pub enabled: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum GroupError {
    #[error("the voice model isn't downloaded")]
    NoModel,
    #[error("turn on Name speakers in Zoom calls or Name speakers in Slack huddles first")]
    NeedsNames,
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Off,
    NoCallNames,
    Grouped(Vec<i64>),
}

fn names_on(store: &Store) -> Result<bool, StoreError> {
    Ok(store.switch(NAME_ZOOM_SPEAKERS)? || store.switch(NAME_SLACK_SPEAKERS)?)
}

pub fn grouping(store: &Store) -> Result<GroupingSetting, StoreError> {
    Ok(GroupingSetting {
        enabled: names_on(store)? && store.switch(GROUP_SPEAKERS)?,
    })
}

pub fn set_grouping(store: &Store, enabled: bool) -> Result<GroupingSetting, GroupError> {
    if enabled && !names_on(store)? {
        return Err(GroupError::NeedsNames);
    }
    if enabled {
        store.set_switch(GROUP_SPEAKERS, true)?;
    } else {
        turn_off(store)?;
    }
    Ok(grouping(store)?)
}

fn turn_off(store: &Store) -> Result<(), StoreError> {
    store.set_switch(GROUP_SPEAKERS, false)?;
    let deleted = store.delete_all_voice_embeddings()?;
    log::info!("turned off voice groups and deleted {deleted} voice embeddings");
    Ok(())
}

pub fn names_changed(store: &Store) -> Result<(), StoreError> {
    if !names_on(store)? && store.switch(GROUP_SPEAKERS)? {
        turn_off(store)?;
    }
    Ok(())
}

pub fn group_meeting(
    store: &Store,
    model_installed: bool,
    meeting_id: i64,
) -> Result<Outcome, GroupError> {
    if !grouping(store)?.enabled {
        return Ok(Outcome::Off);
    }
    if !store.has_call_names(meeting_id)? {
        return Ok(Outcome::NoCallNames);
    }
    let lines = store.voice_lines(meeting_id)?;
    if lines.is_empty() && !model_installed {
        return Err(GroupError::NoModel);
    }
    let embeddings: Vec<Vec<f32>> = lines.iter().map(|line| line.embedding.clone()).collect();
    let groups = average_linkage(&embeddings, DEFAULT_THRESHOLD);
    let other_names = store.names_without_voice_embeddings(meeting_id)?;
    let labels = label_groups(&lines, &groups, &other_names);
    Ok(Outcome::Grouped(
        store.apply_voice_labels(meeting_id, &labels)?,
    ))
}

pub fn group_after_stop(
    store: &Store,
    model_installed: bool,
    meeting_id: i64,
    now_ms: i64,
) -> Result<Option<Vec<i64>>, GroupError> {
    let result = group_meeting(store, model_installed, meeting_id);
    let stored = match &result {
        Ok(Outcome::Grouped(_)) => store.set_voice_groups_error(meeting_id, None),
        Ok(Outcome::Off | Outcome::NoCallNames) => Ok(()),
        Err(error) => {
            log::error!("couldn't group meeting {meeting_id} by voice: {error}");
            store.set_voice_groups_error(meeting_id, Some(&error.to_string()))
        }
    };
    if let Err(error) = stored {
        log::error!("couldn't save the voice grouping result of meeting {meeting_id}: {error}");
    }
    delete_expired(store, now_ms, now_ms);
    match result? {
        Outcome::Grouped(changed) => Ok(Some(changed)),
        Outcome::Off | Outcome::NoCallNames => Ok(None),
    }
}

pub fn group_before_summary(
    store: &Store,
    model_installed: bool,
    meeting_id: i64,
    now_ms: i64,
    summarize: bool,
    report: impl FnOnce(Result<Option<Vec<i64>>, GroupError>),
    queue_summary: impl FnOnce(),
) {
    report(group_after_stop(store, model_installed, meeting_id, now_ms));
    if summarize {
        queue_summary();
    }
}

pub fn delete_expired(store: &Store, now_ms: i64, ended_by_ms: i64) {
    match store.delete_voice_embeddings_of_meetings(now_ms - EMBEDDINGS_KEPT_MS, ended_by_ms) {
        Ok(0) => {}
        Ok(deleted) => log::info!("deleted {deleted} voice embeddings older than a day"),
        Err(error) => log::error!("couldn't delete old voice embeddings: {error}"),
    }
}

#[cfg(test)]
mod tests;
