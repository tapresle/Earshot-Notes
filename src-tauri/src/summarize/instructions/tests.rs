use super::*;

#[test]
fn follows_the_default_until_you_save_your_own() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(custom(&store).unwrap(), None);
    assert_eq!(in_use(&store).unwrap(), DEFAULT_INSTRUCTIONS);

    let saved = save(&store, Some("  List decisions only.\n")).unwrap();

    assert_eq!(saved.as_deref(), Some("List decisions only."));
    assert_eq!(in_use(&store).unwrap(), "List decisions only.");
}

#[test]
fn keeps_your_instructions_whatever_the_default_becomes() {
    let store = Store::open_in_memory().unwrap();
    store
        .set_setting(
            SUMMARY_INSTRUCTIONS,
            Some("Instructions saved by an older version."),
        )
        .unwrap();

    assert_eq!(
        in_use(&store).unwrap(),
        "Instructions saved by an older version."
    );
}

#[test]
fn resetting_goes_back_to_the_default() {
    let store = Store::open_in_memory().unwrap();
    save(&store, Some("List decisions only.")).unwrap();

    assert_eq!(save(&store, None).unwrap(), None);

    assert_eq!(store.setting(SUMMARY_INSTRUCTIONS).unwrap(), None);
    assert_eq!(in_use(&store).unwrap(), DEFAULT_INSTRUCTIONS);
}

#[test]
fn stores_nothing_for_empty_text_or_the_default() {
    let store = Store::open_in_memory().unwrap();
    let default_with_spaces = format!("\n{DEFAULT_INSTRUCTIONS}  \n");

    for text in ["", "   \n", default_with_spaces.as_str()] {
        save(&store, Some("List decisions only.")).unwrap();

        assert_eq!(save(&store, Some(text)).unwrap(), None, "{text:?}");
        assert_eq!(store.setting(SUMMARY_INSTRUCTIONS).unwrap(), None);
    }
}

#[test]
fn refuses_text_over_the_limit_and_keeps_what_was_saved() {
    let store = Store::open_in_memory().unwrap();
    save(&store, Some("List decisions only.")).unwrap();
    let at_limit = "é".repeat(MAX_CHARS);
    let over = "x".repeat(MAX_CHARS + 1);

    let error = save(&store, Some(&over)).unwrap_err();

    assert!(matches!(error, SaveError::TooLong));
    assert!(error.to_string().contains("6,000 characters"), "{error}");
    assert_eq!(MAX_CHARS, 6_000);
    assert_eq!(in_use(&store).unwrap(), "List decisions only.");
    assert_eq!(save(&store, Some(&at_limit)).unwrap(), Some(at_limit));
}

#[test]
fn groups_the_digits_of_a_number_in_threes() {
    assert_eq!(grouped(0), "0");
    assert_eq!(grouped(999), "999");
    assert_eq!(grouped(6_000), "6,000");
    assert_eq!(grouped(1_234_567), "1,234,567");
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shared {
    max_chars: usize,
    lengths: Vec<Length>,
    saves: Vec<Save>,
}

#[derive(serde::Deserialize)]
struct Length {
    text: String,
    length: usize,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Save {
    text: Option<String>,
    #[serde(default)]
    repeat: Option<usize>,
    #[serde(default)]
    saved: Option<String>,
    #[serde(default)]
    too_long: bool,
}

fn shared() -> Shared {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/shared/summary-instructions.json"
    ))
    .unwrap()
}

#[test]
fn allows_the_length_the_window_and_the_test_backend_allow() {
    assert_eq!(shared().max_chars, MAX_CHARS);
}

#[test]
fn counts_length_the_way_the_window_does() {
    for case in shared().lengths {
        assert_eq!(length(&case.text), case.length, "{:?}", case.text);
    }
}

#[test]
fn saves_the_way_the_test_backend_does() {
    for case in shared().saves {
        let store = Store::open_in_memory().unwrap();
        let times = case.repeat.unwrap_or(1);
        let text = case.text.map(|text| {
            text.replace("{default}", DEFAULT_INSTRUCTIONS)
                .repeat(times)
        });

        let result = save(&store, text.as_deref());

        if case.too_long {
            assert!(matches!(result, Err(SaveError::TooLong)), "{text:?}");
        } else {
            assert_eq!(
                result.unwrap(),
                case.saved.map(|saved| saved.repeat(times)),
                "{text:?}"
            );
        }
    }
}
