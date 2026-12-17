pub fn passages(notes: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut current: Option<(usize, usize)> = None;
    let mut offset = 0;
    for line in notes.split_inclusive('\n') {
        let (start, end) = (offset, offset + line.trim_end().len());
        offset += line.len();
        let trimmed = line.trim();
        if trimmed.is_empty() {
            push(notes, current.take(), &mut found);
        } else if is_heading(trimmed) {
            push(notes, current.take(), &mut found);
            push(notes, Some((start, end)), &mut found);
        } else if is_list_item(trimmed) {
            push(notes, current.take(), &mut found);
            current = Some((start, end));
        } else {
            current = Some(current.map_or((start, end), |(s, _)| (s, end)));
        }
    }
    push(notes, current, &mut found);
    found
}

fn push<'a>(notes: &'a str, range: Option<(usize, usize)>, found: &mut Vec<&'a str>) {
    if let Some((start, end)) = range {
        let text = notes[start..end].trim();
        if !text.is_empty() {
            found.push(text);
        }
    }
}

fn is_heading(line: &str) -> bool {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&hashes) && line[hashes..].starts_with(' ')
}

fn is_list_item(line: &str) -> bool {
    if let Some(rest) = line.strip_prefix(['-', '*', '+']) {
        return rest.starts_with(' ');
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    digits > 0
        && line[digits..]
            .strip_prefix(['.', ')'])
            .is_some_and(|rest| rest.starts_with(' '))
}

#[cfg(test)]
mod tests;
