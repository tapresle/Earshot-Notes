use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use macos_audio::{Format, OutputDeviceWatcher, Permission, SystemAudioTap};

use super::{Buffer, Capture, CaptureError, CaptureFormat, ErrorSink};

const SETTLE: Duration = Duration::from_millis(300);
const MAX_GAP: Duration = Duration::from_secs(10);

type OnSamples = Box<dyn FnMut(&[f32], u32) + Send>;
type OnChange = Box<dyn Fn() + Send + Sync>;

trait TapStarter: Send + 'static {
    fn start(&mut self, on_samples: OnSamples) -> Result<(Box<dyn Send>, Format), String>;
}

struct CoreAudioTaps;

impl TapStarter for CoreAudioTaps {
    fn start(&mut self, on_samples: OnSamples) -> Result<(Box<dyn Send>, Format), String> {
        SystemAudioTap::start(on_samples)
            .map(|(tap, format)| (Box::new(tap) as Box<dyn Send>, format))
    }
}

type WatchStarter = Box<dyn FnOnce(OnChange) -> Result<Box<dyn Send>, String>>;

fn watch_core_audio() -> WatchStarter {
    Box::new(|on_change| {
        OutputDeviceWatcher::start(on_change).map(|w| Box::new(w) as Box<dyn Send>)
    })
}

pub struct SystemCapture {
    watcher: Option<Box<dyn Send>>,
    changes: Option<SyncSender<()>>,
    follower: Option<JoinHandle<()>>,
    dropped: Arc<AtomicU64>,
}

impl Capture for SystemCapture {}

impl Drop for SystemCapture {
    fn drop(&mut self) {
        drop(self.watcher.take());
        drop(self.changes.take());
        if let Some(follower) = self.follower.take()
            && follower.join().is_err()
        {
            log::error!("the system audio follower thread panicked");
        }
        let dropped = self.dropped.load(Ordering::Relaxed);
        if dropped > 0 {
            log::warn!(
                "system audio capture dropped {dropped} buffers because transcription fell behind"
            );
        }
    }
}

pub fn start(
    frames: SyncSender<Buffer>,
    on_error: ErrorSink,
) -> Result<(SystemCapture, CaptureFormat), CaptureError> {
    check_access(
        macos_audio::system_audio_permission(),
        macos_audio::request_system_audio_access,
    )?;
    start_following(CoreAudioTaps, watch_core_audio(), frames, on_error)
}

fn start_following(
    taps: impl TapStarter,
    watch: WatchStarter,
    frames: SyncSender<Buffer>,
    on_error: ErrorSink,
) -> Result<(SystemCapture, CaptureFormat), CaptureError> {
    let mut follower = Follower::new(Box::new(taps), frames, on_error);
    let dropped = follower.dropped.clone();
    let format = follower
        .start_tap(None)
        .map_err(CaptureError::SystemAudio)?;
    log::info!(
        "system audio capture started on \"{}\" at {} Hz, {} channels (tap format {} Hz)",
        format.device_name,
        format.sample_rate,
        format.channels,
        format.tap_sample_rate
    );

    let (changes, changed) = sync_channel(1);
    let notify = changes.clone();
    let watcher = watch(Box::new(move || {
        let _ = notify.try_send(());
    }))
    .inspect_err(|error| log::warn!("system audio won't follow output device changes: {error}"))
    .ok();
    let follower = thread::Builder::new()
        .name("system-audio-follower".into())
        .spawn(move || follower.follow(changed))
        .map_err(|e| CaptureError::SystemAudio(e.to_string()))?;

    Ok((
        SystemCapture {
            watcher,
            changes: Some(changes),
            follower: Some(follower),
            dropped,
        },
        CaptureFormat {
            sample_rate: format.sample_rate,
            channels: format.channels,
        },
    ))
}

struct Follower {
    taps: Box<dyn TapStarter>,
    tap: Option<Box<dyn Send>>,
    frames: SyncSender<Buffer>,
    dropped: Arc<AtomicU64>,
    on_error: ErrorSink,
    channels: u16,
    last_buffer: Arc<AtomicU64>,
    epoch: Instant,
}

impl Follower {
    fn new(taps: Box<dyn TapStarter>, frames: SyncSender<Buffer>, on_error: ErrorSink) -> Self {
        Follower {
            taps,
            tap: None,
            frames,
            dropped: Arc::new(AtomicU64::new(0)),
            on_error,
            channels: 0,
            last_buffer: Arc::new(AtomicU64::new(0)),
            epoch: Instant::now(),
        }
    }

    fn follow(mut self, changed: Receiver<()>) {
        while changed.recv().is_ok() {
            thread::sleep(SETTLE);
            while changed.try_recv().is_ok() {}
            self.device_changed();
        }
    }

    fn device_changed(&mut self) {
        drop(self.tap.take());
        let last = self.epoch + Duration::from_nanos(self.last_buffer.load(Ordering::Relaxed));
        let result = self.start_tap(Some(last)).and_then(|format| {
            if format.channels == self.channels {
                Ok(format)
            } else {
                drop(self.tap.take());
                Err(format!(
                    "the new device has {} channels instead of {}",
                    format.channels, self.channels
                ))
            }
        });
        match result {
            Ok(format) => log::info!(
                "the output device changed; system audio moved to \"{}\" at {} Hz",
                format.device_name,
                format.sample_rate
            ),
            Err(error) => {
                log::error!("couldn't move system audio to the new output device: {error}");
                (self.on_error)(format!(
                    "system audio couldn't move to the new output device ({error}), so Meeting Participants stopped transcribing. Stop and start the recording to try again"
                ));
            }
        }
    }

    fn start_tap(&mut self, gap_from: Option<Instant>) -> Result<Format, String> {
        let frames = self.frames.clone();
        let counter = self.dropped.clone();
        let last_buffer = self.last_buffer.clone();
        let (epoch, channels) = (self.epoch, self.channels);
        let mut gap_from = gap_from;
        let on_samples: OnSamples = Box::new(move |samples, sample_rate| {
            let send = |buffer: Buffer| {
                if let Err(TrySendError::Full(_)) = frames.try_send(buffer) {
                    counter.fetch_add(1, Ordering::Relaxed);
                }
            };
            if let Some(from) = gap_from.take() {
                let gap = silence(from.elapsed().min(MAX_GAP), sample_rate, channels);
                if !gap.is_empty() {
                    send(Buffer {
                        samples: gap,
                        sample_rate,
                    });
                }
            }
            send(Buffer {
                samples: samples.to_vec(),
                sample_rate,
            });
            last_buffer.store(epoch.elapsed().as_nanos() as u64, Ordering::Relaxed);
        });
        let (tap, format) = self.taps.start(on_samples)?;
        self.tap = Some(tap);
        if self.channels == 0 {
            self.channels = format.channels;
        }
        Ok(format)
    }
}

fn silence(duration: Duration, sample_rate: u32, channels: u16) -> Vec<f32> {
    let frames = (duration.as_secs_f64() * sample_rate as f64).round() as usize;
    vec![0.0; frames * channels as usize]
}

fn check_access(
    status: Option<Permission>,
    request: impl FnOnce() -> Option<bool>,
) -> Result<(), CaptureError> {
    match status {
        Some(Permission::Authorized) | None => Ok(()),
        Some(Permission::NotDetermined) => match request() {
            Some(false) => Err(CaptureError::SystemAudioPermissionDenied),
            Some(true) | None => Ok(()),
        },
        Some(Permission::Denied | Permission::Restricted) => {
            Err(CaptureError::SystemAudioPermissionDenied)
        }
    }
}

#[cfg(test)]
mod tests;
