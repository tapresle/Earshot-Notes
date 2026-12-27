mod meetings;
mod model_worker;
mod speaker_names;
mod transcription;

pub(crate) use meetings::{OpenedAtLogin, open_meetings, show_status};

use model_worker::spawn_model_worker;
use speaker_names::watch_speakers;
use transcription::spawn_transcription;
