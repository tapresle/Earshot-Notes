use super::*;

fn streamed(pieces: &[&str]) -> String {
    let mut remover = LabelRemover::default();
    let mut out: String = pieces.iter().map(|piece| remover.push(piece)).collect();
    out.push_str(&remover.finish());
    out
}

#[test]
fn removes_the_label_and_the_space_after_it() {
    assert_eq!(
        without_label("- [IMPORTANT] The deadline moved.\n- Done [IMPORTANT]"),
        "- The deadline moved.\n- Done "
    );
}

#[test]
fn removes_a_label_that_arrives_in_pieces() {
    assert_eq!(
        streamed(&["- [IMP", "ORTANT", "]", " The deadline", " moved."]),
        "- The deadline moved."
    );
}

#[test]
fn keeps_brackets_and_words_that_are_not_the_label() {
    for text in [
        "[IMPORT] the file",
        "[[link]] and [IMPORTANT",
        "This is IMPORTANT.",
        "[I",
    ] {
        assert_eq!(without_label(text), text);
    }
    assert_eq!(without_label("[[IMPORTANT] x"), "[x");
}

#[test]
fn removes_the_label_in_the_other_forms_that_a_model_writes() {
    for text in [
        "- **[IMPORTANT]** The deadline moved.",
        "- **[IMPORTANT]:** The deadline moved.",
        "- **[IMPORTANT]**: The deadline moved.",
        "- [IMPORTANT]: The deadline moved.",
        "- [Important] The deadline moved.",
    ] {
        let letters: Vec<String> = text.chars().map(String::from).collect();
        let letters: Vec<&str> = letters.iter().map(String::as_str).collect();
        assert_eq!(without_label(text), "- The deadline moved.", "{text}");
        assert_eq!(streamed(&letters), "- The deadline moved.", "{text}");
    }
    assert_eq!(
        without_label("- **[IMPORTANT] The deadline** moved."),
        "- **The deadline** moved."
    );
}

#[test]
fn keeps_bold_text_and_accents() {
    for text in ["**Decision:** ship", "a * b ** c", "**", "[Impörtant] é"] {
        assert_eq!(without_label(text), text);
    }
}
