#[cfg(target_os = "macos")]
pub(crate) fn text(buffer: &[u8]) -> String {
    match std::ffi::CStr::from_bytes_until_nul(buffer) {
        Ok(text) => text.to_string_lossy().into_owned(),
        Err(_) => String::from_utf8_lossy(buffer).into_owned(),
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn written<T>(buffer: &[T], count: i32) -> &[T] {
    let count = usize::try_from(count).unwrap_or(0);
    &buffer[..count.min(buffer.len())]
}

pub(crate) fn c_text(text: &str) -> std::ffi::CString {
    std::ffi::CString::new(text.replace('\0', "")).unwrap_or_default()
}

#[cfg(test)]
mod tests;
