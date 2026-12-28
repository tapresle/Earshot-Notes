use std::sync::atomic::AtomicBool;

use super::citations::{cited_labels, rewrite};
use super::passages::passages;
use super::prompt::{self, NOT_COVERED, Turn, passage_source, segment_source};
use super::retrieve::{self, Doc, Selection};
use super::time_window::TimeWindow;
use super::timeframe::{meeting_timeframe, mentioned_timeframe, search_text};
use crate::llm::generator::{GenerateError, Generator};
use crate::llm::template::Message;
use crate::store::{ChatMessage, ChatRole, Citation, TranscriptSegment};
use crate::summarize::note_taker::{NoteTaker, you_for_me};

const MARGIN_TOKENS: usize = 64;

pub fn answer_tokens(context: usize) -> usize {
    (context / 4).min(1024)
}

fn history_tokens(context: usize) -> usize {
    context / 8
}

pub struct Ask<'a> {
    pub title: &'a str,
    pub notes_markdown: &'a str,
    pub segments: &'a [TranscriptSegment],
    pub terms: &'a [String],
    pub history: &'a [ChatMessage],
    pub question: &'a str,
}

#[derive(Debug, PartialEq)]
pub struct Answer {
    pub markdown: String,
    pub sources: Vec<Citation>,
}

struct Sent {
    line: String,
    citation: Citation,
}

pub fn answer(
    generator: &mut dyn Generator,
    ask: &Ask,
    cancel: &AtomicBool,
    on_text: &mut dyn FnMut(&str),
) -> Result<Answer, GenerateError> {
    let history_room = history_tokens(generator.context_size());
    let turns = recent_turns(generator, ask.history, history_room)?;
    let sent = choose_sources(generator, ask, &turns)?;
    if sent.is_empty() {
        on_text(NOT_COVERED);
        return Ok(Answer {
            markdown: NOT_COVERED.to_owned(),
            sources: Vec::new(),
        });
    }
    let reply = write_reply(generator, &build(ask, &turns, &sent), cancel, on_text)?;
    Ok(cite(&reply, &sent))
}

fn choose_sources(
    generator: &mut dyn Generator,
    ask: &Ask,
    turns: &[Turn],
) -> Result<Vec<Sent>, GenerateError> {
    let window = meeting_timeframe(ask.question)
        .map(|timeframe| TimeWindow::for_transcript(timeframe, ask.segments));
    let passages = if window.is_some() {
        Vec::new()
    } else {
        passages(ask.notes_markdown)
    };
    let candidates = Selection {
        passages: (0..passages.len()).collect(),
        segments: match &window {
            Some(window) => window.segments_inside(ask.segments),
            None => (0..ask.segments.len()).collect(),
        },
    };
    let everything = label(&passages, ask.segments, &candidates);
    let room = room_for_prompt(generator.context_size());
    if generator.prompt_tokens(&build(ask, turns, &everything))? <= room {
        return Ok(everything);
    }

    let overhead = generator.prompt_tokens(&build(ask, turns, &[]))?;
    let budget = room
        .checked_sub(overhead)
        .filter(|budget| *budget > 0)
        .ok_or(GenerateError::ContextTooSmall)?;
    let selection = with_token_costs(generator, &passages, ask.segments, |cost| match window {
        Some(window) => window.nearest_that_fit(ask.segments, budget, cost),
        None => search_meeting(ask, turns, &passages, budget, cost),
    })?;
    Ok(label(&passages, ask.segments, &selection))
}

fn room_for_prompt(context: usize) -> usize {
    context.saturating_sub(answer_tokens(context) + MARGIN_TOKENS)
}

fn with_token_costs(
    generator: &mut dyn Generator,
    passages: &[&str],
    segments: &[TranscriptSegment],
    select: impl FnOnce(&mut dyn FnMut(Doc) -> usize) -> Selection,
) -> Result<Selection, GenerateError> {
    let mut failed = None;
    let selection = select(&mut |doc| {
        let line = match doc {
            Doc::Passage(i) => passage_source("N000", passages[i]),
            Doc::Segment(i) => segment_source("S0000", &segments[i]),
        };
        generator
            .count_tokens(&line)
            .map(|tokens| tokens + 1)
            .unwrap_or_else(|error| {
                failed = Some(error);
                usize::MAX / 4
            })
    });
    match failed {
        Some(error) => Err(error),
        None => Ok(selection),
    }
}

