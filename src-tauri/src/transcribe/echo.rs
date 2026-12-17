pub const WINDOW_MS: i64 = 2000;
const MIN_WORDS: usize = 3;
const MIN_COVERAGE: f32 = 0.7;

pub fn is_echo(me: &str, participants: &[&str]) -> bool {
    let mine = words(me);
    if mine.len() < MIN_WORDS {
        return false;
    }
    let theirs: Vec<String> = participants.iter().flat_map(|text| words(text)).collect();
    if theirs.is_empty() {
        return false;
    }
    let shared = common_subsequence(&mine, &theirs);
    shared as f32 >= MIN_COVERAGE * mine.len() as f32
}

const MIN_RUN_WORDS: usize = 4;
const RUN_GAP: usize = 2;

pub fn without_echo(me: &str, participants: &[&str]) -> Option<String> {
    let tokens: Vec<&str> = me.split_whitespace().collect();
    let mine: Vec<(usize, String)> = tokens
        .iter()
        .enumerate()
        .flat_map(|(t, token)| words(token).into_iter().map(move |w| (t, w)))
        .collect();
    let theirs: Vec<String> = participants.iter().flat_map(|text| words(text)).collect();
    let words_only: Vec<String> = mine.iter().map(|(_, w)| w.clone()).collect();

    let mut echoed = vec![false; mine.len()];
    let pairs = matched_pairs(&words_only, &theirs);
    let mut start = 0;
    for end in 1..=pairs.len() {
        let breaks = end == pairs.len()
            || pairs[end].0 - pairs[end - 1].0 > RUN_GAP
            || pairs[end].1 - pairs[end - 1].1 > RUN_GAP;
        if !breaks {
            continue;
        }
        let run = &pairs[start..end];
        let span = run[run.len() - 1].0 - run[0].0 + 1;
        if span >= MIN_RUN_WORDS && run.len() as f32 >= MIN_COVERAGE * span as f32 {
            echoed[run[0].0..=run[run.len() - 1].0].fill(true);
        }
        start = end;
    }
    if !echoed.contains(&true) {
        return None;
    }

    let mut keep = vec![true; tokens.len()];
    for (t, token) in tokens.iter().enumerate() {
        let mut its_words = mine.iter().zip(&echoed).filter(|((i, _), _)| *i == t);
        keep[t] = words(token).is_empty() || !its_words.all(|(_, echoed)| *echoed);
    }
    let kept: Vec<&str> = tokens
        .iter()
        .zip(&keep)
        .filter(|(_, k)| **k)
        .map(|(t, _)| *t)
        .collect();
    Some(
        kept.join(" ")
            .trim_matches(|c: char| c == ',' || c.is_whitespace())
            .to_owned(),
    )
}

fn matched_pairs(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let mut table = vec![vec![0u16; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i][j] = if a[i] == b[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut pairs) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            pairs.push((i, j));
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn common_subsequence(a: &[String], b: &[String]) -> usize {
    let mut previous = vec![0; b.len() + 1];
    let mut current = vec![0; b.len() + 1];
    for word in a {
        for (j, other) in b.iter().enumerate() {
            current[j + 1] = if word == other {
                previous[j] + 1
            } else {
                current[j].max(previous[j + 1])
            };
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

#[cfg(test)]
mod tests;
