import { expect, test, type Locator, type Page } from "@playwright/test";

const NOW = new Date("2026-10-06T15:30:00-05:00");

async function open(page: Page, scene: string) {
  await page.clock.setFixedTime(NOW);
  await page.goto(`/preview.html?scene=${scene}`);
}

function sidebar(page: Page) {
  return page.getByRole("navigation", { name: "Meetings" });
}

async function openMeeting(page: Page, title: string) {
  await sidebar(page).getByRole("button", { name: new RegExp(title) }).click();
  await expect(page.getByLabel("Meeting title")).toHaveValue(title);
}

test("empty", async ({ page }) => {
  await open(page, "empty");
  await expect(page.getByRole("heading", { name: "Start your first meeting" })).toBeVisible();
  await expect(page).toHaveScreenshot("empty.png");
});

test("crash", async ({ page }) => {
  await open(page, "crash");
  await expect(page.getByRole("heading", { name: "Earshot Notes ran into a problem" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Reload" })).toBeFocused();
  await expect(page).toHaveScreenshot("crash.png");
});

test("recording overlay", async ({ page }) => {
  await open(page, "overlay");
  const overlay = page.getByRole("button", { name: "Recording. Open Earshot Notes" });
  const lastBar = page.locator(".overlay-bar").last();
  await expect
    .poll(async () => {
      await page.evaluate(() => (window as { showOverlayLevels?: () => Promise<void> }).showOverlayLevels?.());
      return lastBar.evaluate((bar) => bar.style.height);
    })
    .not.toBe("12%");
  await expect(overlay).toHaveScreenshot("overlay.png");
});

test("recording overlay under the mouse", async ({ page }) => {
  await open(page, "overlay-hover");
  const stop = page.getByRole("button", { name: "Stop recording" });
  await expect
    .poll(async () => {
      await page.evaluate(() => (window as { showOverlayHover?: () => Promise<void> }).showOverlayHover?.());
      return stop.isVisible();
    })
    .toBe(true);
  await expect(page.getByRole("button", { name: "Mute your microphone" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Mark important moment" })).toBeVisible();
  await expect(page.locator(".preview-overlay")).toHaveScreenshot("overlay-hover.png");
});

test("the overlay keeps four fixed slots across hover and mute changes", async ({ page }) => {
  await open(page, "overlay");
  const panel = page.locator(".preview-overlay");
  const wave = page.locator(".overlay-open");
  const mark = page.locator(".overlay-mark");
  const mute = page.locator(".overlay-mute");
  const stop = page.locator(".overlay-stop");
  await expect(panel).toHaveCSS("height", "154px");
  const frame = (await panel.boundingBox())!;
  const slot = (offset: number) => ({ x: frame.x, y: frame.y + offset, width: 34, height: 34 });
  expect(await wave.boundingBox()).toEqual(slot(80));
  await expect(mute).toBeHidden();
  await expect(stop).toBeHidden();

  const hover = (inside: boolean) =>
    page.evaluate((value) => (window as { showOverlayHover?: (hovered: boolean) => Promise<void> }).showOverlayHover?.(value), inside);
  await expect.poll(async () => {
    await hover(true);
    return stop.isVisible();
  }).toBe(true);
  expect(await mark.boundingBox()).toEqual(slot(0));
  expect(await mute.boundingBox()).toEqual(slot(40));
  expect(await wave.boundingBox()).toEqual(slot(80));
  expect(await stop.boundingBox()).toEqual(slot(120));
  await hover(false);
  await expect(mute).toBeHidden();
  await expect(stop).toBeHidden();
  expect(await wave.boundingBox()).toEqual(slot(80));
  await hover(true);
  await expect(stop).toBeVisible();

  await page.evaluate(() => (window as { showOverlayMuted?: () => Promise<void> }).showOverlayMuted?.());
  await expect(mute).toHaveAttribute("aria-pressed", "true");
  await hover(false);
  await expect(stop).toBeHidden();
  expect(await mute.boundingBox()).toEqual(slot(40));
  expect(await wave.boundingBox()).toEqual(slot(80));
  expect(await panel.boundingBox()).toEqual(frame);
});

for (const [scene, status] of [
  ["overlay-marked", "Moment marked."],
  ["overlay-mark-failed", "The moment isn't marked."],
]) {
  test(`recording overlay after a mark: ${scene}`, async ({ page }) => {
    await page.clock.install({ time: NOW });
    await page.goto(`/preview.html?scene=${scene}`);
    const mark = page.getByRole("button", { name: "Mark important moment" });
    await expect
      .poll(async () => {
        await page.evaluate(() => (window as { showOverlayHover?: () => Promise<void> }).showOverlayHover?.());
        return mark.isVisible();
      })
      .toBe(true);
    await page.clock.pauseAt(new Date(NOW.getTime() + 60_000));
    await mark.click();
    await expect(page.getByRole("status")).toHaveText(status);
    await expect(page.locator(".preview-overlay")).toHaveScreenshot(`${scene}.png`);
  });
}

test("recording overlay while muted", async ({ page }) => {
  await open(page, "overlay-muted");
  const mute = page.getByRole("button", { name: "Mute your microphone" });
  await expect
    .poll(async () => {
      await page.evaluate(() => (window as { showOverlayMuted?: () => Promise<void> }).showOverlayMuted?.());
      return mute.getAttribute("aria-pressed");
    })
    .toBe("true");
  await expect(page.locator(".preview-overlay")).toHaveScreenshot("overlay-muted.png");
});

test("setup", async ({ page }) => {
  await open(page, "setup");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(page).toHaveScreenshot("setup.png");
});

test("setup while a found model is checked", async ({ page }) => {
  await open(page, "setup-verifying");
  await expect(page.getByText("Verifying the download…")).toBeVisible();
  await expect(page).toHaveScreenshot("setup-verifying.png");
});

test("meeting", async ({ page }) => {
  await open(page, "meeting");
  await openMeeting(page, "Design sync");
  await expect(page.getByText("Thursday works.", { exact: false })).toBeVisible();
  await expect(page).toHaveScreenshot("meeting.png");
});

test("meeting menu", async ({ page }) => {
  await open(page, "meeting");
  await openMeeting(page, "Design sync");
  const meeting = sidebar(page).getByRole("button", { name: /^Launch planning,/ });
  const box = (await meeting.boundingBox())!;
  await page.mouse.click(box.x + 60, box.y + box.height / 2, { button: "right" });
  await expect(page.getByRole("menuitem", { name: "Export" })).toBeFocused();
  await expect(page).toHaveScreenshot("meeting-menu.png");
});

test("the meeting menu highlights an item only on hover or from the keyboard", async ({ page }) => {
  await open(page, "meeting");
  await openMeeting(page, "Design sync");
  const meeting = sidebar(page).getByRole("button", { name: /^Launch planning,/ });
  const exportItem = page.getByRole("menuitem", { name: "Export" });
  const background = () => exportItem.evaluate((item) => getComputedStyle(item).backgroundColor);
  const box = (await meeting.boundingBox())!;

  await page.mouse.click(box.x + 60, box.y + box.height / 2, { button: "right" });
  await expect(exportItem).toBeFocused();
  const plain = await background();
  expect(plain).toBe("rgba(0, 0, 0, 0)");

  await exportItem.hover();
  expect(await background()).not.toBe(plain);

  await page.keyboard.press("Escape");
  await page.mouse.move(0, 0);
  await meeting.focus();
  await page.keyboard.press("Shift+F10");
  await expect(exportItem).toBeFocused();
  expect(await background()).not.toBe(plain);
});

test("delete dialog", async ({ page }) => {
  await open(page, "meeting");
  await openMeeting(page, "Design sync");
  await page.getByRole("button", { name: "Delete", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Delete “Design sync”?" })).toBeVisible();
  await expect(page).toHaveScreenshot("delete-dialog.png");
});

test("the meeting's Delete button is red like the dialog's, without a border", async ({ page }) => {
  await open(page, "meeting");
  await openMeeting(page, "Design sync");
  const style = (element: Locator) =>
    element.evaluate((button) => {
      const { color, borderColor } = getComputedStyle(button);
      return { color, borderColor };
    });
  const deleteButton = page.getByRole("button", { name: "Delete", exact: true });
  const header = await style(deleteButton);

  await deleteButton.click();
  const dialog = await style(page.getByRole("button", { name: "Delete meeting" }));

  expect(header.color).toBe(dialog.color);
  expect(header.borderColor).toBe("rgba(0, 0, 0, 0)");
});

test("summary", async ({ page }) => {
  await open(page, "summary");
  await openMeeting(page, "Design sync");
  await page.getByRole("tab", { name: "Summary" }).click();
  await expect(page.getByRole("heading", { name: "Decisions" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Copy", exact: true })).toBeVisible();
  await expect(page).toHaveScreenshot("summary.png");
});

test("copied summary", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.clock.install({ time: NOW });
  await open(page, "summary");
  await openMeeting(page, "Design sync");
  await page.getByRole("tab", { name: "Summary" }).click();
  await page.clock.pauseAt(new Date(NOW.getTime() + 60_000));
  await page.getByRole("button", { name: "Copy", exact: true }).click();
  await expect(page.getByText("Copied", { exact: true })).toBeVisible();
  const markdown = await page.evaluate(() => navigator.clipboard.readText());
  expect(markdown).toMatch(/^# Design sync, October 6, 2026\n\n## Decisions\n/);
  await expect(page).toHaveScreenshot("summary-copied.png");
});

test("edited summary", async ({ page }) => {
  await open(page, "summary-edited");
  await openMeeting(page, "Design sync");
  await page.getByRole("tab", { name: "Summary" }).click();
  await expect(page.getByText("Edited", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Restore previous version" })).toBeVisible();
  await expect(page).toHaveScreenshot("summary-edited.png");
});

test("edited summary that the meeting went past", async ({ page }) => {
  await open(page, "summary-outdated");
  await openMeeting(page, "Design sync");
  await page.getByRole("tab", { name: "Summary" }).click();
  await expect(page.getByText("Partial summary, up to 00:12:34 into the meeting.")).toBeVisible();
  await expect(page.getByText("To cover the rest, click Summarize.")).toBeVisible();
  await expect(page).toHaveScreenshot("summary-outdated.png");
});

test("summary editor", async ({ page }) => {
  await open(page, "summary");
  await openMeeting(page, "Design sync");
  await page.getByRole("tab", { name: "Summary" }).click();
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("textbox", { name: "Summary text" })).toBeFocused();
  await expect(page.getByRole("button", { name: "Save" })).toBeInViewport();
  await expect(page).toHaveScreenshot("summary-editor.png");
});

test("replace an edited summary", async ({ page }) => {
  await open(page, "summary-edited");
  await openMeeting(page, "Design sync");
  await page.getByRole("button", { name: "Summarize" }).click();
  await expect(page.getByRole("dialog", { name: "Replace your edited summary?" })).toBeVisible();
  await expect(page).toHaveScreenshot("summary-replace.png");
});

test("lose the edits of the version before", async ({ page }) => {
  await open(page, "summary-restored");
  await openMeeting(page, "Design sync");
  await page.getByRole("button", { name: "Summarize" }).click();
  await expect(page.getByRole("dialog", { name: "Lose your earlier edits?" })).toBeVisible();
  await expect(page).toHaveScreenshot("summary-lose-edits.png");
});

test("partial summary that can't be copied", async ({ page }) => {
  await page.addInitScript(() => {
    navigator.clipboard.write = () => Promise.reject(new Error("denied"));
  });
  await open(page, "summary-partial");
  await openMeeting(page, "Design sync");
  await page.getByRole("tab", { name: "Summary" }).click();
  await expect(page.getByText("Partial summary, up to 00:12:34 into the meeting.")).toBeVisible();
  await page.getByRole("button", { name: "Copy", exact: true }).click();
  await expect(page.getByRole("alert")).toHaveText("Earshot Notes couldn't copy the summary. Try again.");
  await expect(page).toHaveScreenshot("summary-copy-failed.png");
});

test("chat", async ({ page }) => {
  await open(page, "chat");
  await openMeeting(page, "Design sync");
  await page.getByRole("tab", { name: "Chat" }).click();
  await expect(page.getByRole("button", { name: "Show 0:37 in the transcript" })).toBeVisible();
  await expect(page).toHaveScreenshot("chat.png");
});

test("recording", async ({ page }) => {
  await open(page, "recording");
  await openMeeting(page, "Customer call");
  await expect(page.getByText("Transcripts, mostly in Markdown.")).toBeVisible();
  await page.evaluate(() =>
    (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } })
      .__TAURI_INTERNALS__.invoke("plugin:event|emit", {
        event: "transcript:preview",
        payload: { meetingId: 6, source: "them", startMs: 28_000, text: "We'd want the import to keep the speaker" },
      }),
  );
  await expect(page.getByText("We'd want the import to keep the speaker")).toBeVisible();
  await expect(page).toHaveScreenshot("recording.png");
});

test("recording-muted", async ({ page }) => {
  await open(page, "recording-muted");
  await openMeeting(page, "Customer call");
  await expect(page.getByText("Your microphone is muted in Earshot Notes.")).toBeVisible();
  await expect(page).toHaveScreenshot("recording-muted.png");
});

test("marked lines", async ({ page }) => {
  await open(page, "marked-lines");
  await openMeeting(page, "Customer call");
  const transcript = page.getByRole("complementary", { name: "Transcript" });
  const marked = transcript.getByText("Good. What happens when two people talk at once?");
  await expect(marked).toHaveCSS("font-weight", "700");
  await expect(transcript.getByText("Thanks for making time today.")).toHaveCSS("font-weight", "400");
  await marked.hover();
  await expect(transcript.locator("li:hover .segment-actions")).toHaveCSS("opacity", "1");
  await expect(transcript.getByRole("button", { name: "Remove mark from line at 0:48" })).toBeVisible();
  await expect(page).toHaveScreenshot("marked-lines.png");
});

test("marks tab", async ({ page }) => {
  await open(page, "marks-tab");
  await openMeeting(page, "Customer call");
  await page.getByRole("tab", { name: "Marks" }).click();
  const marks = page.getByRole("tabpanel", { name: "Marks" });
  await expect(marks.getByRole("listitem")).toHaveCount(3);
  await expect(marks.getByText("Transcripts, mostly in Markdown.").first()).toBeVisible();
  await expect(marks.getByText("No speech near this mark.")).toBeVisible();
  await expect(page).toHaveScreenshot("marks-tab.png");
});

test("recording-scrolled", async ({ page }) => {
  await open(page, "recording-scrolled");
  await openMeeting(page, "Customer call");
  await expect(page.getByText("Let's make that the first import to try next week.")).toBeVisible();

  await page.locator(".transcript-panel").evaluate((pane) => pane.scrollTo(0, 0));
  await expect(page.getByRole("button", { name: "Jump to latest" })).toBeVisible();
  await expect(page).toHaveScreenshot("recording-scrolled.png");
});

test("settings", async ({ page }) => {
  await open(page, "settings");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Settings" })).toBeVisible();
  await expect(page.getByLabel("Record from")).toBeVisible();
  await expect(page).toHaveScreenshot("settings.png");
});

test("settings while a model file is imported", async ({ page }) => {
  await open(page, "model-import");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Import model file" }).click();
  await page.evaluate(
    (importId) =>
      (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } })
        .__TAURI_INTERNALS__.invoke("plugin:event|emit", {
          event: "model:import-progress",
          payload: { importId, step: "checking", done: 2_100_000_000, total: 5_000_000_000 },
        }),
    NOW.getTime(),
  );
  const cancel = page.getByRole("button", { name: "Cancel import" });
  await cancel.scrollIntoViewIfNeeded();
  await expect(cancel).toBeInViewport();
  await expect(page.getByText("Checking the file: 2.1 GB of 5.0 GB (42%)")).toBeVisible();
  await expect(page).toHaveScreenshot("model-import.png");
});

test("named speakers", async ({ page }) => {
  await open(page, "speaker-names");
  await openMeeting(page, "Partner call");
  const transcript = page.getByRole("complementary", { name: "Transcript" });
  await expect(transcript.locator(".speaker", { hasText: "Ava Stone" })).toBeVisible();
  await expect(transcript.locator(".speaker", { hasText: "Ben Ito" })).toBeVisible();
  await expect(page).toHaveScreenshot("named-speakers.png");
});

test("speaker colors", async ({ page }) => {
  await open(page, "speaker-colors");
  await openMeeting(page, "Team review");
  const transcript = page.getByRole("complementary", { name: "Transcript" });
  await expect(transcript.locator(".speaker", { hasText: "Ava Stone" })).toHaveClass(/speaker-color-1\b/);
  await expect(transcript.locator(".speaker", { hasText: "Jae Park" })).toHaveClass(/speaker-color-10\b/);
  const eleventh = transcript.locator(".speaker", { hasText: "Kit Moreno" });
  await expect(eleventh).toHaveClass(/speaker-color-1\b/);
  await expect(eleventh).toBeInViewport();
  await expect(page).toHaveScreenshot("speaker-colors.png");
});

test("speaker names setting", async ({ page }) => {
  await open(page, "speaker-names");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  const section = page.getByRole("region", { name: "Speaker names" });
  await expect(section.getByRole("checkbox", { name: "Name speakers in Zoom calls Beta" })).toBeChecked();
  await expect(section.getByRole("checkbox", { name: "Name speakers in Slack huddles Beta" })).toBeChecked();
  await expect(section.getByRole("button", { name: "Allow" })).toBeVisible();
  await section.getByRole("heading", { name: "Speaker names" }).evaluate((heading) => heading.scrollIntoView());
  await expect(page).toHaveScreenshot("speaker-names-setting.png");
});

test("voice groups setting", async ({ page }) => {
  await open(page, "voice-groups");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  const section = page.getByRole("region", { name: "Speaker names" });
  await expect(section.getByRole("checkbox", { name: "Group speakers by voice Beta" })).toBeChecked();
  await expect(section.getByRole("progressbar", { name: "Downloading the voice model" })).toBeVisible();
  await section
    .getByRole("checkbox", { name: "Group speakers by voice Beta" })
    .evaluate((box) => box.scrollIntoView({ block: "center" }));
  await expect(page).toHaveScreenshot("voice-groups-setting.png");
});

test("rename speaker", async ({ page }) => {
  await open(page, "rename-speaker");
  await openMeeting(page, "Partner call");
  await page.getByRole("button", { name: "Rename Ben Ito" }).first().click();
  const dialog = page.getByRole("dialog", { name: "Rename Ben Ito" });
  await dialog.getByRole("combobox", { name: "Name" }).fill("Ava Stone");
  await expect(dialog.getByRole("button", { name: "Merge" })).toBeVisible();
  await expect(page).toHaveScreenshot("rename-speaker.png");
});

test("edit line", async ({ page }) => {
  await open(page, "edit-line");
  await openMeeting(page, "Partner call");
  const transcript = page.getByRole("complementary", { name: "Transcript" });
  await expect(transcript.getByText("Edited")).toBeVisible();
  const edit = transcript.getByRole("button", { name: "Edit line at 0:02" });
  const actions = edit.locator("..");
  await expect(actions).toHaveCSS("opacity", "0");
  await transcript.getByText("Thanks for making time today, Priya.").hover();
  await expect(actions).toHaveCSS("opacity", "1");
  await edit.click();
  const dialog = page.getByRole("dialog", { name: "Edit line" });
  await expect(dialog.getByRole("button", { name: "Restore original" })).toBeVisible();
  await expect(page).toHaveScreenshot("edit-line.png");
});

test("vocabulary offer", async ({ page }) => {
  await open(page, "vocabulary-offer");
  await openMeeting(page, "Billing review");
  await page.getByText("The invoices are in blue fin ledger now.").hover();
  await page.getByRole("button", { name: "Edit line at 0:02" }).click();
  const field = page.getByRole("dialog", { name: "Edit line" }).getByRole("textbox", { name: "What was said" });
  await field.fill("The invoices are in Bluefin Ledger now.");
  await field.press("Enter");
  const offer = page.getByRole("dialog", { name: "Correct this everywhere?" });
  await expect(offer.getByText("This changes 12 lines in 4 meetings")).toBeVisible();
  await expect(page).toHaveScreenshot("vocabulary-offer.png");
});

test("voice groups failure", async ({ page }) => {
  await open(page, "voice-groups-failed");
  await openMeeting(page, "Partner call");
  await expect(page.getByText(/weren't grouped by voice/)).toBeVisible();
  await expect(page).toHaveScreenshot("voice-groups-failed.png");
});

test("zoom window details", async ({ page }) => {
  await open(page, "zoom-details");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Copy Zoom window details" }).click();
  await expect(page.getByRole("dialog", { name: "Zoom window details" })).toBeVisible();
  await expect(page).toHaveScreenshot("zoom-window-details.png");
});

test("slack window details", async ({ page }) => {
  await open(page, "slack-details");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Copy Slack window details" }).click();
  await expect(page.getByRole("dialog", { name: "Slack window details" })).toBeVisible();
  await expect(page).toHaveScreenshot("slack-window-details.png");
});

test("summary instructions", async ({ page }) => {
  await open(page, "settings");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  const section = page.getByRole("region", { name: "Summaries" });
  await section.getByRole("button", { name: "Customize" }).click();
  await expect(section.getByRole("textbox", { name: "Your summary instructions" })).toBeVisible();
  await section.getByRole("heading", { name: "Summaries" }).evaluate((heading) => heading.scrollIntoView());
  await expect(page).toHaveScreenshot("summary-instructions.png");
});

test("settings scroll inside their pane, not the window", async ({ page }) => {
  await open(page, "settings");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  await expect(page.getByLabel("Record from")).toBeVisible();

  await page.locator(".workspace").evaluate((pane) => pane.scrollTo(0, pane.scrollHeight));

  const size = await page.evaluate(() => ({
    height: document.scrollingElement!.scrollHeight,
    window: window.innerHeight,
  }));
  expect(size.height).toBeLessThanOrEqual(size.window);
});

test("settings fill the window beside the meeting list as it resizes", async ({ page }) => {
  await open(page, "settings");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Settings" })).toBeVisible();
  await expect(page.getByRole("complementary", { name: "Transcript" })).toHaveCount(0);

  for (const width of [1200, 900]) {
    await page.setViewportSize({ width, height: 780 });
    const sidebarBox = await page.locator(".sidebar").boundingBox();
    const workspace = await page.locator(".workspace").boundingBox();
    expect(workspace!.x).toBe(sidebarBox!.x + sidebarBox!.width);
    expect(workspace!.x + workspace!.width).toBe(width);
  }
});

test("search matches", async ({ page }) => {
  await open(page, "search");
  await page.getByRole("searchbox", { name: "Search meetings" }).fill("onboarding");
  await sidebar(page).getByRole("button", { name: "3 more matches" }).click();
  await expect(sidebar(page).getByRole("button", { name: /^Summary:/ })).toHaveCount(2);
  await expect(sidebar(page).getByRole("button", { name: /^Transcript:/ })).toBeVisible();
  await sidebar(page).getByRole("button", { name: /^My notes:/ }).click();
  const notes = page.getByLabel("Meeting notes");
  await expect(notes).toBeFocused();
  await expect
    .poll(() => notes.evaluate((field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd)))
    .toBe("- Onboarding copy is final once Megan signs off");
  await expect(page).toHaveScreenshot("search.png");
});

test("the meeting list scrolls while New meeting, search, and Settings stay put", async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 420 });
  await open(page, "meeting");
  const newMeeting = page.getByRole("button", { name: "New meeting" });
  const settings = sidebar(page).getByRole("button", { name: "Settings" });
  const list = page.locator(".sidebar-list");
  await expect(newMeeting).toBeVisible();
  const before = { top: await newMeeting.boundingBox(), bottom: await settings.boundingBox() };

  const scrolled = await list.evaluate((pane) => {
    pane.scrollTo(0, pane.scrollHeight);
    return pane.scrollTop;
  });

  expect(scrolled, "the list should overflow at this height").toBeGreaterThan(0);
  expect(await newMeeting.boundingBox()).toEqual(before.top);
  expect(await settings.boundingBox()).toEqual(before.bottom);
  await expect(page.getByRole("searchbox")).toBeInViewport();
  await expect(settings).toBeInViewport();
});

test("recovery key", async ({ page }) => {
  await open(page, "recovery-key");
  await expect(page.getByRole("heading", { name: "Save your recovery key" })).toBeVisible();
  await expect(page.getByRole("button")).toHaveText(["Copy", "OK"]);
  await expect(page).toHaveScreenshot("recovery-key.png");
});

test("recovery screen", async ({ page }) => {
  await open(page, "recovery-screen");
  await expect(page.getByRole("heading", { name: "Enter your recovery key" })).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Recovery key" })).toBeFocused();
  await expect(page).toHaveScreenshot("recovery-screen.png");
});

test("recovery screen after a wrong key", async ({ page }) => {
  await open(page, "recovery-screen");
  await page.getByRole("textbox", { name: "Recovery key" }).fill("7M4Q-0D9X-K2VT");
  await page.getByRole("button", { name: "Open my meetings" }).click();
  await expect(page.getByRole("alert")).toHaveText("This recovery key is for a different database.");
  await expect(page).toHaveScreenshot("recovery-screen-wrong-key.png");
});

test("continue without the meetings", async ({ page }) => {
  await open(page, "recovery-screen");
  await page.getByRole("button", { name: "Continue without my meetings" }).click();
  await expect(page.getByRole("dialog", { name: "Continue without your meetings?" })).toBeVisible();
  await expect(page).toHaveScreenshot("recovery-screen-continue.png");
});

test("meetings that couldn't be opened", async ({ page }) => {
  await open(page, "meetings-not-opened");
  await expect(page.getByRole("button", { name: "Try again" })).toBeVisible();
  await expect(page).toHaveScreenshot("meetings-not-opened.png");
});

test("encrypting the meetings", async ({ page }) => {
  await open(page, "encrypting-meetings");
  await expect(page.getByRole("heading", { name: "Encrypting your meetings" })).toBeVisible();
  await expect(page).toHaveScreenshot("encrypting-meetings.png");
});

test("access for AI apps", async ({ page }) => {
  await open(page, "ai-apps");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  const section = page.getByRole("region", { name: "AI apps" });
  await expect(section.getByRole("button", { name: "Copy setup prompt" })).toBeVisible();
  await section.getByRole("heading", { name: "AI apps" }).evaluate((heading) => heading.scrollIntoView());
  await expect(page).toHaveScreenshot("ai-apps.png");
});

test("encryption settings", async ({ page }) => {
  await open(page, "locked-meetings");
  await sidebar(page).getByRole("button", { name: "Settings" }).click();
  const encryption = page.getByRole("region", { name: "Encryption" });
  await encryption.getByRole("button", { name: "Show recovery key" }).click();
  await expect(encryption.getByRole("button", { name: "Hide" })).toBeVisible();
  await page.getByRole("region", { name: "Locked meetings" }).getByRole("button", { name: "Delete" }).click();
  await expect(page.getByRole("group", { name: "Delete locked meetings" })).toBeVisible();
  await encryption.getByRole("heading", { name: "Encryption" }).evaluate((heading) => heading.scrollIntoView());
  await expect(page).toHaveScreenshot("encryption-settings.png");
});
