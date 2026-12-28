import type { MeetingDetail, TranscriptSegment } from "../lib/api";
import {
  chatExchange,
  createFakeBackend,
  savedSummary,
  segment,
  testModel,
  type FakeBackend,
  FAKE_AI_SETUP,
} from "../testing/fakeBackend";

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

function meeting(id: number, title: string, minutesAgo: number, lengthMinutes: number | null, notesMarkdown = ""): MeetingDetail {
  const startedAt = Date.now() - minutesAgo * MINUTE;
  return {
    id,
    title,
    createdAt: startedAt,
    startedAt,
    endedAt: lengthMinutes === null ? null : startedAt + lengthMinutes * MINUTE,
    notesMarkdown,
    notesUpdatedAt: startedAt,
    voiceGroupsError: null,
  };
}

const DESIGN_NOTES = `- Onboarding copy is final once Megan signs off
- Move the empty state illustration to the left
- **Decision:** ship the new settings layout in 0.2

Follow up with Sam about the export folder picker.`;

const DESIGN_SUMMARY = `## Decisions

- The new settings layout ships in version 0.2.
- Onboarding copy is final after Megan's review on Thursday.

## Action items

- **Megan:** review the onboarding copy by Thursday.
- **Sam:** prototype the export folder picker.
- **You:** move the empty state illustration to the left.

## Discussion

The team compared two layouts for **Settings** and chose the grouped version, because it keeps model choices next to their sizes.`;

const DESIGN_TRANSCRIPT: [number, "me" | "them", string][] = [
  [4_000, "me", "Let's start with the onboarding copy."],
  [9_500, "them", "I have one more pass on the second screen, then it's final."],
  [16_000, "me", "Great. Can you have that done by Thursday?"],
  [20_500, "them", "Thursday works. I'll send the strings over when it's done."],
  [31_000, "me", "Next, the settings layout. Sam, did you compare the two versions?"],
  [37_500, "them", "The grouped one tested better. People found the model sizes faster."],
  [46_000, "me", "Then let's ship the grouped layout in 0.2."],
  [52_000, "them", "Sounds good. I'll prototype the export folder picker this week."],
];

const CALL_TRANSCRIPT: [number, "me" | "them", string][] = [
  [2_000, "them", "Thanks for making time today."],
  [6_500, "me", "Of course. What would you like to cover first?"],
  [11_000, "them", "Mostly the import flow. Our team keeps a lot of older recordings."],
  [18_500, "me", "Got it. Are those audio files or existing transcripts?"],
  [24_000, "them", "Transcripts, mostly in Markdown."],
];

const LONG_CALL_TRANSCRIPT: [number, "me" | "them", string][] = [
  ...CALL_TRANSCRIPT,
  [29_500, "me", "Then we can skip the audio step and start from your notes."],
  [35_000, "them", "That would save us a weekend. How are the timestamps handled?"],
  [41_500, "me", "Each line keeps its offset from the start of the call."],
  [48_000, "them", "Good. What happens when two people talk at once?"],
  [55_500, "me", "We show both sides, so you can tell who said what."],
  [62_000, "them", "And the speaker labels stay with the line after import?"],
  [70_000, "me", "They do. The labels match what the summary uses."],
  [78_000, "them", "One more: can we bring in our glossary of product names?"],
  [86_500, "me", "Yes. List the term and what it's usually misheard as."],
  [94_000, "them", "That's exactly what we need for the rollout."],
  [102_000, "me", "Let's make that the first import to try next week."],
];

function transcript(meetingId: number, lines: [number, "me" | "them", string][], firstId: number): TranscriptSegment[] {
  return lines.map(([startMs, source, text], i) => segment(firstId + i, meetingId, source, startMs, text));
}

const CALL_SPEAKERS = ["Ava Stone", "Ben Ito", null];

function namedCall(): MeetingDetail[] {
  return [meeting(7, "Partner call", 30, 20)];
}

function namedTranscript(): TranscriptSegment[] {
  let them = 0;
  return transcript(7, CALL_TRANSCRIPT, 200).map((line) =>
    line.source === "them" ? { ...line, speaker: CALL_SPEAKERS[them++] ?? null } : line,
  );
}

