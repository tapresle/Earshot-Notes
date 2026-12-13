#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AxNode {
    pub depth: usize,
    pub role: String,
    pub subrole: String,
    pub identifier: String,
    pub title: String,
    pub description: String,
    pub value: String,
    pub dom_identifier: String,
    pub dom_classes: Vec<String>,
}

impl AxNode {
    pub fn has_class(&self, class: &str) -> bool {
        self.dom_classes.iter().any(|c| c == class)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeLimits {
    pub max_nodes: usize,
    pub max_depth: usize,
    pub timeout_seconds: f64,
    pub budget_seconds: f64,
}

impl Default for TreeLimits {
    fn default() -> Self {
        Self {
            max_nodes: 4000,
            max_depth: 60,
            timeout_seconds: 0.25,
            budget_seconds: 1.5,
        }
    }
}

pub fn parse_tree(text: &str) -> Vec<AxNode> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let depth = fields.next()?.parse().ok()?;
            let mut next = || fields.next().unwrap_or_default().to_owned();
            Some(AxNode {
                depth,
                role: next(),
                subrole: next(),
                identifier: next(),
                title: next(),
                description: next(),
                value: next(),
                dom_identifier: next(),
                dom_classes: next().split_whitespace().map(str::to_owned).collect(),
            })
        })
        .collect()
}

pub fn accessibility_trusted() -> bool {
    imp::trusted()
}

pub fn request_accessibility() -> bool {
    imp::request()
}

pub fn running_app_pid(bundle_id: &str) -> Option<i32> {
    imp::running_app_pid(bundle_id)
}

pub fn app_version(pid: i32) -> String {
    imp::app_version(pid)
}

pub fn manual_accessibility(pid: i32) -> Option<bool> {
    imp::manual_accessibility(pid)
}

pub fn set_manual_accessibility(pid: i32, enabled: bool) -> bool {
    imp::set_manual_accessibility(pid, enabled)
}

