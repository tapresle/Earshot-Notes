use crate::llm::template::Message;
use crate::store::TranscriptSegment;

pub const DEFAULT_INSTRUCTIONS: &str = "You write meeting notes after a meeting ends, from its transcript and the note-taker's rough notes. Read the whole transcript before you write anything: the notes should reflect the meeting as a whole, so that someone who missed it could act on them.

Structure:
- Group the notes by topic. Topics appear in the order each first came up. Give each topic a heading that names the specific thing discussed, such as a feature, system, customer, or ticket. Never use a generic heading like \"Discussion\" or \"Updates\".
- Each topic gets one heading, which holds everything said about it, including the details from each time the meeting came back to it.
- When the meeting refers to a ticket by its number, that ticket's heading gives the number and what the ticket is about, not the number alone. Only tickets get numbers in headings, and only the numbers said in the meeting. Tickets that get only a one-line status update go together under one heading that names the sprint or project.
- Under each heading, write bullet points. Use nested bullets for causes, details, and consequences.
- When the note-taker wrote notes, use them as the outline and priorities, and cover every point in them that the meeting discussed. For each point the meeting never discussed, write one bullet with the point exactly as the note-taker wrote it, followed by \"(not discussed)\", and add nothing else about it.
- When someone walks through a procedure, write it as numbered steps under its own topic.
- Combine points only when they say the same thing. Keep routine status updates brief.
- End with \"## Next steps\" as a bulleted list: each task, then the owner's name in parentheses, or (you) for the note-taker. Add context to a task only when the task needs it. Include plans that depend on an outcome, with their condition. Omit the section if there are no tasks.

Personal notes:
- When someone shares something about their life outside work, such as a trip to the Moon or a new pet dragon, add \"## Personal notes\" just before Next steps, with one brief bullet for each. It's the one heading that doesn't name a specific thing discussed.
- Only personal details go there, never work, tasks, or decisions. Leave out greetings and pleasantries. When no one shared anything personal, leave the section out: never write the heading alone or a section that says there's nothing.

Content:
- Keep specifics exactly: ticket and issue numbers, error codes and messages, amounts, dates, and the names of people, systems, products, customers, and settings.
- State what happened or was found, not that it was discussed. Write \"The lunar rover's battery drains overnight\", not \"Discussed an issue with the rover\".
- When something was suggested but not agreed, say so.
- Include reasons, results, rejected options, open questions, and risks when the meeting covered them.
- When a speaker corrects themselves, keep the corrected statement and drop the first one. A corrected number or code still belongs in the notes. Coming back to a topic later is not a correction: what was said each time stays, unless someone says the earlier point was wrong.";

pub const READING_RULES: &str = "- The transcript comes from speech recognition and misspells names. When the note-taker's notes or the meeting title spell a name differently from the transcript, such as \"Lindgren\" in the notes and \"Lindgrin\" in the transcript, always use the notes' spelling.
- Only state what the transcript or notes support. Never invent names, numbers, dates, or decisions.
- \"Me\" is the note-taker. \"Meeting Participants\" is everyone else on the call; use their names when the transcript gives them.
- Attribute each statement and task to whoever said or took it on. A task is yours only when a \"Me\" line takes it on; when a participant says \"I'll do it\", it's theirs.
- Write plain Markdown without backslash escapes, such as $48,000 rather than \\$48,000.
- Reply with the notes only, no preamble.";

const PART_SYSTEM: &str =
    "You condense one part of a longer meeting transcript into factual bullet points that later become detailed meeting notes.

Rules:
- Specifics come first. Keep every specific exactly: ticket and issue numbers, error codes and messages, amounts, dates, and the names of people, systems, products, customers, and settings.
- Keep every decision with its reason, problem with its cause, change made with its result, rejected option, open question, risk, how-to explanation as steps, task with its owner and any condition, and anything someone said about their own life outside work.
- When the note-taker's notes are given, cover every point in them that this part of the transcript discusses.
- Compress routine status updates, such as \"no change\" or \"ready for review next week\", to at most one short bullet per project or person, and put them last. Never let routine updates crowd out specifics.
- State what happened or was found, not that it was discussed.
- When a speaker corrects themselves, keep only the corrected statement.
- Leave out greetings and pleasantries.
- \"Me\" is the note-taker. \"Meeting Participants\" is everyone else on the call.
- Only state what the transcript supports.
- Reply with bullet points only.";

const NEXT_STEPS_SYSTEM: &str = "You list the tasks in finished meeting notes, checking each owner against the meeting.

Rules:
- List every task someone took on in the notes, as one bullet each: the task, starting with its verb, then the owner's name in parentheses, or (you) for the note-taker.
- Take each owner from the transcript: the person who said they'd do it. A task is the note-taker's only when a \"Me\" line takes it on; when a participant says \"I'll do it\", it's theirs. Use the name the transcript gives them.
- \"Me\" and \"you\" are the note-taker. \"Meeting Participants\" is everyone else on the call.
- Include plans that depend on an outcome, with their condition.
- A decision, or a status update on work already under way, is not a task.
- Only list tasks the notes state. Never invent tasks, names, dates, or numbers.
- Reply with the bullets only, no heading. When the notes have no tasks, reply with nothing.";

