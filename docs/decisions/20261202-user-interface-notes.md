# User interface: decisions moved from code comments

- **Status:** Accepted
- **Date:** 2026-12-02

## Context

These decisions were code comments until the codebase stopped using comments (see [Ban code comments](20261202-no-code-comments.md)). Each entry names the file and the line of code the comment sat above, as it read on 2026-12-02. When you change that code, update or remove its entry here.

## Decisions

### `src/App.test.tsx`

- `expect(vi.mocked(listen).mock.calls.filter(([event]) => event === "meeting:open")).toHa...`: Each new registration leaves a moment with no listener, and an event then is lost.
- `emit("recording:changed", { meetingId: null });`: The window's stop only announces the change; `meeting:open` comes from the menu bar alone.
- `expect(items[1].closest("[aria-live]")).toBeNull();`: Outside the live region, so a screen reader isn't read every revision.
- `function scrollPane(position: "bottom" | "top")`: jsdom has no layout, so the pane's scroll metrics are faked, then a scroll event is dispatched the way the browser would after the change.

### `src/App.tsx`

- `const meetings = list.kind === "ready" ? list.meetings : [];`: What the window shows, for the menu bar's event listeners. They register once and read this instead of re-registering on every change, which would drop an event that arrives between two registrations.
- `const openRequest = useRef(0);`: Bumped on every openMeeting, so only the latest one opens its meeting.
- `const openMeeting = useCallback(`: Opens a meeting in the meetings view: selects it, lists it in the sidebar, and switches away from Settings or the setup checklist. If you open something else while the meeting loads, what you picked stays.
- `if (!now.meetings.some((m) => m.id === meeting.id))`: A search that hides the meeting is cleared, so the sidebar lists it.
- `useEffect(() =>`: Recordings can also start and stop from the menu bar. One started there records a new meeting, which opens here so the window shows it. A recording of the open meeting started from this window needs nothing more.
- `useEffect(() =>`: A stop from the menu bar opens the meeting that stopped (#184), so the transcript and summary you just finished are in front of you. The window's own stop stays where it is, and a meeting already on screen and in the sidebar needs nothing more, which keeps a multi-selection.
- `setRecordOnOpen(record && recordingMeetingId === null ? meeting.id : null);`: Another recording keeps running; this meeting opens without starting a second one.
- `setSearch("");`: A new meeting matches no search, so show the full list it belongs to.
- `<div className={view === "meetings" ? "app-shell" : "app-shell is-wide"}>`: Settings and setup have no transcript beside them, so they take its width too.

### `src/features/meetings/ContextMenu.tsx`

- `onClose(true);`: Back to the meeting first; a dialog the item opens takes it from there.

### `src/features/meetings/DeleteMeetingDialog.tsx`

- `export function DeleteMeetingDialog({ meetingId, title, onDeleted, onClose }: DeleteMee...`: Asks before deleting a meeting. A modal <dialog> keeps the rest of the window inert while it's open, and Escape cancels it.
- `cancel.current?.focus();`: Deleting can't be undone, so the safe choice has focus.
- `onCancel={(event) => deleting && event.preventDefault()}`: Escape waits while the delete is in progress.

### `src/features/meetings/LoadMore.tsx`

- `export function LoadMore({ hasMore, loading, error, onLoadMore }: LoadMoreProps)`: The end of a paged list. Loads the next page when it scrolls into view, and offers a button for the same thing. After an error it waits for the button.

### `src/features/meetings/MeetingView.tsx`

- `End of file`: The panels stay mounted so unsaved notes and a typed question survive switching tabs.
- `const [field, setField] = useState({ value: meeting.title, saved: meeting.title });`: The text in the field and the stored title, kept together so a title from a summary can tell whether you've started typing.
- `useEffect(() =>`: A summary can name an untitled meeting. Anything you're typing stays, and replaces that title when you commit it.

### `src/features/meetings/selection.ts`

- `export function select(order: number[], current: Selection, clicked: number, mode: Sele...`: Finder-style selection: a click selects one, Cmd-click toggles, Shift-click selects a range.

### `src/features/meetings/useDebounced.ts`

- `export function useDebounced(value: string, delayMs: number): string`: `value`, once it has stopped changing for `delayMs`. An empty string comes through at once.

### `src/features/meetings/useMeetingList.ts`

- `const generation = useRef(0);`: Bumped on every reload, so a response for an older load is ignored.

### `src/features/meetings/useToday.test.ts`

- `vi.setSystemTime(new Date(2026, 9, 6, 9, 0));`: A sleeping computer moves the clock without firing timers.

### `src/features/meetings/useToday.ts`

- `export function useToday(): number`: The start of the current local day, updated at midnight. Timers can run late after the computer sleeps, so it also checks when the window regains focus or becomes visible.

### `src/features/notepad/useAutosave.ts`

- `export function useAutosave(save: (value: string) => Promise<unknown>, delayMs = 500)`: Debounces saves of the latest value. Saves run one at a time in order, so an older value never lands after a newer one. A pending value is saved immediately on unmount, for example when you switch meetings.
- `pending.current ??= value;`: Keep the failed value unless a newer edit replaced it, so the next flush retries it.

### `src/features/recording/consent.ts`

- `File overview`: Shown before recording and in the setup checklist. A plain reminder, not legal advice.

### `src/features/settings/SettingsView.tsx`

- `useEffect(() =>`: Read again when the window comes back, as after changing it in System Settings.
- `});`: Only the warning depends on it, so a failed check shows none.

### `src/features/settings/softwareTerms.ts`

- `File overview`: Technical terms that transcription turns into everyday words, such as "async" as "a sink" or "params" as "palms", offered as a one-step addition to the vocabulary (#104). Terms only, never mishearings: a rule such as "a sink" to "async" would be wrong outside software meetings. Measured on a real call and on non-software speech before shipping. Common words that transcribe well, such as "commit" and "branch", are left out because they gain nothing and risk false hits. "Docker" turned "document" into "docker", and "undefined" garbled an unrelated sentence, so neither is listed.

### `src/features/summary/Markdown.tsx`

- `export function Markdown({ source, citation }: { source: string; citation?: RenderCitat...`: Renders the Markdown subset summaries and chat answers use: headings, bulleted and numbered lists (nested by indentation), paragraphs, bold, and inline code. It builds React elements and never injects HTML, so model output can't inject markup. With `citation`, groups such as `[S3, N1]` are rendered by it instead of as text.
- `const level = Math.min(block.level + 1, 6);`: The meeting title is the page's h1, so summary headings start at h2.
- `const ESCAPABLE = /[!-/:-@[-'{-~]/;`: ASCII punctuation, which a backslash escapes in Markdown.
- `function inline(text: string, citation?: RenderCitation): ReactNode`: Bold (`**text**`), inline code (`` `text` ``), and backslash escapes such as `\$48,000`; everything else is plain text. A backslash before punctuation is dropped, except inside code, so escaped asterisks are never bold markers.

### `src/features/summary/useSummary.ts`

- `export function useSummary(meetingId: number, onStartedElsewhere: () => void): SummaryS...`: The meeting's latest summary, the selected model, and any summary in progress. `onStartedElsewhere` runs when a summary this view didn't start begins or fails, such as the one that starts when you stop recording.
- `const noticeElsewhere = useEffectEvent(() =>`: Summarize marks its own run as running before the backend reports on it, so progress or a failure while idle comes from a run started elsewhere.

### `src/features/transcript/TranscriptPanel.tsx`

- `const panelRef = useRef<HTMLElement>(null);`: The pane itself scrolls; MeetingTranscript watches it to tell whether the user is following the latest text.
- `const [following, setFollowing] = useState(true);`: The pane follows new text while the user is at the bottom. A scroll up detaches it; scrolling back down, or the jump control, reattaches it.
- `const removed = new Set<number>();`: Echo found after it was shown is removed. Remembered, so a transcript loaded before the removal can't bring it back.
- `Promise.all([`: Subscribe before loading so no segment slips between the two.
- `const tentative = Object.values(previews).sort((a, b) => a.startMs - b.startMs);`: A source's preview stays until the worker clears it, after the segment that replaces it, including the last ones after recording stops.
- `End of file`: Outside the live region: this text changes every second until its segment is final.

### `src/features/transcript/nearBottom.ts`

- `File overview`: How close to the bottom, in pixels, counts as "at the bottom" for following.

### `src/features/transcript/showSegment.ts`

- `export function showSegment(segmentId: number, startMs: number): boolean`: Scrolls the transcript panel to a segment, focuses it, and highlights it briefly. A segment removed since it was cited falls back to the one that starts nearest `startMs`. Returns whether a segment was shown.

### `src/lib/api.ts`

- `return sentence(error.message);`: These messages are written for people and explain what to do.
- `checkForUpdate: () => invoke<UpdateCheck>("check_for_update"),`: Contacts GitHub. Call only when the user asks.

### `src/preview/main.tsx`

- `File overview`: Renders the real app with a fake backend, for the committed screenshots. Open /preview.html?scene=<name> while `vite` runs. Never part of the app build.

### `src/preview/scenes.ts`

- `File overview`: The app states captured in docs/screenshots. Every name and line here is made up. Times are relative to the page's clock, which the screenshot run fixes, so day labels and durations never change between runs.

### `src/styles.css`

- `.sidebar,`: Each pane scrolls on its own. Positioning them makes each one the containing block for absolutely positioned content inside it, such as .sr-only inputs; otherwise that content escapes the pane and makes the whole window scroll.
- `.sidebar`: The sidebar itself doesn't scroll: only its meeting list does, between New meeting and search above and the footer below.
- `.transcript-jump`: The jump control floats at the bottom of the pane while the user has scrolled up, so the transcript lines behind it stay readable.
- `.button.danger:disabled`: After .button.danger, which would otherwise keep a disabled button red.
- `.meeting-item[aria-current="page"] .meeting-meta,`: The selected tint lowers contrast below 4.5:1 for muted text, so selected rows use the secondary color for their details.
- `.context-menu-item:focus`: Like a macOS menu, nothing is highlighted until you point at an item or use the keyboard: the first item has focus from the start, so the arrow keys work, but plain focus doesn't show.
- `.installed-model.selected .model-details`: The tint lowers contrast: muted text drops to 4.0:1 in dark mode, and a tinted badge on a tinted card falls below 4.5:1 in dark mode.

### `src/test/setup.ts`

- `if (typeof HTMLDialogElement !== "undefined" && !HTMLDialogElement.prototype.showModal)`: jsdom has <dialog> but not its methods. Opening and closing are enough for the tests; the webview provides the modal behavior (inert page, Escape). The script tests run without a DOM, so there is none to patch.

### `src/testing/fakeBackend.ts`

- `File overview`: Synthetic data only: these fixtures also render the committed screenshots.
- `state.vocabulary = (terms as VocabularyTerm[]).map((t) => (`: Trims like the real command, which also validates.
