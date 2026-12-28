import type {
  AiAccess,
  AiSetup,
  CallApp,
  ChatMessage,
  Mark,
  MeetingDetail,
  LockedMeetings,
  ModelRecord,
  Summary,
  SummaryInstructions,
  TranscriptSegment,
  UpdateCheck,
  VaultStatus,
  VocabularyOffer,
  VocabularyTerm,
} from "../lib/api";
import { trimWhiteSpace } from "../lib/text";
import { containsEveryTerm, searchMatches, searchTerms, type Searchable } from "./fakeSearch";
import { isMarked } from "../features/marks/isMarked";
import { instructionLength } from "../features/settings/instructionLength";

type Args = Record<string, unknown>;

const CALL_APPS: Record<CallApp, { name: string; setting: string; call: string }> = {
  zoom: { name: "Zoom", setting: "Name speakers in Zoom calls", call: "a Zoom meeting" },
  slack: { name: "Slack", setting: "Name speakers in Slack huddles", call: "a Slack huddle" },
};

const WHISPER_ID = "whisper-large-v3-turbo-q5_0";
const WHISPER_BYTES = 574_041_195;
const VOICE_MODEL_BYTES = 29_596_979;

export const FAKE_DEFAULT_INSTRUCTIONS = `You write meeting notes after a meeting ends, from its transcript and the note-taker's rough notes.

Structure:
- Group the notes by topic. Topics appear in the order each first came up.
- Under each heading, write bullet points.
- End with "## Next steps" as a bulleted list: each task, then the owner's name in parentheses.`;
export const FAKE_READING_RULES = `- Only state what the transcript or notes support. Never invent names, numbers, dates, or decisions.
- "Me" is the note-taker. "Meeting Participants" is everyone else on the call.
- Reply with the notes only, no preamble.`;
export const FAKE_RECOVERY_KEY = "7M4Q-0D9X-K2VT-R8HC-5NWE-3BZA-GY61-PJ4S-T0QK-8XDF-M2R7-VC9H-1NEW-B53G";
const FAKE_PROGRAM = "/Applications/Earshot Notes.app/Contents/MacOS/earshot";
export const FAKE_AI_SETUP: AiSetup = {
  program: FAKE_PROGRAM,
  argument: "mcp",
  prompt: `Connect the Earshot Notes MCP server to this app.\n- Command: ${FAKE_PROGRAM}`,
  jsonConfiguration: JSON.stringify({ mcpServers: { earshot: { command: FAKE_PROGRAM, args: ["mcp"] } } }),
};
const MARK_REACH_MS = 30_000;
const MAX_MATCHES = 50;
const MAX_INSTRUCTION_CHARS = 6000;

