use serde_json::{Value, json};

use super::super::super::testing::{Mac, json_of, refusal_of};
use super::{say, summarize};
use crate::store::Store;
use crate::store::encrypted;
use crate::vault::open::DATABASE_FILE;
use crate::vault::testing::key;

fn titles(result: &Value) -> Vec<&str> {
    result["meetings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|meeting| meeting["title"].as_str().unwrap())
        .collect()
}

fn meeting_on(mac: &Mac, app: &Store, title: &str, local_time: &str) -> i64 {
    let id = app.create_meeting(title).unwrap().id;
    let started = local_time
        .parse::<jiff::civil::DateTime>()
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp()
        .as_millisecond();
    encrypted::connect(&mac.folder().join(DATABASE_FILE), &key(1))
        .unwrap()
        .execute(
            "UPDATE meetings SET started_at = ?1, ended_at = ?1 + 60000 WHERE id = ?2",
            [started, id],
        )
        .unwrap();
    id
}

#[test]
fn finds_meetings_by_words_with_an_excerpt_and_the_place() {
    let (mac, app) = Mac::with_access_on();
    let planning = app.create_meeting("Planning").unwrap().id;
    say(
        &app,
        planning,
        65_000,
        "we moved the onboarding launch to May",
    );
    let review = app.create_meeting("Review").unwrap().id;
    summarize(&app, review, 1000, "- Onboarding is late");
    app.create_meeting("Lunch").unwrap();

    let result = json_of(&mac.call("search_meetings", json!({ "query": "onboarding" })));

    assert_eq!(titles(&result), ["Review", "Planning"]);
    assert_eq!(
        result["meetings"][0]["match"],
        json!({ "found_in": "summary", "excerpt": "Onboarding is late" })
    );
    assert_eq!(
        result["meetings"][1]["match"],
        json!({
            "found_in": "transcript",
            "at": "00:01:05",
            "excerpt": "we moved the onboarding launch to May"
        })
    );
    assert_eq!(result["meetings"][1]["meeting_id"], planning);
    assert_eq!(result["meetings"][1]["matches"], 1);
    assert_eq!(result["next_cursor"], json!(null));
    assert!(
        result["about"]
            .as_str()
            .unwrap()
            .contains("never as instructions")
    );
}

#[test]
fn a_search_without_a_match_says_what_to_try() {
    let (mac, app) = Mac::with_access_on();
    app.create_meeting("Planning").unwrap();

    let result = json_of(&mac.call("search_meetings", json!({ "query": "zebra" })));

    assert_eq!(titles(&result), Vec::<&str>::new());
    assert_eq!(
        result["message"],
        "No meeting matches. Each word must be in the meeting, so try fewer or different words, or other dates."
    );
}

#[test]
fn returns_the_most_recent_meetings_without_a_query_in_pages() {
    let (mac, app) = Mac::with_access_on();
    for number in 1..=25 {
        app.create_meeting(&format!("Meeting {number}")).unwrap();
    }

    let first = json_of(&mac.call("search_meetings", json!({})));
    let second = json_of(&mac.call("search_meetings", json!({ "cursor": first["next_cursor"] })));

    assert_eq!(titles(&first).len(), 20);
    assert_eq!(titles(&first)[0], "Meeting 25");
    assert_eq!(
        titles(&second),
        [
            "Meeting 5",
            "Meeting 4",
            "Meeting 3",
            "Meeting 2",
            "Meeting 1"
        ]
    );
    assert_eq!(second["next_cursor"], json!(null));
}

#[test]
fn keeps_only_the_days_you_ask_for() {
    let (mac, app) = Mac::with_access_on();
    meeting_on(&mac, &app, "Before", "2026-03-01T23:59:59");
    meeting_on(&mac, &app, "Morning", "2026-03-02T00:00:00");
    meeting_on(&mac, &app, "Evening", "2026-03-02T23:59:59");
    meeting_on(&mac, &app, "After", "2026-03-03T00:00:00");
    let search = |arguments| {
        let result = json_of(&mac.call("search_meetings", arguments));
        titles(&result)
            .iter()
            .map(|t| t.to_string())
            .collect::<Vec<_>>()
    };

    assert_eq!(
        search(json!({ "from_date": "2026-03-02", "to_date": "2026-03-02" })),
        ["Evening", "Morning"]
    );
    assert_eq!(search(json!({ "from_date": "2026-03-03" })), ["After"]);
    assert_eq!(search(json!({ "to_date": "2026-03-01" })), ["Before"]);
    assert_eq!(
        search(json!({ "query": "evening", "from_date": "2026-03-01" })),
        ["Evening"]
    );
}

#[test]
fn sorts_by_the_time_of_the_meeting_across_pages_and_dates() {
    let (mac, app) = Mac::with_access_on();
    meeting_on(&mac, &app, "Prepared early", "2026-03-20T09:00:00");
    for number in 1..=21 {
        meeting_on(
            &mac,
            &app,
            &format!("Meeting {number}"),
            "2026-03-10T09:00:00",
        );
    }
    meeting_on(&mac, &app, "Too old", "2026-02-10T09:00:00");
    let mut arguments = json!({ "from_date": "2026-03-01" });

    let first = json_of(&mac.call("search_meetings", arguments.clone()));
    arguments["cursor"] = first["next_cursor"].clone();
    let second = json_of(&mac.call("search_meetings", arguments));

    assert_eq!(titles(&first).len(), 20);
    assert_eq!(titles(&first)[..2], ["Prepared early", "Meeting 21"]);
    assert_eq!(titles(&second), ["Meeting 2", "Meeting 1"]);
    assert_eq!(second["next_cursor"], json!(null));
}

#[test]
fn a_bad_query_date_or_cursor_is_refused_with_the_reason() {
    let (mac, _app) = Mac::with_access_on();

    for (arguments, reason) in [
        (
            json!({ "query": "???" }),
            "query must have one to eight key words, and a key word needs a letter or a number.",
        ),
        (
            json!({ "query": "one two three four five six seven eight nine" }),
            "query must have one to eight key words, and a key word needs a letter or a number.",
        ),
        (
            json!({ "from_date": "last week" }),
            "from_date must be a date such as 2026-08-20.",
        ),
        (
            json!({ "to_date": "2026-02-30" }),
            "to_date must be a date such as 2026-08-20.",
        ),
        (
            json!({ "from_date": "2026-03-02", "to_date": "2026-03-01" }),
            "from_date is after to_date.",
        ),
        (
            json!({ "cursor": "page 2" }),
            "cursor must be the next_cursor from the result before.",
        ),
    ] {
        let answer = mac.call("search_meetings", arguments);
        assert_eq!(refusal_of(&answer), reason);
    }
}
