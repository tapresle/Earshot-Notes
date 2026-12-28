macro_rules! events {
    ($($constant:ident = $name:literal),* $(,)?) => {
        $(pub const $constant: &str = $name;)*

        #[cfg(test)]
        pub const ALL: &[&str] = &[$($name),*];
    };
}

events! {
    TRANSCRIPT_SEGMENT = "transcript:segment",
    TRANSCRIPT_PREVIEW = "transcript:preview",
    TRANSCRIPT_REMOVED = "transcript:removed",
    MARKS_CHANGED = "marks:changed",
    RECORDING_ISSUE = "recording:issue",
    RECORDING_CHANGED = "recording:changed",
    RECORDING_LEVEL = "recording:level",
    RECORDING_MUTED = "recording:muted",
    OVERLAY_HOVER = "overlay:hover",
    MEETING_OPEN = "meeting:open",
    SUMMARY_PROGRESS = "summary:progress",
    SUMMARY_TEXT = "summary:text",
    SUMMARY_DONE = "summary:done",
    SUMMARY_FAILED = "summary:failed",
    CHAT_PROGRESS = "chat:progress",
    CHAT_TEXT = "chat:text",
    CHAT_DONE = "chat:done",
    CHAT_FAILED = "chat:failed",
    MODEL_DOWNLOAD_PROGRESS = "model:download-progress",
    MODEL_DOWNLOAD_DONE = "model:download-done",
    MODEL_DOWNLOAD_FAILED = "model:download-failed",
    MODEL_IMPORT_PROGRESS = "model:import-progress",
    TRANSCRIPTION_DOWNLOAD_PROGRESS = "transcription:download-progress",
    TRANSCRIPTION_DOWNLOAD_DONE = "transcription:download-done",
    TRANSCRIPTION_DOWNLOAD_FAILED = "transcription:download-failed",
    VOICE_DOWNLOAD_PROGRESS = "voice:download-progress",
    VOICE_DOWNLOAD_DONE = "voice:download-done",
    VOICE_DOWNLOAD_FAILED = "voice:download-failed",
    VOICE_GROUPS = "voice:groups",
    VAULT_CHANGED = "vault:changed",
}

#[derive(Clone, Copy)]
pub struct DownloadEvents {
    pub progress: &'static str,
    pub done: &'static str,
    pub failed: &'static str,
}

pub const MODEL_DOWNLOAD: DownloadEvents = DownloadEvents {
    progress: MODEL_DOWNLOAD_PROGRESS,
    done: MODEL_DOWNLOAD_DONE,
    failed: MODEL_DOWNLOAD_FAILED,
};

pub const TRANSCRIPTION_DOWNLOAD: DownloadEvents = DownloadEvents {
    progress: TRANSCRIPTION_DOWNLOAD_PROGRESS,
    done: TRANSCRIPTION_DOWNLOAD_DONE,
    failed: TRANSCRIPTION_DOWNLOAD_FAILED,
};

pub const VOICE_DOWNLOAD: DownloadEvents = DownloadEvents {
    progress: VOICE_DOWNLOAD_PROGRESS,
    done: VOICE_DOWNLOAD_DONE,
    failed: VOICE_DOWNLOAD_FAILED,
};
