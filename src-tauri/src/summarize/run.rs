use std::sync::atomic::AtomicBool;

use super::note_taker::{NoteTaker, you_for_me};
use super::prompt::{
    self, combine_messages, next_steps_messages, part_messages, summary_messages, transcript_line,
};
use crate::llm::generator::{GenerateError, Generator};
use crate::llm::template::Message;
use crate::store::TranscriptSegment;

pub fn summary_tokens(context: usize) -> usize {
    (context / 4).min(4096)
}

pub fn part_tokens(context: usize) -> usize {
    (context / 8).min(1024)
}

const MARGIN_TOKENS: usize = 64;

const NEXT_STEPS_TOKENS: usize = 512;

const NEXT_STEPS_HEADING: &str = "## Next steps";

#[derive(Debug, thiserror::Error)]
pub enum SummaryError {
    #[error("there's nothing to summarize yet: no transcript and no notes")]
    NothingToSummarize,
    #[error(transparent)]
    Generate(#[from] GenerateError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Reading { part: usize, parts: usize },
    Writing,
}

pub struct Request<'a> {
    pub title: &'a str,
    pub notes_markdown: &'a str,
    pub segments: &'a [TranscriptSegment],
    pub terms: &'a [String],
    pub instructions: &'a str,
}

pub fn summarize(
    generator: &mut dyn Generator,
    request: &Request,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Progress),
    on_text: &mut dyn FnMut(&str),
) -> Result<String, SummaryError> {
    let mut note_taker = NoteTaker::default();
    let (notes, input) = write_notes(generator, request, cancel, on_progress, &mut |text| {
        let shown = note_taker.push(text);
        if !shown.is_empty() {
            on_text(&shown);
        }
    })?;
    let rest = note_taker.finish();
    if !rest.is_empty() {
        on_text(&rest);
    }
    let section = missing_next_steps(generator, request, &notes, &input, cancel)?;
    if !section.is_empty() {
        on_text(&you_for_me(&section));
    }
    Ok(you_for_me(&format!("{notes}{section}")))
}

fn missing_next_steps(
    generator: &mut dyn Generator,
    request: &Request,
    notes: &str,
    input: &Input,
    cancel: &AtomicBool,
) -> Result<String, SummaryError> {
    if !request.instructions.contains(NEXT_STEPS_HEADING) || has_next_steps(notes) {
        return Ok(String::new());
    }
    let messages = next_steps_messages(notes, &input.text, input.condensed);
    let context = generator.context_size();
    if !fits(generator, &messages, NEXT_STEPS_TOKENS, context)? {
        return Ok(String::new());
    }
    let reply = generator.generate(&messages, NEXT_STEPS_TOKENS, cancel, &mut |_| {})?;
    let tasks = task_bullets(&reply);
    if tasks.is_empty() {
        return Ok(String::new());
    }
    let gap = match notes.len() - notes.trim_end_matches('\n').len() {
        0 => "\n\n",
        1 => "\n",
        _ => "",
    };
    Ok(format!("{gap}{NEXT_STEPS_HEADING}\n{}", tasks.join("\n")))
}

fn has_next_steps(notes: &str) -> bool {
    notes.lines().any(|line| {
        line.starts_with('#')
            && line
                .trim_start_matches('#')
                .trim()
                .eq_ignore_ascii_case("next steps")
    })
}

fn task_bullets(reply: &str) -> Vec<String> {
    reply
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            line.strip_prefix("- ").or_else(|| line.strip_prefix("* "))
        })
        .map(str::trim)
        .filter(|task| {
            let bare = task.trim_end_matches('.').to_lowercase();
            !task.is_empty() && bare != "none" && bare != "no tasks"
        })
        .map(|task| format!("- {task}"))
        .collect()
}

struct Input {
    text: String,
    condensed: bool,
}

fn write_notes(
    generator: &mut dyn Generator,
    request: &Request,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Progress),
    on_text: &mut dyn FnMut(&str),
) -> Result<(String, Input), SummaryError> {
    if request.segments.is_empty() && request.notes_markdown.trim().is_empty() {
        return Err(SummaryError::NothingToSummarize);
    }
    let context = generator.context_size();
    let (summary_room, part_room) = (summary_tokens(context), part_tokens(context));
    let lines: Vec<String> = request.segments.iter().map(transcript_line).collect();

    let transcript = lines.join("\n");
    let single = summary_messages(
        request.instructions,
        request.title,
        request.notes_markdown,
        request.terms,
        &transcript,
    );
    if fits(generator, &single, summary_room, context)? {
        on_progress(Progress::Writing);
        let notes = generator.generate(&single, summary_room, cancel, on_text)?;
        let input = Input {
            text: transcript,
            condensed: false,
        };
        return Ok((notes, input));
    }

    let overhead = generator.prompt_tokens(&part_messages(
        1,
        1,
        request.notes_markdown,
        request.terms,
        "",
    ))?;
    let budget = context
        .checked_sub(overhead + part_room + MARGIN_TOKENS)
        .filter(|b| *b > 0)
        .ok_or(GenerateError::ContextTooSmall)?;
    let mut pieces = lines;
    loop {
        let costs = pieces
            .iter()
            .map(|p| generator.count_tokens(p))
            .collect::<Result<Vec<_>, _>>()?;
        let windows = prompt::windows(&pieces, &costs, budget);
        if windows.len() >= pieces.len() && pieces.len() > 1 {
            return Err(GenerateError::ContextTooSmall.into());
        }
        let mut parts = Vec::with_capacity(windows.len());
        for (i, window) in windows.iter().enumerate() {
            on_progress(Progress::Reading {
                part: i + 1,
                parts: windows.len(),
            });
            let messages = part_messages(
                i + 1,
                windows.len(),
                request.notes_markdown,
                request.terms,
                window,
            );
            parts.push(generator.generate(&messages, part_room, cancel, &mut |_| {})?);
        }

        let combined = combine_messages(
            request.instructions,
            request.title,
            request.notes_markdown,
            request.terms,
            &parts,
        );
        if fits(generator, &combined, summary_room, context)? {
            on_progress(Progress::Writing);
            let notes = generator.generate(&combined, summary_room, cancel, on_text)?;
            let input = Input {
                text: prompt::condensed(&parts),
                condensed: true,
            };
            return Ok((notes, input));
        }
        pieces = parts;
    }
}

fn fits(
    generator: &mut dyn Generator,
    messages: &[Message],
    output: usize,
    context: usize,
) -> Result<bool, GenerateError> {
    Ok(generator.prompt_tokens(messages)? + output + MARGIN_TOKENS <= context)
}

#[cfg(test)]
mod tests;
