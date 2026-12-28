# User interface

## Notes

### `src/App.tsx`

- A new meeting matches no search. So Earshot Notes clears the search and shows the full list that the meeting is in.
  Code: `setSearch("");`
- Settings and setup have no transcript next to them. So they also use the width of the transcript.
  Code: `<div className={view === "meetings" ? "app-shell" : "app-shell is-wide"}>`

### `src/features/meetings/useOpenMeeting.ts`

- This is what the window shows, for the event listeners of the menu bar. The listeners register one time and read this value. If they registered again at each change, an event that came between two registrations would be lost.
  Code: `const shown = useRef({ view, selectedId, meetings });`
- Each time `openMeeting` runs, this number goes up by 1. So only the latest request opens its meeting.
  Code: `const openRequest = useRef(0);`
- This opens a meeting in the meetings view. It selects the meeting, shows it in the sidebar, and leaves Settings or the setup checklist. If you open something else while the meeting loads, what you picked stays.
  Code: `const openMeeting = useCallback(`
- If a search hides the meeting, Earshot Notes clears the search. Then the sidebar shows the meeting.
  Code: `if (!now.meetings.some((m) => m.id === meeting.id))`

### `src/features/meetings/useNewMeeting.ts`

- If a different recording runs, it continues. This meeting opens, and does not start a second recording.
  Code: `const start = record && recordingMeetingId === null ? recordNewMeeting(meeting.id) : null;`

### `src/features/recording/useRecordingMeeting.ts`

- Recordings can also start and stop from the menu bar. A recording that starts there records a new meeting. That meeting opens here, so the window shows it. A recording of the open meeting that you started from this window needs nothing more.
  Code: `const unlisten = api.onRecordingChanged(({ meetingId }) => {`
