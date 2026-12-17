pub mod mic;
pub mod resample;
pub mod system;

use std::sync::Arc;

pub trait Capture: Send {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureFormat {
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Buffer {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

pub type ErrorSink = Arc<dyn Fn(String) + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("no microphone is available")]
    NoDevice,
    #[error(
        "microphone access is off. Turn it on in System Settings > Privacy & Security > Microphone"
    )]
    MicPermissionDenied,
    #[error("the microphone couldn't start: {0}")]
    Device(String),
    #[error("system audio couldn't start: {0}")]
    SystemAudio(String),
    #[error(
        "system audio recording is off, so only your side is transcribed. Turn on Earshot Notes in System Settings > Privacy & Security > Screen & System Audio Recording"
    )]
    SystemAudioPermissionDenied,
}

pub fn downmix(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    interleaved
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

#[cfg(test)]
mod tests;
