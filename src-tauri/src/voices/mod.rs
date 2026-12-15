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
mod tests {
    #[test]
    fn the_fetched_library_matches_the_crate_version() {
        let fetched = include_str!("../../../scripts/fetch-native.sh")
            .lines()
            .find_map(|line| line.strip_prefix("SHERPA_VERSION=\""))
            .and_then(|rest| rest.strip_suffix('"'));
        let locked = include_str!("../../Cargo.lock")
            .split("[[package]]")
            .find(|package| package.contains("name = \"sherpa-onnx\"\n"))
            .and_then(|package| {
                package
                    .lines()
                    .find_map(|line| line.strip_prefix("version = \""))
            })
            .and_then(|rest| rest.strip_suffix('"'));
        assert!(fetched.is_some(), "no SHERPA_VERSION line");
        assert_eq!(fetched, locked);
    }
}
