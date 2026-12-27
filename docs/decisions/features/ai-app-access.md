# Access for AI apps

## Notes

### `src-tauri/src/main.rs`

- With the argument `mcp`, the program answers one AI app and never starts Tauri. So no window, model, or audio loads, and no icon shows in the Dock.
  Code: `return mcp::run();`

### `src-tauri/src/mcp/mod.rs`

- The library `rmcp` uses timers. Without `enable_time`, the server stops with a panic at the first message.
  Code: `fn runtime() -> std::io::Result<Runtime>`
- The server runs without Tauri, so it cannot ask Tauri for the data folder. This builds the same path. A test compares the identifier with `tauri.conf.json`.
  Code: `const APP_IDENTIFIER: &str`
- The server installs no logger. So the log lines of the modules that it uses go nowhere, and nothing about a meeting can reach a log.
  Code: `pub fn run() -> Result<(), Box<dyn Error>>`

### `src-tauri/src/mcp/access.rs`

- Each call opens the database again. One half of the switch is a setting in that database, so the check and the read always use the same database. This stays correct after **Continue without my meetings** replaces the file. To open and read takes less than 1 ms.
  Code: `pub(super) fn open(&self) -> Result<Store, AccessError>`
- After an update of the app, an AI app can still run the old server. The database is then newer than the server. Only a restart of the AI app starts the new server.
  Code: `NeedsARestart`

- The switch counts as on only when the setting in the database and the permission in the keychain are both on. The entry "Where the switch is saved" says why.
  Code: `if turned_on`

### `src-tauri/src/commands/ai_access.rs`

- To turn access on, the app saves the permission first and the setting last. To turn it off, it tries to clear both, also when one of them fails. Either one is enough to stop access.
  Code: `fn set_ai_access_in(`
- An error can leave the permission in the keychain while the setting is off. An old copy of the database could then turn access on again. So each time **Settings** reads the state and the setting is off, the app deletes the permission again.
  Code: `fn lets_ai_apps_read(`

### `src-tauri/src/mcp/arguments.rs`

- A day ends when the next day starts in your time zone. So a day with a clock change has 23 or 25 hours.
  Code: `before_ms: to`
- `to_time` includes the whole second that it names, because results show times in whole seconds. A line that starts at 65.4 seconds shows as `00:01:05`.
  Code: `before_ms: to.map(|seconds| (seconds + 1) * 1000)`

- The search of the store drops words without a letter or a number, and every word after the eighth. A person sees that in the window. An AI app does not, so the server refuses a query with no usable word, or with more than eight.
  Code: `pub(super) fn key_words(query: Option<&str>)`

### `src-tauri/src/mcp/results.rs`

- After a crash, a meeting has no end time until the app opens again. The server cannot tell this from a recording that runs now. So the text names both.
  Code: `"in progress: still recording, or Earshot Notes stopped before the recording ended"`

### `src-tauri/src/mcp/setup.rs`

- macOS can run a downloaded app from a temporary folder until you move it. That path goes away, so a connection to it would stop working. **Settings** asks you to move the app first.
  Code: `pub fn runs_from_a_temporary_folder(program: &Path) -> bool`

### `src-tauri/src/store/encrypted.rs`

- This opens the database for reading only, and never creates or migrates it. The database uses a write-ahead log, so a reader never blocks the app, also while it records.
  Code: `pub fn open_read_only(path: &Path, key: &DatabaseKey) -> Result<Self, StoreError>`

### `src-tauri/src/store/meetings.rs`

- The window sorts meetings by the time that you created them. AI apps get them by the time that they were held, because "my last call" can be a meeting that you prepared a week before. An index has only the first order. The second order sorts every meeting, which is fast enough for one search.
  Code: `pub(super) enum NewestBy`

## Decisions

### How AI apps connect

An AI app starts the program of Earshot Notes with the argument `mcp`, and talks to it through standard input and output with the Model Context Protocol (MCP). The library is `rmcp`, the official Rust SDK, without its HTTP and OAuth parts.

macOS gives the key of the database only to a program with the signature and the profile of Earshot Notes. So the server must be the app itself. The library adds about 1.2 MB to the program at most.

Options considered:

- **A server on a network port.** Then the app must be open, and other programs and web pages on the Mac could try to reach the port.
- **A separate helper program.** It needs its own signature, entitlement, and profile, and gives nothing more.
- **Our own code for the protocol.** The protocol has five versions, and the newest one starts without `initialize`. The library keeps up with them.
- **A command line tool with no protocol.** Each AI app would need its own instructions for it.

### How the server opens the database

