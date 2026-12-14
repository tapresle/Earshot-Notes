use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use sherpa_onnx::{SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig};

use super::VoiceError;
use crate::transcribe::whistle::SAMPLE_RATE;

const THREADS: i32 = 4;
const BYTES_PER_SAMPLE: u64 = 2;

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

pub struct PartReader {
    file: BufReader<File>,
    path: PathBuf,
    data_start: u64,
    samples: u64,
}

impl PartReader {
    pub fn open(path: &Path) -> Result<Self, VoiceError> {
        let reader = hound::WavReader::open(path).map_err(|error| audio(path, error))?;
        let spec = reader.spec();
        if spec.channels != 1
            || spec.sample_rate != SAMPLE_RATE
            || spec.bits_per_sample != 16
            || spec.sample_format != hound::SampleFormat::Int
        {
            return Err(VoiceError::Format(path.to_path_buf()));
        }
        let samples = u64::from(reader.duration());
        let mut file = reader.into_inner();
        let data_start = file
            .stream_position()
            .map_err(|error| audio(path, hound::Error::IoError(error)))?;
        Ok(PartReader {
            file,
            path: path.to_path_buf(),
            data_start,
            samples,
        })
    }

    pub fn duration_ms(&self) -> i64 {
        (self.samples * 1000 / u64::from(SAMPLE_RATE)) as i64
    }

    pub fn read(&mut self, start_ms: i64, end_ms: i64) -> Result<Vec<f32>, VoiceError> {
        let first = sample_at(start_ms).min(self.samples);
        let last = sample_at(end_ms).clamp(first, self.samples);
        let mut bytes = vec![0u8; ((last - first) * BYTES_PER_SAMPLE) as usize];
        self.file
            .seek(SeekFrom::Start(self.data_start + first * BYTES_PER_SAMPLE))
            .and_then(|_| self.file.read_exact(&mut bytes))
            .map_err(|error| audio(&self.path, hound::Error::IoError(error)))?;
        Ok(bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0)
            .collect())
    }
}

fn sample_at(ms: i64) -> u64 {
    (ms.max(0) as u64) * u64::from(SAMPLE_RATE) / 1000
}

fn audio(path: &Path, error: hound::Error) -> VoiceError {
    VoiceError::Audio {
        path: path.to_path_buf(),
        reason: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_wav(path: &Path, sample_rate: u32, channels: u16, samples: &[i16]) {
        let spec = hound::WavSpec {
            channels,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        for &sample in samples {
            writer.write_sample(sample).unwrap();
        }
        writer.finalize().unwrap();
    }

    fn counting(seconds: usize) -> Vec<i16> {
        (0..seconds * SAMPLE_RATE as usize)
            .map(|i| (i % 30_000) as i16)
            .collect()
    }

    #[test]
    fn reads_only_the_samples_of_the_requested_line() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("0-them.wav");
        let written = counting(60);
        write_wav(&path, SAMPLE_RATE, 1, &written);
        let mut reader = PartReader::open(&path).unwrap();
        assert_eq!(reader.duration_ms(), 60_000);
        let read = reader.read(30_000, 31_500).unwrap();
        let expected: Vec<f32> = written[480_000..504_000]
            .iter()
            .map(|&s| f32::from(s) / 32768.0)
            .collect();
        assert_eq!(read, expected);
    }

    #[test]
    fn stops_reading_at_the_end_of_the_part() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("0-them.wav");
        write_wav(&path, SAMPLE_RATE, 1, &counting(2));
        let mut reader = PartReader::open(&path).unwrap();
        assert_eq!(reader.read(1_500, 4_000).unwrap().len(), 8_000);
        assert!(reader.read(3_000, 4_000).unwrap().is_empty());
    }

    #[test]
    fn refuses_audio_that_is_not_16_khz_mono_16_bit() {
        let dir = tempfile::tempdir().unwrap();
        let wrong_rate = dir.path().join("rate.wav");
        write_wav(&wrong_rate, 44_100, 1, &[0; 100]);
        let wrong_channels = dir.path().join("channels.wav");
        write_wav(&wrong_channels, SAMPLE_RATE, 2, &[0; 100]);
        let wrong_bits = dir.path().join("bits.wav");
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&wrong_bits, spec).unwrap();
        writer.write_sample(0i32).unwrap();
        writer.finalize().unwrap();
        for path in [wrong_rate, wrong_channels, wrong_bits] {
            assert!(
                matches!(PartReader::open(&path), Err(VoiceError::Format(_))),
                "{}",
                path.display()
            );
        }
    }

    #[test]
    fn reports_a_missing_model() {
        let dir = tempfile::tempdir().unwrap();
        let result = VoiceModel::load(&dir.path().join("missing.onnx"));
        assert!(matches!(result, Err(VoiceError::Model(_))));
    }
}
