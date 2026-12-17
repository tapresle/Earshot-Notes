use std::ffi::c_void;

#[derive(Debug, Clone, PartialEq)]
pub struct Format {
    pub sample_rate: u32,
    pub tap_sample_rate: u32,
    pub channels: u16,
    pub device_name: String,
}

type Callback = Box<dyn FnMut(&[f32], u32) + Send>;

pub struct SystemAudioTap {
    handle: *mut c_void,
    callback: *mut Callback,
}

// SAFETY: the raw pointers are used only in `drop`. `callback` points to a boxed
// `Callback`, which is `Send`. `handle` is the native tap, and
// gc_system_audio_stop has no thread affinity: it stops the Core Audio device and
// waits on the tap's own serial queue, so any thread can call it.
unsafe impl Send for SystemAudioTap {}

impl SystemAudioTap {
    pub fn start(
        on_samples: impl FnMut(&[f32], u32) + Send + 'static,
    ) -> Result<(Self, Format), String> {
        imp::start(Box::new(on_samples))
    }
}

impl Drop for SystemAudioTap {
    fn drop(&mut self) {
        imp::stop(self.handle);
        // SAFETY: `self.callback` came from `Box::into_raw` in `imp::start` and is
        // freed only here. `imp::stop` has returned, and `audio_tap.h` promises that
        // the callback does not run after gc_system_audio_stop returns: it waits for
        // the tap's queue to drain with dispatch_sync.
        drop(unsafe { Box::from_raw(self.callback) });
    }
}

type ChangeCallback = Box<dyn Fn() + Send + Sync>;

pub struct OutputDeviceWatcher {
    handle: *mut c_void,
    callback: *mut ChangeCallback,
}

// SAFETY: the raw pointers are used only in `drop`. `callback` points to a boxed
// `ChangeCallback`, which is `Send` and `Sync`. `handle` is the native watcher,
// and gc_output_device_unwatch has no thread affinity: it removes the listener
// and waits on the watcher's own serial queue, so any thread can call it.
unsafe impl Send for OutputDeviceWatcher {}

impl OutputDeviceWatcher {
    pub fn start(on_change: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        imp::watch(Box::new(on_change))
    }
}

