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
