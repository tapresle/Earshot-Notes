use super::*;
use crate::llm::template::Message;

#[test]
fn keeps_a_plain_title() {
    assert_eq!(
        clean_title("Budget review").as_deref(),
        Some("Budget review")
    );
}

#[test]
fn strips_quotes() {
    assert_eq!(
        clean_title("\"Budget review\"").as_deref(),
        Some("Budget review")
    );
    assert_eq!(
        clean_title("\u{201C}Budget review\u{201D}").as_deref(),
        Some("Budget review")
    );
    assert_eq!(
        clean_title("'Budget review'").as_deref(),
        Some("Budget review")
    );
}

#[test]
fn strips_markdown_markers() {
    assert_eq!(
        clean_title("# Budget review").as_deref(),
        Some("Budget review")
    );
    assert_eq!(
        clean_title("**Budget review**").as_deref(),
        Some("Budget review")
    );
    assert_eq!(
        clean_title("- Budget review").as_deref(),
        Some("Budget review")
    );
    assert_eq!(
        clean_title("**Title:** Budget review").as_deref(),
        Some("Budget review")
    );
}

#[test]
fn strips_trailing_punctuation() {
    assert_eq!(
        clean_title("Budget review.").as_deref(),
        Some("Budget review")
    );
    assert_eq!(
        clean_title("\"Budget review\".").as_deref(),
        Some("Budget review")
    );
    assert_eq!(clean_title("Ship it!").as_deref(), Some("Ship it"));
    assert_eq!(
        clean_title("Should we ship Friday?").as_deref(),
        Some("Should we ship Friday?")
    );
}

#[test]
fn keeps_only_the_first_line() {
    assert_eq!(
        clean_title("\n\nBudget review\nThis meeting covered the budget.").as_deref(),
        Some("Budget review")
    );
}

#[test]
fn keeps_a_fifteen_word_title() {
    let reply = "Quarterly planning for the partner portal launch, the pricing page refresh, and Q1 support staffing";

    assert_eq!(clean_title(reply).as_deref(), Some(reply));
}

#[test]
fn cuts_an_overlong_reply_at_a_word() {
    let reply = "word ".repeat(40);

    let title = clean_title(&reply).unwrap();

    assert!(title.chars().count() <= MAX_TITLE_CHARS, "{title}");
    assert!(title.ends_with("word"), "{title}");
}

#[test]
fn has_nothing_for_an_empty_reply() {
    assert_eq!(clean_title(""), None);
    assert_eq!(clean_title("  \n \n"), None);
    assert_eq!(clean_title("\"\"."), None);
    assert_eq!(clean_title("Title:"), None);
}

struct Replies {
    reply: &'static str,
    prompts: Vec<String>,
}

impl Generator for Replies {
    fn context_size(&self) -> usize {
        8192
    }
    fn prompt_tokens(&mut self, _: &[Message]) -> Result<usize, GenerateError> {
        Ok(0)
    }
    fn count_tokens(&mut self, _: &str) -> Result<usize, GenerateError> {
        Ok(0)
    }
    fn generate(
        &mut self,
        messages: &[Message],
        _: usize,
        _: &AtomicBool,
        _: &mut dyn FnMut(&str),
    ) -> Result<String, GenerateError> {
        self.prompts.push(messages[1].content.clone());
        Ok(self.reply.into())
    }
}

#[test]
fn names_the_meeting_from_the_summary() {
    let mut model = Replies {
        reply: "\"Q3 budget review.\"",
        prompts: Vec::new(),
    };

    let title = suggest_title(
        &mut model,
        "## Budget\n- Cut travel",
        &AtomicBool::new(false),
    );

    assert_eq!(title.unwrap().as_deref(), Some("Q3 budget review"));
    assert!(model.prompts[0].contains("<notes>\n## Budget\n- Cut travel\n</notes>"));
}
