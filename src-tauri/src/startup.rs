mod model_worker;
mod speaker_names;
mod transcription;

pub(crate) use model_worker::spawn_model_worker;
pub(crate) use speaker_names::watch_speakers;
pub(crate) use transcription::spawn_transcription;
