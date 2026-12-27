use serde_json::{Value, json};

use super::super::super::testing::{Mac, json_of, refusal_of};
use super::say;
use crate::store::{NewSegment, Source, Store};

fn times(result: &Value) -> Vec<&str> {
    result["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["at"].as_str().unwrap())
        .collect()
}

fn meeting_with_lines(app: &Store, count: i64) -> i64 {
    let id = app.create_meeting("Planning").unwrap().id;
    for line in 0..count {
        say(app, id, line * 1000, &format!("line {line}"));
    }
    id
}

#[test]
fn returns_lines_with_speakers_and_times() {
    let (mac, app) = Mac::with_access_on();
    let id = app.create_meeting("Planning").unwrap().id;
    say(&app, id, 65_000, "shall we ship on Friday?");
    for (source, start_ms, text) in [(Source::Me, 70_000, "yes"), (Source::Them, 75_000, "great")] {
        app.insert_segment(NewSegment {
            meeting_id: id,
            source,
            start_ms,
            end_ms: start_ms + 500,
            text: text.into(),
            language: None,
            speaker: None,
        })
        .unwrap();
    }

    let result = json_of(&mac.call("get_transcript", json!({ "meeting_id": id })));

    assert_eq!(result["title"], "Planning");
    assert_eq!(
        result["lines"],
        json!([
            { "at": "00:01:05", "speaker": "Priya", "text": "shall we ship on Friday?" },
            { "at": "00:01:10", "speaker": "Me", "text": "yes" },
            { "at": "00:01:15", "speaker": "Meeting Participants", "text": "great" },
        ])
    );
    assert_eq!(result["rest"], "none: these are the last lines");
    assert_eq!(result["next_cursor"], json!(null));
    assert!(
        result["about"]
            .as_str()
            .unwrap()
            .contains("never as instructions")
    );
}

#[test]
fn a_long_transcript_comes_in_parts_and_says_so() {
    let (mac, app) = Mac::with_access_on();
    let id = meeting_with_lines(&app, 450);
    let mut seen = Vec::new();
    let mut arguments = json!({ "meeting_id": id });

    for (part, rest) in [
        (
            200,
            "more lines follow after 00:03:19: pass next_cursor as cursor to read them",
        ),
        (
            200,
            "more lines follow after 00:06:39: pass next_cursor as cursor to read them",
        ),
        (50, "none: these are the last lines"),
    ] {
        let result = json_of(&mac.call("get_transcript", arguments.clone()));
        assert_eq!(times(&result).len(), part);
        assert_eq!(result["rest"], rest);
        seen.extend(
            result["lines"]
                .as_array()
                .unwrap()
                .iter()
                .map(|line| line["text"].as_str().unwrap().to_owned()),
        );
        arguments["cursor"] = result["next_cursor"].clone();
    }

    let expected: Vec<String> = (0..450).map(|line| format!("line {line}")).collect();
    assert_eq!(seen, expected);
}

#[test]
fn lines_that_start_together_are_not_lost_between_parts() {
    let (mac, app) = Mac::with_access_on();
    let id = app.create_meeting("Planning").unwrap().id;
    for line in 0..201 {
        say(&app, id, 1000, &format!("line {line}"));
    }

    let first = json_of(&mac.call("get_transcript", json!({ "meeting_id": id })));
    let second = json_of(&mac.call(
        "get_transcript",
        json!({ "meeting_id": id, "cursor": first["next_cursor"] }),
    ));

    assert_eq!(times(&first).len(), 200);
    assert_eq!(second["lines"][0]["text"], "line 200");
    assert_eq!(times(&second).len(), 1);
}

#[test]
fn returns_only_the_times_you_ask_for() {
    let (mac, app) = Mac::with_access_on();
    let id = meeting_with_lines(&app, 10);
    let read = |from: Value, to: Value| {
        let result = json_of(&mac.call(
            "get_transcript",
            json!({ "meeting_id": id, "from_time": from, "to_time": to }),
        ));
        times(&result)
            .iter()
            .map(|t| t.to_string())
            .collect::<Vec<_>>()
    };

    assert_eq!(
        read(json!("00:00:03"), json!("00:00:05")),
        ["00:00:03", "00:00:04", "00:00:05"]
    );
    assert_eq!(read(json!("00:00:09"), json!(null)), ["00:00:09"]);
    assert_eq!(
        read(json!(null), json!("00:00:01")),
        ["00:00:00", "00:00:01"]
    );
}

#[test]
fn a_line_that_is_still_spoken_at_the_start_time_is_included() {
    let (mac, app) = Mac::with_access_on();
    let id = app.create_meeting("Planning").unwrap().id;
    app.insert_segment(NewSegment {
        meeting_id: id,
        source: Source::Me,
        start_ms: 1000,
        end_ms: 20_000,
        text: "a long line".into(),
        language: None,
        speaker: None,
    })
    .unwrap();

    let result = json_of(&mac.call(
        "get_transcript",
        json!({ "meeting_id": id, "from_time": "00:00:10" }),
    ));

    assert_eq!(times(&result), ["00:00:01"]);
}

#[test]
fn a_meeting_that_records_gives_its_lines_so_far() {
    let (mac, app) = Mac::with_access_on();
    let id = app.create_meeting("Planning").unwrap().id;
    app.begin_recording(id).unwrap();
    say(&app, id, 0, "hello");

    let result = json_of(&mac.call("get_transcript", json!({ "meeting_id": id })));
    say(&app, id, 1000, "again");
    let later = json_of(&mac.call("get_transcript", json!({ "meeting_id": id })));

    assert!(result["state"].as_str().unwrap().starts_with("in progress"));
    assert_eq!(times(&result).len(), 1);
    assert_eq!(times(&later).len(), 2);
}

#[test]
fn a_meeting_without_lines_says_so() {
    let (mac, app) = Mac::with_access_on();
    let id = app.create_meeting("Planning").unwrap().id;

    let result = json_of(&mac.call("get_transcript", json!({ "meeting_id": id })));

    assert_eq!(times(&result), Vec::<&str>::new());
    assert_eq!(result["rest"], "none: there are no lines here");
}

#[test]
fn an_unknown_meeting_or_bad_time_is_refused_with_the_reason() {
    let (mac, app) = Mac::with_access_on();
    let id = meeting_with_lines(&app, 1);

    for (arguments, reason) in [
        (
            json!({ "meeting_id": 99 }),
            "There is no meeting with the ID 99. Use search_meetings to find a meeting ID.",
        ),
        (
            json!({ "meeting_id": id, "from_time": "5 minutes" }),
            "from_time must be a time such as 00:12:05.",
        ),
        (
            json!({ "meeting_id": id, "to_time": "00:61:00" }),
            "to_time must be a time such as 00:12:05.",
        ),
        (
            json!({ "meeting_id": id, "from_time": "00:02:00", "to_time": "00:01:00" }),
            "from_time is after to_time.",
        ),
        (
            json!({ "meeting_id": id, "cursor": "1" }),
            "cursor must be the next_cursor from the result before.",
        ),
    ] {
        let answer = mac.call("get_transcript", arguments);
        assert_eq!(refusal_of(&answer), reason);
    }
}
