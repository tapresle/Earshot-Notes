use std::path::Path;

use sherpa_onnx::{SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig};

use super::VoiceError;
use crate::transcribe::whistle::SAMPLE_RATE;

const THREADS: i32 = 4;

pub struct VoiceModel {
    extractor: SpeakerEmbeddingExtractor,
}

impl VoiceModel {
    pub fn load(path: &Path) -> Result<Self, VoiceError> {
        let model = path
            .to_str()
            .ok_or_else(|| VoiceError::Model(format!("{} is not a UTF-8 path", path.display())))?;
        let config = SpeakerEmbeddingExtractorConfig {
            model: Some(model.to_owned()),
            num_threads: THREADS,
            ..SpeakerEmbeddingExtractorConfig::default()
        };
        let extractor = SpeakerEmbeddingExtractor::create(&config)
            .ok_or_else(|| VoiceError::Model(format!("{} couldn't be loaded", path.display())))?;
        Ok(VoiceModel { extractor })
    }

    pub fn embed(&self, samples: &[f32]) -> Result<Option<Vec<f32>>, VoiceError> {
        let stream = self
            .extractor
            .create_stream()
            .ok_or(VoiceError::Engine("couldn't create a stream"))?;
        stream.accept_waveform(SAMPLE_RATE as i32, samples);
        stream.input_finished();
        if !self.extractor.is_ready(&stream) {
            return Ok(None);
        }
        self.extractor
            .compute(&stream)
            .map(Some)
            .ok_or(VoiceError::Engine("couldn't compute an embedding"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_a_missing_model() {
        let dir = tempfile::tempdir().unwrap();
        let result = VoiceModel::load(&dir.path().join("missing.onnx"));
        assert!(matches!(result, Err(VoiceError::Model(_))));
    }
}
