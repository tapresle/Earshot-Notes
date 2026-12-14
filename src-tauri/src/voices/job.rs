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
    pub available: bool,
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
    let available = names_on(store)?;
    Ok(GroupingSetting {
        enabled: available && store.switch(GROUP_SPEAKERS)?,
        available,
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
    let labels = label_groups(&lines, &groups);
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
    delete_expired(store, now_ms);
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

pub fn delete_expired(store: &Store, now_ms: i64) {
    match store.delete_voice_embeddings_started_before(now_ms - EMBEDDINGS_KEPT_MS) {
        Ok(0) => {}
        Ok(deleted) => log::info!("deleted {deleted} voice embeddings older than a day"),
        Err(error) => log::error!("couldn't delete old voice embeddings: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{NewSegment, Source};

    const VOICE_A: [f32; 3] = [1.0, 0.1, 0.0];
    const VOICE_B: [f32; 3] = [0.0, 0.1, 1.0];
    const VOICE_C: [f32; 3] = [0.0, 1.0, 0.1];

    fn store_with_names() -> Store {
        let store = Store::open_in_memory().unwrap();
        store.set_switch(NAME_ZOOM_SPEAKERS, true).unwrap();
        store
    }

    fn line(
        store: &Store,
        meeting_id: i64,
        start_ms: i64,
        speaker: Option<&str>,
        voice: Option<[f32; 3]>,
    ) -> i64 {
        let id = store
            .insert_segment(NewSegment {
                meeting_id,
                source: Source::Them,
                start_ms,
                end_ms: start_ms + 1_000,
                text: "Hello there.".into(),
                language: None,
                speaker: speaker.map(str::to_owned),
            })
            .unwrap()
            .id;
        if let Some(voice) = voice {
            store.save_voice_embedding(id, &voice).unwrap();
        }
        id
    }

    fn speakers(store: &Store, meeting_id: i64) -> Vec<Option<String>> {
        store
            .list_segments(meeting_id)
            .unwrap()
            .into_iter()
            .map(|s| s.speaker)
            .collect()
    }

    fn embeddings(store: &Store) -> i64 {
        store.voice_embedding_count()
    }

    #[test]
    fn refuses_to_turn_on_without_names_from_a_call_app() {
        let store = Store::open_in_memory().unwrap();
        assert!(matches!(
            set_grouping(&store, true),
            Err(GroupError::NeedsNames)
        ));
        assert_eq!(
            grouping(&store).unwrap(),
            GroupingSetting {
                enabled: false,
                available: false
            }
        );
        store.set_switch(NAME_SLACK_SPEAKERS, true).unwrap();
        assert_eq!(
            set_grouping(&store, true).unwrap(),
            GroupingSetting {
                enabled: true,
                available: true
            }
        );
    }

    #[test]
    fn turning_off_deletes_every_embedding() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, None, Some(VOICE_A));
        set_grouping(&store, false).unwrap();
        assert_eq!(embeddings(&store), 0);
    }

    #[test]
    fn turns_off_when_both_call_apps_stop_naming() {
        let store = store_with_names();
        store.set_switch(NAME_SLACK_SPEAKERS, true).unwrap();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, None, Some(VOICE_A));
        store.set_switch(NAME_ZOOM_SPEAKERS, false).unwrap();
        names_changed(&store).unwrap();
        assert!(grouping(&store).unwrap().enabled);
        assert_eq!(embeddings(&store), 1);
        store.set_switch(NAME_SLACK_SPEAKERS, false).unwrap();
        names_changed(&store).unwrap();
        assert!(!store.switch(GROUP_SPEAKERS).unwrap());
        assert_eq!(embeddings(&store), 0);
    }

    #[test]
    fn refuses_the_job_when_both_call_apps_are_off() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, Some("Ava Stone"), Some(VOICE_A));
        line(&store, meeting.id, 2_000, None, Some(VOICE_A));
        store.set_switch(NAME_ZOOM_SPEAKERS, false).unwrap();
        assert_eq!(
            group_meeting(&store, true, meeting.id).unwrap(),
            Outcome::Off
        );
        assert_eq!(speakers(&store, meeting.id)[1], None);
    }

    #[test]
    fn leaves_a_meeting_without_call_app_names_alone() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, None, Some(VOICE_A));
        line(&store, meeting.id, 2_000, None, Some(VOICE_B));
        assert_eq!(
            group_meeting(&store, true, meeting.id).unwrap(),
            Outcome::NoCallNames
        );
        assert_eq!(speakers(&store, meeting.id), vec![None, None]);
    }

    #[test]
    fn names_groups_from_the_call_app_and_numbers_the_rest() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, None, Some(VOICE_B));
        line(&store, meeting.id, 1_000, Some("Ava Stone"), Some(VOICE_A));
        line(&store, meeting.id, 2_000, Some("Ava Stone"), Some(VOICE_A));
        line(&store, meeting.id, 3_000, None, Some(VOICE_A));
        line(&store, meeting.id, 4_000, None, None);
        let Outcome::Grouped(changed) = group_meeting(&store, true, meeting.id).unwrap() else {
            panic!("expected the meeting to be grouped");
        };
        assert_eq!(changed.len(), 2);
        assert_eq!(
            speakers(&store, meeting.id),
            vec![
                Some("Speaker 1".into()),
                Some("Ava Stone".into()),
                Some("Ava Stone".into()),
                Some("Ava Stone".into()),
                None
            ]
        );
    }

    #[test]
    fn keeps_groups_across_a_break_in_the_recording() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, Some("Ava Stone"), Some(VOICE_A));
        line(&store, meeting.id, 1_000, None, Some(VOICE_B));
        line(&store, meeting.id, 2_000, None, Some(VOICE_B));
        group_meeting(&store, true, meeting.id).unwrap();
        line(&store, meeting.id, 60_000, Some("Ava Stone"), Some(VOICE_A));
        line(&store, meeting.id, 61_000, None, Some(VOICE_B));
        line(&store, meeting.id, 62_000, None, Some(VOICE_A));
        group_meeting(&store, true, meeting.id).unwrap();
        assert_eq!(
            speakers(&store, meeting.id),
            vec![
                Some("Ava Stone".into()),
                Some("Speaker 1".into()),
                Some("Speaker 1".into()),
                Some("Ava Stone".into()),
                Some("Speaker 1".into()),
                Some("Ava Stone".into())
            ]
        );
    }

    fn steps_before_summary(
        store: &Store,
        installed: bool,
        meeting_id: i64,
        summarize: bool,
    ) -> Vec<String> {
        let steps = std::cell::RefCell::new(Vec::new());
        group_before_summary(
            store,
            installed,
            meeting_id,
            0,
            summarize,
            |result| {
                let step = if result.is_ok() { "grouped" } else { "failed" };
                steps.borrow_mut().push(step.to_owned());
            },
            || {
                let labels = speakers(store, meeting_id).into_iter().flatten();
                steps.borrow_mut().push(format!(
                    "summary sees {}",
                    labels.collect::<Vec<_>>().join(", ")
                ));
            },
        );
        steps.into_inner()
    }

    #[test]
    fn queues_the_summary_after_the_groups_are_saved() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, Some("Ava Stone"), Some(VOICE_A));
        line(&store, meeting.id, 1_000, None, Some(VOICE_B));
        assert_eq!(
            steps_before_summary(&store, true, meeting.id, true),
            vec!["grouped", "summary sees Ava Stone, Speaker 1"]
        );
    }

    #[test]
    fn queues_the_summary_when_the_grouping_fails() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, Some("Ava Stone"), None);
        assert_eq!(
            steps_before_summary(&store, false, meeting.id, true),
            vec!["failed", "summary sees Ava Stone"]
        );
    }

    #[test]
    fn queues_no_summary_when_summaries_on_stop_are_off() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, Some("Ava Stone"), Some(VOICE_A));
        assert_eq!(
            steps_before_summary(&store, true, meeting.id, false),
            vec!["grouped"]
        );
    }

    #[test]
    fn reports_a_missing_model_and_clears_the_report_after_a_grouping() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, Some("Ava Stone"), None);
        assert!(matches!(
            group_after_stop(&store, false, meeting.id, 0),
            Err(GroupError::NoModel)
        ));
        assert_eq!(
            store
                .get_meeting(meeting.id)
                .unwrap()
                .voice_groups_error
                .as_deref(),
            Some("the voice model isn't downloaded")
        );
        line(&store, meeting.id, 1_000, None, Some(VOICE_A));
        group_after_stop(&store, true, meeting.id, 0).unwrap();
        assert_eq!(
            store.get_meeting(meeting.id).unwrap().voice_groups_error,
            None
        );
    }

    #[test]
    fn deletes_embeddings_of_meetings_older_than_a_day_after_each_stop() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        store.begin_recording(meeting.id).unwrap();
        line(&store, meeting.id, 0, None, Some(VOICE_A));
        store.end_recording(meeting.id).unwrap();
        let started = store
            .get_meeting(meeting.id)
            .unwrap()
            .meeting
            .started_at
            .unwrap();
        group_after_stop(&store, true, meeting.id, started + EMBEDDINGS_KEPT_MS).unwrap();
        assert_eq!(embeddings(&store), 1);
        group_after_stop(&store, true, meeting.id, started + EMBEDDINGS_KEPT_MS + 1).unwrap();
        assert_eq!(embeddings(&store), 0);
    }

    #[test]
    fn reports_no_result_for_a_stop_it_skips() {
        let store = store_with_names();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, Some("Ava Stone"), None);
        assert_eq!(
            group_after_stop(&store, false, meeting.id, 0).unwrap(),
            None
        );
        set_grouping(&store, true).unwrap();
        let other = store.create_meeting("Retro").unwrap();
        line(&store, other.id, 0, None, Some(VOICE_A));
        assert_eq!(group_after_stop(&store, false, other.id, 0).unwrap(), None);
        assert_eq!(
            store.get_meeting(other.id).unwrap().voice_groups_error,
            None
        );
    }

    #[test]
    fn keeps_a_rename_and_a_merge_after_a_break() {
        let store = store_with_names();
        set_grouping(&store, true).unwrap();
        let meeting = store.create_meeting("Sync").unwrap();
        line(&store, meeting.id, 0, Some("Ava Stone"), Some(VOICE_A));
        line(&store, meeting.id, 1_000, None, Some(VOICE_B));
        line(&store, meeting.id, 2_000, None, Some(VOICE_B));
        line(&store, meeting.id, 3_000, None, Some(VOICE_C));
        line(&store, meeting.id, 4_000, None, Some(VOICE_C));
        group_meeting(&store, true, meeting.id).unwrap();
        assert_eq!(
            speakers(&store, meeting.id)[1..],
            [
                Some("Speaker 1".into()),
                Some("Speaker 1".into()),
                Some("Speaker 2".into()),
                Some("Speaker 2".into())
            ]
        );
        store
            .rename_speaker(meeting.id, "Speaker 1", "Cy Park")
            .unwrap();
        store
            .rename_speaker(meeting.id, "Speaker 2", "Cy Park")
            .unwrap();

        line(&store, meeting.id, 60_000, None, Some(VOICE_B));
        line(&store, meeting.id, 61_000, None, Some(VOICE_C));
        group_meeting(&store, true, meeting.id).unwrap();

        assert!(
            speakers(&store, meeting.id)[1..]
                .iter()
                .all(|speaker| speaker.as_deref() == Some("Cy Park"))
        );
    }
}