impl Drop for OutputDeviceWatcher {
    fn drop(&mut self) {
        imp::unwatch(self.handle);
        // SAFETY: `self.callback` came from `Box::into_raw` in `imp::watch` and is
        // freed only here. `imp::unwatch` has returned, and `audio_tap.h` promises
        // that the callback does not run after gc_output_device_unwatch returns: it
        // waits for the watcher's queue to drain with dispatch_sync.
        drop(unsafe { Box::from_raw(self.callback) });
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use crate::c_strings::text;
    use std::ffi::c_char;

    #[repr(C)]
    struct RawFormat {
        sample_rate: f64,
        tap_sample_rate: f64,
        channels: u32,
        device_name: [u8; 128],
    }

    type RawCallback = unsafe extern "C" fn(*mut c_void, *const f32, u32, u32, f64);

    unsafe extern "C" {
        fn gc_system_audio_start(
            callback: RawCallback,
            context: *mut c_void,
            format: *mut RawFormat,
            error: *mut c_char,
            error_len: usize,
        ) -> *mut c_void;
        fn gc_system_audio_stop(handle: *mut c_void);
        fn gc_output_device_watch(
            callback: unsafe extern "C" fn(*mut c_void),
            context: *mut c_void,
            error: *mut c_char,
            error_len: usize,
        ) -> *mut c_void;
        fn gc_output_device_unwatch(handle: *mut c_void);
    }

    unsafe extern "C" fn trampoline(
        context: *mut c_void,
        samples: *const f32,
        frames: u32,
        channels: u32,
        sample_rate: f64,
    ) {
        if samples.is_null() || frames == 0 {
            return;
        }
        // SAFETY: `context` is the `*mut Callback` that `start` passed to
        // gc_system_audio_start, and `SystemAudioTap::drop` frees it only after the
        // tap stops. The native side calls this only from the tap's serial queue, so
        // this `&mut` is the only reference to the callback while it lives.
        let callback = unsafe { &mut *(context as *mut Callback) };
        // SAFETY: `samples` is not NULL, checked above, and `audio_tap.h` says it
        // holds `frames * channels` interleaved floats for the duration of the call.
        let samples =
            unsafe { std::slice::from_raw_parts(samples, frames as usize * channels as usize) };
        callback(samples, sample_rate.round() as u32);
    }

    pub fn start(callback: Callback) -> Result<(SystemAudioTap, Format), String> {
        let callback = Box::into_raw(Box::new(callback));
        let mut format = RawFormat {
            sample_rate: 0.0,
            tap_sample_rate: 0.0,
            channels: 0,
            device_name: [0; 128],
        };
        let mut error = [0u8; 512];
        // SAFETY: `trampoline` has the `gc_audio_callback` signature, and `callback`
        // stays allocated until the tap stops (see `SystemAudioTap::drop`). `format`
        // and `error` are live, writable buffers, and `error.len()` is the size of
        // `error`.
        let handle = unsafe {
            gc_system_audio_start(
                trampoline,
                callback.cast(),
                &mut format,
                error.as_mut_ptr().cast(),
                error.len(),
            )
        };
        if handle.is_null() {
            // SAFETY: `callback` came from `Box::into_raw` above, and the start failed,
            // so no tap exists to call it.
            drop(unsafe { Box::from_raw(callback) });
            return Err(text(&error));
        }
        Ok((
            SystemAudioTap { handle, callback },
            Format {
                sample_rate: format.sample_rate.round() as u32,
                tap_sample_rate: format.tap_sample_rate.round() as u32,
                channels: format.channels as u16,
                device_name: text(&format.device_name),
            },
        ))
    }

    pub fn stop(handle: *mut c_void) {
        // SAFETY: `handle` is the tap from gc_system_audio_start, and only
        // `SystemAudioTap::drop` calls this, once.
        unsafe { gc_system_audio_stop(handle) };
    }

    unsafe extern "C" fn change_trampoline(context: *mut c_void) {
        // SAFETY: `context` is the `*mut ChangeCallback` that `watch` passed to
        // gc_output_device_watch, and `OutputDeviceWatcher::drop` frees it only
        // after the watcher stops. The reference is shared, and the callback is
        // `Sync`.
        let callback = unsafe { &*(context as *const ChangeCallback) };
        callback();
    }

    pub fn watch(callback: ChangeCallback) -> Result<OutputDeviceWatcher, String> {
        let callback = Box::into_raw(Box::new(callback));
        let mut error = [0u8; 512];
        // SAFETY: `change_trampoline` has the `gc_device_change_callback` signature,
        // and `callback` stays allocated until the watcher stops (see
        // `OutputDeviceWatcher::drop`). `error` is a live, writable buffer of
        // `error.len()` bytes.
        let handle = unsafe {
            gc_output_device_watch(
                change_trampoline,
                callback.cast(),
                error.as_mut_ptr().cast(),
                error.len(),
            )
        };
        if handle.is_null() {
            // SAFETY: `callback` came from `Box::into_raw` above, and the watch failed,
            // so no watcher exists to call it.
            drop(unsafe { Box::from_raw(callback) });
            return Err(text(&error));
        }
        Ok(OutputDeviceWatcher { handle, callback })
    }

    pub fn unwatch(handle: *mut c_void) {
        // SAFETY: `handle` is the watcher from gc_output_device_watch, and only
        // `OutputDeviceWatcher::drop` calls this, once.
        unsafe { gc_output_device_unwatch(handle) };
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;

    pub fn start(_callback: Callback) -> Result<(SystemAudioTap, Format), String> {
        Err("system audio capture isn't supported on this platform yet".into())
    }

    pub fn stop(_handle: *mut c_void) {}

    pub fn watch(_callback: ChangeCallback) -> Result<OutputDeviceWatcher, String> {
        Err("watching the output device isn't supported on this platform yet".into())
    }

    pub fn unwatch(_handle: *mut c_void) {}
}

#[cfg(test)]
mod tests;
