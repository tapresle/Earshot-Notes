use earshot_lib::store::Source;

use super::Line;

const PROJECTS: &[&str] = &[
    "the onboarding redesign",
    "the mobile release",
    "the reporting dashboards",
    "the search rewrite",
    "the data retention work",
    "the accessibility audit",
    "the partner portal",
    "the pricing page",
];
const PEOPLE: &[&str] = &["Ana", "Theo", "Rosa", "Kenji", "Lena", "Omar"];
const DONE: &[&str] = &[
    "finished the first round of reviews",
    "merged the last of the cleanup changes",
    "got through most of the open bugs",
    "wrapped up the design pass",
    "ran the load test again",
];
const NEXT: &[&str] = &[
    "the next step is more testing",
    "we're waiting on feedback from the design team",
    "it should be ready for review next week",
    "there's nothing blocking it right now",
    "we still need to write the docs",
];

pub fn padded(meeting: &[Line], minutes: u64) -> Vec<Line> {
    let mut rng = Lcg(8);
    let lines = minutes * 10;
    let block = lines / 4;
    let mut out = Vec::new();
    let mut clock = 0;
    let status = |rng: &mut Lcg, out: &mut Vec<Line>, clock: &mut i64| {
        for _ in 0..block {
            let pick =
                |rng: &mut Lcg, list: &[&'static str]| list[rng.below(list.len() as u64) as usize];
            let (source, text) = match rng.below(3) {
                0 => (
                    Source::Me,
                    format!(
                        "okay, {}, how's {} going",
                        pick(rng, PEOPLE),
                        pick(rng, PROJECTS)
                    ),
                ),
                1 => (
                    Source::Them,
                    format!(
                        "for {}, we {} and {}",
                        pick(rng, PROJECTS),
                        pick(rng, DONE),
                        pick(rng, NEXT)
                    ),
                ),
                _ => (
                    Source::Them,
                    format!(
                        "{} here, nothing new from me on {}",
                        pick(rng, PEOPLE),
                        pick(rng, PROJECTS)
                    ),
                ),
            };
            out.push(Line {
                source,
                start_ms: *clock,
                text,
                speaker: None,
                origin: None,
            });
            *clock += 6000;
        }
    };
    let quarter = meeting.len().div_ceil(4);
    for chunk in meeting.chunks(quarter.max(1)) {
        status(&mut rng, &mut out, &mut clock);
        let base = chunk[0].start_ms;
        for line in chunk {
            out.push(Line {
                start_ms: clock + line.start_ms - base,
                ..line.clone()
            });
        }
        clock += chunk.last().map_or(0, |c| c.start_ms - base) + 6000;
    }
    out
}

struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

const FILLERS: &[&str] = &["um", "uh", "so", "like", "you know", "I mean", "yeah"];

const ASIDES: &[(Source, &str)] = &[
    (
        Source::Them,
        "sorry, can you hear me okay? my audio's been weird today",
    ),
    (Source::Me, "yeah, you're a little quiet but it's fine"),
    (
        Source::Them,
        "hang on, let me share my screen. can everyone see that",
    ),
    (Source::Me, "not yet. okay, now it's there"),
    (Source::Them, "sorry, I was on mute"),
    (Source::Me, "no worries. did everyone have a good weekend"),
    (Source::Them, "it was fine. raining the whole time though"),
    (Source::Me, "let me just pull up the ticket, one second"),
    (Source::Them, "I think someone else just joined, hi"),
    (Source::Me, "okay, I think we're good, where were we"),
];

pub fn noisier(clean: &[Line]) -> Vec<Line> {
    let mut rng = Lcg(70);
    let mut out = Vec::new();
    for (index, line) in clean.iter().enumerate() {
        if rng.below(4) == 0 {
            let (source, aside) = ASIDES[index % ASIDES.len()];
            out.push(Line {
                source,
                start_ms: line.start_ms - 1500,
                text: aside.to_owned(),
                speaker: None,
                origin: None,
            });
        }
        let mut words: Vec<String> = line.text.split_whitespace().map(str::to_owned).collect();
        if rng.below(3) == 0 {
            let filler = FILLERS[rng.below(FILLERS.len() as u64) as usize];
            words.insert(0, format!("{filler},"));
        }
        if let Some(first) = words.first_mut() {
            *first = first.to_lowercase();
        }
        for word in &mut words {
            if rng.below(6) == 0 {
                *word = word.trim_end_matches([',', '.']).to_owned();
            }
        }
        let pieces: Vec<Vec<String>> = if words.len() > 12 && rng.below(2) == 0 {
            let at = words.len() / 2;
            vec![words[..at].to_vec(), words[at..].to_vec()]
        } else {
            vec![words]
        };
        let mut offset = 0;
        for piece in pieces {
            out.push(Line {
                source: line.source,
                start_ms: line.start_ms + offset,
                text: piece.join(" "),
                speaker: line.speaker.clone(),
                origin: line.origin,
            });
            if line.source == Source::Them && rng.below(3) == 0 {
                out.push(Line {
                    source: Source::Me,
                    start_ms: line.start_ms + offset + 400,
                    text: piece[..piece.len().min(6)].join(" "),
                    speaker: None,
                    origin: line.origin,
                });
            }
            offset += 2000;
        }
    }
    out
}
