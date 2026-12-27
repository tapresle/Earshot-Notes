use super::*;

fn key() -> DatabaseKey {
    DatabaseKey::from_bytes(std::array::from_fn(|index| index as u8 * 7))
}

#[test]
fn a_recovery_key_gives_back_the_same_database_key() {
    let recovery = key().recovery_key();

    assert_eq!(DatabaseKey::from_recovery_key(&recovery).unwrap(), key());
}

#[test]
fn a_recovery_key_is_fourteen_groups_of_four() {
    let recovery = key().recovery_key();
    let groups: Vec<&str> = recovery.split('-').collect();

    assert_eq!(groups.len(), 14);
    assert!(groups.iter().all(|group| group.len() == 4));
}

#[test]
fn the_smallest_and_largest_keys_survive_the_round_trip() {
    for byte in [0x00, 0xff] {
        let key = DatabaseKey::from_bytes([byte; 32]);

        assert_eq!(
            DatabaseKey::from_recovery_key(&key.recovery_key()).unwrap(),
            key
        );
    }
}

#[test]
fn accepts_lower_case_spaces_and_missing_hyphens() {
    let typed = key().recovery_key().to_lowercase().replace('-', " ");

    assert_eq!(
        DatabaseKey::from_recovery_key(&format!("  {typed}\n")).unwrap(),
        key()
    );
}

#[test]
fn reads_letters_that_look_like_digits_as_those_digits() {
    let recovery = DatabaseKey::from_bytes([0; 32]).recovery_key();
    let typed = recovery.replacen('0', "O", 1).replacen('0', "o", 1);

    assert_eq!(
        DatabaseKey::from_recovery_key(&typed).unwrap(),
        DatabaseKey::from_bytes([0; 32])
    );
}

#[test]
fn every_single_wrong_character_is_a_typing_mistake() {
    let recovery = key().recovery_key();
    for (index, original) in recovery.char_indices().filter(|(_, char)| *char != '-') {
        let replacement = if original == '7' { "8" } else { "7" };
        let mut typed = recovery.clone();
        typed.replace_range(index..index + 1, replacement);

        assert_eq!(
            DatabaseKey::from_recovery_key(&typed),
            Err(RecoveryKeyError::Mistyped),
            "position {index}"
        );
    }
}

#[test]
fn refuses_a_recovery_key_with_characters_missing_or_added() {
    let recovery = key().recovery_key();

    for typed in ["", &recovery[..recovery.len() - 1], &format!("{recovery}7")] {
        assert_eq!(
            DatabaseKey::from_recovery_key(typed),
            Err(RecoveryKeyError::WrongLength)
        );
    }
}

#[test]
fn refuses_a_character_that_no_recovery_key_has() {
    let typed = key().recovery_key().replacen('-', "!", 1);

    assert_eq!(
        DatabaseKey::from_recovery_key(&typed),
        Err(RecoveryKeyError::UnknownCharacter)
    );
}

#[test]
fn debug_output_never_shows_the_key() {
    let shown = format!("{:?}", DatabaseKey::from_bytes([0xab; 32]));

    assert_eq!(shown, "DatabaseKey(hidden)");
}

#[test]
fn two_new_keys_are_different() {
    assert_ne!(
        DatabaseKey::generate().unwrap(),
        DatabaseKey::generate().unwrap()
    );
}
