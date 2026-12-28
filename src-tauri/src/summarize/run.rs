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
    #[error(
        "your notes are too long for this model. Shorten them, or choose a model with a larger context, then try again"
    )]
    NotesTooLong,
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
    let lines: Vec<String> = request.segments.iter().map(transcript_line).collect();
    let transcript = lines.join("\n");
    let single = summary_messages(
        request.instructions,
        request.title,
        request.notes_markdown,
        request.terms,
        &transcript,
    );
    if let Some(notes) = write_if_it_fits(generator, &single, cancel, on_progress, on_text)? {
        let input = Input {
            text: transcript,
            condensed: false,
        };
        return Ok((notes, input));
    }

    if !fits_summary(generator, &combined_prompt(request, &[]))? {
        return Err(too_long_error(generator, request, &[])?);
    }
    let budget = part_budget(generator, request)?;
    let mut pieces = lines;
    loop {
        let parts = condense(generator, request, &pieces, budget, cancel, on_progress)?;
        let combined = combined_prompt(request, &parts);
        if let Some(notes) = write_if_it_fits(generator, &combined, cancel, on_progress, on_text)? {
            let input = Input {
                text: prompt::condensed(&parts),
                condensed: true,
            };
            return Ok((notes, input));
        }
        if pieces.len() == 1 && !is_shorter(generator, &parts, &pieces)? {
            return Err(too_long_error(generator, request, &parts)?);
        }
        pieces = parts;
    }
}

fn combined_prompt(request: &Request, parts: &[String]) -> Vec<Message> {
    combine_messages(
        request.instructions,
        request.title,
        request.notes_markdown,
        request.terms,
        parts,
    )
}

fn too_long_error(
    generator: &mut dyn Generator,
    request: &Request,
    pieces: &[String],
) -> Result<SummaryError, GenerateError> {
    let without_notes = Request {
        notes_markdown: "",
        ..*request
    };
    if fits_summary(generator, &combined_prompt(&without_notes, pieces))? {
        Ok(SummaryError::NotesTooLong)
    } else {
        Ok(GenerateError::ContextTooSmall.into())
    }
}

fn write_if_it_fits(
    generator: &mut dyn Generator,
    messages: &[Message],
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Progress),
    on_text: &mut dyn FnMut(&str),
) -> Result<Option<String>, GenerateError> {
    if !fits_summary(generator, messages)? {
        return Ok(None);
    }
    let room = summary_tokens(generator.context_size());
    on_progress(Progress::Writing);
    generator
        .generate(messages, room, cancel, on_text)
        .map(Some)
}

fn part_budget(generator: &mut dyn Generator, request: &Request) -> Result<usize, GenerateError> {
    let context = generator.context_size();
    let without_transcript = part_messages(1, 1, request.notes_markdown, request.terms, "");
    let overhead = generator.prompt_tokens(&without_transcript)?;
    context
        .checked_sub(overhead + part_tokens(context) + MARGIN_TOKENS)
        .filter(|budget| *budget > 0)
        .ok_or(GenerateError::ContextTooSmall)
}

fn condense(
    generator: &mut dyn Generator,
    request: &Request,
    pieces: &[String],
    budget: usize,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<Vec<String>, SummaryError> {
    let room = part_tokens(generator.context_size());
    let costs = token_counts(generator, pieces)?;
    let windows = prompt::windows(pieces, &costs, budget);
    if windows.len() >= pieces.len() && pieces.len() > 1 {
        return Err(too_long_error(generator, request, pieces)?);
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
        parts.push(generator.generate(&messages, room, cancel, &mut |_| {})?);
    }
    Ok(parts)
}

fn is_shorter(
    generator: &mut dyn Generator,
    parts: &[String],
    pieces: &[String],
) -> Result<bool, GenerateError> {
    let after: usize = token_counts(generator, parts)?.iter().sum();
    let before: usize = token_counts(generator, pieces)?.iter().sum();
    Ok(after < before)
}

fn token_counts(
    generator: &mut dyn Generator,
    pieces: &[String],
) -> Result<Vec<usize>, GenerateError> {
    pieces
        .iter()
        .map(|piece| generator.count_tokens(piece))
        .collect()
}

fn fits_summary(
    generator: &mut dyn Generator,
    messages: &[Message],
) -> Result<bool, GenerateError> {
    let context = generator.context_size();
    fits(generator, messages, summary_tokens(context), context)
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
