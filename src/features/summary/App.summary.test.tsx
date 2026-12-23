import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { savedSummary, seedMeeting, testModel } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

describe("App", () => {
  describe("summaries", () => {
    const summaryTab = () => within(screen.getByRole("tabpanel", { name: "Summary" }));

    async function openMeeting(title: string) {
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: new RegExp(title) }));
      await screen.findByRole("tab", { name: "My notes" });
      return user;
    }

    it("explains how to add a model and imports one", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.pick = "/Users/me/Downloads/Qwen3.5-4B-Q4_K_M.gguf";
      const user = await openMeeting("Sync");

      await user.click(screen.getByRole("tab", { name: "Summary" }));
      expect(await screen.findByRole("heading", { name: "Add a local AI model" })).toBeInTheDocument();
      await user.click(await screen.findByRole("button", { name: "Import model file" }));

      expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();
      expect(backend.state.model?.filePath).toBe("/Users/me/Downloads/Qwen3.5-4B-Q4_K_M.gguf");
    });

    it("leaves things unchanged when the file picker is cancelled", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.pick = null;
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      await user.click(await screen.findByRole("button", { name: "Import model file" }));

      await waitFor(() => expect(screen.getByRole("button", { name: "Import model file" })).toBeEnabled());
      expect(backend.state.dialogs).toEqual(["model file"]);
      expect(backend.state.model).toBeNull();
      expect(screen.getByRole("heading", { name: "Add a local AI model" })).toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("explains a file that isn't a model", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.importError = { kind: "invalid", message: "that file isn't a GGUF model" };
      backend.state.pick = "/tmp/notes.gguf";
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      await user.click(await screen.findByRole("button", { name: "Import model file" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("That file isn't a GGUF model.");
    });

    it("streams a summary and then shows the saved notes", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      const user = await openMeeting("Sync");

      await user.click(screen.getByRole("button", { name: "Summarize" }));

      expect(screen.getByRole("tab", { name: "Summary" })).toHaveAttribute("aria-selected", "true");
      expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
      emit("summary:progress", { meetingId: 1, stage: "reading", part: 1, parts: 3 });
      expect(screen.getByText("Reading the transcript, part 1 of 3…")).toBeInTheDocument();
      emit("summary:progress", { meetingId: 1, stage: "writing" });
      emit("summary:text", { meetingId: 1, text: "## Decisions\n- Ship " });
      emit("summary:text", { meetingId: 1, text: "Friday" });
      expect(screen.getByRole("heading", { name: "Decisions" })).toBeInTheDocument();
      expect(screen.getByText("Ship Friday")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Summarizing…" })).toBeDisabled();

      emit("summary:done", { meetingId: 1, summary: savedSummary(1, "## Decisions\n- Ship Friday") });

      expect(await screen.findByText("Summary of the whole meeting")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled();
    });

    it("shows the title a summary gives an untitled meeting", async () => {
      const backend = fakeBackend([seedMeeting(1, "Untitled meeting")]);
      backend.state.model = testModel();
      const user = await openMeeting("Untitled meeting");
      await user.click(screen.getByRole("button", { name: "Summarize" }));

      emit("summary:done", { meetingId: 1, summary: savedSummary(1, "- Cut travel"), title: "Budget review" });

      await waitFor(() => expect(screen.getByLabelText("Meeting title")).toHaveValue("Budget review"));
      expect(within(sidebar()).getByRole("button", { name: /Budget review/ })).toBeInTheDocument();
    });

    it("names a meeting in the sidebar while another meeting is open", async () => {
      fakeBackend([seedMeeting(1, "Untitled meeting"), seedMeeting(2, "Standup")]);
      await openMeeting("Standup");

      emit("summary:done", { meetingId: 1, summary: savedSummary(1, "- Cut travel"), title: "Budget review" });

      expect(await within(sidebar()).findByRole("button", { name: /Budget review/ })).toBeInTheDocument();
      expect(screen.getByLabelText("Meeting title")).toHaveValue("Standup");
    });

    it("keeps a title you're typing when a summary names the meeting", async () => {
      const backend = fakeBackend([seedMeeting(1, "Untitled meeting")]);
      const user = await openMeeting("Untitled meeting");
      const field = screen.getByLabelText("Meeting title");
      await user.clear(field);
      await user.type(field, "Mine");

      emit("summary:done", { meetingId: 1, summary: savedSummary(1, "- Cut travel"), title: "Budget review" });
      await within(sidebar()).findByRole("button", { name: /Budget review/ });
      expect(field).toHaveValue("Mine");
      await user.tab();

      expect(await within(sidebar()).findByRole("button", { name: /Mine/ })).toBeInTheDocument();
      expect(backend.get(1)?.title).toBe("Mine");
    });

    it("labels the button and the result as partial while recording", async () => {
      const backend = fakeBackend([seedMeeting(1, "Live")]);
      backend.state.model = testModel();
      backend.state.recording = 1;
      backend.state.summaries.set(1, savedSummary(1, "- so far", false));
      const user = await openMeeting("Live");

      expect(screen.getByRole("button", { name: "Summarize so far" })).toBeInTheDocument();
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await screen.findByText("Partial summary, up to 00:12:34 into the meeting.")).toBeInTheDocument();
    });

    it("cancels a running summary", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("button", { name: "Summarize" }));

      await user.click(await screen.findByRole("button", { name: "Cancel" }));
      emit("summary:failed", { meetingId: 1, message: "the summary was cancelled", cancelled: true });

      expect(backend.state.cancelled).toBe(true);
      expect(await screen.findByText("Summary cancelled.")).toBeInTheDocument();
    });

    it("shows why a summary couldn't start", async () => {
      const backend = fakeBackend([seedMeeting(1, "Empty")]);
      backend.state.model = testModel();
      backend.state.summarizeError = {
        kind: "conflict",
        message: "there's nothing to summarize yet. Record the meeting or write some notes first",
      };
      const user = await openMeeting("Empty");

      await user.click(screen.getByRole("button", { name: "Summarize" }));

      expect(await screen.findByText(/There's nothing to summarize yet/)).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled();
    });

    it("keeps unsaved notes when switching tabs", async () => {
      fakeBackend([seedMeeting(1, "Sync")]);
      const user = await openMeeting("Sync");

      await user.type(screen.getByLabelText("Meeting notes"), "draft idea");
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      await user.click(screen.getByRole("tab", { name: "My notes" }));

      expect(screen.getByLabelText("Meeting notes")).toHaveValue("draft idea");
    });

    it("shows a summary that started when the recording stopped", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();

      emit("summary:progress", { meetingId: 1, stage: "loading" });

      expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Summarizing…" })).toBeDisabled();
      emit("summary:done", { meetingId: 1, summary: savedSummary(1, "## Decisions\n- Ship Friday") });
      expect(await screen.findByText("Summary of the whole meeting")).toBeInTheDocument();
    });

    it("switches to the summary when one starts after the recording stops", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Chat" }));

      emit("summary:progress", { meetingId: 1, stage: "loading" });

      expect(await screen.findByRole("tab", { name: "Summary", selected: true })).toBeInTheDocument();
      expect(screen.getByText("Loading the model…")).toBeVisible();
    });

    it("switches to the summary to explain there's nothing to summarize after the recording stops", async () => {
      const backend = fakeBackend([seedMeeting(1, "Empty")]);
      backend.state.model = testModel();
      await openMeeting("Empty");

      emit("summary:failed", {
        meetingId: 1,
        message: "there's nothing to summarize yet. Record the meeting or write some notes first",
        cancelled: false,
      });

      expect(await screen.findByRole("tab", { name: "Summary", selected: true })).toBeInTheDocument();
      expect(screen.getByRole("alert")).toHaveTextContent("Couldn't write the summary: there's nothing to summarize yet.");
    });

    it("stays on your notes when another meeting's summary starts or fails", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync"), seedMeeting(2, "Other")]);
      backend.state.model = testModel();
      await openMeeting("Sync");

      emit("summary:progress", { meetingId: 2, stage: "loading" });
      emit("summary:failed", { meetingId: 2, message: "the model couldn't load", cancelled: false });

      await waitFor(() => expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled());
      expect(screen.getByRole("tab", { name: "My notes", selected: true })).toBeInTheDocument();
    });

    it("explains why a summary started when the recording stopped failed", async () => {
      const backend = fakeBackend([seedMeeting(1, "Empty")]);
      backend.state.model = testModel();
      const user = await openMeeting("Empty");
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      await screen.findByText(/No summary yet/);

      emit("summary:failed", {
        meetingId: 1,
        message: "there's nothing to summarize yet. Record the meeting or write some notes first",
        cancelled: false,
      });

      expect(await screen.findByRole("alert")).toHaveTextContent(
        "Couldn't write the summary: there's nothing to summarize yet.",
      );
      expect(screen.getByRole("button", { name: "Summarize" })).toBeEnabled();
    });

    it("resumes showing a summary that was already running", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      backend.state.summarizing = 1;
      const user = await openMeeting("Sync");

      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
    });

    it("downloads the recommended model with progress", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await summaryTab().findByText("Recommended")).toBeInTheDocument();
      await user.click(within(screen.getByRole("group", { name: "Qwen3.5 4B" })).getByRole("button", { name: "Download (2.7 GB)" }));

      expect(backend.state.downloading).toBe(true);
      emit("model:download-progress", {
        modelId: "qwen3.5-4b-q4_k_m",
        phase: "downloading",
        received: 1_370_468_944,
        total: 2_740_937_888,
      });
      expect(screen.getByRole("status")).toHaveTextContent("1.4 GB of 2.7 GB (50%)");
      expect(screen.getByRole("progressbar", { name: "Downloading Qwen3.5 4B" })).toHaveAttribute("value", "1370468944");
      emit("model:download-progress", { modelId: "qwen3.5-4b-q4_k_m", phase: "verifying" });
      expect(summaryTab().getByText("Verifying the download…")).toBeInTheDocument();

      emit("model:download-done", { model: testModel() });

      expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();
    });

    it("lists every model with a description and recommends only Qwen3.5 4B", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await summaryTab().findByText("The most detailed summaries. Slower, and uses more memory.")).toBeInTheDocument();
      expect(summaryTab().getByText("Fast and light, with detailed summaries. A good fit for most meetings.")).toBeInTheDocument();
      expect(summaryTab().getAllByText("Recommended")).toHaveLength(1);
      const qwen = screen.getByRole("group", { name: "Qwen3.5 9B" });

      await user.click(within(qwen).getByRole("button", { name: "Download (5.7 GB)" }));

      expect(backend.state.downloadedId).toBe("qwen3.5-9b-q4_k_m");
    });

    it("shows where each model comes from and opens its Hugging Face page", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      const qwen = await screen.findByRole("group", { name: "Qwen3.5 9B" });
      expect(qwen).toHaveTextContent("unsloth/Qwen3.5-9B-GGUF - Q4_K_M - 99a1b21");
      await user.click(within(qwen).getByRole("button", { name: "unsloth/Qwen3.5-9B-GGUF" }));

      expect(backend.state.openedModelPage).toBe("qwen3.5-9b-q4_k_m");
    });

    it("explains when a model's page can't be opened", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.openModelPageError = { kind: "unavailable", message: "couldn't open the model's Hugging Face page" };
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      await user.click(await screen.findByRole("button", { name: "unsloth/Qwen3.5-4B-GGUF" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't open the model's Hugging Face page");
    });

    it("offers to resume a partial download", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.partialBytes = 1_200_000_000;
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await screen.findByRole("button", { name: "Resume download (1.2 of 2.7 GB)" })).toBeInTheDocument();
    });

    it("cancels a download and explains a failed one", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      const user = await openMeeting("Sync");
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      await user.click(within(await screen.findByRole("group", { name: "Qwen3.5 4B" })).getByRole("button", { name: "Download (2.7 GB)" }));

      await user.click(await screen.findByRole("button", { name: "Cancel" }));
      expect(backend.state.downloadCancelled).toBe(true);
      backend.state.downloading = false;
      backend.state.partialBytes = 400_000_000;
      emit("model:download-failed", { modelId: "qwen3.5-4b-q4_k_m", message: "the download was cancelled", cancelled: true });
      expect(await screen.findByRole("button", { name: "Resume download (0.4 of 2.7 GB)" })).toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();

      emit("model:download-failed", {
        modelId: "qwen3.5-4b-q4_k_m",
        message: "there isn't enough free disk space for this model",
        cancelled: false,
      });
      expect(await screen.findByRole("alert")).toHaveTextContent("There isn't enough free disk space for this model.");
    });

    it("picks up a download already in progress", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.downloading = true;
      backend.state.partialBytes = 274_093_789;
      const user = await openMeeting("Sync");

      await user.click(screen.getByRole("tab", { name: "Summary" }));

      expect(await summaryTab().findByText(/0.3 GB of 2.7 GB \(10%\)/)).toBeInTheDocument();
    });
  });
});