fn search_meeting(
    ask: &Ask,
    turns: &[Turn],
    passages: &[&str],
    budget: usize,
    cost: &mut dyn FnMut(Doc) -> usize,
) -> Selection {
    let texts: Vec<&str> = ask.segments.iter().map(|s| s.text.as_str()).collect();
    let previous_question = turns.last().map(|turn| turn.question);
    let query = retrieve::question_for_search(ask.question, previous_question);
    let found = retrieve::select(&search_text(query), passages, &texts, budget, cost);
    match mentioned_timeframe(ask.question) {
        Some(timeframe) if found.is_empty() => TimeWindow::for_transcript(timeframe, ask.segments)
            .nearest_that_fit(ask.segments, budget, cost),
        _ => found,
    }
}

fn write_reply(
    generator: &mut dyn Generator,
    messages: &[Message],
    cancel: &AtomicBool,
    on_text: &mut dyn FnMut(&str),
) -> Result<String, GenerateError> {
    let answer_room = answer_tokens(generator.context_size());
    let mut note_taker = NoteTaker::default();
    let reply = generator.generate(messages, answer_room, cancel, &mut |text| {
        let shown = note_taker.push(text);
        if !shown.is_empty() {
            on_text(&shown);
        }
    })?;
    let rest = note_taker.finish();
    if !rest.is_empty() {
        on_text(&rest);
    }
    Ok(you_for_me(&reply))
}

fn cite(reply: &str, sent: &[Sent]) -> Answer {
    let find = |label: &str| sent.iter().find(|s| s.citation.label() == label);
    Answer {
        markdown: rewrite(reply.trim(), |label| find(label).map(|_| label.to_owned())),
        sources: cited_labels(reply)
            .iter()
            .filter_map(|label| find(label).map(|s| s.citation.clone()))
            .collect(),
    }
}

fn build(ask: &Ask, turns: &[Turn], sent: &[Sent]) -> Vec<Message> {
    let lines: Vec<String> = sent.iter().map(|s| s.line.clone()).collect();
    prompt::messages(ask.title, ask.terms, turns, &lines, ask.question)
}

fn label(passages: &[&str], segments: &[TranscriptSegment], chosen: &Selection) -> Vec<Sent> {
    let notes = chosen.passages.iter().enumerate().map(|(n, &i)| {
        let label = format!("N{}", n + 1);
        Sent {
            line: passage_source(&label, passages[i]),
            citation: Citation::Notes {
                label,
                text: passages[i].to_owned(),
            },
        }
    });
    let transcript = chosen.segments.iter().enumerate().map(|(n, &i)| {
        let label = format!("S{}", n + 1);
        let segment = &segments[i];
        Sent {
            line: segment_source(&label, segment),
            citation: Citation::Transcript {
                label,
                segment_id: segment.id,
                start_ms: segment.start_ms,
            },
        }
    });
    notes.chain(transcript).collect()
}

fn recent_turns<'a>(
    generator: &mut dyn Generator,
    history: &'a [ChatMessage],
    budget: usize,
) -> Result<Vec<Turn<'a>>, GenerateError> {
    let mut turns = Vec::new();
    let mut spent = 0;
    for pair in history.rchunks_exact(2) {
        let [question, answer] = pair else {
            unreachable!("chunks of two")
        };
        if question.role != ChatRole::User || answer.role != ChatRole::Assistant {
            continue;
        }
        let cost = generator.count_tokens(&question.body_markdown)?
            + generator.count_tokens(&answer.body_markdown)?;
        if spent + cost > budget {
            break;
        }
        spent += cost;
        turns.push(Turn {
            question: &question.body_markdown,
            answer: rewrite(&answer.body_markdown, |_| None),
        });
    }
    turns.reverse();
    Ok(turns)
}

#[cfg(test)]
mod tests;
