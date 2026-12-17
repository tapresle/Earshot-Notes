use super::*;

#[test]
fn reports_why_window_details_are_unavailable() {
    let error = CommandError::from(DetailsError::NotRunning(CallApp::Slack));

    assert_eq!(error.kind, ErrorKind::Unavailable);
    assert_eq!(
        error.message,
        "Slack isn't open, so open a Slack huddle and try again"
    );
}
