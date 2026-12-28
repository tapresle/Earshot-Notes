use super::Outcome;
use super::checks::Landing;

pub fn print_markdown(outcome: &Outcome) {
    println!(
        "## {} ({})\n\n{:.1} s, {}, {} of {} specifics kept",
        outcome.title,
        outcome.fixture,
        outcome.total_seconds,
        if outcome.parts > 0 {
            format!("condensed in {} parts", outcome.parts)
        } else {
            "one pass".into()
        },
        outcome.found,
        outcome.expected,
    );
    if !outcome.missing.is_empty() {
        println!("missing: {}", outcome.missing.join(", "));
    }
    if outcome.me_as_name > 0 || outcome.doubled_you > 0 {
        println!(
            "\"Me\" as a name: {}, \"You (you)\": {}",
            outcome.me_as_name, outcome.doubled_you
        );
    }
    if !outcome.forbidden.is_empty() {
        println!("forbidden text present: {}", outcome.forbidden.join(", "));
    }
    if !outcome.invented_tickets.is_empty() {
        println!("invented tickets: {}", outcome.invented_tickets.join(", "));
    }
    if !outcome.groups_apart.is_empty() {
        println!("not under one heading: {}", outcome.groups_apart.join("; "));
    }
    if let Some(title) = &outcome.generated_title {
        print!("generated title: {title}");
        if outcome.title_missing.is_empty() {
            println!();
        } else {
            println!(" (lacks {})", outcome.title_missing.join(", "));
        }
    }
    println!("\nWhere each specific landed:\n");
    for landing in &outcome.landed {
        println!("- {}: {}", landing.specific, headings(landing));
    }
    println!("\n```markdown\n{}\n```\n", outcome.notes.trim());
}

fn headings(landing: &Landing) -> String {
    if landing.headings.is_empty() {
        return "missing".to_owned();
    }
    landing
        .headings
        .iter()
        .map(|heading| match heading.as_str() {
            "" => "(before any heading)",
            heading => heading,
        })
        .collect::<Vec<_>>()
        .join("; ")
}
