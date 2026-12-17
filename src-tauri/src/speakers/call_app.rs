use serde::{Deserialize, Serialize};

use super::{slack, zoom};
use crate::store::settings::{NAME_SLACK_SPEAKERS, NAME_ZOOM_SPEAKERS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CallApp {
    Zoom,
    Slack,
}

impl CallApp {
    pub const ALL: [CallApp; 2] = [CallApp::Zoom, CallApp::Slack];

    pub fn name(self) -> &'static str {
        match self {
            CallApp::Zoom => "Zoom",
            CallApp::Slack => "Slack",
        }
    }

    pub fn bundle_id(self) -> &'static str {
        match self {
            CallApp::Zoom => zoom::BUNDLE_ID,
            CallApp::Slack => slack::BUNDLE_ID,
        }
    }

    pub fn setting(self) -> &'static str {
        match self {
            CallApp::Zoom => NAME_ZOOM_SPEAKERS,
            CallApp::Slack => NAME_SLACK_SPEAKERS,
        }
    }

    pub(super) fn setting_label(self) -> &'static str {
        match self {
            CallApp::Zoom => "Name speakers in Zoom calls",
            CallApp::Slack => "Name speakers in Slack huddles",
        }
    }

    pub(super) fn call(self) -> &'static str {
        match self {
            CallApp::Zoom => "a Zoom meeting",
            CallApp::Slack => "a Slack huddle",
        }
    }

    pub fn needs_tree(self) -> bool {
        matches!(self, CallApp::Slack)
    }
}