- A stop from the menu bar opens the meeting that stopped (#184). So the transcript and summary that you just finished are in front of you. A stop from the window itself stays where it is. If the meeting is already on the screen and in the sidebar, nothing more happens. So a selection of many meetings stays.
  Code: `const unlisten = api.onMeetingOpen(({ meetingId }) => {`

### `src/features/marks/isMarked.ts`

- The core also has this test, for exports and to remove marks. Both sides check their copy against `src-tauri/tests/fixtures/shared/marked-lines.json`. So the lines that you see in bold are the lines that the export shows in bold.
  Code: the whole file

### `src/features/marks/useMarkMoment.ts`

- The overlay hides a failure after 2 seconds, because it has no room for text. The main window keeps the message until you try again.
  Code: `const hides = outcome?.kind === "marked" || (outcome?.kind === "failed" && hideFailure);`

### `src/features/marks/MarksPanel.tsx`

- A mark with no lines can mean three things: the transcript still loads, the transcript cannot be read, or no one spoke. Each one has its own text, so the tab never says that no one spoke when it does not know.
  Code: `const NO_LINES`
- The tab can go away while it has the focus. You removed the last mark, or a new read found no marks. This runs just before React removes the panel, while the panel still has the focus. Then the focus goes to the **My notes** tab. If the focus is somewhere else, such as on a transcript line, it stays there.
  Code: `useFocusOnClose(panelRef, onClosedWithFocus);`
- **Try again** goes away when the marks load. If it had the focus, the panel takes it, so you can continue with the keyboard.
  Code: `useFocusOnClose(errorRef, onClosedWithFocus);`
- Lines can arrive live while the transcript itself cannot be shown. The entries then show no lines, because a click would have no place to go.
  Code: `const shownLines = load.kind === "ready" ? segments : [];`
- After you remove a mark, the focus goes to the entry after it, or to the one before it. So you can remove several marks with the keyboard. If you moved the focus to a different place, it stays there.
  Code: `function focusNeighbor()`

### `src/features/marks/useMarks.ts`

- Each change reads all the marks of the meeting again. Two reads can finish in the wrong order, so only the newest read counts.
  Code: `if (thisRead !== newestRead.current) return;`

### `src/features/meetings/ContextMenu.tsx`

- Focus goes back to the meeting first. If the item opens a dialog, the dialog then takes the focus.
  Code: `onClose(true);`

### `src/features/meetings/DeleteMeetingDialog.tsx`

- This asks before it deletes a meeting. A modal `<dialog>` keeps the rest of the window from responding while it is open. Escape cancels it.
  Code: `export function DeleteMeetingDialog(`
- You cannot undo a delete. So the safe choice, **Cancel**, gets the focus.
  Code: `cancel.current?.focus();`
- While the delete runs, Escape does nothing.
  Code: `onCancel={(event) => deleting && event.preventDefault()}`

### `src/features/meetings/LoadMore.tsx`

- This is the end of a list that loads in pages. When it comes into view, it loads the next page. It also shows a button that does the same thing. After an error, it waits until you press the button.
  Code: `export function LoadMore({ hasMore, loading, error, onLoadMore }: LoadMoreProps)`

### `src/features/meetings/MeetingView.tsx`

- The panels stay on the page when you change tabs. So notes that are not saved yet, and a question that you typed, stay.
  Code: end of the file
- This keeps the text in the field and the stored title together. So when a summary gives a title, the code can tell if you already started to type.
  Code: `const [field, setField] = useState({ value: meeting.title, saved: meeting.title });`
- A summary can give a name to a meeting with no title. If you are typing a title, your text stays. When you save it, your text replaces the title from the summary.
  Code: `useEffect(() =>`

- This changes the tab while React draws, not after. So the notes are visible before the code selects a line in them. A hidden field cannot take the focus.
  Code: `if (match !== followedMatch)`
- The meeting can load after you started to type somewhere else. If the notes took the focus then, your next key would replace the selected line, and autosave would store the loss. So nothing takes the focus while you type in a text field.
  Code: `if (match.place === "notes" && !isTyping()) notepad.current?.select(match.passage);`

- The **Marks** tab shows when the meeting has a mark, and also when the marks cannot be read. Without a tab, a failed read looks like a meeting without marks.
  Code: `const hasMarksTab = marks.length > 0 || marksError !== null;`
- When the **Marks** tab goes away, this changes the open tab to **My notes**, and does not only hide the panel. So a new mark does not open the **Marks** tab again by itself.
  Code: `if (tab === "marks" && !hasMarksTab) setTab("notes");`

### `src/features/meetings/SearchMatches.tsx`

- The lines can change between the search and the click on "more matches". So the hint about left out matches shows only when the list has the largest number that the core sends.
  Code: `shown.length === MAX_LISTED_MATCHES`
- On macOS, a click on a button does not give it the focus. So the search field would keep the focus, and `isTyping` would think that you still type there. The match takes the focus itself.
  Code: `event.currentTarget.focus();`

### `src/features/meetings/selection.ts`

- Selection works as in Finder. A click selects one meeting. Cmd-click adds or removes one meeting. Shift-click selects a range.
  Code: `export function select(order: number[], current: Selection, clicked: number, mode: Sele...`

### `src/features/meetings/useDebounced.ts`

- This gives `value` after it has not changed for `delayMs`. An empty string comes through at once.
  Code: `export function useDebounced(value: string, delayMs: number): string`

### `src/features/meetings/useMeetingList.ts`

- Each reload adds 1 to this number. So the list ignores an answer for an older load.
  Code: `const generation = useRef(0);`

### `src/features/meetings/useToday.test.ts`

- In a test: when a computer sleeps, the clock moves, but timers do not fire.
  Code: `vi.setSystemTime(new Date(2026, 9, 6, 9, 0));`

### `src/features/meetings/useToday.ts`

- This gives the start of the current local day, and updates it at midnight. Timers can run late after the computer sleeps. So it also checks when the window gets focus again or becomes visible.
  Code: `export function useToday(): number`

### `src/features/notepad/Notepad.tsx`

- WebKit scrolls to a selection when the field gets the focus, not when the selection changes. So this selects the text first, and takes the focus after that. In the other order, a match far down in long notes is selected but not visible. A test in a real `WKWebView` on 2026-12-23 showed this. Chromium does not act the same, so the screenshots cannot check it.
  Code: `element.setSelectionRange(start, end);`

### `src/features/notepad/useAutosave.ts`

- This saves the latest value after a short pause in your typing. Saves run one at a time, in order. So an older value never replaces a newer one. When the notepad closes, for example when you change meetings, a value that waits is saved at once.
  Code: `export function useAutosave(save: (value: string) => Promise<unknown>, delayMs = 500)`
- If a save fails, this keeps the value, unless a newer edit replaced it. Then the next save tries it again.
  Code: `pending.current ??= value;`

### `src/features/recording/App.recording.test.tsx`

- In a test: each new registration of a listener leaves a moment with no listener. An event that comes in that moment is lost. So the listener must register only one time.
  Code: `expect(vi.mocked(listen).mock.calls.filter(([event]) => event === "meeting:open")).toHa...`
- In a test: a stop from the window only announces the change. Only a stop from the menu bar also sends `meeting:open`.
  Code: `emit("recording:changed", { meetingId: null });`

### `src/features/recording/consent.ts`

- Earshot Notes shows this before a recording and in the setup checklist. It is a plain reminder, not legal advice.
  Code: the whole file

### `src/features/settings/RecordingSection.tsx`

- Earshot Notes reads this again when the window comes back, for example after you change it in System Settings.
  Code: `useEffect(() =>`
- Only the warning uses this value. So if the check fails, no warning shows.
  Code: `});`

### `src/features/settings/softwareTerms.ts`

- Transcription turns some technical terms into everyday words, such as "async" into "a sink" or "params" into "palms". This list adds those terms to the vocabulary in one step (#104). It has terms only, never mishearings. A rule such as "a sink" to "async" would be wrong outside meetings about software. The list was tested on a real call and on speech about other things before it shipped. Common words that transcription gets right, such as "commit" and "branch", are not in the list. They gain nothing, and they could cause wrong matches. "Docker" turned "document" into "docker", and "undefined" damaged a sentence about something else. So neither is in the list.
  Code: the whole file

### `src/features/summary/CopySummaryButton.tsx`

- This button copies the summary, then shows "Copied" for 2 seconds. If the copy fails, it shows an error and never shows "Copied". It ignores a click while a copy still runs. It logs nothing, because a summary is private.
  Code: `export function CopySummaryButton({ summary }: { summary: Summary })`

### `src/features/summary/Markdown.tsx`

- This shows the part of Markdown that summaries and chat answers use: headings, bulleted and numbered lists (nested by indent), paragraphs, bold, and inline code. It builds React elements and never adds HTML. So the output of the model cannot add markup to the page. With `citation`, it shows groups such as `[S3, N1]` as citations, not as text.
  Code: `export function Markdown({ source, citation }: { source: string; citation?: RenderCitat...`
- The title of the meeting is the `h1` of the page. So headings in a summary start at `h2`.
  Code: `const level = Math.min(block.level + 1, 6);`
- These are the ASCII punctuation marks, which a backslash escapes in Markdown.
  Code: `const ESCAPABLE =`
- This shows bold (`**text**`), inline code (`` `text` ``), and backslash escapes such as `\$48,000`. Everything else is plain text. A backslash before punctuation is dropped, except inside code. So escaped asterisks never start bold text.
  Code: `function inline(text: string, citation?: RenderCitation): ReactNode`

- A list starts at the number that the text gives. So when a paragraph splits a list of steps, step 2 stays step 2. A list that starts at 1 needs no start number.
  Code: `function startNumber(bullet: string): number | undefined`
- A list ends when bullets change to numbers, or numbers to bullets, at the same indent. So a bullet between two steps does not count as a step.
  Code: `if (isNumber(markerBullet) !== ordered) break;`

### `src/features/summary/partialSummary.ts`

- This is the line that says a summary is partial. The **Summary** tab and a copied summary both use it. The export has the same line in Rust. The two sides share a test fixture, `partial-summary.json`, so they cannot differ.
  Code: `export function partialSummaryLine(uptoMs: number): string`

### `src/features/summary/SummarizeButton.tsx`

- A new summary puts the version before this one out of reach. So the app asks when your edits are in this version or in the version before it. `canRestore` is true in both cases.
  Code: `if (state.summary?.canRestore) setAsking(true);`

### `src/features/summary/SummaryEditor.tsx`

- The editor takes the focus when it opens, and again after an error. It does not take the focus while you type in another field, such as the search.
  Code: `if (!isTyping()) field.current?.focus();`

### `src/features/summary/SummaryPanel.tsx`

- When the editor closes, the button that you used goes away and the focus is lost. So the focus moves to **Edit**.
  Code: `if (wasEditing.current && !editing && document.activeElement === document.body)`
- The editor shows even when the app cannot read the summary, or when no local AI model is installed. So you can always get to an edit that you did not save.
  Code: `if (draft)`

### `src/features/summary/summaryDrafts.tsx`

- This holds the summary edit of each meeting that you did not save. It is above the meeting view, because that view goes away when you open another meeting or **Settings**. So you do not lose an edit, and the app needs no warning. If you quit the app, the edits are lost.
  Code: `export function SummaryDraftsProvider(`

### `src/features/summary/summaryCopy.tsx`

- This reads the meeting again when you copy. The open view keeps the title and the start time from when it loaded, and both can change after that.
  Code: `const markdown = api.getMeeting(summary.meetingId)`
- WebKit lets a page write to the clipboard only during a click. So the write starts at once, and the clipboard item holds promises for the text. If the code waited for the meeting first, WebKit could refuse the write.
  Code: `const item = new ClipboardItem({`
- The clipboard gets two formats. An app that accepts formatting takes the HTML. A plain text field takes the Markdown.
  Code: `"text/html": markdown.then(`
- This is the title of a meeting that you did not name. The core has the same value. Tests on both sides compare it with the fixture `default-title.json`. A copied summary leaves this title out.
  Code: `const DEFAULT_TITLE = "Untitled meeting";`
- A title is plain text, but the copied text is Markdown. So this puts a backslash before the marks that `Markdown` would read as formatting. A plain text field shows that backslash, but few titles have these marks.
  Code: `function escapeMarkdown(text: string): string`
- This makes the HTML with the same `Markdown` component that the screen uses. So text from the model that looks like HTML stays text. It draws into an element that is not on the page. `react-dom/server` could do the same, but it would add a second renderer to the app.
  Code: `export function summaryHtml(markdown: string): string`

### `src/features/summary/useSummary.ts`

- This gives the latest summary of the meeting, the selected model, and any summary in progress. `onStartedElsewhere` runs when a summary that this view did not start begins or fails. An example is the summary that starts when you stop a recording.
  Code: `export function useSummary(meetingId: number, onStartedElsewhere: () => void): SummaryS...`
- **Summarize** marks its own run as running before the backend reports on it. So if progress or a failure comes while this view is idle, the run started somewhere else.
  Code: `const noticeElsewhere = useEffectEvent(() =>`
- New transcript lines can arrive while the summary is on the screen. This keeps the end of the last line, so the summary becomes partial at once. `store/summaries.rs` uses the same rule when it reads a summary.
  Code: `const summary = saved &&`
- You can leave the meeting during a save and come back before it ends. The new view then holds the old text. So it reads the summary again when the editor closes.
  Code: `}, [meetingId, attempt, editing]);`

### `src/features/transcript/App.transcript.test.tsx`

- In a test: this item is outside the live region. So a screen reader does not read it again at each change.
  Code: `expect(nth(items, 1).closest("[aria-live]")).toBeNull();`
- In a test: jsdom does not lay out the page. So the test makes up the scroll values of the pane. Then it sends a scroll event, as the browser would after the change.
  Code: `function scrollPane(position: "bottom" | "top")`

### `src/features/transcript/EditLineDialog.tsx`

- The dialog keeps its own copy of the line. So your text stays when new lines arrive, or when echo removal deletes the line before you save.
  Code: `line: TranscriptSegment;`

### `src/features/transcript/EditLineForm.tsx`

- A field that is off during a save loses the focus. After an error, the focus returns to your text.
  Code: `useEffect(() => field.current?.focus(), [error]);`

### `src/features/transcript/VocabularyOfferStep.tsx`

- The focus goes to **Not now**. You save an edit with Enter, and a second Enter must not change other meetings.
  Code: `useEffect(() => dismiss.current?.focus(), [error]);`

### `src/features/transcript/TranscriptLine.tsx`

- **Remove mark** goes away when the mark is gone. This can be before or after the command returns. Then nothing has the focus, so the line takes it. If you moved the focus to a different place, it stays there.
  Code: `if (focused === document.body || lineRef.current?.contains(focused)) lineRef.current?.focus();`

### `src/features/transcript/OpenTranscriptProvider.tsx`

- This holds the lines and the marks of the open meeting. The transcript panel and the **Marks** tab both read them here. An edit or a rename sends no event. With a copy in each place, one copy would show old text.
  Code: the whole file
- While **Settings** or setup is open, no meeting is open here. So the transcript loads again when you come back, with the changes that you made to the vocabulary.
  Code: `<OpenTranscriptProvider meetingId={view === "meetings" ? selectedId : null}>` in `src/App.tsx`

### `src/features/transcript/transcriptLines.ts`

- Echo removal can send an older copy of a line just after you edit it. This keeps your edit on the screen.
  Code: `export function withLiveLine(`
- Earshot Notes can find echo after it already showed it. Then it removes it, and remembers the removal. So a transcript that loaded before the removal cannot bring the echo back.
  Code: `export function withoutLines(`

### `src/features/transcript/useTranscript.ts`

- The state says which meeting it belongs to. An event or an answer for a different meeting changes nothing. So the listeners register one time, and need no list of what is open.
  Code: `setOpen((current) => (current.meetingId === id ? { ...current, ...next(current) } : current));`
- Two reads of the same meeting can finish in the wrong order, for example when you open **Settings** and come back. Only the newest read counts, so an older one cannot bring back old text.
  Code: `if (thisRead === newestRead.current) change(id, next);`
- This listens for new segments before it reads the transcript. So no segment can come between the two and get lost. If it cannot listen, it still reads the saved lines.
  Code: `if (!cancelled) setListening(true);`

### `src/features/transcript/TranscriptPanel.tsx`

- The editor belongs to the pane, not to the open meeting. A recording that stops can open another meeting while you type. Your text then stays, and a save still changes the correct line.
  Code: `const [editing, setEditing] = useState<TranscriptSegment | null>(null);`
- The pane itself scrolls. `MeetingTranscript` watches it to tell if you follow the latest text.
  Code: `const panelRef = useRef<HTMLElement>(null);`
- While you are at the bottom, the pane follows new text. When you scroll up, it stops. When you scroll back down, or use the jump control, it follows again.
  Code: `const [following, setFollowing] = useState(true);`
- The preview of a source stays until the worker clears it, after the final segment replaces it. This includes the last previews after the recording stops.
  Code: `const tentative = Object.values(previews).sort((a, b) => a.startMs - b.startMs);`
- This text is outside the live region, because it changes every second until its segment is final.
  Code: end of the file

### `src/features/transcript/nearBottom.ts`

- This is how close to the bottom, in pixels, counts as "at the bottom" for the pane to follow new text.
  Code: the whole file

### `src/features/transcript/showSegment.ts`

- This scrolls the transcript panel to a segment, puts the focus on it, and highlights it for a short time. If the segment was removed after an answer cited it, this shows the segment that starts nearest to `startMs`. It returns whether it showed a segment.
  Code: `export function showSegment(segmentId: number, startMs: number, takeFocus = true): boolean`

### `src/lib/api/errors.ts`

- These messages are written for people, and they tell you what to do.
  Code: `return sentence(error.message);`

### `src/lib/api/app.ts`

- This contacts GitHub. Call it only when the user asks for it.
  Code: `checkForUpdate: () => invoke<UpdateCheck>("check_for_update"),`

### `src/preview/main.tsx`

- This shows the real app with a fake backend, for the committed screenshots. While `vite` runs, open `/preview.html?scene=<name>`. It is never part of the app build.
  Code: the whole file

### `src/preview/scenes.ts`

- These are the states of the app in `docs/screenshots`. Every name and line here is invented. Times are relative to the clock of the page, which the screenshot run fixes. So day labels and durations are the same on every run.
  Code: the whole file

### `src/styles.css`

- Each part of the window has its own file in `src/styles/`. This file imports them, and the order matters. When two rules are equally specific, the later one wins. So add a new file in the place where its rules must take effect, and do not sort the list.
  Code: the whole file

### `src/styles/layout.css`

- Each pane scrolls on its own. With a position set, each pane holds the content inside it that has an absolute position, such as `.sr-only` inputs. Without it, that content goes outside the pane and makes the whole window scroll.
  Code: `.sidebar,`
- The sidebar itself does not scroll. Only its list of meetings scrolls, between **New meeting** and search above and the footer below.
  Code: `.sidebar`
- While you are scrolled up, the jump control floats at the bottom of the pane. So you can still read the lines of the transcript behind it.
  Code: `.transcript-jump`

### `src/styles/buttons.css`

- This rule must come after `.button.danger`. If not, a disabled button stays red.
  Code: `.button.danger:disabled`

### `src/styles/meeting-list.css`

- The color of a selected row makes muted text less clear than the 4.5:1 contrast limit. So selected rows show their details in the secondary color.
  Code: `.meeting-item[aria-current="page"] .meeting-meta,`

### `src/styles/context-menu.css`

- As in a macOS menu, no item is highlighted until you point at it or use the keyboard. The first item has focus from the start, so the arrow keys work. But that first focus does not show.
  Code: `.context-menu-item:focus`

### `src/styles/model-choices.css`

- The color of the card lowers contrast. In dark mode, muted text drops to 4.0:1. A colored badge on a colored card also drops below 4.5:1 in dark mode.
  Code: `.installed-model.selected .model-details`

### `src/test/setup.ts`

- In a test: jsdom has `<dialog>`, but not its methods. The tests only need to open and close it. The webview gives the modal behavior (the page does not respond, and Escape closes the dialog). The script tests run without a DOM, so there is no dialog to add the methods to.
  Code: `if (typeof HTMLDialogElement !== "undefined" && !HTMLDialogElement.prototype.showModal)`

### `src/testing/fakeBackend.ts`

- Use synthetic data only. These fixtures also make the committed screenshots.
  Code: the whole file
- This trims the terms the same way as the real command, which also checks them.
  Code: `state.vocabulary = (terms as VocabularyTerm[]).map((t) => (`

## Decisions

### Where the window lists marked moments

#### Decision

A meeting with marks has a **Marks** tab after **Chat** (#403). The tab and the transcript read one shared copy of the lines and marks, in `OpenTranscriptProvider`.

#### Options

- **One shared copy, above the meeting and the transcript.** Both places always show the same text.
- **A second copy for the tab.** It needs no change to the transcript. But an edit or a rename sends no event, so one copy would show old text.
- **State in `App`, passed down.** This is also one copy. But then the whole window draws again for each new line.

#### Why

In a long meeting, you had to scroll through the transcript to find the lines that you marked. A list is only useful if it agrees with the transcript, so the two cannot have separate copies.

## Changes

- 2026-12-16: Merged from `20261202-user-interface-notes.md`.
- 2026-12-25: Added "Where the window lists marked moments".
