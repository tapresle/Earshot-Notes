mod call_app;
mod details;
mod naming;
mod poller;
pub mod redact;
pub mod slack;
pub mod tile_order;
pub mod tiles;
pub mod timeline;
mod windows;
pub mod zoom;

use std::sync::Mutex;

pub use call_app::CallApp;
pub use details::{DetailsError, window_details};
pub use naming::{SpeakerNaming, naming, set_naming};
pub use poller::{Enabled, POLL, Poller, Recording};
pub use windows::{CallWindows, MacCallWindows, TREE_SETTLE};

use tiles::Speaking;
use timeline::Timeline;

#[derive(Default)]
pub struct SpeakerNames {
    current: Mutex<Option<(i64, Timeline)>>,
}

impl SpeakerNames {
    pub fn record(&self, meeting_id: i64, at_ms: i64, speaking: Speaking) {
        let mut current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        if current.as_ref().map(|(id, _)| *id) != Some(meeting_id) {
            *current = Some((meeting_id, Timeline::default()));
        }
        if let Some((_, timeline)) = current.as_mut() {
            timeline.push(at_ms, speaking);
        }
    }

    pub fn name_for(&self, meeting_id: i64, start_ms: i64, end_ms: i64) -> Option<String> {
        let current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        match current.as_ref() {
            Some((id, timeline)) if *id == meeting_id => timeline.name_for(start_ms, end_ms),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
