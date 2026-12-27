use rusqlite::{OptionalExtension, params};

use super::{Source, Store, StoreError};

pub const INPUT_DEVICE: &str = "input_device_id";
pub const KEEP_AUDIO: &str = "keep_audio_recordings";
pub const ON: &str = "on";
pub const OFF: &str = "off";
pub const RECORD_NEW_MEETINGS: &str = "record_new_meetings";
pub const RECORD_CALLS: &str = "record_calls";
pub const CALL_START: &str = "call_start";
pub const SUMMARIZE_ON_STOP: &str = "summarize_on_stop";
pub const STOP_WHEN_CALL_ENDS: &str = "stop_when_call_ends";
pub const NAME_ZOOM_SPEAKERS: &str = "name_zoom_speakers";
pub const NAME_SLACK_SPEAKERS: &str = "name_slack_speakers";
pub const COLOR_SPEAKERS: &str = "color_speakers";
pub const GROUP_SPEAKERS: &str = "group_speakers";
pub const MIC_SENSITIVITY: &str = "mic_speech_sensitivity";
pub const SYSTEM_SENSITIVITY: &str = "system_speech_sensitivity";
pub const VOCABULARY: &str = "vocabulary";
pub const SUMMARY_INSTRUCTIONS: &str = "summary_instructions";
pub const TRANSCRIPTION_MODEL: &str = "transcription_model";
pub const KEEP_MODEL_LOADED: &str = "keep_model_loaded";
pub const SHOW_RECORDING_OVERLAY: &str = "show_recording_overlay";
pub const RECORDING_OVERLAY_POSITION: &str = "recording_overlay_position";
pub const UNFINISHED_RESTORES: &str = "unfinished_restores";
pub const RECOVERY_KEY_SAVED: &str = "recovery_key_saved";
pub const LET_AI_APPS_READ: &str = "let_ai_apps_read";

pub fn sensitivity_key(source: Source) -> &'static str {
    match source {
        Source::Me => MIC_SENSITIVITY,
        Source::Them => SYSTEM_SENSITIVITY,
    }
}

impl Store {
    pub fn setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn()
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn switch(&self, key: &str) -> Result<bool, StoreError> {
        Ok(self.setting(key)?.as_deref() == Some(ON))
    }

    pub fn set_switch(&self, key: &str, on: bool) -> Result<(), StoreError> {
        self.set_setting(key, on.then_some(ON))
    }

    pub fn switch_on_by_default(&self, key: &str) -> Result<bool, StoreError> {
        Ok(self.setting(key)?.as_deref() != Some(OFF))
    }

    pub fn set_switch_on_by_default(&self, key: &str, on: bool) -> Result<(), StoreError> {
        self.set_setting(key, (!on).then_some(OFF))
    }

    pub fn set_setting(&self, key: &str, value: Option<&str>) -> Result<(), StoreError> {
        let conn = self.conn();
        match value {
            Some(value) => conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?,
            None => conn.execute("DELETE FROM settings WHERE key = ?1", [key])?,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests;
