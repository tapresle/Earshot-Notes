use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::Serialize;

use crate::chat::citations;
use crate::marks::is_marked;
use crate::store::{ChatMessage, ChatRole, Citation, ExportMeeting};

const MAX_SLUG_CHARS: usize = 60;

pub fn render_meeting(meeting: &ExportMeeting, tz: &TimeZone) -> String {
    let m = &meeting.meeting;
    let mut out = String::new();

    out.push_str("---\n");
    out.push_str(&format!("title: \"{}\"\n", yaml_escape(&m.title)));
    out.push_str(&format!(
        "date: {}\n",
        local(m.started_at.unwrap_or(m.created_at), tz).strftime("%Y-%m-%dT%H:%M:%S%:z")
    ));
    if let (Some(start), Some(end)) = (m.started_at, m.ended_at) {
        out.push_str(&format!("duration: {}\n", duration(end - start)));
    }
    out.push_str("---\n\n");
    out.push_str(&format!("# {}\n\n", m.title));

    out.push_str("## Summary\n\n");
    match &meeting.summary {
        Some(summary) => {
            if !summary.is_final {
                out.push_str(&format!(
                    "_Partial summary, up to {} into the meeting._\n\n",
                    clock(summary.upto_ms)
                ));
            }
            out.push_str(&demote_headings(summary.body_markdown.trim()));
            out.push_str("\n\n");
        }
        None => out.push_str("_No summary yet._\n\n"),
    }

    out.push_str("## My notes\n\n");
    match meeting.notes_markdown.trim() {
        "" => out.push_str("_No notes._\n\n"),
        notes => {
            out.push_str(&demote_headings(notes));
            out.push_str("\n\n");
        }
    }

    out.push_str("## Chat\n\n");
    if meeting.chat.is_empty() {
        out.push_str("_No chat._\n\n");
    }
    for message in &meeting.chat {
        out.push_str(&chat_message(message));
        out.push_str("\n\n");
    }

    out.push_str("## Transcript\n\n");
    if meeting.segments.is_empty() {
        out.push_str("_No transcript._\n");
    }
    for segment in &meeting.segments {
        let text = segment.text.trim();
        let text = if is_marked(&meeting.marks, segment) {
            format!("**{text}**")
        } else {
            text.to_owned()
        };
        out.push_str(&format!(
            "**{}** [{}] {text}\n",
            segment.speaker_label(),
            clock(segment.start_ms),
        ));
    }
    out
}

fn chat_message(message: &ChatMessage) -> String {
    match message.role {
        ChatRole::User => format!(
            "**You:** {}",
            message
                .body_markdown
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        ),
        ChatRole::Assistant => {
            let answer = citations::rewrite(message.body_markdown.trim(), |label| {
                message
                    .sources
                    .iter()
                    .find(|c| c.label() == label)
                    .map(|c| match c {
                        Citation::Transcript { start_ms, .. } => clock(*start_ms),
                        Citation::Notes { .. } => "My notes".to_owned(),
                    })
            });
            demote_headings(&answer)
        }
    }
}

pub fn file_name(meeting: &ExportMeeting, tz: &TimeZone) -> String {
    let m = &meeting.meeting;
    format!(
        "{}-{}.md",
        local(m.started_at.unwrap_or(m.created_at), tz).strftime("%Y-%m-%d"),
        slug(&m.title)
    )
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFailure {
    pub title: String,
    pub message: String,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    pub written: Vec<String>,
    pub failed: Vec<ExportFailure>,
}

pub fn write_meetings(meetings: &[ExportMeeting], dir: &Path, tz: &TimeZone) -> ExportReport {
    let mut report = ExportReport::default();
    for meeting in meetings {
        let result = write_new(
            &dir.join(file_name(meeting, tz)),
            &render_meeting(meeting, tz),
        );
        match result {
            Ok(path) => report.written.push(path.to_string_lossy().into_owned()),
            Err(error) => report.failed.push(ExportFailure {
                title: meeting.meeting.title.clone(),
                message: error.to_string(),
            }),
        }
    }
    report
}

pub fn write_meeting(meeting: &ExportMeeting, path: &Path, tz: &TimeZone) -> io::Result<()> {
    std::fs::write(path, render_meeting(meeting, tz))
}

fn write_new(path: &Path, contents: &str) -> io::Result<PathBuf> {
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let candidates = std::iter::once(path.to_path_buf())
        .chain((2..).map(|n| path.with_file_name(format!("{stem}-{n}.md"))));
    for candidate in candidates.take(1000) {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                file.write_all(contents.as_bytes())?;
                return Ok(candidate);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("too many files with the same name"))
}

pub(crate) fn local(ms: i64, tz: &TimeZone) -> jiff::ZonedDateTime {
    Timestamp::from_millisecond(ms)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(tz.clone())
}

pub(crate) fn clock(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

pub(crate) fn duration(ms: i64) -> String {
    let minutes = (ms.max(0) + 30_000) / 60_000;
    if minutes < 60 {
        format!("{minutes}m")
    } else {
        format!("{}h {:02}m", minutes / 60, minutes % 60)
    }
}

fn yaml_escape(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

fn slug(title: &str) -> String {
    let mut slug = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let mut slug: String = slug.chars().take(MAX_SLUG_CHARS).collect();
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "meeting".into()
    } else {
        slug
    }
}

fn demote_headings(markdown: &str) -> String {
    let mut in_fence = false;
    markdown
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("```") {
                in_fence = !in_fence;
            }
            let hashes = line.chars().take_while(|&c| c == '#').count();
            let is_heading =
                !in_fence && (1..=6).contains(&hashes) && line[hashes..].starts_with(' ');
            if is_heading && hashes < 6 {
                format!("#{line}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests;
