use super::*;

const CHATML: &str = "{% for message in messages %}{{'<|im_start|>' + message['role'] + '\n' + message['content'] + '<|im_end|>' + '\n'}}{% endfor %}{% if add_generation_prompt %}{{ '<|im_start|>assistant\n' }}{% endif %}";

fn gemma4() -> String {
    std::fs::read_to_string("tests/fixtures/gemma4-chat-template.jinja").unwrap()
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("tests/fixtures/{name}-chat-template.jinja")).unwrap()
}

fn conversation() -> Vec<Message> {
    vec![
        Message::system("Summarize meetings."),
        Message::user("Notes and transcript"),
    ]
}

#[test]
fn renders_chatml() {
    let prompt = render(CHATML, &conversation(), &SpecialTokens::default()).unwrap();

    assert_eq!(
        prompt,
        "<|im_start|>system\nSummarize meetings.<|im_end|>\n<|im_start|>user\nNotes and transcript<|im_end|>\n<|im_start|>assistant\n"
    );
}

#[test]
fn renders_the_gemma_4_template() {
    let tokens = SpecialTokens {
        bos: "<bos>".into(),
        eos: "<turn|>".into(),
    };

    let prompt = render(&gemma4(), &conversation(), &tokens).unwrap();

    assert!(
        prompt.starts_with("<bos><|turn>system\nSummarize meetings."),
        "{prompt}"
    );
    assert!(
        prompt.contains("<|turn>user\nNotes and transcript<turn|>\n"),
        "{prompt}"
    );
    assert!(prompt.ends_with("<|turn>model\n"), "{prompt}");
    assert!(
        !prompt.contains("thought"),
        "thinking must stay off: {prompt}"
    );
}

#[test]
fn renders_the_qwen3_5_template_with_thinking_off() {
    let prompt = render(
        &fixture("qwen3.5"),
        &conversation(),
        &SpecialTokens::default(),
    )
    .unwrap();

    assert!(
        prompt.starts_with("<|im_start|>system\nSummarize meetings.<|im_end|>\n"),
        "{prompt}"
    );
    assert!(
        prompt.contains("<|im_start|>user\nNotes and transcript<|im_end|>\n"),
        "{prompt}"
    );
    assert!(
        prompt.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"),
        "thinking must stay off: {prompt}"
    );
}

#[test]
fn renders_the_ministral_3_template() {
    let tokens = SpecialTokens {
        bos: "<s>".into(),
        eos: "</s>".into(),
    };

    let prompt = render(&fixture("ministral3"), &conversation(), &tokens).unwrap();

    assert_eq!(
        prompt,
        "<s>[SYSTEM_PROMPT]Summarize meetings.[/SYSTEM_PROMPT][INST]Notes and transcript[/INST]"
    );
}

#[test]
fn merges_the_system_message_when_the_template_rejects_it() {
    let strict = "{% for message in messages %}{% if message['role'] == 'system' %}{{ raise_exception('System role not supported') }}{% endif %}[{{ message['role'] }}]{{ message['content'] }}{% endfor %}[assistant]";

    let prompt = render(strict, &conversation(), &SpecialTokens::default()).unwrap();

    assert_eq!(
        prompt,
        "[user]Summarize meetings.\n\nNotes and transcript[assistant]"
    );
}

#[test]
fn reports_a_broken_template() {
    let error = render("{% for %}", &conversation(), &SpecialTokens::default()).unwrap_err();

    assert!(error.to_string().contains("chat template"));
}