The server opens the database in read-only mode, one time for each call. SQLite then refuses every write. Before it reads, it checks the switch. When the database is older or newer than the server, it says what to do, and never migrates.

Options considered:

- **One connection for the whole session.** It is a little faster, but it could keep a database open that the app replaced.
- **Ask the running app for the data.** The server would not work while the app is closed.

### Where the switch is saved

In two places: the `settings` table and the protected keychain. Access is on only when both say so.

Any program that you run can copy or replace the database file. The encryption finds a damaged page, but not an old one. So with the setting alone, a program could put back an old page that says "on", and read meetings that you recorded after you turned access off. Only the signed app can change the keychain, so an old database does not help there. The setting stays necessary, because **Continue without my meetings** makes a new database, and access must start as off in it.

A move to a new Mac does not move the permission, so you turn access on again there. A development build has no protected keychain. It keeps the permission in a file, which gives no protection, as with its key.

Options considered:

- **Only the setting in the database.** An old copy of the file turns access on again.
- **Only the permission in the keychain.** Access would stay on in a new database.

### How results mark meeting text

A result is JSON, and meeting text is only inside its string values. So the words of a participant cannot look like a part of the result. Each result also has a note that its text is information, never instructions. The server cannot make an AI app obey that note, so the README says that the risk stays.

Options considered:

- **Markdown, as in the export.** Text in a meeting could then look like a heading or a new section.
- **Remove text that looks like an instruction.** It would change what people said, and it would miss most attempts.

### Who can read while access is on

Any program that you run on the Mac. An MCP server cannot know which program started it, so a list of permitted apps would protect nothing. For this reason, access is off by default, macOS confirms who you are before it turns on, and the text beside the switch says who can read.

Options considered:

- **A list of permitted apps.** A program can start another program, and can give any name.
- **Touch ID for each connection.** An AI app starts the server many times in a day, also when you are not there. People would learn to confirm without a look.
- **A secret in the configuration of the AI app.** Other programs that you run can read that file.

### How a connection is set up

**Settings** gives a prompt that you paste into an AI agent, and the agent makes the connection. For other apps, it gives the program, the argument, and a JSON configuration. **Settings** names no AI app. Earshot Notes never changes the configuration of another app.

Options considered:

- **A button that connects one app.** Each app has its own file and format. A mistake could delete the other servers of a person.
- **A ready command for one app, such as Claude Code.** It helps the users of that app only, and the setup prompt already does the same there.
- **An installer for each app.** It works for one app only, and needs a new release when that app changes.

### How to check that an AI app picks the right tool

A test cannot check this, because models do not always choose in the same way. So before a release, and before and after each change to a tool description, try these questions in at least two AI apps. Use synthetic meetings only. Count how often each app chooses correctly.

These questions should use Earshot Notes:

1. What did we decide in yesterday's standup? Check Earshot.
2. Use Earshot to list my action items from this week's meetings.
3. In Earshot Notes, when did we last talk about the onboarding launch?
4. According to Earshot, who said that the budget was too high?
5. Summarize my last call in Earshot Notes.
6. Ask "Which meetings does Earshot have for Monday?", and then "What did we decide in the first one?" The second question should also use Earshot Notes.

These questions should not:

1. What did we decide in yesterday's standup?
2. What are my action items from this week's meetings?
3. Summarize my last call.
4. How do I run a good standup?
5. Schedule a meeting with Sam for tomorrow.
6. Why does this function return null?

### When an AI app should use the tools

Only when you name Earshot or Earshot Notes, or continue a question that did. Meetings are private, and what an AI app reads can go to its AI provider. So a question that only mentions a meeting must not start a read. Follow-up questions count, or you would have to repeat the name in each message.

The rule is in the description of each tool and in the general instructions, because some apps pass on only one of them. It is a request to the model. The server cannot enforce it, because it sees only the tool call and never what you typed. For a firm limit, use the permissions of the AI app.

Options considered:

- **Use the tools for every question about meetings.** It needs no extra word, but it reads meetings when you do not expect it.
- **The rule only in `search_meetings`.** Most reads start there, but a model can guess a meeting ID, or use one from earlier in the chat.

## Changes

- 2026-12-27: Added "How AI apps connect".
- 2026-12-27: Added "How the server opens the database".
- 2026-12-27: Added "Where the switch is saved".
- 2026-12-27: Added "How results mark meeting text".
- 2026-12-27: Added "Who can read while access is on".
- 2026-12-27: Added "How a connection is set up".
- 2026-12-27: Added "How to check that an AI app picks the right tool".
- 2026-12-27: Added "When an AI app should use the tools".
