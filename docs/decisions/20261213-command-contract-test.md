# Check the command names with a contract file

- **Status:** Accepted
- **Date:** 2026-12-13

## Context

The window talks to the Rust core through Tauri commands and events. `src/lib/api.ts` writes each command name, each argument name, and each event name by hand. The Rust code has the same names in its own place. Nothing compared the two lists.

The frontend tests use the fake backend in `src/testing/fakeBackend.ts`. The fake uses the names from `api.ts`. So when a name changed on the Rust side only, every Rust test and every frontend test still passed. The app then failed when it ran, with an "unknown command" error or a missing argument.

[#301](https://github.com/tapresle/Earshot-Notes/issues/301) gave two options:

1. **Make the TypeScript from the Rust code.** A tool such as `tauri-specta` or `ts-rs` writes the types and the command calls. This also checks the payload shapes. But it adds a new dependency, and it changes how every command and type is written.
2. **Add a contract test.** A Rust test writes the names to a JSON file. A frontend test compares the file with `api.ts`. This adds no dependency.

## Decision

Use option 2.

The Rust test writes `src-tauri/ipc-contract.json`. The file has each registered command with the argument names that the window must send, and each event name that the core emits. Tauri changes snake_case argument names to camelCase, so the file has the camelCase names. It leaves out the arguments that Tauri fills in itself, such as `State`, `AppHandle`, and `Window`.

The names come from these places:

- **Commands:** `lib.rs` lists each command one time, in `registered_commands!`. That macro makes the Tauri handler and the list for the test from the same lines, so the two can't be different.
- **Arguments:** the test reads each command's function in `src-tauri/src/commands/`. It stops with an error when it can't find or read a function. It also stops when a command has options in `#[tauri::command(...)]`, because an option such as `rename_all` changes the names the window sends.
- **Events:** each event name is a constant in `src-tauri/src/events.rs`. A second test fails when code emits an event with a string instead of a constant.

When the file is out of date, the Rust test fails and tells you to run `EARSHOT_UPDATE_CONTRACT=1 cargo test contract` in `src-tauri/`. Commit the new file.

The frontend test, `src/lib/api/contract.test.ts`, reads the file and each `.ts` file directly in `src/lib/api/`, except the `*.test.ts` files. So put API calls only in those files, and put test helpers in files named `*.test.ts` or outside the folder. It fails in these cases:

- `src/lib/api/` calls a command that the file doesn't have.
- `src/lib/api/` sends arguments that are different from the ones in the file.
- The file has a command that `src/lib/api/` never calls. To keep a command like that, add it to `NOT_CALLED_BY_API` with a reason.
- `src/lib/api/` listens for an event that the file doesn't have.
- The test can't read an `invoke` or `listen` call in `src/lib/api/`.
- `api` does not have exactly one function for each `invoke` and `listen` call. For example, two files give `api` the same key. `index.ts` builds `api` with a spread, which keeps only the last one, so a function would go missing without an error. The test also fails when a function in `api` makes no call, or two.

So when a name changes on one side only, CI fails on one side or the other.

## Consequences

- The check doesn't cover payload shapes. A changed field name inside a value that a command returns, or inside an event's payload, still passes. Option 1 would catch that. Choose it later if payload bugs become a problem.
- The check covers only `src/lib/api/`. The fake backend in `src/testing/fakeBackend.ts` can still use a different name. A frontend test that calls that command through the fake then fails, because the fake has no handler for the name that `api` sends.
- The argument reader is simple text matching, not a Rust parser. It is enough for the way commands are written today. If it can't read a new command, it fails with the file and the command name. It never skips the command.
