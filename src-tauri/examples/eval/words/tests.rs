use super::*;

#[test]
fn matches_whole_words_in_any_case() {
    assert!(contains_any("Customers on Lakeside", "lakeside"));
    assert!(contains_any("Is it a 502?", "503|502"));
    assert!(!contains_any("It's included.", "clud"));
    assert!(!contains_any("The 2021 plan", "21|twenty-first"));
    assert!(!contains_any("Version 14.2 shipped", "4.2"));
}

#[test]
fn keeps_digits_joined_by_commas_and_points_together() {
    assert!(!contains_any("It costs 4,500 a year", "500"));
    assert!(!contains_any("Took 1.502 seconds", "502"));
    assert!(contains_any("Seats: 500, then more", "500"));
    assert!(contains_any("It ends at 500.", "500"));
}

#[test]
fn matches_entries_with_punctuation_and_digits() {
    assert!(contains_any("Fixes SUP-4821.", "SUP-4821"));
    assert!(contains_any("under 0.5% errors", "half a percent|0.5%"));
    assert!(contains_any("about $48,000 a year", "48,000|48000"));
    assert!(contains_any("error: invalid_grant.", "invalid_grant"));
    assert!(contains_any("roll back 4.2, then", "4.2"));
}

#[test]
fn matches_plurals_of_words() {
    assert!(contains_any("Use the hotspots", "hotspot"));
    assert!(contains_any("Bigger batches", "batch"));
    assert!(contains_any("Issue the refunds", "refund"));
    assert!(!contains_any("A hotspotter", "hotspot"));
    assert!(!contains_any("SUP-48210", "SUP-4821"));
}

#[test]
fn matches_ordinals_of_numbers() {
    assert!(contains_any("Keys on November 21st.", "21|twenty-first"));
    assert!(contains_any("the 22nd and 23rd", "23"));
    assert!(contains_any("not the 14th", "14th|fourteenth"));
    assert!(!contains_any("the 21sts", "21"));
}
