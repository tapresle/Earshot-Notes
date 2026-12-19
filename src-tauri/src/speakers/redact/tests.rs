use super::*;
use crate::speakers::zoom::tests::node;

fn tree() -> Vec<AxNode> {
    vec![
        AxNode {
            title: "Quarterly planning with Ava".into(),
            subrole: "AXStandardWindow".into(),
            ..node(0, "AXWindow", "zm.meeting.window.main", "")
        },
        node(
            1,
            "AXTabGroup",
            "",
            "Ava Stone, Computer audio unmuted, Video off, active speaker",
        ),
        node(
            1,
            "AXTabGroup",
            "",
            "Stone, Ben, Computer audio muted, Video on",
        ),
        node(1, "AXOutline", "", "Participants list"),
        node(2, "AXRow", "", "Ava Stone (Host)"),
        node(2, "AXRow", "", "Dee Lam (Host, me)"),
        node(1, "AXStaticText", "", "Viewing Ava Stone's screen"),
        AxNode {
            value: "Can you see my slides?".into(),
            ..node(1, "AXTextArea", "", "")
        },
        node(1, "AXButton", "", "Mute my audio"),
    ]
}

#[test]
fn keeps_the_structure_and_known_phrases() {
    let text = redact(&tree(), "Zoom", "7.1.9");

    assert_eq!(
        text,
        "Zoom 7.1.9\n\
             AXWindow /AXStandardWindow #zm.meeting.window.main title=\"Text 1\"\n  \
             AXTabGroup description=\"Text 2, Computer audio unmuted, Video off, active speaker\"\n  \
             AXTabGroup description=\"Text 3, Text 4, Computer audio muted, Video on\"\n  \
             AXOutline description=\"Participants list\"\n    \
             AXRow description=\"Text 2 (Host)\"\n    \
             AXRow description=\"Text 5 (Host, me)\"\n  \
             AXStaticText description=\"Viewing Text 2's screen\"\n  \
             AXTextArea value=\"Text 6\"\n  \
             AXButton description=\"Mute my audio\"\n"
    );
}

#[test]
fn leaves_no_names_topic_or_chat() {
    let text = redact(&tree(), "Zoom", "7.1.9");

    for private in ["Ava", "Stone", "Ben", "Dee", "Lam", "Quarterly", "slides"] {
        assert!(!text.contains(private), "{private} in {text}");
    }
}

#[test]
fn splits_only_on_commas_outside_parentheses() {
    assert_eq!(
        parts("Dee Lam (Host, me), Video on"),
        vec!["Dee Lam (Host, me)", "Video on"]
    );
    assert_eq!(parts(""), vec![""]);
}

fn slack_tree() -> Vec<AxNode> {
    use crate::speakers::slack::tests::el;
    vec![
        el(0, "AXWindow", "", "", ""),
        el(
            1,
            "AXGroup",
            "",
            "p-view_contents p-view_contents--huddle",
            "",
        ),
        el(
            2,
            "AXCell",
            "huddle-grid-gridcell-self_U01AAAAAAA",
            "p-huddle_peer_tile",
            "View Dee Lam's profile",
        ),
        el(
            2,
            "AXCell",
            "huddle-grid-gridcell-U02BBBBBBB",
            "p-huddle_peer_tile",
            "View Ava Stone’s profile",
        ),
        el(
            3,
            "AXGroup",
            "",
            "p-huddle_peer_tile__overlay--active_speaker",
            "",
        ),
        el(2, "AXGroup", "channel-C0123ABCDE", "", ""),
        el(2, "AXButton", "", "", "Mute microphone"),
    ]
}

#[test]
fn keeps_the_html_classes_and_hides_slack_ids() {
    let text = redact(&slack_tree(), "Slack", "4.53.292");

    assert_eq!(
        text,
        "Slack 4.53.292\n\
             AXWindow\n  \
             AXGroup class=\"p-view_contents p-view_contents--huddle\"\n    \
             AXCell id=\"huddle-grid-gridcell-self_ID1\" class=\"p-huddle_peer_tile\" description=\"View Text 1's profile\"\n    \
             AXCell id=\"huddle-grid-gridcell-ID2\" class=\"p-huddle_peer_tile\" description=\"View Text 2’s profile\"\n      \
             AXGroup class=\"p-huddle_peer_tile__overlay--active_speaker\"\n    \
             AXGroup id=\"channel-ID3\"\n    \
             AXButton description=\"Mute microphone\"\n"
    );
}

#[test]
fn says_when_the_version_is_unknown() {
    assert_eq!(redact(&[], "Zoom", ""), "Zoom (version unknown)\n");
}

fn one_slack_node(id: &str, classes: &str) -> AxNode {
    crate::speakers::slack::tests::el(0, "AXGroup", id, classes, "")
}

#[test]
fn hides_slack_ids_in_html_classes() {
    let text = redact(
        &[one_slack_node("", "p-member_U0123ABCD")],
        "Slack",
        "4.53.292",
    );

    assert_eq!(text, "Slack 4.53.292\nAXGroup class=\"p-member_ID1\"\n");
}

#[test]
fn gives_an_id_one_number_in_html_ids_and_classes() {
    let text = redact(
        &[one_slack_node(
            "huddle-grid-gridcell-U0123ABCD",
            "p-member_U0123ABCD p-member_U0456EFGH",
        )],
        "Slack",
        "4.53.292",
    );

    assert_eq!(
        text,
        "Slack 4.53.292\n\
         AXGroup id=\"huddle-grid-gridcell-ID1\" class=\"p-member_ID1 p-member_ID2\"\n"
    );
}

#[test]
fn keeps_html_classes_that_hold_no_ids() {
    let text = redact(
        &[one_slack_node("", "c-avatar p-huddle_sidebar")],
        "Slack",
        "4.53.292",
    );

    assert_eq!(
        text,
        "Slack 4.53.292\nAXGroup class=\"c-avatar p-huddle_sidebar\"\n"
    );
}

#[test]
fn hides_slack_ids_in_the_accessibility_identifier() {
    let text = redact(
        &[node(0, "AXGroup", "member_U0123ABCD", "")],
        "Slack",
        "4.53.292",
    );

    assert_eq!(text, "Slack 4.53.292\nAXGroup #member_ID1\n");
}

#[test]
fn keeps_an_accessibility_identifier_that_holds_no_ids() {
    let text = redact(
        &[node(0, "AXWindow", "zm.meeting.window.main", "")],
        "Zoom",
        "7.1.9",
    );

    assert_eq!(text, "Zoom 7.1.9\nAXWindow #zm.meeting.window.main\n");
}
