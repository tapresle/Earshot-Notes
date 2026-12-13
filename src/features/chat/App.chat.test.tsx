import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { StrictMode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import chatQuestion from "../../../src-tauri/tests/fixtures/shared/chat-question.json";
import { chatExchange, seedMeeting, segment, testModel } from "../../testing/fakeBackend";
import { emit, fakeBackend, listenerCount, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

describe("App", () => {
  describe("chat", () => {
    const LAUNCH_SOURCES = [
      { kind: "transcript" as const, label: "S1", segmentId: 7, startMs: 65_000 },
      { kind: "notes" as const, label: "N1", text: "- Launch: May 4" },
    ];

    async function openChat(notes = "- Launch: May 4\n- Hiring: two roles", withModel = true) {
      const backend = fakeBackend(
        [seedMeeting(1, "Sync", notes)],
        [segment(7, 1, "them", 65_000, "The launch moves to May 4.")],
      );
      if (withModel) backend.state.model = testModel();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
      await user.click(await screen.findByRole("tab", { name: "Chat" }));
      return { backend, user };
    }

    it("asks a question, streams the answer, and shows it with its sources", async () => {
      const { backend, user } = await openChat();
      expect(await screen.findByText(/Ask a question about this meeting/)).toBeInTheDocument();

      await user.type(screen.getByLabelText("Ask about this meeting"), "When is the launch?{Enter}");

      expect(backend.state.asked).toEqual([{ meetingId: 1, question: "When is the launch?" }]);
      expect(screen.getByLabelText("Ask about this meeting")).toHaveValue("");
      expect(screen.getByText("Loading the model…")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Ask" })).toBeDisabled();
      emit("chat:progress", { meetingId: 1, stage: "writing" });
      emit("chat:text", { meetingId: 1, text: "It moves to May 4 [S1" });
      emit("chat:text", { meetingId: 1, text: "]." });
      expect(screen.getByText("Writing an answer…")).toBeInTheDocument();
      expect(screen.getByText("It moves to May 4.")).toBeInTheDocument();

      const [question, answer] = chatExchange(1, 1, "When is the launch?", "It moves to May 4 [S1, N1].", LAUNCH_SOURCES);
      emit("chat:done", { meetingId: 1, question, answer });

      expect(await screen.findByRole("button", { name: "Show 1:05 in the transcript" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Show this in My notes" })).toBeInTheDocument();
      expect(screen.getByText("When is the launch?")).toBeInTheDocument();
      expect(screen.queryByText("Writing an answer…")).not.toBeInTheDocument();
    });

    it("shows a saved conversation and leaves out labels it has no source for", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      backend.state.chats.set(1, chatExchange(1, 1, "Who owns QA?", "Dana [S1] and maybe Sam [S4].", LAUNCH_SOURCES));
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
      await user.click(await screen.findByRole("tab", { name: "Chat" }));

      const answer = (await screen.findByText(/Dana/)).closest(".chat-message") as HTMLElement;
      expect(answer).toHaveTextContent("Dana 1:05 and maybe Sam.");
      expect(within(answer).getAllByRole("button")).toHaveLength(1);
    });

    it("shows the cited line in the transcript", async () => {
      const { user } = await openChat();
      await user.type(screen.getByLabelText("Ask about this meeting"), "When?{Enter}");
      const [question, answer] = chatExchange(1, 1, "When?", "May 4 [S1].", LAUNCH_SOURCES);
      emit("chat:done", { meetingId: 1, question, answer });

      await user.click(await screen.findByRole("button", { name: "Show 1:05 in the transcript" }));

      const line = screen.getByText("The launch moves to May 4.").closest("li")!;
      expect(line).toHaveFocus();
      expect(line).toHaveClass("is-cited");
    });

    it("opens My notes at the cited passage", async () => {
      const { user } = await openChat("- Hiring: two roles\n- Launch: May 4\n");
      await user.type(screen.getByLabelText("Ask about this meeting"), "When?{Enter}");
      const [question, answer] = chatExchange(1, 1, "When?", "May 4 [N1].", LAUNCH_SOURCES);
      emit("chat:done", { meetingId: 1, question, answer });

      await user.click(await screen.findByRole("button", { name: "Show this in My notes" }));

      expect(screen.getByRole("tab", { name: "My notes" })).toHaveAttribute("aria-selected", "true");
      const notes = screen.getByLabelText("Meeting notes") as HTMLTextAreaElement;
      await waitFor(() => expect(notes).toHaveFocus());
      expect(notes.value.slice(notes.selectionStart, notes.selectionEnd)).toBe("- Launch: May 4");
    });

    it("cancels an answer and gives the question back", async () => {
      const { backend, user } = await openChat();
      await user.type(screen.getByLabelText("Ask about this meeting"), "Who owns hiring?{Enter}");

      await user.click(screen.getByRole("button", { name: "Cancel" }));
      emit("chat:failed", { meetingId: 1, message: "the summary was cancelled", cancelled: true });

      expect(backend.state.chatCancelled).toBe(true);
      expect(await screen.findByText("Answer cancelled.")).toBeInTheDocument();
      expect(screen.getByLabelText("Ask about this meeting")).toHaveValue("Who owns hiring?");
      expect(screen.getByRole("button", { name: "Ask" })).toBeEnabled();
    });

    it("explains a failed answer", async () => {
      const { user } = await openChat();
      await user.type(screen.getByLabelText("Ask about this meeting"), "When?{Enter}");

      emit("chat:failed", { meetingId: 1, message: "the model failed: out of memory", cancelled: false });

      expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't answer: the model failed: out of memory.");
      expect(screen.getByLabelText("Ask about this meeting")).toHaveValue("When?");
    });

    it("explains why a question can't be asked and keeps it", async () => {
      const { backend, user } = await openChat();
      backend.state.askError = {
        kind: "conflict",
        message: "a summary is being written; wait for it to finish or cancel it",
      };

      await user.type(screen.getByLabelText("Ask about this meeting"), "When?");
      await user.click(screen.getByRole("button", { name: "Ask" }));

      expect(await screen.findByRole("alert")).toHaveTextContent(
        "A summary is being written; wait for it to finish or cancel it.",
      );
      expect(screen.getByLabelText("Ask about this meeting")).toHaveValue("When?");
      expect(screen.getByLabelText("Ask about this meeting")).toHaveAttribute("aria-invalid", "true");
    });

    it("limits a question to the length the core accepts", async () => {
      await openChat();

      expect(screen.getByLabelText("Ask about this meeting")).toHaveAttribute(
        "maxlength",
        String(chatQuestion.maxChars),
      );
    });

    it("adds a line with Shift-Return instead of asking", async () => {
      const { backend, user } = await openChat();

      await user.type(screen.getByLabelText("Ask about this meeting"), "First{Shift>}{Enter}{/Shift}second");

      expect(screen.getByLabelText("Ask about this meeting")).toHaveValue("First\nsecond");
      expect(backend.state.asked).toEqual([]);
    });

    it("shows an answer already being written when the meeting opens", async () => {
      const backend = fakeBackend([seedMeeting(1, "Sync")]);
      backend.state.model = testModel();
      backend.state.asking = 1;
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
      await user.click(await screen.findByRole("tab", { name: "Chat" }));

      expect(await screen.findByText("Loading the model…")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    });

    it("offers the model setup in the Chat tab", async () => {
      const { backend, user } = await openChat(undefined, false);

      expect(await screen.findByRole("heading", { name: "Add a local AI model" })).toBeInTheDocument();
      expect(screen.queryByLabelText("Ask about this meeting")).not.toBeInTheDocument();
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      expect(await screen.findByRole("heading", { name: "Add a local AI model" })).toBeInTheDocument();

      backend.state.pick = "/Users/me/Downloads/Qwen3.5-4B-Q4_K_M.gguf";
      await user.click(await screen.findByRole("button", { name: "Import model file" }));
      expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();
      await user.click(screen.getByRole("tab", { name: "Chat" }));
      expect(await screen.findByLabelText("Ask about this meeting")).toBeInTheDocument();
    });

    it("shows one download in both the Chat and Summary tabs", async () => {
      const { backend, user } = await openChat(undefined, false);
      await user.click(
        within(await screen.findByRole("group", { name: "Qwen3.5 4B" })).getByRole("button", { name: "Download (2.7 GB)" }),
      );
      expect(document.querySelectorAll(".model-setup")).toHaveLength(2);
      expect(listenerCount("model:download-progress")).toBe(1);

      await user.click(screen.getByRole("tab", { name: "Summary" }));
      expect(screen.getByRole("status")).toHaveTextContent("0.0 GB of 2.7 GB (0%)");
      emit("model:download-progress", {
        modelId: "qwen3.5-4b-q4_k_m",
        phase: "downloading",
        received: 1_370_468_944,
        total: 2_740_937_888,
      });
      expect(screen.getByRole("status")).toHaveTextContent("1.4 GB of 2.7 GB (50%)");
      await user.click(screen.getByRole("tab", { name: "Chat" }));
      expect(screen.getByRole("status")).toHaveTextContent("1.4 GB of 2.7 GB (50%)");

      backend.state.downloading = false;
      backend.state.model = testModel();
      emit("model:download-done", { model: testModel() });

      expect(await screen.findByLabelText("Ask about this meeting")).toBeInTheDocument();
      await user.click(screen.getByRole("tab", { name: "Summary" }));
      expect(await screen.findByText(/No summary yet/)).toBeInTheDocument();
      expect(document.querySelectorAll(".model-setup")).toHaveLength(0);
    });

    describe("a failed download", () => {
      async function failDownload() {
        const backend = fakeBackend([seedMeeting(1, "Sync"), seedMeeting(2, "Retro")]);
        const user = userEvent.setup();
        render(
          <StrictMode>
            <App />
          </StrictMode>,
        );
        await user.click(await within(sidebar()).findByRole("button", { name: /Sync/ }));
        await user.click(await screen.findByRole("tab", { name: "Summary" }));
        await user.click(
          within(await screen.findByRole("group", { name: "Qwen3.5 4B" })).getByRole("button", { name: "Download (2.7 GB)" }),
        );
        backend.state.downloading = false;
        emit("model:download-failed", {
          modelId: "qwen3.5-4b-q4_k_m",
          message: "there isn't enough free disk space for this model",
          cancelled: false,
        });
        expect(await screen.findByRole("alert")).toHaveTextContent("There isn't enough free disk space for this model.");
        return user;
      }

      it("shows its error in both tabs of the meeting", async () => {
        const user = await failDownload();

        await user.click(screen.getByRole("tab", { name: "Chat" }));

        expect(screen.getByRole("alert")).toHaveTextContent("There isn't enough free disk space for this model.");
      });

      it("clears its error after you open another meeting and come back", async () => {
        const user = await failDownload();

        await user.click(within(sidebar()).getByRole("button", { name: /Retro/ }));
        await user.click(await screen.findByRole("tab", { name: "Summary" }));
        expect(await screen.findByRole("group", { name: "Qwen3.5 4B" })).toBeInTheDocument();
        expect(screen.queryByRole("alert")).not.toBeInTheDocument();

        await user.click(within(sidebar()).getByRole("button", { name: /Sync/ }));
        await user.click(await screen.findByRole("tab", { name: "Summary" }));
        expect(await screen.findByRole("group", { name: "Qwen3.5 4B" })).toBeInTheDocument();
        expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      });

      it("clears its error after you open Settings", async () => {
        const user = await failDownload();

        await user.click(within(sidebar()).getByRole("button", { name: "Settings" }));

        expect(await screen.findByRole("group", { name: "Qwen3.5 4B" })).toBeInTheDocument();
        expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      });
    });
  });
});
