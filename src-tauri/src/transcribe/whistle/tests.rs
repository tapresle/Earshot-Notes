use super::*;

#[test]
fn parses_speech_output() {
    let json = br#"{"text":" Hello there. ","language":"en","ttft_ms":5.9,"decode_tps":1159.7}"#;
    let t = parse_output(json).unwrap();
    assert_eq!(t.text, "Hello there.");
    assert_eq!(t.language.as_deref(), Some("en"));
}

#[test]
fn maps_empty_language_to_none() {
    let json = br#"{"text":"","language":"","ttft_ms":0.0,"decode_tps":0.0}"#;
    let t = parse_output(json).unwrap();
    assert_eq!(t.text, "");
    assert_eq!(t.language, None);
}

#[test]
fn grows_the_output_buffer_to_the_size_the_engine_needs() {
    let mut reader = hound::WavReader::open("tests/fixtures/speech-en.wav").unwrap();
    let pcm: Vec<f32> = reader
        .samples::<i16>()
        .map(|s| f32::from(s.unwrap()) / 32768.0)
        .collect();
    let mut whistle = Whistle::load(std::path::Path::new("resources/models/whistle.cact")).unwrap();

    let result = whistle.transcribe_with_capacity(&pcm, None, 16).unwrap();

    assert!(result.text.ends_with("budget report."));
}

#[test]
fn retries_with_the_size_the_engine_needs() {
    let capacity = retry_capacity("output buffer is too small: 138 bytes needed", 16).unwrap();
    assert_eq!(capacity, 138);
}

#[test]
fn refuses_output_over_the_limit() {
    let error = format!(
        "output buffer is too small: {} bytes needed",
        MAX_OUTPUT_CAPACITY + 1
    );
    assert!(matches!(
        retry_capacity(&error, 16),
        Err(WhistleError::OutputTooLarge)
    ));
}

#[test]
fn reports_a_needed_size_that_would_not_grow_the_buffer() {
    assert!(matches!(
        retry_capacity("output buffer is too small: 16 bytes needed", 16),
        Err(WhistleError::Engine(_))
    ));
}

#[test]
fn reports_other_engine_errors() {
    let result = retry_capacity(
        "no speech model loaded; pass a Whistle .cact to cactus_load",
        16,
    );
    assert!(
        matches!(result, Err(WhistleError::Engine(message)) if message.starts_with("no speech"))
    );
}

#[test]
fn rejects_truncated_output() {
    let json = br#"{"text":"The qu"#;
    assert!(matches!(
        parse_output(json),
        Err(WhistleError::InvalidOutput(_))
    ));
}
