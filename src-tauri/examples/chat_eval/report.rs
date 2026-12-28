use super::Outcome;

pub fn print_markdown(outcome: &Outcome) {
    println!("## {} ({})\n", outcome.question, outcome.fixture);
    if outcome.answerable {
        println!(
            "{} of {} facts found, {} of {} citations right",
            outcome.found, outcome.expected, outcome.cited_right, outcome.cited
        );
    } else {
        println!(
            "can't be answered: {}",
            if outcome.refused {
                "refused"
            } else {
                "answered anyway"
            }
        );
    }
    if outcome.wrong_refusal() {
        println!("refused a question the meeting answers");
    }
    if !outcome.missing.is_empty() {
        println!("missing: {}", outcome.missing.join(", "));
    }
    if !outcome.forbidden.is_empty() {
        println!("forbidden text present: {}", outcome.forbidden.join(", "));
    }
    if !outcome.cited_wrong.is_empty() {
        println!("wrong citations: {}", outcome.cited_wrong.join("; "));
    }
    println!(
        "{} of {} sources sent, {:.1} s\n\n```markdown\n{}\n```\n",
        outcome.sources_sent,
        outcome.sources_total,
        outcome.total_seconds,
        outcome.answer.trim()
    );
}

pub fn print_total(outcomes: &[Outcome]) {
    let answerable: Vec<&Outcome> = outcomes.iter().filter(|o| o.answerable).collect();
    let unanswerable = outcomes.len() - answerable.len();
    println!(
        "## Total\n\n{} of {} facts found\n{} of {} citations right\n{} of {} answerable questions with a right citation\n{} of {} questions the meeting can't answer refused\n{} answerable questions refused",
        answerable.iter().map(|o| o.found).sum::<usize>(),
        answerable.iter().map(|o| o.expected).sum::<usize>(),
        outcomes.iter().map(|o| o.cited_right).sum::<usize>(),
        outcomes.iter().map(|o| o.cited).sum::<usize>(),
        answerable.iter().filter(|o| o.cited_right > 0).count(),
        answerable.len(),
        outcomes.iter().filter(|o| o.correct_refusal()).count(),
        unanswerable,
        outcomes.iter().filter(|o| o.wrong_refusal()).count(),
    );
}
