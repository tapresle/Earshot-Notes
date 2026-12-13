use std::cell::Cell;
use std::ffi::{CStr, c_char, c_int};
use std::marker::PhantomData;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Deserialize;

pub const SAMPLE_RATE: u32 = 16_000;
pub const MAX_SAMPLES: usize = 30 * SAMPLE_RATE as usize;

const INITIAL_OUTPUT_CAPACITY: usize = 64 * 1024;
const MAX_OUTPUT_CAPACITY: usize = 1024 * 1024;
const LANGUAGE: &CStr = c"en";

static LOADED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, thiserror::Error)]
pub enum WhistleError {
    #[error("a Whistle model is already loaded in this process")]
    AlreadyLoaded,
    #[error("couldn't read the model file: {0}")]
    Io(#[from] std::io::Error),
    #[error("the engine couldn't load the model: {0}")]
    Load(String),
    #[error("clip has {samples} samples; the limit is {MAX_SAMPLES} (30 s at 16 kHz)")]
    ClipTooLong { samples: usize },
    #[error("transcription failed: {0}")]
    Engine(String),
    #[error("transcription output exceeded {MAX_OUTPUT_CAPACITY} bytes")]
    OutputTooLarge,
    #[error("the engine returned unreadable output: {0}")]
    InvalidOutput(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transcription {
    pub text: String,
    pub language: Option<String>,
    pub ttft_ms: f32,
    pub decode_tps: f32,
}

pub struct Whistle {
    _not_sync: PhantomData<Cell<()>>,
}

impl Whistle {
    pub fn load(path: &Path) -> Result<Self, WhistleError> {
        if LOADED.swap(true, Ordering::AcqRel) {
            return Err(WhistleError::AlreadyLoaded);
        }
        let guard = Self {
            _not_sync: PhantomData,
        };

        let cact = std::fs::read(path)?;
        // SAFETY: `cact` holds `cact.len()` bytes for the whole call. The engine takes
        // the model as bytes and copies what it keeps, so `cact` can be freed after.
        // `LOADED` makes this the only `Whistle`, so no other engine call runs at the
        // same time.
        let code = unsafe { needle_sys::cactus_load(cact.as_ptr(), cact.len() as u64) };
        if code < 0 {
            return Err(WhistleError::Load(last_error()));
        }
        // SAFETY: the function takes no arguments, and `guard` is the only `Whistle`,
        // so no other engine call runs at the same time.
        if unsafe { needle_sys::cactus_models() } & needle_sys::CACTUS_SPEECH == 0 {
            return Err(WhistleError::Load(
                "the file doesn't contain a speech model".into(),
            ));
        }
        Ok(guard)
    }

    pub fn transcribe(&mut self, pcm: &[f32]) -> Result<Transcription, WhistleError> {
        self.transcribe_with_capacity(pcm, None, INITIAL_OUTPUT_CAPACITY)
    }

    pub fn transcribe_with_keywords(
        &mut self,
        pcm: &[f32],
        keywords: Option<&CStr>,
    ) -> Result<Transcription, WhistleError> {
        self.transcribe_with_capacity(pcm, keywords, INITIAL_OUTPUT_CAPACITY)
    }

    fn transcribe_with_capacity(
        &mut self,
        pcm: &[f32],
        keywords: Option<&CStr>,
        initial_capacity: usize,
    ) -> Result<Transcription, WhistleError> {
        if pcm.len() > MAX_SAMPLES {
            return Err(WhistleError::ClipTooLong { samples: pcm.len() });
        }

        let mut capacity = initial_capacity;
        loop {
            let mut out = vec![0u8; capacity];
            // SAFETY: `pcm` holds `pcm.len()` floats, at most `MAX_SAMPLES`, so the
            // length fits in a `c_int`. `LANGUAGE` and `keywords` are NUL-terminated
            // strings that outlive the call. `out` holds `capacity` bytes, at most
            // `MAX_OUTPUT_CAPACITY`, and the engine writes at most that many. The
            // engine is not thread-safe: `&mut self` on the only `Whistle`, which is
            // not `Sync`, keeps calls on one thread at a time.
            let code = unsafe {
                needle_sys::cactus_transcribe(
                    pcm.as_ptr(),
                    pcm.len() as c_int,
                    LANGUAGE.as_ptr(),
                    keywords.map_or(std::ptr::null(), CStr::as_ptr),
                    0,
                    out.as_mut_ptr().cast::<c_char>(),
                    capacity as c_int,
                )
            };
            if code < 0 {
                capacity = retry_capacity(&last_error(), capacity)?;
                continue;
            }

            let len = out.iter().position(|&b| b == 0).unwrap_or(capacity);
            return parse_output(&out[..len]);
        }
    }
}

const TOO_SMALL_PREFIX: &str = "output buffer is too small: ";
const TOO_SMALL_SUFFIX: &str = " bytes needed";

fn retry_capacity(error: &str, capacity: usize) -> Result<usize, WhistleError> {
    let needed = error
        .strip_prefix(TOO_SMALL_PREFIX)
        .and_then(|rest| rest.strip_suffix(TOO_SMALL_SUFFIX))
        .and_then(|bytes| bytes.parse::<usize>().ok());
    match needed {
        Some(needed) if needed > MAX_OUTPUT_CAPACITY => Err(WhistleError::OutputTooLarge),
        Some(needed) if needed > capacity => Ok(needed),
        _ => Err(WhistleError::Engine(error.to_owned())),
    }
}

impl Drop for Whistle {
    fn drop(&mut self) {
        LOADED.store(false, Ordering::Release);
    }
}

fn last_error() -> String {
    // SAFETY: the function takes no arguments and returns NULL or a pointer to the
    // engine's last error. It is called only right after a failed engine call, on
    // the thread that made it.
    let ptr = unsafe { needle_sys::cactus_last_error() };
    if ptr.is_null() {
        return "unknown engine error".into();
    }
    // SAFETY: `ptr` is not NULL and points to a NUL-terminated message that stays
    // valid until the next engine call. It is copied before that.
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

#[derive(Deserialize)]
struct RawTranscription {
    text: String,
    language: String,
    ttft_ms: f32,
    decode_tps: f32,
}

fn parse_output(json: &[u8]) -> Result<Transcription, WhistleError> {
    let raw: RawTranscription = serde_json::from_slice(json)?;
    Ok(Transcription {
        text: raw.text.trim().to_owned(),
        language: (!raw.language.is_empty()).then_some(raw.language),
        ttft_ms: raw.ttft_ms,
        decode_tps: raw.decode_tps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_speech_output() {
        let json =
            br#"{"text":" Hello there. ","language":"en","ttft_ms":5.9,"decode_tps":1159.7}"#;
        let t = parse_output(json).unwrap();
        assert_eq!(t.text, "Hello there.");
        assert_eq!(t.language.as_deref(), Some("en"));
    }

    #[test]
    fn maps_empty_language_to_none() {
        let json = br#"{"text":"","language":"","ttft_ms":0.0,"decode_tps":0.0}"#;
        let t = parse_output(json).unwrap();
        assert_eq!(t.text, "");
        assert_eq!(t.language, None);
    }

    #[test]
    fn grows_the_output_buffer_to_the_size_the_engine_needs() {
        let mut reader = hound::WavReader::open("tests/fixtures/speech-en.wav").unwrap();
        let pcm: Vec<f32> = reader
            .samples::<i16>()
            .map(|s| f32::from(s.unwrap()) / 32768.0)
            .collect();
        let mut whistle =
            Whistle::load(std::path::Path::new("resources/models/whistle.cact")).unwrap();

        let result = whistle.transcribe_with_capacity(&pcm, None, 16).unwrap();

        assert!(result.text.ends_with("budget report."));
    }

    #[test]
    fn retries_with_the_size_the_engine_needs() {
        let capacity = retry_capacity("output buffer is too small: 138 bytes needed", 16).unwrap();
        assert_eq!(capacity, 138);
    }

    #[test]
    fn refuses_output_over_the_limit() {
        let error = format!(
            "output buffer is too small: {} bytes needed",
            MAX_OUTPUT_CAPACITY + 1
        );
        assert!(matches!(
            retry_capacity(&error, 16),
            Err(WhistleError::OutputTooLarge)
        ));
    }

    #[test]
    fn reports_a_needed_size_that_would_not_grow_the_buffer() {
        assert!(matches!(
            retry_capacity("output buffer is too small: 16 bytes needed", 16),
            Err(WhistleError::Engine(_))
        ));
    }

    #[test]
    fn reports_other_engine_errors() {
        let result = retry_capacity(
            "no speech model loaded; pass a Whistle .cact to cactus_load",
            16,
        );
        assert!(
            matches!(result, Err(WhistleError::Engine(message)) if message.starts_with("no speech"))
        );
    }

    #[test]
    fn rejects_truncated_output() {
        let json = br#"{"text":"The qu"#;
        assert!(matches!(
            parse_output(json),
            Err(WhistleError::InvalidOutput(_))
        ));
    }
}
