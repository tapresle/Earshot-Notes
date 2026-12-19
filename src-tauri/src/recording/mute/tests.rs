use super::*;

#[test]
fn a_muted_source_hears_silence_of_the_same_length() {
    let samples = [0.2, -0.4, 0.1];

    assert_eq!(*heard(&samples, true), [0.0, 0.0, 0.0]);
}

#[test]
fn an_unmuted_source_hears_its_own_samples() {
    let samples = [0.2, -0.4, 0.1];

    assert_eq!(*heard(&samples, false), samples);
}

#[test]
fn every_copy_of_a_mute_shares_one_switch() {
    let mute = Mute::default();
    let copy = mute.clone();

    copy.set(true);

    assert!(mute.is_on());
    copy.set(false);
    assert!(!mute.is_on());
}