export function createFakeBackend(seed: MeetingDetail[] = [], segments: TranscriptSegment[] = []) {
  const meetings = new Map(seed.map((m) => [m.id, { ...m }]));
  const previousSummaries = new Map<number, Summary>();
  const heardTexts = new Map<number, string>();
  let nextId = Math.max(0, ...seed.map((m) => m.id)) + 1;
  let nextMarkId = 1;
  const notFound = { kind: "notFound", missing: "meeting", message: "meeting doesn't exist" };
  const state = {
    listError: null as unknown,
    matchesError: null as unknown,
    queries: [] as (string | null)[],
    recording: null as number | null,
    startError: null as unknown,
    unavailable: [] as { source: "me" | "them"; message: string }[],
    model: null as ModelRecord | null,
    summaries: new Map<number, Summary>(),
    summarizing: null as number | null,
    summarizeError: null as unknown,
    summaryLoadError: null as unknown,
    summaryEditError: null as unknown,
    summaryRestoreError: null as unknown,
    summaryEditDone: null as Promise<void> | null,
    chats: new Map<number, ChatMessage[]>(),
    asking: null as number | null,
    asked: [] as { meetingId: number; question: string }[],
    askError: null as unknown,
    chatCancelled: false,
    importError: null as unknown,
    importDone: null as Promise<void> | null,
    importIds: [] as number[],
    cancelImport: null as (() => void) | null,
    cancelled: false,
    partialBytes: 0,
    downloading: false,
    verifying: false,
    downloadedId: null as string | null,
    removeError: null as unknown,
    openedModelPage: null as string | null,
    openModelPageError: null as unknown,
    downloadCancelled: false,
    exports: [] as { ids: number[] | null; folder: string }[],
    exportFailures: [] as { title: string; message: string }[],
    savedTo: null as string | null,
    pick: null as string | null,
    dialogs: [] as string[],
    devices: [
      { id: "builtin", name: "MacBook Pro Microphone", isDefault: true },
      { id: "usb", name: "USB Podcast Mic", isDefault: false },
    ],
    inputDevice: null as string | null,
    sensitivity: { me: "normal", them: "normal" } as Record<string, string>,
    keepAudio: false,
    recordNewMeetings: false,
    recordCalls: false,
    stopWhenCallEnds: true,
    showRecordingOverlay: true,
    mainWindowShown: 0,
    overlayStops: 0,
    overlayStopError: null as unknown,
    overlayStopDone: null as Promise<void> | null,
    muted: false,
    muteRequests: [] as boolean[],
    muteDone: null as Promise<void> | null,
    mutedRead: null as Promise<boolean> | null,
    marks: [] as { id: number; meetingId: number; atMs: number }[],
    audioMs: 0,
    markError: null as unknown,
    markDone: null as Promise<void> | null,
    marksRead: null as Promise<void> | null,
    listMarksError: null as unknown,
    removeMarksError: null as unknown,
    removeMarksDone: null as Promise<void> | null,
    callStart: "ask" as string,
    notificationPermission: "allowed" as string,
    speakerNaming: { zoom: false, slack: false } as Record<CallApp, boolean>,
    groupSpeakers: false,
    voiceModelInstalled: false,
    voiceModelDownloading: false,
    voiceModelReceived: 0,
    accessibilityAllowed: false,
    accessibilityAnswer: true,
    accessibilityAsked: 0,
    windowDetails: { zoom: null, slack: null } as Record<CallApp, string | null>,
    summarizeOnStop: false,
    colorSpeakers: false,
    keepModelLoaded: "fiveMinutes" as string,
    launchAtLogin: { enabled: false, needsApproval: false, available: true },
    launchAtLoginError: null as unknown,
    recordingsSize: 0,
    shownRecordings: false,
    installed: [] as ModelRecord[],
    transcriptionUnavailable: null as string | null,
    transcriptionModelsError: null as unknown,
    transcriptionModel: "whistle",
    whisperInstalled: false,
    whisperPartialBytes: 0,
    whisperDownloading: false,
    setupComplete: true,
    micPermission: "authorized" as string,
    systemAudioPermission: "authorized" as string | null,
    systemAudioAnswer: "authorized" as string | null,
    openedPanes: [] as string[],
    editError: null as unknown,
    vocabularyOffer: null as VocabularyOffer | null,
    vocabulary: [] as VocabularyTerm[],
    vocabularyUpdated: 0,
    vocabularyError: null as unknown,
    customInstructions: null as string | null,
    updateChecks: 0,
    updateCheck: { current: "0.1.6", latest: "0.1.6", newer: false, notes: "" } as UpdateCheck,
    updateCheckError: null as unknown,
    openedReleasePage: null as string | null,
    vault: { state: "ready" } as VaultStatus,
    vaultOpened: 0,
    vaultSetAside: 0,
    vaultSetAsideError: null as unknown,
    unlockError: null as unknown,
    recoveryKeySaved: true,
    locked: [] as LockedMeetings[],
    lockedError: null as unknown,
    lockedAudioMoves: true,
    meetingsToRestore: [] as MeetingDetail[],
    restored: [] as { name: string; recoveryKey: string | null }[],
    recoveryKeyError: null as unknown,
    aiAccess: { state: "off" } as AiAccess,
    aiAccessError: null as unknown,
    confirmRecoveryKeyError: null as unknown,
    ownerConfirms: true,
  };

  const marksOf = (meetingId: number): Mark[] =>
    state.marks
      .filter((mark) => mark.meetingId === meetingId)
      .sort((a, b) => a.atMs - b.atMs || a.id - b.id)
      .map(({ id, atMs }) => ({ id, fromMs: Math.max(0, atMs - MARK_REACH_MS), toMs: atMs }));

  const instructions = (): SummaryInstructions => ({
    default: FAKE_DEFAULT_INSTRUCTIONS,
    rules: FAKE_READING_RULES,
    custom: state.customInstructions,
    maxChars: MAX_INSTRUCTION_CHARS,
  });

  const recommendedDownload = () => {
    if (state.verifying) return { phase: "verifying" };
    if (!state.downloading) return null;
    return { phase: "downloading", received: state.partialBytes, total: 2_740_937_888 };
  };
  const pick = (dialog: string): string | null => {
    state.dialogs.push(dialog);
    return state.pick;
  };
  const searchable = (meeting: MeetingDetail): Searchable => ({
    meeting,
    summary: state.summaries.get(meeting.id),
    segments: segments.filter((s) => s.meetingId === meeting.id),
  });

  const currentSummary = (meetingId: number, summaryId: number): Summary => {
    if (state.summarizing === meetingId) {
      throw { kind: "conflict", message: "a summary is being written; wait for it to finish or cancel it" };
    }
    const current = state.summaries.get(meetingId);
    if (current?.id !== summaryId) {
      throw { kind: "conflict", message: "a newer summary replaced this one, so nothing was saved" };
    }
    return current;
  };

  const saveVersion = (current: Summary, version: Summary): Summary => {
    const saved = { ...version, id: current.id + 1, canRestore: true };
    previousSummaries.set(current.meetingId, current);
    state.summaries.set(current.meetingId, saved);
    return saved;
  };

  const handlers: Record<string, (args: Args) => unknown> = {
    vault_status: () => state.vault,
    open_vault: () => {
      state.vaultOpened++;
    },
    unlock_vault: ({ recoveryKey }) => {
      if (state.unlockError) throw state.unlockError;
      if (recoveryKey !== FAKE_RECOVERY_KEY) {
        throw { kind: "invalid", message: "this recovery key is for a different database" };
      }
    },
    set_vault_aside: () => {
      if (state.vaultSetAsideError) throw state.vaultSetAsideError;
      state.vaultSetAside++;
    },
    recovery_key_to_save: () => {
      if (state.recoveryKeyError) throw state.recoveryKeyError;
      return state.recoveryKeySaved ? null : FAKE_RECOVERY_KEY;
    },
    confirm_recovery_key_saved: () => {
      if (state.confirmRecoveryKeyError) throw state.confirmRecoveryKeyError;
      state.recoveryKeySaved = true;
    },
    locked_meetings: () => state.locked,
    restore_locked_meetings: ({ name, recoveryKey }) => {
      if (state.lockedError) throw state.lockedError;
      if (recoveryKey !== null && recoveryKey !== FAKE_RECOVERY_KEY) {
        throw { kind: "invalid", message: "the recovery key has a typing mistake" };
      }
      state.restored.push({ name: name as string, recoveryKey: recoveryKey as string | null });
      state.locked = state.locked.filter((locked) => locked.name !== name);
      for (const meeting of state.meetingsToRestore) meetings.set(meeting.id, { ...meeting });
      return { meetings: 5, audioMoved: state.lockedAudioMoves };
    },
    delete_locked_meetings: ({ name }) => {
      if (state.lockedError) throw state.lockedError;
      state.locked = state.locked.filter((locked) => locked.name !== name);
    },
    ai_access: () => state.aiAccess,
    set_ai_access: ({ enabled }) => {
      if (state.aiAccessError) throw state.aiAccessError;
      if (enabled && !state.ownerConfirms) return state.aiAccess;
      state.aiAccess = enabled ? { state: "on", setup: FAKE_AI_SETUP } : { state: "off" };
      return state.aiAccess;
    },
    show_recovery_key: () => {
      if (state.recoveryKeyError) throw state.recoveryKeyError;
      return state.ownerConfirms ? FAKE_RECOVERY_KEY : null;
    },
    list_meetings: ({ query, after, limit }) => {
      if (state.listError) throw state.listError;
      state.queries.push((query as string | null) ?? null);
      const cursor = after as { createdAt: number; id: number } | null;
      const terms = searchTerms((query as string | null) ?? "");
      const newestFirst = [...meetings.values()]
        .filter((m) => containsEveryTerm(searchable(m), terms))
        .sort((a, b) => b.createdAt - a.createdAt || b.id - a.id)
        .filter((m) => !cursor || m.createdAt < cursor.createdAt || (m.createdAt === cursor.createdAt && m.id < cursor.id));
      const page = newestFirst.slice(0, limit as number);
      const last = page.at(-1);
      return {
        meetings: page.map(({ id, title, createdAt, startedAt, endedAt }) => ({ id, title, createdAt, startedAt, endedAt })),
        next: last && newestFirst.length > page.length ? { createdAt: last.createdAt, id: last.id } : null,
        matches: page.flatMap((m) => {
          const found = searchMatches(searchable(m), terms);
          return found[0] ? [{ meetingId: m.id, total: found.length, best: found[0] }] : [];
        }),
      };
    },
    meeting_matches: ({ id, query }) => {
      if (state.matchesError) throw state.matchesError;
      const meeting = meetings.get(id as number);
      return meeting ? searchMatches(searchable(meeting), searchTerms(query as string)).slice(0, MAX_MATCHES) : [];
    },
    create_meeting: () => {
      const meeting: MeetingDetail = {
        id: nextId++,
        title: "Untitled meeting",
        createdAt: Date.now(),
        startedAt: null,
        endedAt: null,
        notesMarkdown: "",
        notesUpdatedAt: Date.now(),
        voiceGroupsError: null,
      };
      meetings.set(meeting.id, meeting);
      return meeting;
    },
    get_meeting: ({ id }) => {
      const meeting = meetings.get(id as number);
      if (!meeting) throw notFound;
      return meeting;
    },
    rename_meeting: ({ id, title }) => {
      const meeting = meetings.get(id as number);
      if (!meeting) throw notFound;
      meeting.title = (title as string).trim() || "Untitled meeting";
      return meeting.title;
    },
    update_notes: ({ id, bodyMarkdown }) => {
      const meeting = meetings.get(id as number);
      if (!meeting) throw notFound;
      meeting.notesMarkdown = bodyMarkdown as string;
      return Date.now();
    },
    delete_meeting: ({ id }) => {
      if (state.recording === id) throw { kind: "conflict", message: "stop recording before deleting this meeting" };
      if (!meetings.delete(id as number)) throw notFound;
    },
    active_recording: () => state.recording,
    recording_muted: () => (state.recording === null ? false : (state.mutedRead ?? state.muted)),
    set_recording_muted: async ({ muted }) => {
      state.muteRequests.push(Boolean(muted));
      await state.muteDone;
      if (state.recording === null) throw { kind: "conflict", message: "nothing is recording" };
      state.muted = Boolean(muted);
    },
    start_recording: ({ meetingId }) => {
      if (state.startError) throw state.startError;
      if (state.recording !== null) throw { kind: "conflict", message: "another meeting is already recording; stop it first" };
      state.recording = meetingId as number;
      return { unavailable: state.unavailable };
    },
    stop_recording: () => {
      const stopped = state.recording;
      state.recording = null;
      state.muted = false;
      return stopped;
    },
    list_transcript: ({ meetingId }) => segments.filter((s) => s.meetingId === meetingId).map((s) => ({ ...s })),
    rename_speaker: ({ meetingId, from, to }) => {
      const name = String(to).trim();
      if (!name) throw { kind: "invalid", message: "type a name" };
      if (name === from) return [];
      const renamed = segments.filter((s) => s.meetingId === meetingId && s.source === "them" && s.speaker === from);
      for (const segment of renamed) segment.speaker = name;
      return renamed.map((segment) => ({ ...segment }));
    },
    mark_moment: async () => {
      if (state.markError) {
        await state.markDone;
        throw state.markError;
      }
      if (state.recording === null) throw { kind: "conflict", message: "nothing is recording" };
      state.marks.push({ id: nextMarkId++, meetingId: state.recording, atMs: state.audioMs });
      await state.markDone;
    },
    list_marks: async ({ meetingId }) => {
      if (state.listMarksError) throw state.listMarksError;
      const listed = marksOf(meetingId as number);
      await state.marksRead;
      return listed;
    },
    remove_mark: async ({ markId }) => {
      if (state.removeMarksError) throw state.removeMarksError;
      state.marks = state.marks.filter((mark) => mark.id !== markId);
      await state.removeMarksDone;
    },
    remove_marks: async ({ segmentId }) => {
      if (state.removeMarksError) throw state.removeMarksError;
      const line = segments.find((s) => s.id === segmentId);
      if (!line) throw { kind: "notFound", missing: "transcriptLine", message: "transcript line doesn't exist" };
      const covering = new Set(
        marksOf(line.meetingId)
          .filter((mark) => isMarked([mark], line.startMs, line.endMs))
          .map((mark) => mark.id),
      );
      state.marks = state.marks.filter((mark) => !covering.has(mark.id));
      await state.removeMarksDone;
    },
    edit_transcript_line: ({ segmentId, text }) => {
      if (state.editError) throw state.editError;
      const line = segments.find((s) => s.id === segmentId);
      if (!line) throw { kind: "notFound", missing: "transcriptLine", message: "transcript line doesn't exist" };
      const next = String(text).split(/\s+/).filter(Boolean).join(" ");
      if (!next) throw { kind: "invalid", message: "type what was said" };
      if (next !== line.text) {
        if (!heardTexts.has(line.id)) heardTexts.set(line.id, line.text);
        Object.assign(line, { text: next, edited: true });
      }
      return { line: { ...line }, offer: state.vocabularyOffer };
    },
    add_mishearing: ({ term, heardAs }) => {
      if (state.vocabularyError) throw state.vocabularyError;
      state.vocabulary = [...state.vocabulary, { term: String(term), heardAs: [String(heardAs)] }];
      const matching = segments.filter((s) => !s.edited && s.text.includes(String(heardAs)));
      for (const line of matching) line.text = line.text.replaceAll(String(heardAs), String(term));
      return matching.length;
    },
    restore_transcript_line: ({ segmentId }) => {
      if (state.editError) throw state.editError;
      const line = segments.find((s) => s.id === segmentId);
      if (!line) throw { kind: "notFound", missing: "transcriptLine", message: "transcript line doesn't exist" };
      Object.assign(line, { text: heardTexts.get(line.id) ?? line.text, edited: false });
      heardTexts.delete(line.id);
      return { ...line };
    },
    selected_model: () => state.model,
    available_models: () => [
      {
        id: "qwen3.5-4b-q4_k_m",
        displayName: "Qwen3.5 4B",
        description: "Fast and light, with detailed summaries. A good fit for most meetings.",
        fileName: "Qwen3.5-4B-Q4_K_M.gguf",
        huggingFace: RECOMMENDED_SOURCE,
        sizeBytes: 2_740_937_888,
        recommended: true,
        installed: state.model !== null,
        partialBytes: state.partialBytes,
        download: recommendedDownload(),
      },
      {
        id: "qwen3.5-9b-q4_k_m",
        displayName: "Qwen3.5 9B",
        description: "The most detailed summaries. Slower, and uses more memory.",
        fileName: "Qwen3.5-9B-Q4_K_M.gguf",
        huggingFace: {
          repo: "unsloth/Qwen3.5-9B-GGUF",
          quantization: "Q4_K_M",
          revision: "99a1b2185534379e6e8b5ec869da25d3e7b3f73c",
        },
        sizeBytes: 5_680_522_464,
        recommended: false,
        installed: false,
        partialBytes: 0,
        download: null,
      },
    ],
    download_model: ({ modelId }) => {
      state.downloading = true;
      state.downloadedId = String(modelId);
    },
    export_meeting: ({ meetingId }) => {
      const path = pick(`save 2026-10-03-meeting-${meetingId}.md`);
      if (path === null) return null;
      state.savedTo = path.toLowerCase().endsWith(".md") ? path : `${path}.md`;
      return state.savedTo;
    },
    export_meetings: ({ meetingIds }) => {
      const folder = pick("folder");
      if (folder === null) return null;
      const ids = (meetingIds as number[] | null) ?? [...meetings.keys()];
      state.exports.push({ ids: meetingIds as number[] | null, folder });
      const failed = state.exportFailures;
      return { folder, written: ids.slice(failed.length).map((id) => `${folder}/${id}.md`), failed };
    },
    transcription_models: () => {
      if (state.transcriptionModelsError) throw state.transcriptionModelsError;
      return {
        models: [
          {
            id: "whistle",
            displayName: "Whistle",
            description: "Fast and light, and works from the first launch.",
            bundled: true,
            sizeBytes: 0,
            installed: true,
            partialBytes: 0,
            download: null,
            huggingFace: null,
          },
          {
            id: WHISPER_ID,
            displayName: "Whisper",
            description:
              "More accurate, especially for the other side of calls and technical terms. Heavier: it stays loaded while the app is open, using about 1 GB of memory.",
            bundled: false,
            sizeBytes: WHISPER_BYTES,
            installed: state.whisperInstalled,
            partialBytes: state.whisperPartialBytes,
            download: state.whisperDownloading
              ? { phase: "downloading", received: state.whisperPartialBytes, total: WHISPER_BYTES }
              : null,
            huggingFace: {
              repo: "ggerganov/whisper.cpp",
              quantization: "Q5_0",
              revision: "98aa99a0a9db05ae2342309f5096248665f7cba3",
              variant: "large-v3-turbo-q5_0",
            },
          },
        ],
        selectedId: state.transcriptionModel,
        unavailable: state.transcriptionUnavailable,
      };
    },
    select_transcription_model: ({ modelId }) => {
      if (modelId === WHISPER_ID && !state.whisperInstalled) {
        throw { kind: "invalid", message: "download Whisper before choosing it" };
      }
      state.transcriptionModel = String(modelId);
    },
    download_transcription_model: () => {
      state.whisperDownloading = true;
    },
    remove_transcription_model: () => {
      state.whisperInstalled = false;
      state.transcriptionModel = "whistle";
    },
    input_devices: () => state.devices,
    input_device: () => state.inputDevice,
    vocabulary: () => state.vocabulary.map((t) => ({ ...t, heardAs: [...t.heardAs] })),
    set_vocabulary: ({ terms }) => {
      if (state.vocabularyError) throw state.vocabularyError;
      state.vocabulary = (terms as VocabularyTerm[]).map((t) => ({
        term: t.term.trim(),
        heardAs: t.heardAs.map((h) => h.trim()).filter(Boolean),
      }));
      return { terms: state.vocabulary, updated: state.vocabularyUpdated };
    },
    summary_instructions: () => instructions(),
    set_summary_instructions: ({ text }) => {
      const trimmed = trimWhiteSpace((text as string | null) ?? "");
      if (instructionLength(trimmed) > MAX_INSTRUCTION_CHARS) {
        throw {
          kind: "invalid",
          message: `summary instructions can be at most ${MAX_INSTRUCTION_CHARS.toLocaleString("en-US")} characters`,
        };
      }
      state.customInstructions = trimmed && trimmed !== FAKE_DEFAULT_INSTRUCTIONS ? trimmed : null;
      return instructions();
    },
    check_for_update: () => {
      state.updateChecks++;
      if (state.updateCheckError) throw state.updateCheckError;
      return { ...state.updateCheck };
    },
    open_release_page: ({ version }) => {
      state.openedReleasePage = version as string;
    },
    launch_at_login: () => ({ ...state.launchAtLogin }),
    set_launch_at_login: ({ enabled }) => {
      if (state.launchAtLoginError) throw state.launchAtLoginError;
      state.launchAtLogin = { ...state.launchAtLogin, enabled: Boolean(enabled) };
      return { ...state.launchAtLogin };
    },
    record_new_meetings: () => state.recordNewMeetings,
    set_record_new_meetings: ({ enabled }) => {
      state.recordNewMeetings = Boolean(enabled);
    },
    record_calls: () => state.recordCalls,
    set_record_calls: ({ enabled }) => {
      state.recordCalls = Boolean(enabled);
    },
    stop_when_call_ends: () => state.stopWhenCallEnds,
    set_stop_when_call_ends: ({ enabled }) => {
      state.stopWhenCallEnds = Boolean(enabled);
    },
    recording_overlay: () => state.showRecordingOverlay,
    set_recording_overlay: ({ enabled }) => {
      state.showRecordingOverlay = Boolean(enabled);
      if (!enabled) state.muted = false;
    },
    show_main_window: () => {
      state.mainWindowShown++;
    },
    stop_recording_from_overlay: async () => {
      state.overlayStops++;
      await state.overlayStopDone;
      if (state.overlayStopError) throw state.overlayStopError;
      state.muted = false;
      state.recording = null;
    },
    call_start: () => state.callStart,
    set_call_start: ({ start }) => {
      state.callStart = String(start);
    },
    notification_permission: () => state.notificationPermission,
    speaker_naming: ({ app }) => ({ enabled: state.speakerNaming[app as CallApp], allowed: state.accessibilityAllowed }),
    set_speaker_naming: ({ app, enabled }) => {
      state.speakerNaming[app as CallApp] = Boolean(enabled);
      if (!state.speakerNaming.zoom && !state.speakerNaming.slack) state.groupSpeakers = false;
      if (enabled && !state.accessibilityAllowed) {
        state.accessibilityAsked++;
        state.accessibilityAllowed = state.accessibilityAnswer;
      }
      return { enabled: Boolean(enabled), allowed: state.accessibilityAllowed };
    },
    call_window_details: ({ app }) => {
      const call = CALL_APPS[app as CallApp];
      if (!state.speakerNaming[app as CallApp]) throw { kind: "unavailable", message: `turn on ${call.setting} first` };
      if (!state.accessibilityAllowed) {
        throw {
          kind: "unavailable",
          message: "allow Earshot Notes in System Settings > Privacy & Security > Accessibility first",
        };
      }
      const details = state.windowDetails[app as CallApp];
      if (details === null) {
        throw { kind: "unavailable", message: `${call.name} isn't open, so open ${call.call} and try again` };
      }
      return details;
    },
    summarize_on_stop: () => state.summarizeOnStop,
    set_summarize_on_stop: ({ enabled }) => {
      state.summarizeOnStop = Boolean(enabled);
    },
    group_speakers: () => {
      const available = state.speakerNaming.zoom || state.speakerNaming.slack;
      return { enabled: available && state.groupSpeakers };
    },
    set_group_speakers: ({ enabled }) => {
      const available = state.speakerNaming.zoom || state.speakerNaming.slack;
      if (enabled && !available) {
        throw {
          kind: "invalid",
          message: "turn on Name speakers in Zoom calls or Name speakers in Slack huddles first",
        };
      }
      state.groupSpeakers = Boolean(enabled);
      return { enabled: state.groupSpeakers };
    },
    voice_model_status: () => ({
      sizeBytes: VOICE_MODEL_BYTES,
      installed: state.voiceModelInstalled,
      partialBytes: 0,
      download: state.voiceModelDownloading ? { phase: "downloading", received: state.voiceModelReceived, total: VOICE_MODEL_BYTES } : null,
    }),
    download_voice_model: () => {
      state.voiceModelDownloading = true;
    },
    color_speakers: () => state.colorSpeakers,
    set_color_speakers: ({ enabled }) => {
      state.colorSpeakers = Boolean(enabled);
    },
    keep_audio: () => state.keepAudio,
    set_keep_audio: ({ enabled }) => {
      state.keepAudio = Boolean(enabled);
    },
    recordings_size: () => state.recordingsSize,
    delete_all_recordings: () => {
      if (state.recording !== null) throw { kind: "conflict", message: "stop recording to delete recordings" };
      state.recordingsSize = 0;
      return 0;
    },
    show_recordings: () => {
      state.shownRecordings = true;
    },
    keep_model_loaded: () => state.keepModelLoaded,
    set_keep_model_loaded: ({ keep }) => {
      state.keepModelLoaded = String(keep);
    },
    speech_sensitivity: () => ({ ...state.sensitivity }),
    set_speech_sensitivity: ({ source, level }) => {
      state.sensitivity[String(source)] = String(level);
    },
    set_input_device: ({ deviceId }) => {
      state.inputDevice = (deviceId as string | null) ?? null;
    },
    installed_models: () => ({
      models: state.installed.map((m) => ({ ...m, huggingFace: m.id === "qwen3.5-4b-q4_k_m" ? RECOMMENDED_SOURCE : null })),
      selectedId: state.model?.id ?? null,
    }),
    open_model_page: ({ modelId }) => {
      if (state.openModelPageError) throw state.openModelPageError;
      state.openedModelPage = String(modelId);
    },
    select_model: ({ modelId }) => {
      const model = state.installed.find((m) => m.id === modelId);
      if (!model) throw { kind: "notFound", missing: "model", message: `model ${String(modelId)} doesn't exist` };
      state.model = model;
    },
    remove_model: ({ modelId }) => {
      if (state.removeError) throw state.removeError;
      state.installed = state.installed.filter((m) => m.id !== modelId);
      if (state.model?.id === modelId) state.model = state.installed[0] ?? null;
    },
    setup_complete: () => state.setupComplete,
    set_setup_complete: ({ complete }) => {
      state.setupComplete = Boolean(complete);
    },
    mic_permission: () => state.micPermission,
    request_mic_permission: () => {
      state.micPermission = "authorized";
      return state.micPermission;
    },
    system_audio_permission: () => state.systemAudioPermission,
    request_system_audio_permission: () => {
      state.systemAudioPermission = state.systemAudioAnswer;
      return state.systemAudioPermission;
    },
    open_privacy_settings: ({ pane }) => {
      state.openedPanes.push(String(pane));
    },
    cancel_download: () => {
      state.downloadCancelled = true;
      return true;
    },
    import_model: async ({ importId }) => {
      state.importIds.push(Number(importId));
      const path = pick("model file");
      if (path === null) return null;
      const cancelled = new Promise<"cancelled">((resolve) => (state.cancelImport = () => resolve("cancelled")));
      if ((await Promise.race([state.importDone, cancelled])) === "cancelled") return null;
      if (state.importError) throw state.importError;
      state.model = testModel(path);
      return state.model;
    },
    cancel_import: ({ importId }) => {
      if (importId !== state.importIds.at(-1) || !state.cancelImport) return false;
      state.cancelImport();
      return true;
    },
    latest_summary: ({ meetingId }) => {
      if (state.summaryLoadError) throw state.summaryLoadError;
      return state.summaries.get(meetingId as number) ?? null;
    },
    edit_summary: async ({ meetingId, summaryId, text }) => {
      await state.summaryEditDone;
      if (state.summaryEditError) throw state.summaryEditError;
      if (!String(text).trim()) throw { kind: "invalid", message: "a summary can't be empty" };
      const current = currentSummary(meetingId as number, summaryId as number);
      if (current.bodyMarkdown === text) return current;
      return saveVersion(current, { ...current, bodyMarkdown: String(text), edited: true });
    },
    restore_previous_summary: ({ meetingId, summaryId }) => {
      if (state.summaryRestoreError) throw state.summaryRestoreError;
      const current = currentSummary(meetingId as number, summaryId as number);
      const previous = previousSummaries.get(current.meetingId);
      if (!previous) throw { kind: "conflict", message: "there's no edited version to restore" };
      return saveVersion(current, previous);
    },
    active_summary: () => state.summarizing,
    summarize_meeting: ({ meetingId }) => {
      if (state.summarizeError) throw state.summarizeError;
      state.summarizing = meetingId as number;
    },
    cancel_summary: () => {
      state.cancelled = true;
      return true;
    },
    chat_messages: ({ meetingId }) => state.chats.get(meetingId as number) ?? [],
    active_chat: () => state.asking,
    ask_meeting: ({ meetingId, question }) => {
      if (state.askError) throw state.askError;
      state.asking = meetingId as number;
      state.asked.push({ meetingId: meetingId as number, question: String(question) });
    },
    cancel_chat: () => {
      state.chatCancelled = true;
      return true;
    },
  };

  async function handle(command: string, args?: unknown): Promise<unknown> {
    const handler = handlers[command];
    if (!handler) throw new Error(`the fake backend has no command ${command}`);
    return handler((args ?? {}) as Args);
  }

  return Object.assign(meetings, { state, handle });
}

