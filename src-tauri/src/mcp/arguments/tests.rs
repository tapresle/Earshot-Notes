use super::*;

#[test]
fn a_day_follows_the_clocks_of_its_time_zone() {
    let new_york = TimeZone::get("America/New_York").unwrap();

    let short_day = held_between(Some("2026-03-08"), Some("2026-03-08"), &new_york).unwrap();

    let hours = (short_day.before_ms.unwrap() - short_day.from_ms.unwrap()) / 3_600_000;
    assert_eq!(hours, 23);
}

#[test]
fn reads_only_whole_clock_times() {
    assert_eq!(clock_seconds("01:02:03"), Some(3723));
    for text in [
        "", "5", "02:03", "1:2:3:4", "00:60:00", "00:00:60", "-1:00:00", "a:b:c",
    ] {
        assert_eq!(clock_seconds(text), None, "{text}");
    }
}

#[test]
fn a_cursor_reads_back_as_it_was_written() {
    assert_eq!(cursor(Some(&cursor_text(1_700, 4))), Ok(Some((1_700, 4))));
    assert_eq!(cursor(None), Ok(None));
    for text in ["", "4", "a:b", "1:2:3"] {
        assert_eq!(cursor(Some(text)), Err(ArgumentError::Cursor), "{text}");
    }
}