pub fn window_tree(pid: i32, limits: TreeLimits) -> Result<Vec<AxNode>, String> {
    imp::window_tree(pid, limits).map(|text| parse_tree(&text))
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{CStr, CString, c_char};

    use super::TreeLimits;

    unsafe extern "C" {
        fn gc_ax_trusted() -> i32;
        fn gc_ax_request() -> i32;
        fn gc_running_app_pid(bundle_id: *const c_char) -> i32;
        fn gc_app_version(pid: i32, version: *mut c_char, version_len: usize);
        fn gc_ax_windows(
            pid: i32,
            max_nodes: usize,
            max_depth: usize,
            timeout_seconds: f64,
            budget_seconds: f64,
            error: *mut c_char,
            error_len: usize,
        ) -> *mut c_char;
        fn gc_ax_free(text: *mut c_char);
        fn gc_ax_manual_accessibility(pid: i32) -> i32;
        fn gc_ax_set_manual_accessibility(pid: i32, enabled: i32) -> i32;
    }

    pub fn manual_accessibility(pid: i32) -> Option<bool> {
        // SAFETY: the function takes a process ID by value and returns a status code.
        match unsafe { gc_ax_manual_accessibility(pid) } {
            1 => Some(true),
            0 => Some(false),
            _ => None,
        }
    }

    pub fn set_manual_accessibility(pid: i32, enabled: bool) -> bool {
        // SAFETY: the function takes a process ID by value and returns a status code.
        unsafe { gc_ax_set_manual_accessibility(pid, enabled.into()) == 1 }
    }

    pub fn trusted() -> bool {
        // SAFETY: the function takes no arguments and returns a status code.
        unsafe { gc_ax_trusted() == 1 }
    }

    pub fn request() -> bool {
        // SAFETY: the function takes no arguments and returns a status code.
        unsafe { gc_ax_request() == 1 }
    }

    pub fn running_app_pid(bundle_id: &str) -> Option<i32> {
        let bundle_id = CString::new(bundle_id).ok()?;
        // SAFETY: `bundle_id` is a NUL-terminated string that outlives the call.
        match unsafe { gc_running_app_pid(bundle_id.as_ptr()) } {
            0 => None,
            pid => Some(pid),
        }
    }

    pub fn app_version(pid: i32) -> String {
        let mut version = [0 as c_char; 64];
        // SAFETY: `version` is a live, writable buffer of `version.len()` bytes.
        unsafe { gc_app_version(pid, version.as_mut_ptr(), version.len()) };
        // SAFETY: `version` starts zeroed, and the native side writes into it only
        // with strlcpy and `version.len()`, which always ends the text with a NUL
        // inside the buffer.
        unsafe { CStr::from_ptr(version.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn window_tree(pid: i32, limits: TreeLimits) -> Result<String, String> {
        let mut error = [0 as c_char; 256];
        // SAFETY: `error` is a live, writable buffer of `error.len()` bytes. The
        // other arguments are passed by value.
        let text = unsafe {
            gc_ax_windows(
                pid,
                limits.max_nodes,
                limits.max_depth,
                limits.timeout_seconds,
                limits.budget_seconds,
                error.as_mut_ptr(),
                error.len(),
            )
        };
        if text.is_null() {
            // SAFETY: `error` starts zeroed, and the native side writes into it only
            // with strlcpy and `error.len()`, which always ends the text with a NUL
            // inside the buffer.
            let message = unsafe { CStr::from_ptr(error.as_ptr()) };
            return Err(message.to_string_lossy().into_owned());
        }
        // SAFETY: `text` is not NULL, checked above. It is a NUL-terminated string
        // from `strdup` in the native side, and it is freed only below.
        let owned = unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: `text` came from gc_ax_windows, is freed only here, and is not used
        // after.
        unsafe { gc_ax_free(text) };
        Ok(owned)
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::TreeLimits;

    pub fn trusted() -> bool {
        false
    }

    pub fn request() -> bool {
        false
    }

    pub fn running_app_pid(_bundle_id: &str) -> Option<i32> {
        None
    }

    pub fn app_version(_pid: i32) -> String {
        String::new()
    }

    pub fn manual_accessibility(_pid: i32) -> Option<bool> {
        None
    }

    pub fn set_manual_accessibility(_pid: i32, _enabled: bool) -> bool {
        false
    }

    pub fn window_tree(_pid: i32, _limits: TreeLimits) -> Result<String, String> {
        Err("reading other apps isn't supported on this platform yet".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_one_element_per_line() {
        let nodes = parse_tree(
            "0\tAXWindow\tAXStandardWindow\tzm.meeting.window.main\tZoom Meeting\t\t\n\
             1\tAXTabGroup\t\t\t\tAva Stone, Video off\t\n",
        );

        assert_eq!(
            nodes,
            vec![
                AxNode {
                    depth: 0,
                    role: "AXWindow".into(),
                    subrole: "AXStandardWindow".into(),
                    identifier: "zm.meeting.window.main".into(),
                    title: "Zoom Meeting".into(),
                    ..AxNode::default()
                },
                AxNode {
                    depth: 1,
                    role: "AXTabGroup".into(),
                    description: "Ava Stone, Video off".into(),
                    ..AxNode::default()
                },
            ]
        );
    }

    #[test]
    fn reads_the_html_id_and_classes_of_web_content() {
        let nodes = parse_tree(
            "3\tAXCell\t\t\tView Ava's profile\tView Ava's profile\t\thuddle-grid-gridcell-self_U01ABCDEFG\tp-huddle_peer_tile  extra\n",
        );

        assert_eq!(
            nodes[0].dom_identifier,
            "huddle-grid-gridcell-self_U01ABCDEFG"
        );
        assert_eq!(nodes[0].dom_classes, ["p-huddle_peer_tile", "extra"]);
        assert!(nodes[0].has_class("p-huddle_peer_tile"));
        assert!(!nodes[0].has_class("p-huddle"));
    }

    #[test]
    fn skips_lines_without_a_depth() {
        assert!(parse_tree("AXWindow\t\t\n\n").is_empty());
    }

    #[test]
    fn finds_no_app_for_an_unknown_bundle() {
        assert_eq!(running_app_pid("com.example.not-installed"), None);
    }

    #[test]
    fn reads_accessibility_trust_without_prompting() {
        let _ = accessibility_trusted();
    }
}
