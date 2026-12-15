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
mod tests {
    use super::*;

    #[test]
    fn stores_replaces_and_clears_a_setting() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.setting(INPUT_DEVICE).unwrap(), None);

        store.set_setting(INPUT_DEVICE, Some("usb-mic")).unwrap();
        store.set_setting(INPUT_DEVICE, Some("headset")).unwrap();
        assert_eq!(
            store.setting(INPUT_DEVICE).unwrap().as_deref(),
            Some("headset")
        );

        store.set_setting(INPUT_DEVICE, None).unwrap();
        assert_eq!(store.setting(INPUT_DEVICE).unwrap(), None);
    }

    #[test]
    fn switches_stay_off_until_turned_on() {
        let store = Store::open_in_memory().unwrap();
        for key in [RECORD_NEW_MEETINGS, SUMMARIZE_ON_STOP, COLOR_SPEAKERS] {
            assert!(!store.switch(key).unwrap());

            store.set_switch(key, true).unwrap();
            assert!(store.switch(key).unwrap());

            store.set_switch(key, false).unwrap();
            assert!(!store.switch(key).unwrap());
            assert_eq!(store.setting(key).unwrap(), None);
        }
    }

    #[test]
    fn stopping_when_a_call_ends_is_on_until_turned_off() {
        let store = Store::open_in_memory().unwrap();
        assert!(store.switch_on_by_default(STOP_WHEN_CALL_ENDS).unwrap());
        assert_eq!(store.setting(STOP_WHEN_CALL_ENDS).unwrap(), None);

        store
            .set_switch_on_by_default(STOP_WHEN_CALL_ENDS, false)
            .unwrap();
        assert!(!store.switch_on_by_default(STOP_WHEN_CALL_ENDS).unwrap());
        assert_eq!(
            store.setting(STOP_WHEN_CALL_ENDS).unwrap().as_deref(),
            Some(OFF)
        );

        store
            .set_switch_on_by_default(STOP_WHEN_CALL_ENDS, true)
            .unwrap();
        assert!(store.switch_on_by_default(STOP_WHEN_CALL_ENDS).unwrap());
        assert_eq!(store.setting(STOP_WHEN_CALL_ENDS).unwrap(), None);
    }

    #[test]
    fn switches_are_independent() {
        let store = Store::open_in_memory().unwrap();
        store.set_switch(SUMMARIZE_ON_STOP, true).unwrap();

        assert!(store.switch(SUMMARIZE_ON_STOP).unwrap());
        assert!(!store.switch(RECORD_NEW_MEETINGS).unwrap());
    }

    #[test]
    fn keeps_each_source_s_sensitivity_under_its_own_key() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.setting(sensitivity_key(Source::Me)).unwrap(), None);

        store
            .set_setting(sensitivity_key(Source::Me), Some("high"))
            .unwrap();
        store
            .set_setting(sensitivity_key(Source::Them), Some("low"))
            .unwrap();

        assert_eq!(
            store.setting(MIC_SENSITIVITY).unwrap().as_deref(),
            Some("high")
        );
        assert_eq!(
            store.setting(SYSTEM_SENSITIVITY).unwrap().as_deref(),
            Some("low")
        );
    }
}
