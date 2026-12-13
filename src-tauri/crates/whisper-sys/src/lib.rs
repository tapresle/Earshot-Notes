use std::ffi::{CStr, CString, c_char, c_float, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub const LIBRARY_FILE: &str = "libearshot_whisper.dylib";

#[cfg(debug_assertions)]
pub const VENDOR_LIBRARY: &str = env!("EARSHOT_WHISPER_VENDOR_LIBRARY");

#[repr(C)]
pub struct EarshotWhisper {
    _private: [u8; 0],
}

pub type LoadFn =
    unsafe extern "C" fn(model_path: *const c_char, use_gpu: c_int) -> *mut EarshotWhisper;
pub type TranscribeFn = unsafe extern "C" fn(
    whisper: *mut EarshotWhisper,
    pcm: *const c_float,
    samples: c_int,
    out: *mut c_char,
    out_capacity: c_int,
) -> c_int;
pub type FreeFn = unsafe extern "C" fn(whisper: *mut EarshotWhisper);
pub type LastErrorFn = unsafe extern "C" fn() -> *const c_char;

#[derive(Clone, Copy)]
pub struct Library {
    pub load: LoadFn,
    pub transcribe: TranscribeFn,
    pub free: FreeFn,
    pub last_error: LastErrorFn,
}

const LOAD: &CStr = c"earshot_whisper_load";
const TRANSCRIBE: &CStr = c"earshot_whisper_transcribe";
const FREE: &CStr = c"earshot_whisper_free";
const LAST_ERROR: &CStr = c"earshot_whisper_last_error";

const RTLD_NOW: c_int = 0x2;
const RTLD_LOCAL: c_int = 0x4;

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}

impl Library {
    pub fn open(path: &Path) -> Result<Self, String> {
        let path_c = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| format!("{} contains a NUL byte", path.display()))?;
        // SAFETY: `path_c` is a NUL-terminated string that outlives the call. dlopen
        // copies the path and returns NULL on failure, which is checked below.
        let handle = unsafe { dlopen(path_c.as_ptr(), RTLD_NOW | RTLD_LOCAL) };
        if handle.is_null() {
            return Err(dl_error());
        }
        // SAFETY: `handle` is a live handle from dlopen above, and it is never passed
        // to dlclose, so the library and its function pointers stay valid for the
        // life of the process. `symbol` returns only non-NULL pointers. Each pointer
        // is cast to the signature that `earshot_whisper.h` declares for that name,
        // and the test `loads_every_function_the_header_declares_with_its_signature`
        // fails when a type here differs from the header.
        unsafe {
            Ok(Self {
                load: std::mem::transmute::<*mut c_void, LoadFn>(symbol(handle, LOAD)?),
                transcribe: std::mem::transmute::<*mut c_void, TranscribeFn>(symbol(
                    handle, TRANSCRIBE,
                )?),
                free: std::mem::transmute::<*mut c_void, FreeFn>(symbol(handle, FREE)?),
                last_error: std::mem::transmute::<*mut c_void, LastErrorFn>(symbol(
                    handle, LAST_ERROR,
                )?),
            })
        }
    }
}

unsafe fn symbol(handle: *mut c_void, name: &CStr) -> Result<*mut c_void, String> {
    // SAFETY: the caller passes a live handle from dlopen, and `name` is a
    // NUL-terminated string that outlives the call.
    let ptr = unsafe { dlsym(handle, name.as_ptr()) };
    if ptr.is_null() {
        return Err(dl_error());
    }
    Ok(ptr)
}

fn dl_error() -> String {
    // SAFETY: dlerror takes no arguments and returns NULL or a pointer to a
    // thread-local message.
    let ptr = unsafe { dlerror() };
    if ptr.is_null() {
        return "unknown dynamic loader error".into();
    }
    // SAFETY: `ptr` is not NULL, and dlerror returns a NUL-terminated string that
    // stays valid until the next dl call on this thread. It is copied before that.
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::any::type_name;
    use std::collections::BTreeMap;

    fn rust_type(c_type: &str) -> &'static str {
        match c_type {
            "void" => "()",
            "int" => "i32",
            "char *" => "*mut i8",
            "const char *" => "*const i8",
            "const float *" => "*const f32",
            "earshot_whisper *" => "*mut whisper_sys::EarshotWhisper",
            other => panic!("no Rust type for the C type {other:?}"),
        }
    }

    fn split_type_and_name(declaration: &str) -> (String, String) {
        let spaced = declaration.replace('*', " * ");
        let mut tokens: Vec<&str> = spaced.split_whitespace().collect();
        let name = tokens.pop().unwrap_or_default().to_owned();
        (tokens.join(" "), name)
    }

    fn header_functions() -> BTreeMap<String, String> {
        let code: String = include_str!("../native/earshot_whisper.h")
            .lines()
            .map(str::trim)
            .filter(|line| !line.starts_with("//") && !line.starts_with('#'))
            .collect::<Vec<_>>()
            .join(" ");
        code.split(';')
            .filter_map(|statement| {
                let statement = statement.rsplit(['{', '}']).next().unwrap_or_default();
                let (head, params) = statement.split_once('(')?;
                let params = params.trim().strip_suffix(')')?;
                let (returns, name) = split_type_and_name(head);
                let params: Vec<&str> = if params.trim() == "void" {
                    Vec::new()
                } else {
                    params
                        .split(',')
                        .map(|param| rust_type(&split_type_and_name(param).0))
                        .collect()
                };
                let returns = match rust_type(&returns) {
                    "()" => String::new(),
                    rust => format!(" -> {rust}"),
                };
                let signature = format!("unsafe extern \"C\" fn({}){returns}", params.join(", "));
                Some((name, signature))
            })
            .collect()
    }

    #[test]
    fn loads_every_function_the_header_declares_with_its_signature() {
        let rust: BTreeMap<String, String> = [
            (LOAD, type_name::<LoadFn>()),
            (TRANSCRIBE, type_name::<TranscribeFn>()),
            (FREE, type_name::<FreeFn>()),
            (LAST_ERROR, type_name::<LastErrorFn>()),
        ]
        .into_iter()
        .map(|(name, signature)| (name.to_str().unwrap().to_owned(), signature.to_owned()))
        .collect();

        assert_eq!(rust, header_functions());
    }
}
