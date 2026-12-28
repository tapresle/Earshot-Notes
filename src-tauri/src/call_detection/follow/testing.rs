use std::time::Duration;

use super::Follow;

impl Follow {
    pub(in crate::call_detection) fn with_ask_for(mut self, ask_for: Duration) -> Self {
        self.ask_for = ask_for;
        self
    }
}