export type FakeBackend = ReturnType<typeof createFakeBackend>;

export const RECOMMENDED_SOURCE = {
  repo: "unsloth/Qwen3.5-4B-GGUF",
  quantization: "Q4_K_M",
  revision: "720bb031aae5488eae5d6a78768e6d826662b2ae",
};

export function testModel(path = "/models/qwen.gguf"): ModelRecord {
  return {
    id: "qwen3.5-4b-q4_k_m",
    displayName: "Qwen3.5 4B",
    filePath: path,
    sizeBytes: 2_740_937_888,
    sha256: "abc",
    source: "import",
    sourceUrl: null,
    version: null,
    minRuntime: null,
    addedAt: 0,
  };
}

export function savedSummary(meetingId: number, bodyMarkdown: string, isFinal = true): Summary {
  return { id: 1, meetingId, uptoMs: 754_000, isFinal, bodyMarkdown, modelId: "qwen3.5-4b-q4_k_m", createdAt: 0, edited: false, canRestore: false };
}

export function segment(
  id: number,
  meetingId: number,
  source: "me" | "them",
  startMs: number,
  text: string,
  speaker: string | null = null,
): TranscriptSegment {
  return { id, meetingId, source, startMs, endMs: startMs + 2000, text, language: "en", speaker, edited: false };
}

export function seedMeeting(id: number, title: string, notesMarkdown = ""): MeetingDetail {
  const createdAt = Date.now() - id * 1000;
  return {
    id,
    title,
    createdAt,
    startedAt: null,
    endedAt: null,
    notesMarkdown,
    notesUpdatedAt: createdAt,
    voiceGroupsError: null,
  };
}

export function chatExchange(
  meetingId: number,
  id: number,
  question: string,
  answer: string,
  sources: ChatMessage["sources"] = [],
): ChatMessage[] {
  const base = { meetingId, createdAt: 0 };
  return [
    { ...base, id, role: "user", bodyMarkdown: question, sources: [], modelId: null },
    { ...base, id: id + 1, role: "assistant", bodyMarkdown: answer, sources, modelId: "qwen3.5-4b-q4_k_m" },
  ];
}
