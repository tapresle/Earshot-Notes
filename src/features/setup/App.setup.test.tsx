import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { CONSENT_NOTICE } from "../recording/consent";
import { seedMeeting, testModel } from "../../testing/fakeBackend";
import { emit, fakeBackend, resetTauriMocks, sidebar } from "../../testing/appSetup";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

beforeEach(resetTauriMocks);

describe("App", () => {
  describe("first-run setup", () => {
    function firstRun(configure: (state: ReturnType<typeof fakeBackend>["state"]) => void = () => {}) {
      const backend = fakeBackend();
      backend.state.setupComplete = false;
      configure(backend.state);
      const user = userEvent.setup();
      render(<App />);
      return { backend, user };
    }

    it("shows the checklist until setup is finished", async () => {
      const { backend, user } = firstRun();

      expect(await screen.findByRole("heading", { level: 1, name: "Get set up" })).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Finish setup" }));

      expect(await screen.findByRole("heading", { name: "Start your first meeting" })).toBeInTheDocument();
      expect(backend.state.setupComplete).toBe(true);
    });

    it("names the model in use when the app finds model files after it starts", async () => {
      const { backend } = firstRun();
      await screen.findByRole("button", { name: "Add a local AI model" });

      emit("model:download-progress", { modelId: "qwen3.5-4b-q4_k_m", phase: "verifying" });
      expect(await screen.findByText("Verifying the download…")).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Add a local AI model" })).not.toBeInTheDocument();

      backend.state.model = testModel();
      emit("model:download-done", { model: { ...testModel(), id: "another", displayName: "Another model" } });
      expect(await screen.findByText("Ready, using Qwen3.5 4B")).toBeInTheDocument();
    });

    it("offers to add a model again when a found file has other contents", async () => {
      firstRun();
      await screen.findByRole("button", { name: "Add a local AI model" });
      emit("model:download-progress", { modelId: "qwen3.5-4b-q4_k_m", phase: "verifying" });
      await screen.findByText("Verifying the download…");

      emit("model:download-failed", { modelId: "qwen3.5-4b-q4_k_m", message: "the file isn't this model", cancelled: true });

      expect(await screen.findByRole("button", { name: "Add a local AI model" })).toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("includes a reminder about recording consent", async () => {
      firstRun();

      const item = (await screen.findByRole("heading", { level: 2, name: "Recording consent" })).closest("li");
      expect(item).not.toBeNull();
      expect(within(item as HTMLElement).getByText(CONSENT_NOTICE)).toBeInTheDocument();
    });

    it("asks for the microphone when macOS hasn't asked yet", async () => {
      const { user } = firstRun((state) => {
        state.micPermission = "notDetermined";
        state.systemAudioPermission = "notDetermined";
      });

      await user.click(await screen.findByRole("button", { name: "Allow microphone" }));

      expect(await screen.findByText("Allowed")).toBeInTheDocument();
    });

    it("links to Privacy settings when the microphone is blocked", async () => {
      const { backend, user } = firstRun((state) => {
        state.micPermission = "denied";
      });

      expect(await screen.findByText(/Turn on Earshot Notes in Privacy & Security > Microphone/)).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Open Microphone settings" }));

      expect(backend.state.openedPanes).toEqual(["microphone"]);
    });

    it("asks for system audio when macOS hasn't asked yet", async () => {
      const { user } = firstRun((state) => {
        state.systemAudioPermission = "notDetermined";
      });

      await user.click(await screen.findByRole("button", { name: "Allow system audio" }));

      const items = within(screen.getByRole("list"));
      expect(await items.findAllByText("Allowed")).toHaveLength(2);
    });

    it("links to Privacy settings when system audio is blocked", async () => {
      const { backend, user } = firstRun((state) => {
        state.systemAudioPermission = "notDetermined";
        state.systemAudioAnswer = "denied";
      });

      await user.click(await screen.findByRole("button", { name: "Allow system audio" }));
      expect(await screen.findByText(/System audio recording is off\. Turn on Earshot Notes in/)).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Open audio recording settings" }));

      expect(backend.state.openedPanes).toEqual(["systemAudio"]);
    });

    it("falls back to prompting without a status when macOS can't report it", async () => {
      const { user } = firstRun((state) => {
        state.systemAudioPermission = null;
        state.systemAudioAnswer = null;
      });

      await user.click(await screen.findByRole("button", { name: "Allow system audio" }));

      expect(await screen.findByText(/macOS asked for permission\. If you declined, turn on Earshot Notes in/)).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Allow system audio" })).not.toBeInTheDocument();
    });

    it("sends you to settings to add a local AI model", async () => {
      const { user } = firstRun();

      await user.click(await screen.findByRole("button", { name: "Add a local AI model" }));

      expect(await screen.findByRole("heading", { level: 1, name: "Settings" })).toBeInTheDocument();
    });

    it("shows the local AI model when one is installed", async () => {
      firstRun((state) => {
        state.model = testModel();
      });

      expect(await screen.findByText("Ready, using Qwen3.5 4B")).toBeInTheDocument();
    });

    it("can be shown again from settings", async () => {
      const backend = fakeBackend();
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: "Settings" }));

      await user.click(await screen.findByRole("button", { name: "Show the setup checklist again" }));

      expect(await screen.findByRole("heading", { level: 1, name: "Get set up" })).toBeInTheDocument();
      expect(backend.state.setupComplete).toBe(false);
    });

    it("skips the system audio hint when permission is known to be granted", async () => {
      fakeBackend([seedMeeting(1, "Call")]);
      const user = userEvent.setup();
      render(<App />);
      await user.click(await within(sidebar()).findByRole("button", { name: /Call/ }));
      await user.click(await screen.findByRole("button", { name: "Start recording" }));
      const transcript = screen.getByRole("complementary", { name: "Transcript" });

      expect(await within(transcript).findByText(/Listening/)).toBeInTheDocument();
      expect(within(transcript).queryByText(/Not seeing the other side/)).not.toBeInTheDocument();
    });
  });
});
