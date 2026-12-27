use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::store::{HeldBetween, MAX_SEARCH_WORDS, SpokenBetween, search_words};

#[derive(Debug, thiserror::Error, PartialEq)]
pub(super) enum ArgumentError {
    #[error("{0} must be a date such as 2026-08-20.")]
    Date(&'static str),
    #[error("{0} must be a time such as 00:12:05.")]
    Time(&'static str),
    #[error("{0} is after {1}.")]
    Order(&'static str, &'static str),
    #[error("cursor must be the next_cursor from the result before.")]
    Cursor,
    #[error("query must have one to eight key words, and a key word needs a letter or a number.")]
    Query,
}

pub(super) fn key_words(query: Option<&str>) -> Result<&str, ArgumentError> {
    let query = query.unwrap_or_default().trim();
    let words = search_words(query).count();
    if words > MAX_SEARCH_WORDS || (words == 0 && !query.is_empty()) {
        return Err(ArgumentError::Query);
    }
    Ok(query)
}

pub(super) fn held_between(
    from_date: Option<&str>,
    to_date: Option<&str>,
    tz: &TimeZone,
) -> Result<HeldBetween, ArgumentError> {
    let from = date("from_date", from_date)?;
    let to = date("to_date", to_date)?;
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        return Err(ArgumentError::Order("from_date", "to_date"));
    }
    let start_of_day = |date: Date| {
        date.to_zoned_datetime(tz.clone())
            .map(|start| start.timestamp().as_millisecond())
    };
    Ok(HeldBetween {
        from_ms: from
            .map(start_of_day)
            .transpose()
            .map_err(|_| ArgumentError::Date("from_date"))?,
        before_ms: to
            .map(|date| date.tomorrow().and_then(start_of_day))
            .transpose()
            .map_err(|_| ArgumentError::Date("to_date"))?,
    })
}

fn date(name: &'static str, text: Option<&str>) -> Result<Option<Date>, ArgumentError> {
    text.map(|text| Date::strptime("%Y-%m-%d", text).map_err(|_| ArgumentError::Date(name)))
        .transpose()
}

pub(super) fn spoken_between(
    from_time: Option<&str>,
    to_time: Option<&str>,
) -> Result<SpokenBetween, ArgumentError> {
    let from = seconds("from_time", from_time)?;
    let to = seconds("to_time", to_time)?;
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        return Err(ArgumentError::Order("from_time", "to_time"));
    }
    Ok(SpokenBetween {
        from_ms: from.map(|seconds| seconds * 1000),
        before_ms: to.map(|seconds| (seconds + 1) * 1000),
    })
}

fn seconds(name: &'static str, text: Option<&str>) -> Result<Option<i64>, ArgumentError> {
    text.map(|text| clock_seconds(text).ok_or(ArgumentError::Time(name)))
        .transpose()
}

fn clock_seconds(text: &str) -> Option<i64> {
    let parts: Vec<u32> = text
        .split(':')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let [hours, minutes, seconds] = parts[..] else {
        return None;
    };
    (minutes < 60 && seconds < 60)
        .then(|| i64::from(hours) * 3600 + i64::from(minutes) * 60 + i64::from(seconds))
}

pub(super) fn cursor_text(sorted_by: i64, id: i64) -> String {
    format!("{sorted_by}:{id}")
}

pub(super) fn cursor(text: Option<&str>) -> Result<Option<(i64, i64)>, ArgumentError> {
    text.map(|text| {
        let (sorted_by, id) = text.split_once(':')?;
        Some((sorted_by.parse().ok()?, id.parse().ok()?))
    })
    .map(|cursor| cursor.ok_or(ArgumentError::Cursor))
    .transpose()
}

#[cfg(test)]
mod tests;