const TITLE_SYSTEM: &str = "You name meetings from their notes.

Rules:
- If the notes show what the meeting was for, such as a goal stated at the start, name that.
- Otherwise, name the topic the notes cover most: the heading with the most bullets under it, wherever it comes in the notes.
- Reply with that one name only, as a short phrase of at most 15 words.
- Use only what the notes say.
- No quotes, no Markdown, and no punctuation at the end.";

pub fn transcript_line(segment: &TranscriptSegment) -> String {
    let speaker = segment.speaker_label();
    let seconds = segment.start_ms.max(0) / 1000;
    let stamp = if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    };
    format!("[{stamp}] {speaker}: {}", segment.text)
}

fn terms_section(terms: &[String]) -> String {
    if terms.is_empty() {
        return String::new();
    }
    format!(
        "Spell these names and terms exactly as written here, including when the transcript spells them differently: {}.\n\n",
        terms.join(", ")
    )
}

fn notes_section(notes_markdown: &str) -> String {
    let notes = notes_markdown.trim();
    if notes.is_empty() {
        "The note-taker didn't write any notes. Choose the outline from the transcript.".into()
    } else {
        format!("The note-taker's notes:\n<notes>\n{notes}\n</notes>")
    }
}

fn notes_system(instructions: &str) -> Message {
    Message::system(format!("{}\n{READING_RULES}", instructions.trim()))
}

pub fn summary_messages(
    instructions: &str,
    title: &str,
    notes_markdown: &str,
    terms: &[String],
    transcript: &str,
) -> Vec<Message> {
    vec![
        notes_system(instructions),
        Message::user(format!(
            "Meeting: {title}\n\n{}{}\n\nTranscript:\n<transcript>\n{transcript}\n</transcript>",
            terms_section(terms),
            notes_section(notes_markdown)
        )),
    ]
}

pub fn part_messages(
    part: usize,
    parts: usize,
    notes_markdown: &str,
    terms: &[String],
    transcript: &str,
) -> Vec<Message> {
    let notes = notes_markdown.trim();
    let notes = if notes.is_empty() {
        String::new()
    } else {
        format!("The note-taker's notes, which mark what matters:\n<notes>\n{notes}\n</notes>\n\n")
    };
    vec![
        Message::system(PART_SYSTEM),
        Message::user(format!(
            "{}{notes}Part {part} of {parts} of the transcript:\n<transcript>\n{transcript}\n</transcript>",
            terms_section(terms)
        )),
    ]
}

pub fn combine_messages(
    instructions: &str,
    title: &str,
    notes_markdown: &str,
    terms: &[String],
    parts: &[String],
) -> Vec<Message> {
    let condensed = condensed(parts);
    vec![
        notes_system(instructions),
        Message::user(format!(
            "Meeting: {title}\n\n{}{}\n\nThe transcript was long, so here it is condensed in order:\n<transcript>\n{condensed}\n</transcript>",
            terms_section(terms),
            notes_section(notes_markdown)
        )),
    ]
}

pub fn condensed(parts: &[String]) -> String {
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| format!("Part {}:\n{}", i + 1, part.trim()))
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn next_steps_messages(
    summary_markdown: &str,
    transcript: &str,
    was_condensed: bool,
) -> Vec<Message> {
    let label = if was_condensed {
        "The transcript was long, so here it is condensed in order:"
    } else {
        "Transcript:"
    };
    vec![
        Message::system(NEXT_STEPS_SYSTEM),
        Message::user(format!(
            "Meeting notes:\n<notes>\n{}\n</notes>\n\n{label}\n<transcript>\n{}\n</transcript>",
            summary_markdown.trim(),
            transcript.trim()
        )),
    ]
}

pub fn title_messages(summary_markdown: &str) -> Vec<Message> {
    vec![
        Message::system(TITLE_SYSTEM),
        Message::user(format!(
            "Meeting notes:\n<notes>\n{}\n</notes>",
            summary_markdown.trim()
        )),
    ]
}

pub fn windows(lines: &[String], costs: &[usize], budget: usize) -> Vec<String> {
    let mut windows = Vec::new();
    let mut current = String::new();
    let mut used = 0;
    for (line, cost) in lines.iter().zip(costs) {
        let cost = cost + 1;
        if used + cost > budget && !current.is_empty() {
            windows.push(std::mem::take(&mut current));
            used = 0;
        }
        if !current.is_empty() {
            current.push('\n');
        }
        current.push_str(line);
        used += cost;
    }
    if !current.is_empty() {
        windows.push(current);
    }
    windows
}

#[cfg(test)]
mod tests;
