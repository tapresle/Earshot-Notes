use super::{ASK_FOR, RELEASE};

pub fn ask_notification(app_name: &str) -> (String, String) {
    let (heading, user) = match app_name.trim() {
        "" => ("Record this call?".to_owned(), "An app"),
        name => (format!("Record this {name} call?"), name),
    };
    (
        heading,
        format!(
            "{user} is using the microphone. Earshot Notes records only if you choose Record within {} seconds.",
            ASK_FOR.as_secs()
        ),
    )
}

pub fn ended_notification(app_name: &str) -> (String, String) {
    let (heading, user) = match app_name.trim() {
        "" => ("Stopped recording: call ended".to_owned(), "the app"),
        name => (format!("Stopped recording: {name} call ended"), name),
    };
    (
        heading,
        format!(
            "Earshot Notes stopped recording {} seconds after {user} let go of the microphone.",
            RELEASE.as_secs()
        ),
    )
}

pub fn started_notification(app_name: &str) -> (String, String) {
    let (heading, user) = match app_name.trim() {
        "" => ("Recording a call".to_owned(), "An app"),
        name => (format!("Recording {name} call"), name),
    };
    (
        heading,
        format!(
            "{user} is using the microphone. To stop recording, use the Earshot Notes menu bar icon."
        ),
    )
}