const TEAM_SPEAKERS = [
  "Ava Stone",
  "Ben Ito",
  "Cara Diaz",
  "Dev Patel",
  "Eli Moss",
  "Fay Lund",
  "Gus Ortiz",
  "Hana Kim",
  "Ivo Brandt",
  "Jae Park",
  "Kit Moreno",
];

const TEAM_LINES = [
  "The import is ready to test.",
  "I can run it this afternoon.",
  "The glossary loads fine.",
  "Timestamps line up.",
  "Two files failed to parse.",
  "Both have empty headers.",
  "I'll add a check for that.",
  "Docs need one more screenshot.",
  "Release notes are drafted.",
  "QA signs off tomorrow.",
  "Then we ship on Friday.",
];

function teamCall(): MeetingDetail[] {
  return [meeting(8, "Team review", 30, 20)];
}

function teamTranscript(): TranscriptSegment[] {
  const lines: [number, "me" | "them", string][] = [
    [1_000, "me", "Let's go around the room."],
    ...TEAM_LINES.map((text, i): [number, "me" | "them", string] => [4_000 + i * 4_000, "them", text]),
    [50_000, "them", "Sounds good to everyone here."],
  ];
  return transcript(8, lines, 300).map((line, i) => ({ ...line, speaker: TEAM_SPEAKERS[i - 1] ?? null }));
}

const ZOOM_DETAILS = `Zoom 7.1.9
AXWindow /AXStandardWindow #zm.meeting.window.main title="Text 1"
  AXGroup
    AXTabGroup description="Text 2, Computer audio unmuted, Video on, active speaker"
    AXTabGroup description="Text 3, Computer audio muted, Video off"
    AXTabGroup description="Text 4 (me), Computer audio unmuted, Video on"
  AXOutline description="Participants list"
    AXRow description="Text 2 (Host)"
    AXRow description="Text 3"
    AXRow description="Text 4 (me)"
  AXButton description="Mute my audio"
`;

const SLACK_DETAILS = `Slack 4.53.292
AXWindow /AXStandardWindow title="Text 1"
  AXGroup class="p-view_contents p-view_contents--huddle"
    AXTable class="p-huddle_grid_component"
      AXRow
        AXCell id="huddle-grid-gridcell-self_ID1" class="p-huddle_peer_tile" description="View Text 2's profile"
          AXGroup class="p-huddle_peer_tile__mic_overlay"
        AXCell id="huddle-grid-gridcell-ID2" class="p-huddle_peer_tile" description="View Text 3's profile"
          AXGroup class="p-huddle_peer_tile__mic_overlay p-huddle_peer_tile__overlay--active_speaker"
    AXButton description="Mute microphone"
    AXButton description="Leave Huddle"
`;

function history(): MeetingDetail[] {
  return [
    meeting(1, "Design sync", 90, 42, DESIGN_NOTES),
    meeting(2, "Launch planning", 5 * 60, 30, "- Launch moves to the second week of November"),
    meeting(3, "Weekly 1:1", DAY / MINUTE + 120, 25),
    meeting(4, "Hiring debrief", (3 * DAY) / MINUTE, 45),
    meeting(5, "Quarterly roadmap review", (8 * DAY) / MINUTE, 60),
    meeting(10, "Support handoff", (9 * DAY) / MINUTE, 20),
    meeting(11, "Pricing page review", (10 * DAY) / MINUTE + 90, 35),
    meeting(12, "Accessibility audit kickoff", (12 * DAY) / MINUTE, 50),
    meeting(13, "Weekly 1:1", (15 * DAY) / MINUTE + 120, 25),
    meeting(14, "Partner onboarding call", (16 * DAY) / MINUTE, 40),
    meeting(15, "Release retrospective", (17 * DAY) / MINUTE + 60, 55),
    meeting(16, "Search rewrite planning", (19 * DAY) / MINUTE, 45),
    meeting(17, "Customer interview", (22 * DAY) / MINUTE, 30),
  ];
}

