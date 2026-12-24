use super::*;

const NOTES: &str = "Intro line about Harbor Street.\n\n## Office\n- Harbor Street, $48,000\n### Parking\n- twelve spaces\n## Next steps\n- Sign the Harbor Street lease";

#[test]
fn reports_the_nearest_heading_for_each_line() {
    assert_eq!(
        landings(NOTES, "Harbor Street"),
        vec!["", "Office", "Next steps"]
    );
    assert_eq!(landings(NOTES, "twelve"), vec!["Parking"]);
    assert!(landings(NOTES, "Elm Court").is_empty());
}

#[test]
fn a_section_includes_its_subheadings_and_stops_at_the_next_peer() {
    let sections = sections(NOTES);
    let office = sections.iter().find(|s| s.heading == "Office").unwrap();

    assert!(office.text.contains("twelve spaces"));
    assert!(!office.text.contains("lease"));
}

#[test]
fn checks_a_group_against_one_heading() {
    let sections = sections(NOTES);
    let holds = |heading: Option<&str>, expect: &[&str]| {
        let group = Group {
            heading: heading.map(str::to_owned),
            expect: expect.iter().map(|e| (*e).to_owned()).collect(),
        };
        sections.iter().any(|s| s.holds(&group))
    };

    assert!(holds(None, &["48,000|48000", "twelve"]));
    assert!(!holds(None, &["48,000", "lease"]));
    assert!(holds(Some("Parking|Garage"), &["twelve"]));
    assert!(!holds(Some("Next steps"), &["twelve"]));
}

#[test]
fn finds_ticket_numbers() {
    assert_eq!(
        tickets("## WEB-1200: Parley\n- SUP-4821 and SUP-4821, not COVID-19 or x-1"),
        vec!["WEB-1200", "SUP-4821", "COVID-19"]
    );
    assert!(tickets("a 2-step fix, re-run, A-1").is_empty());
}

#[test]
fn needs_a_space_after_the_hashes() {
    assert_eq!(heading("## Budget"), Some((2, "Budget")));
    assert_eq!(heading("#hashtag"), None);
    assert_eq!(heading("plain"), None);
}

#[test]
fn a_mark_follows_its_line_through_padding_and_noise() {
    let fixture: Meeting = serde_json::from_str(include_str!(
        "../../tests/fixtures/meetings/short-meeting.json"
    ))
    .unwrap();
    let lines = fixture::prepared(&fixture.segments, 20, true);
    let segments = fixture::transcript(&lines);

    let marks = clicks(&fixture.marks, &lines, &segments, 30);

    assert_eq!(marks.len(), fixture.marks.len());
    for (mark, moment) in marks.iter().zip(&fixture.marks) {
        let covered: Vec<Option<usize>> = segments
            .iter()
            .filter(|segment| mark.covers(segment))
            .map(|segment| lines[segment.id as usize].origin)
            .collect();
        assert!(covered.contains(&Some(moment.line)), "{covered:?}");
        assert!(mark.to_ms - mark.from_ms <= 30_000);
    }
}

#[test]
fn counts_the_labels_that_the_model_wrote() {
    let outputs = ["- [IMPORTANT] One", "**[Important]** two", "important"].map(str::to_owned);

    assert_eq!(labels_in(&outputs), 2);
}
