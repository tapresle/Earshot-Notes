use super::*;

#[test]
fn before_the_meetings_open_only_the_commands_that_open_them_run() {
    for (_, command) in COMMANDS {
        let opens_meetings = matches!(
            *command,
            "vault_status" | "open_vault" | "unlock_vault" | "set_vault_aside"
        );

        assert_eq!(may_run(command, false), opens_meetings, "{command}");
        assert!(may_run(command, true), "{command}");
    }
}
