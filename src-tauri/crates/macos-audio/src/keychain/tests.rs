use super::*;

#[test]
fn only_the_not_found_status_means_that_no_key_exists() {
    assert_eq!(found(0), Ok(true));
    assert_eq!(found(-25300), Ok(false));
    for status in [-34018, -25308, -25291, -50] {
        assert_eq!(found(status), Err(KeychainError(status)));
    }
}

#[test]
#[cfg(target_os = "macos")]
fn a_program_without_the_entitlement_has_no_access_group() {
    assert_eq!(keychain_group(), None);
}

#[test]
#[cfg(target_os = "macos")]
fn a_program_without_the_entitlement_gets_an_error_and_not_a_missing_key() {
    let keychain = Keychain::new(
        "EXAMPLE000.com.example.notes".into(),
        "com.example.notes".into(),
    );

    assert!(keychain.read::<32>("example").is_err());
}