function withHistory(extra: MeetingDetail[] = [], segments: TranscriptSegment[] = []): FakeBackend {
  const backend = createFakeBackend([...extra, ...history()], [...transcript(1, DESIGN_TRANSCRIPT, 1), ...segments]);
  const model = testModel("/Users/you/Library/Application Support/com.tedpresley.earshot/models/Qwen3.5-4B-Q4_K_M.gguf");
  const installed = { ...model, source: "download" as const };
  backend.state.installed = [installed];
  backend.state.model = installed;
  backend.state.summaries.set(1, { ...savedSummary(1, DESIGN_SUMMARY), uptoMs: 42 * MINUTE });
  backend.state.whisperInstalled = true;
  backend.state.transcriptionModel = "whisper-large-v3-turbo-q5_0";
  return backend;
}

function withEditedSummary(isFinal: boolean): FakeBackend {
  const backend = withHistory();
  backend.state.summaries.set(1, { ...savedSummary(1, DESIGN_SUMMARY, isFinal), edited: true, canRestore: true });
  return backend;
}

export const scenes: Record<string, () => FakeBackend> = {
  empty: () => createFakeBackend(),

  setup: () => {
    const backend = createFakeBackend();
    Object.assign(backend.state, {
      setupComplete: false,
      micPermission: "notDetermined",
      systemAudioPermission: "notDetermined",
    });
    return backend;
  },

  "setup-verifying": () => {
    const backend = createFakeBackend();
    Object.assign(backend.state, { setupComplete: false, verifying: true });
    return backend;
  },

  meeting: () => withHistory(),

  summary: () => withHistory(),

  search: () => withHistory(),

  "summary-edited": () => withEditedSummary(true),

  "summary-outdated": () => withEditedSummary(false),

  "summary-restored": () => {
    const backend = withHistory();
    backend.state.summaries.set(1, { ...savedSummary(1, DESIGN_SUMMARY), canRestore: true });
    return backend;
  },

  "summary-partial": () => {
    const backend = withHistory();
    backend.state.summaries.set(1, savedSummary(1, DESIGN_SUMMARY, false));
    return backend;
  },

  chat: () => {
    const backend = withHistory();
    backend.state.chats.set(1, [
      ...chatExchange(
        1,
        1,
        "Which settings layout did we pick, and why?",
        "The grouped layout, because it tested better: people found the model sizes faster [S1]. It ships in 0.2 [S2, N1].",
        [
          { kind: "transcript", label: "S1", segmentId: 6, startMs: 37_500 },
          { kind: "transcript", label: "S2", segmentId: 7, startMs: 46_000 },
          { kind: "notes", label: "N1", text: "- **Decision:** ship the new settings layout in 0.2" },
        ],
      ),
      ...chatExchange(1, 3, "Who is sending the onboarding strings?", "Megan sends them on Thursday, after one more pass on the second screen [S1].", [
        { kind: "transcript", label: "S1", segmentId: 4, startMs: 20_500 },
      ]),
    ]);
    return backend;
  },

  recording: () => {
    const call = meeting(6, "Customer call", 4, null, "- Import from Markdown transcripts\n- ");
    const backend = withHistory([call], transcript(6, CALL_TRANSCRIPT, 100));
    backend.state.recording = 6;
    return backend;
  },

  "recording-muted": () => {
    const call = meeting(6, "Customer call", 4, null, "- Import from Markdown transcripts\n- ");
    const backend = withHistory([call], transcript(6, CALL_TRANSCRIPT, 100));
    backend.state.recording = 6;
    backend.state.muted = true;
    return backend;
  },

  "marked-lines": () => {
    const call = meeting(6, "Customer call", 4, 30, "- Import from Markdown transcripts");
    const backend = withHistory([call], transcript(6, LONG_CALL_TRANSCRIPT, 100));
    backend.state.marks = [{ id: 1, meetingId: 6, atMs: 49_000 }];
    return backend;
  },

  "marks-tab": () => {
    const call = meeting(6, "Customer call", 4, 30, "- Import from Markdown transcripts");
    const backend = withHistory([call], transcript(6, CALL_TRANSCRIPT, 100));
    backend.state.marks = [
      { id: 1, meetingId: 6, atMs: 26_000 },
      { id: 2, meetingId: 6, atMs: 49_000 },
      { id: 3, meetingId: 6, atMs: 400_000 },
    ];
    return backend;
  },

  "recording-scrolled": () => {
    const call = meeting(6, "Customer call", 4, null, "- Import from Markdown transcripts\n- ");
    const backend = withHistory([call], transcript(6, LONG_CALL_TRANSCRIPT, 100));
    backend.state.recording = 6;
    return backend;
  },

  "speaker-names": () => {
    const backend = withHistory(namedCall(), namedTranscript());
    backend.state.speakerNaming = { zoom: true, slack: true };
    backend.state.accessibilityAllowed = false;
    return backend;
  },

  "voice-groups": () => {
    const backend = withHistory(namedCall(), namedTranscript());
    backend.state.speakerNaming.zoom = true;
    backend.state.accessibilityAllowed = true;
    backend.state.groupSpeakers = true;
    backend.state.voiceModelDownloading = true;
    backend.state.voiceModelReceived = 12_400_000;
    return backend;
  },

  "rename-speaker": () => withHistory(namedCall(), namedTranscript()),

  "edit-line": () => {
    const [first, ...rest] = namedTranscript();
    return withHistory(namedCall(), [{ ...first!, text: "Thanks for making time today, Priya.", edited: true }, ...rest]);
  },

  "vocabulary-offer": () => {
    const backend = withHistory(
      [meeting(9, "Billing review", 30, 20)],
      transcript(9, [
        [2_000, "them", "The invoices are in blue fin ledger now."],
        [7_000, "me", "Did blue fin ledger import the old ones?"],
        [12_000, "them", "All but two of them."],
      ], 400),
    );
    backend.state.vocabularyOffer = {
      kind: "learn",
      term: "Bluefin Ledger",
      heardAs: "blue fin ledger",
      lines: 12,
      meetings: 4,
    };
    return backend;
  },

  "voice-groups-failed": () =>
    withHistory(
      [{ ...meeting(7, "Partner call", 30, 20), voiceGroupsError: "the voice model isn't downloaded" }],
      namedTranscript(),
    ),

  "speaker-colors": () => {
    const backend = withHistory(teamCall(), teamTranscript());
    backend.state.colorSpeakers = true;
    return backend;
  },

  "zoom-details": () => {
    const backend = withHistory();
    backend.state.speakerNaming.zoom = true;
    backend.state.accessibilityAllowed = true;
    backend.state.windowDetails.zoom = ZOOM_DETAILS;
    return backend;
  },

  "slack-details": () => {
    const backend = withHistory();
    backend.state.speakerNaming.slack = true;
    backend.state.accessibilityAllowed = true;
    backend.state.windowDetails.slack = SLACK_DETAILS;
    return backend;
  },

  settings: () => {
    const backend = withHistory();
    backend.state.vocabulary = [{ term: "Bluefin Ledger", heardAs: ["blue fin ledger", "bluefinn ledger"] }];
    return backend;
  },

  "model-import": () => {
    const backend = withHistory();
    backend.state.pick = "/Users/you/Downloads/Example-4B-Q4_K_M.gguf";
    backend.state.importDone = new Promise(() => {});
    return backend;
  },

  "ai-apps": () => {
    const backend = withHistory();
    backend.state.aiAccess = { state: "on", setup: FAKE_AI_SETUP };
    return backend;
  },

  "recovery-key": () => {
    const backend = withHistory();
    backend.state.recoveryKeySaved = false;
    return backend;
  },

  "recovery-screen": () => {
    const backend = createFakeBackend();
    backend.state.vault = { state: "locked", reason: "noKey" };
    return backend;
  },

  "meetings-not-opened": () => {
    const backend = createFakeBackend();
    backend.state.vault = {
      state: "failed",
      message: "the key for your meetings can't be read right now: the keychain returned error -25308",
    };
    return backend;
  },

  "encrypting-meetings": () => {
    const backend = createFakeBackend();
    backend.state.vault = { state: "encrypting" };
    return backend;
  },

  "locked-meetings": () => {
    const backend = withHistory();
    backend.state.locked = [
      { name: "earshot-locked-2026-10-02", date: "2026-10-02", sizeBytes: 48_000_000, needsRecoveryKey: true },
    ];
    return backend;
  },
};
