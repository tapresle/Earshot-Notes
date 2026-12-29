pub mod cleanup;
pub mod cluster;
pub mod embed;
pub mod job;
pub mod labels;
pub mod live;
pub mod rename;

pub use embed::VoiceModel;

pub const DEFAULT_THRESHOLD: f32 = 0.48;

#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("the voice model couldn't be loaded: {0}")]
    Model(String),
    #[error("the voice engine failed: {0}")]
    Engine(&'static str),
}

#[cfg(test)]
mod tests;
