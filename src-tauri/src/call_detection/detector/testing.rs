use std::time::Duration;

use super::Detector;

impl Detector {
    pub(in crate::call_detection) fn with_timing(
        mut self,
        hold: Duration,
        release: Duration,
    ) -> Self {
        self.hold = hold;
        self.release = release;
        self
    }
}
