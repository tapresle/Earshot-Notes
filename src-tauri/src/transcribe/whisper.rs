use std::ffi::{CStr, CString, c_char, c_int};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::OnceLock;

use whisper_sys::{EarshotWhisper, Library};

use super::whistle::MAX_SAMPLES;

const INITIAL_OUTPUT_CAPACITY: usize = 4 * 1024;
const MAX_OUTPUT_CAPACITY: usize = 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum WhisperError {
    #[error("the Whisper engine couldn't be loaded: {0}")]
    Library(String),
    #[error("the Whisper model couldn't be loaded: {0}")]
    Load(String),
    #[error("clip has {samples} samples; the limit is {MAX_SAMPLES} (30 s at 16 kHz)")]
    ClipTooLong { samples: usize },
    #[error("transcription failed: {0}")]
    Engine(String),
    #[error("transcription output exceeded {MAX_OUTPUT_CAPACITY} bytes")]
    OutputTooLarge,
}

pub struct Whisper {
    library: Library,
    model: NonNull<EarshotWhisper>,
}

// SAFETY: a whisper.cpp context has no thread affinity. `whisper.h` says its
// interface is thread-safe as long as one context is not used by two threads at
// the same time. `Whisper` owns its context, and every call through it
// takes `&mut self` or runs in `drop`, so only one thread can use it at a time.
// `Whisper` is not `Sync`, because `NonNull` is not. `Library` holds only
// function pointers into a library that is never closed.
unsafe impl Send for Whisper {}

impl Whisper {
    pub fn load(model: &Path, use_gpu: bool) -> Result<Self, WhisperError> {
        let library = library()?;
        let path = CString::new(model.as_os_str().as_bytes())
            .map_err(|_| WhisperError::Load("the model path contains a NUL byte".into()))?;
        // SAFETY: `path` is a NUL-terminated string that outlives the call, and the
        // load function returns NULL on failure, which `NonNull::new` checks.
        let ptr = unsafe { (library.load)(path.as_ptr(), c_int::from(use_gpu)) };
        let model = NonNull::new(ptr).ok_or_else(|| WhisperError::Load(last_error(&library)))?;
        Ok(Self { library, model })
    }

    pub fn transcribe(&mut self, pcm: &[f32]) -> Result<String, WhisperError> {
        if pcm.len() > MAX_SAMPLES {
            return Err(WhisperError::ClipTooLong { samples: pcm.len() });
        }
        let mut capacity = INITIAL_OUTPUT_CAPACITY;
        loop {
            let mut out = vec![0u8; capacity];
            // SAFETY: `self.model` is a live context from `load` that only `drop`
            // frees. `pcm` holds `pcm.len()` floats, at most `MAX_SAMPLES`, so the
            // length fits in a `c_int`. `out` holds `capacity` bytes, at most
            // `MAX_OUTPUT_CAPACITY`, and the C side writes at most that many.
            let len = unsafe {
                (self.library.transcribe)(
                    self.model.as_ptr(),
                    pcm.as_ptr(),
                    pcm.len() as c_int,
                    out.as_mut_ptr().cast::<c_char>(),
                    capacity as c_int,
                )
            };
            let Ok(len) = usize::try_from(len) else {
                return Err(WhisperError::Engine(last_error(&self.library)));
            };
            if len >= capacity {
                if capacity >= MAX_OUTPUT_CAPACITY {
                    return Err(WhisperError::OutputTooLarge);
                }
                capacity = (len + 1).min(MAX_OUTPUT_CAPACITY);
                continue;
            }
            return Ok(strip_sound_labels(&String::from_utf8_lossy(&out[..len])));
        }
    }
}

impl Drop for Whisper {
    fn drop(&mut self) {
        // SAFETY: `self.model` is a live context from `load`, and `drop` runs once,
        // so it is freed only once and never used after.
        unsafe { (self.library.free)(self.model.as_ptr()) };
    }
}

fn library() -> Result<Library, WhisperError> {
    static LIBRARY: OnceLock<Result<Library, String>> = OnceLock::new();
    LIBRARY
        .get_or_init(|| {
            let candidates = library_candidates(std::env::current_exe().ok().as_deref());
            let mut errors = Vec::new();
            for path in candidates.iter().filter(|p| p.exists()) {
                match Library::open(path) {
                    Ok(library) => return Ok(library),
                    Err(error) => errors.push(format!("{}: {error}", path.display())),
                }
            }
            if errors.is_empty() {
                errors.push(format!(
                    "{} not found (looked in {})",
                    whisper_sys::LIBRARY_FILE,
                    candidates
                        .iter()
                        .map(|p| p.display().to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            Err(errors.join("; "))
        })
        .clone()
        .map_err(WhisperError::Library)
}

fn library_candidates(exe: Option<&Path>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(contents) = exe.and_then(Path::parent).and_then(Path::parent) {
        candidates.push(contents.join("Frameworks").join(whisper_sys::LIBRARY_FILE));
    }
    #[cfg(debug_assertions)]
    candidates.push(PathBuf::from(whisper_sys::VENDOR_LIBRARY));
    candidates
}

fn last_error(library: &Library) -> String {
    // SAFETY: the function takes no arguments and returns NULL or a pointer to a
    // thread-local buffer in the C side.
    let ptr = unsafe { (library.last_error)() };
    if ptr.is_null() {
        return "unknown engine error".into();
    }
    // SAFETY: `ptr` is not NULL, and it points to the C side's thread-local
    // buffer, which always ends with a NUL. The text is copied before another
    // call on this thread can change it.
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

fn strip_sound_labels(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut closing: Option<char> = None;
    for c in text.chars() {
        match (closing, c) {
            (None, '[') => closing = Some(']'),
            (None, '(') => closing = Some(')'),
            (Some(end), c) if c == end => closing = None,
            (Some(_), _) => {}
            (None, c) => kept.push(c),
        }
    }
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_sound_labels() {
        assert_eq!(strip_sound_labels(" [BLANK_AUDIO]"), "");
        assert_eq!(strip_sound_labels(" (clicking)"), "");
        assert_eq!(
            strip_sound_labels(" So the deploy (keyboard clicking) went out [MUSIC] fine."),
            "So the deploy went out fine."
        );
    }

    #[test]
    fn keeps_text_without_labels() {
        assert_eq!(
            strip_sound_labels(" The webhook retries three times."),
            "The webhook retries three times."
        );
    }

    #[test]
    fn drops_an_unclosed_label_to_the_end() {
        assert_eq!(strip_sound_labels(" Okay. [inaudible"), "Okay.");
    }

    #[test]
    fn looks_for_the_library_in_the_app_bundle_first() {
        let exe = Path::new("/Applications/Earshot Notes.app/Contents/MacOS/earshot");
        let candidates = library_candidates(Some(exe));
        assert_eq!(
            candidates[0],
            Path::new(
                "/Applications/Earshot Notes.app/Contents/Frameworks/libearshot_whisper.dylib"
            )
        );
    }
}
