//! Raw bindings to `vendor/cactus/<platform>/cactus.h`.
//!
//! The engine keeps one process-global, non-thread-safe model per kind (text and
//! speech). Negative return values signal failure; `cactus_last_error` returns the
//! reason. Callers must serialize every call into this library.

use std::ffi::{c_char, c_float, c_int, c_uchar, c_ulonglong};

pub const CACTUS_TEXT: c_int = 1;
pub const CACTUS_SPEECH: c_int = 2;

unsafe extern "C" {
    pub fn cactus_load(cact: *const c_uchar, n: c_ulonglong) -> c_int;
    pub fn cactus_models() -> c_int;
    pub fn cactus_last_error() -> *const c_char;
    pub fn cactus_reset();
    pub fn cactus_transcribe(
        pcm: *const c_float,
        samples: c_int,
        language: *const c_char,
        keywords: *const c_char,
        word_timestamps: c_int,
        out: *mut c_char,
        out_capacity: c_int,
    ) -> c_int;
    pub fn cactus_embed(
        input: *const c_char,
        pcm: *const c_float,
        samples: c_int,
        out: *mut c_float,
        out_capacity: c_int,
    ) -> c_int;
}
