use std::path::Path;

use super::*;
use crate::vault::keeper::KeeperError;

fn vault() -> Vault {
    Vault::new(Place::new(Path::new("/tmp/example"), None))
}

#[test]
fn only_a_locked_database_offers_the_recovery_screen() {
    assert_eq!(
        Status::from(&OpenError::Locked(LockedReason::NoKey)),
        Status::Locked {
            reason: LockedReason::NoKey
        }
    );
    assert!(matches!(
        Status::from(&OpenError::Key(KeeperError::Keychain(-25308))),
        Status::Failed { .. }
    ));
}

#[test]
fn a_stopped_start_can_be_tried_again_one_time() {
    let vault = vault();
    vault.set(Status::Failed {
        message: "example".into(),
    });

    assert!(vault.begin_again());
    assert!(!vault.begin_again());
    assert_eq!(vault.status(), Status::Opening);
}

#[test]
fn an_open_database_is_never_opened_again() {
    let vault = vault();
    vault.set(Status::Ready);

    assert!(!vault.begin_again());

    assert!(vault.is_ready());
}

#[test]
fn sends_each_status_in_the_shape_the_window_reads() {
    let cases: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/shared/vault-status.json"
    ))
    .unwrap();
    let statuses = [
        Status::Opening,
        Status::Encrypting,
        Status::Ready,
        Status::Locked {
            reason: LockedReason::NoKey,
        },
        Status::Locked {
            reason: LockedReason::KeyDoesNotOpen,
        },
        Status::Failed {
            message: "example".into(),
        },
    ];

    assert_eq!(serde_json::to_value(statuses).unwrap(), cases);
}
