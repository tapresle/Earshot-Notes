use super::*;

#[test]
fn starts_at_zero() {
    assert_eq!(AudioClock::default().ms(), 0);
}

#[test]
fn follows_the_source_that_is_further_along() {
    let clock = AudioClock::default();
    let same_clock = clock.clone();

    clock.reached(32_000);
    same_clock.reached(16_000);

    assert_eq!(clock.ms(), 2_000);
}
