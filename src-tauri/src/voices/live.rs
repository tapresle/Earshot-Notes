use std::path::PathBuf;

use crate::store::Store;

use super::VoiceModel;
use super::job::grouping;

pub struct LineEmbedder {
    model_path: PathBuf,
    model: Option<VoiceModel>,
}

impl LineEmbedder {
    pub fn new(model_path: PathBuf) -> Self {
        LineEmbedder {
            model_path,
            model: None,
        }
    }

    pub fn on_line(&mut self, store: &Store, segment_id: i64, samples: &[f32]) {
        match grouping(store) {
            Ok(setting) if setting.enabled => {}
            Ok(_) => {
                self.model = None;
                return;
            }
            Err(error) => {
                log::error!("couldn't read whether to group speakers by voice: {error}");
                return;
            }
        }
        let Some(model) = self.loaded() else {
            return;
        };
        match model.embed(samples) {
            Ok(Some(embedding)) => {
                if let Err(error) = store.save_voice_embedding(segment_id, &embedding) {
                    log::error!("couldn't save the voice of segment {segment_id}: {error}");
                }
            }
            Ok(None) => {}
            Err(error) => log::error!("couldn't embed the voice of segment {segment_id}: {error}"),
        }
    }

    fn loaded(&mut self) -> Option<&VoiceModel> {
        if self.model.is_none() && self.model_path.is_file() {
            match VoiceModel::load(&self.model_path) {
                Ok(model) => self.model = Some(model),
                Err(error) => log::error!("{error}"),
            }
        }
        self.model.as_ref()
    }
}
