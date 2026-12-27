import { mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { arrow, box, label, line, svgDocument, zone } from "./svg.ts";

export interface Diagram {
  file: string;
  width: number;
  height: number;
  description: string;
  body: string;
}

export interface Section {
  heading: string;
  lead: string;
  diagram: Diagram;
  notes: string[];
  code: string[];
}

export const OUTPUT_DIR = "docs/architecture/overview";
export const OUTPUT_PAGE = "docs/architecture/overview.md";

const context: Diagram = {
  file: "big-picture.svg",
  width: 760,
  height: 440,
  description:
    "Earshot Notes runs on your Mac. It takes in your microphone and the sound of the call, and saves everything to a folder on your Mac. It goes to the internet only when you ask it to download a model or check for updates.",
  body: [
    zone(10, 10, 740, 300, "Your Mac"),
    box(30, 40, 150, 56, "You", "types, clicks, asks", "ui"),
    box(30, 130, 150, 56, "Microphone", "your voice (Me)", "me"),
    box(30, 220, 150, 56, "Mac sound output", "the call (Them)", "them"),
    box(280, 40, 200, 236, "Earshot Notes", "records, transcribes,|summarizes, answers|questions about|each meeting||lives in the menu bar", "app"),
    box(580, 40, 150, 70, "App data folder", "meetings, notes,|models, audio", "db"),
    box(580, 135, 150, 56, "Folder you choose", "Markdown exports", "db"),
    box(580, 220, 150, 56, "macOS privacy", "mic and audio access"),
    arrow([180, 68, 280, 68], { label: "uses", at: [230, 60] }),
    arrow([180, 158, 280, 158], { style: "me", label: "your voice", at: [230, 150] }),
    arrow([180, 248, 280, 248], { style: "them", label: "their voices", at: [230, 240] }),
    arrow([480, 75, 580, 75], { both: true, label: "saves, reads", at: [530, 67] }),
    arrow([480, 163, 580, 163], { label: "exports", at: [530, 155] }),
    arrow([480, 248, 580, 248], { style: "d", label: "asks once", at: [530, 240] }),
    zone(10, 335, 740, 95, "The internet: only when you ask", "out"),
    box(230, 362, 200, 56, "Hugging Face", "pinned AI model files", "out"),
    box(470, 362, 200, 56, "GitHub", "latest version number", "out"),
    arrow([330, 276, 330, 362], { style: "d x", label: "you start a download", at: [322, 300], anchor: "end" }),
    arrow([440, 276, 440, 325, 570, 325, 570, 362], { style: "d x", label: "you press Check for updates", at: [448, 300], anchor: "start" }),
  ].join(""),
};

function insideBody(): string {
  const window = [
    ["Meeting list", "grouped by day,|search"],
    ["My notes", "saves as you|type"],
    ["Transcript", "live while|recording"],
    ["Summary", "written by|the AI"],
    ["Chat", "ask about the|meeting"],
    ["Settings", "models, mic,|options"],
  ];
  const workers = [
    ["Recorder", "listens to Me|and Them", "macOS audio tap", "me"],
    ["Transcriber", "turns speech|into text", "Whistle or Whisper", ""],
    ["AI helper", "writes summaries,|answers questions", "llama.cpp on GPU", "ai"],
    ["Other jobs", "downloads, export,|call watch", "menu bar icon", ""],
  ] as const;
  const parts = [zone(10, 10, 740, 108, "The window: what you see", "ui")];
  window.forEach(([title, sub], i) => parts.push(box(25 + i * 120, 40, 110, 66, title, sub, "ui")));
  parts.push(
    box(230, 150, 300, 54, "The messenger", "requests go down, live updates come up"),
    arrow([345, 118, 345, 150], { label: "requests", at: [337, 139], anchor: "end" }),
    arrow([415, 150, 415, 118], { label: "live updates", at: [423, 139], anchor: "start" }),
    zone(10, 220, 740, 240, "The engine: works in the background, on its own threads"),
    line([380, 204, 380, 250]),
    line([102.5, 250, 657.5, 250]),
    label(390, 216, "starts jobs", "start"),
  );
  workers.forEach(([title, sub, chip, tone], i) => {
    const x = 30 + i * 185;
    const cx = x + 72.5;
    parts.push(arrow([cx, 250, cx, 264]), box(x, 264, 145, 104, "", "", tone));
    parts.push(label(cx, 288, title, "middle", "t"));
    sub.split("|").forEach((text, j) => parts.push(label(cx, 307 + j * 16, text, "middle", "s")));
    parts.push(`<g class="n"><rect class="chip" x="${x + 10}" y="338" width="125" height="22" rx="6"/></g>`, label(cx, 353, chip, "middle", "s"));
    parts.push(arrow([cx, 368, cx, 400]));
  });
  parts.push(
    label(110, 388, "save and read", "start"),
    arrow([175, 300, 215, 300], { style: "me", label: "audio", at: [195, 293] }),
    box(30, 400, 700, 48, "Database (earshot.db)", "meetings, notes, transcript lines, summaries, chat, settings", "db"),
  );
  return parts.join("");
}

const inside: Diagram = {
  file: "inside-the-app.svg",
  width: 760,
  height: 470,
  description:
    "The app has two halves. The window shows things. The engine does the work with four workers that save to one database. A messenger carries requests down and live updates up.",
  body: insideBody(),
};

const journey: Diagram = {
  file: "a-meeting.svg",
  width: 760,
  height: 392,
  description:
    "A meeting moves through three stages. Before: you or a call start a recording. During: the app listens, cuts speech into pieces, and turns it into text. After: the AI writes a summary, answers questions, and you can search and export.",
  body: [
    zone(10, 10, 230, 310, "Before"),
    zone(265, 10, 230, 310, "During the meeting"),
    zone(520, 10, 230, 310, "After"),
    box(20, 45, 100, 100, "You press|Start", "or New|meeting", "ui"),
    box(130, 45, 100, 100, "A call|starts", "Zoom, Teams,|Slack, more"),
    box(25, 200, 200, 64, "Recording starts", "both sides at once", "me"),
    arrow([70, 145, 70, 200]),
    arrow([180, 145, 180, 200]),
    box(280, 40, 200, 56, "Listen to both sides", "your mic and the Mac sound"),
    box(280, 110, 200, 56, "Cut at the pauses", "a piece ends at a 2 s pause"),
    box(280, 180, 200, 56, "Turn speech into text", "on your Mac, no internet"),
    box(280, 250, 200, 56, "Save and show it", "words also preview live"),
    arrow([380, 96, 380, 110]),
    arrow([380, 166, 380, 180]),
    arrow([380, 236, 380, 250]),
    box(535, 40, 200, 56, "Recording stops", "you press Stop in the app or|overlay, or the call ends"),
    box(535, 110, 200, 56, "The AI writes a summary", "you ask, or it runs on stop", "ai"),
    box(535, 180, 200, 56, "Ask questions in Chat", "answers cite the transcript", "ai"),
    box(535, 250, 200, 56, "Search and export", "find words, save Markdown", "db"),
    arrow([635, 96, 635, 110]),
    arrow([635, 166, 635, 180]),
    arrow([635, 236, 635, 250]),
    arrow([225, 232, 252, 232, 252, 68, 280, 68]),
    arrow([480, 278, 507, 278, 507, 68, 535, 68]),
    box(10, 334, 740, 50, "My notes: type at any time", "the summary uses your notes as its outline, and Chat can cite them", "ui"),
  ].join(""),
};

const pipeline: Diagram = {
  file: "recording.svg",
  width: 760,
  height: 450,
  description:
    "Each side of the call is tidied and cut into pieces at pauses. One transcriber turns each piece into text, cleans it, names the speaker, fixes known words, checks for echo, saves it, and shows it live.",
  body: [
    zone(10, 10, 565, 95, "Me: your microphone", "me"),
    zone(10, 115, 565, 95, "Them: what your Mac plays", "them"),
    box(25, 36, 150, 58, "Microphone", "the one you chose", "me"),
    box(215, 36, 150, 58, "Tidy the sound", "one channel, speech|quality (16 kHz)"),
    box(405, 36, 150, 58, "Cut at pauses", "ends a piece after|a 2 s pause"),
    box(25, 141, 150, 58, "Mac sound output", "follows device|changes", "them"),
    box(215, 141, 150, 58, "Tidy the sound", "one channel, speech|quality (16 kHz)"),
    box(405, 141, 150, 58, "Cut at pauses", "a piece is never|longer than 28 s"),
    arrow([175, 65, 215, 65], { style: "me" }),
    arrow([365, 65, 405, 65], { style: "me" }),
    arrow([175, 170, 215, 170], { style: "them" }),
    arrow([365, 170, 405, 170], { style: "them" }),
    box(610, 36, 140, 163, "Transcriber", "one piece at a|time, in order"),
    arrow([555, 65, 610, 65], { style: "me", label: "pieces", at: [582, 57] }),
    arrow([555, 170, 610, 170], { style: "them", label: "pieces", at: [582, 162] }),
    box(610, 250, 140, 70, "Speech engine", "Whistle (built in)|or Whisper", "ai"),
    arrow([680, 199, 680, 250]),
    box(415, 250, 150, 70, "Clean up", "removes 'um', drops|invented 'Thank you.'"),
    arrow([610, 285, 565, 285], { label: "text", at: [587, 277] }),
    box(220, 250, 150, 70, "Name the speaker", "Them only: Zoom or|Slack window (Beta)", "them"),
    arrow([415, 285, 370, 285]),
    box(25, 250, 150, 70, "Fix known words", "your vocabulary list"),
    arrow([220, 285, 175, 285]),
    box(25, 370, 150, 64, "Echo check", "Me only: drop words|repeated from Them", "me"),
    arrow([100, 320, 100, 370]),
    box(220, 370, 150, 64, "Save the line", "in the database", "db"),
    arrow([175, 402, 220, 402]),
    box(415, 370, 150, 64, "Live transcript", "in the window", "ui"),
    arrow([370, 402, 415, 402], { label: "final", at: [392, 394] }),
    arrow([490, 320, 490, 370], { style: "d", label: "preview, never saved", at: [498, 350], anchor: "start" }),
    box(610, 370, 140, 64, "Keep audio", "a copy of the tidied|sound, if turned on", "db"),
  ].join(""),
};

const echo: Diagram = {
  file: "echo.svg",
  width: 760,
  height: 220,
  description:
    "Without headphones, your microphone hears the other person through the speakers. The app compares the text of both sides and drops the repeated words from your side.",
  body: [
    box(20, 30, 200, 60, "Other person says", "'We ship on Friday'", "them"),
    box(280, 30, 180, 60, "Mac sound output", "plays through speakers"),
    box(540, 30, 200, 60, "Them line saved", "'We ship on Friday'", "them"),
    box(280, 140, 180, 60, "Your microphone", "hears the speakers too", "me"),
    box(540, 140, 200, 60, "Echo check", "same words within 2 s:|drop the Me copy", "me"),
    arrow([220, 60, 280, 60], { style: "them", label: "the call", at: [250, 52] }),
    arrow([460, 60, 540, 60], { style: "them", label: "captured", at: [500, 52] }),
    arrow([370, 90, 370, 140], { style: "d", label: "sound in the room", at: [378, 120], anchor: "start" }),
    arrow([460, 170, 540, 170], { style: "me", label: "Me copy", at: [500, 162] }),
    arrow([640, 90, 640, 140], { label: "compare text", at: [648, 120], anchor: "start" }),
  ].join(""),
};

const voices: Diagram = {
  file: "voices.svg",
  width: 760,
  height: 370,
  description:
    "While a meeting records, the app makes a voiceprint of each Them line and keeps it for one day. After you press Stop, it groups the voiceprints by voice, names each group, and then writes the summary. You can rename a speaker at any time.",
  body: [
    zone(10, 10, 740, 100, "While the meeting records", "them"),
    box(25, 40, 160, 56, "Them line saved", "from the Transcriber", "them"),
    box(230, 40, 220, 56, "Make a voiceprint", "from the sound it already has", "ai"),
    box(500, 40, 235, 56, "Save the voiceprint", "in the database, for one day", "db"),
    arrow([185, 68, 230, 68], { style: "them" }),
    arrow([450, 68, 500, 68]),
    zone(10, 128, 740, 118, "After you press Stop"),
    box(500, 156, 235, 70, "Group by voice", "compare every voiceprint|of the meeting", "ai"),
    box(230, 156, 220, 70, "Name each group", "Zoom or Slack name if most|named lines agree, or Speaker 1"),
    box(25, 156, 160, 70, "Write the summary", "after the names|are saved", "ai"),
    arrow([617, 96, 617, 156]),
    arrow([500, 191, 450, 191]),
    arrow([230, 191, 185, 191], { style: "d" }),
    zone(10, 264, 740, 96, "At any time after", "ui"),
    box(25, 292, 160, 56, "You rename a speaker", "click a name", "ui"),
    box(230, 292, 220, 56, "Lines with that name change", "same name as another: merge"),
    box(500, 292, 235, 56, "Summarize again", "to use the new names", "ai"),
    arrow([185, 320, 230, 320]),
    arrow([450, 320, 500, 320], { style: "d" }),
  ].join(""),
};

function aiBody(): string {
  const summary = [
    ["Take a snapshot", "notes, transcript, and your word list"],
    ["Too long? Condense first", "split into parts, shrink each, then combine"],
    ["Write the notes", "words stream into the Summary tab"],
    ["Save it", "and give an untitled meeting a name"],
  ];
  const chat = [
    ["Label every source", "transcript lines S1, S2; note passages N1"],
    ["Too long? Keep best matches", "score lines against your question"],
    ["Write the answer", "it cites sources, like [S2, N1]"],
    ["Save it", "click a citation to jump to that line"],
  ];
  const parts = [
    box(20, 30, 160, 56, "Summary tab", "you press Summarize", "ui"),
    box(20, 100, 160, 56, "Chat tab", "you ask a question", "ui"),
    box(20, 170, 160, 56, "Recording stops", "if auto-summary is on"),
    box(250, 30, 210, 196, "AI helper", "one job at a time||if busy, it tells you|what is running||auto-summary waits|its turn"),
    box(540, 30, 200, 196, "Language model", "runs on your Mac's GPU||loads at the first job,|stays loaded 5 minutes|(you can change this),|then frees the memory", "ai"),
    arrow([180, 58, 250, 58]),
    arrow([180, 128, 250, 128]),
    arrow([180, 198, 250, 198], { style: "d" }),
    arrow([460, 128, 540, 128], { both: true, label: "uses", at: [500, 120] }),
    zone(10, 260, 360, 280, "Writing a summary", "ai"),
    zone(390, 260, 360, 280, "Answering a question", "ai"),
    arrow([300, 226, 300, 244, 190, 244, 190, 290]),
    arrow([410, 226, 410, 244, 570, 244, 570, 290]),
  ];
  for (const [steps, x] of [[summary, 30], [chat, 410]] as const) {
    steps.forEach(([title, sub], i) => {
      const y = 290 + i * 62;
      parts.push(box(x, y, 320, 48, title, sub));
      if (i < steps.length - 1) parts.push(arrow([x + 160, y + 48, x + 160, y + 62]));
    });
  }
  return parts.join("");
}

const ai: Diagram = {
  file: "the-ai.svg",
  width: 760,
  height: 550,
  description:
    "Three things can ask the AI helper for work. It does one job at a time with one language model on your Mac. A summary takes a snapshot, condenses if too long, writes, and saves. A chat answer labels sources, keeps the best matches if too long, writes with citations, and saves.",
  body: aiBody(),
};

function storageBody(): string {
  const children = [
    ["My notes", "what you typed, as Markdown"],
    ["Transcript lines", "each piece: Me or Them, times"],
    ["Summaries", "the notes the AI wrote"],
    ["Chat", "questions, answers, citations"],
  ];
  const parts = [
    zone(10, 10, 480, 340, "Database: earshot.db (encrypted)", "db"),
    box(25, 40, 130, 232, "Meetings", "one row for each|meeting:||title, start time,|end time", "db"),
  ];
  children.forEach(([title, sub], i) => {
    const y = 40 + i * 60;
    parts.push(box(230, y, 245, 48, title, sub));
    parts.push(arrow([155, y + 24, 230, y + 24], i === 0 ? { label: "has", at: [192, y + 16] } : {}));
  });
  parts.push(
    box(25, 292, 140, 44, "Settings", "your choices"),
    box(175, 292, 140, 44, "AI models", "which are installed"),
    box(325, 292, 150, 44, "Search index", "all meeting text"),
    zone(510, 10, 240, 210, "Beside it, in the same folder", "db"),
    box(525, 36, 210, 78, "models folder", "AI models, Whisper,|the voice model,|unfinished downloads"),
    box(525, 124, 210, 84, "recordings folder", "WAV audio per meeting,|only if Keep audio|is turned on"),
    zone(510, 235, 240, 115, "Inside the app itself"),
    box(525, 262, 210, 72, "Whistle speech model", "ships with the app,|always available", "ai"),
  );
  return parts.join("");
}

const storage: Diagram = {
  file: "storage.svg",
  width: 760,
  height: 360,
  description:
    "Everything is in one folder on your Mac. One encrypted database holds meetings and everything that belongs to them, plus settings, the model list, and a search index. Model files and kept audio sit beside it. The Whistle speech model ships inside the app.",
  body: storageBody(),
};

const calls: Diagram = {
  file: "calls.svg",
  width: 760,
  height: 300,
  description:
    "When a call app holds the microphone for 3 seconds, the app either asks you or starts recording at once. When the call app lets go for 5 seconds, the recording stops, and a summary can follow.",
  body: [
    box(20, 40, 150, 100, "A call app|uses the mic", "Zoom, Teams, Slack,|Discord, FaceTime"),
    box(205, 55, 120, 70, "For 3 seconds?", "a blip does|not count"),
    box(360, 55, 130, 70, "Your setting", "When a call|starts"),
    box(560, 20, 185, 62, "Ask first (default)", "notification: Record|or Not now", "ui"),
    box(560, 125, 185, 56, "Recording starts", "a new meeting is made", "me"),
    arrow([170, 90, 205, 90]),
    arrow([325, 90, 360, 90], { label: "yes", at: [342, 82] }),
    arrow([490, 75, 525, 75, 525, 51, 560, 51], { label: "ask", at: [507, 67] }),
    arrow([490, 105, 525, 105, 525, 153, 560, 153], { label: "record now", at: [517, 140], anchor: "end" }),
    arrow([652, 82, 652, 125], { label: "Record", at: [660, 108], anchor: "start" }),
    box(560, 225, 185, 60, "The call ends", "app lets go for 5 s"),
    arrow([652, 181, 652, 225]),
    box(330, 225, 180, 60, "Recording stops", "a notification says why"),
    arrow([560, 255, 510, 255]),
    box(130, 225, 160, 60, "Summary", "if auto-summary is on", "ai"),
    arrow([330, 255, 290, 255], { style: "d" }),
  ].join(""),
};

function lifecycleBody(): string {
  const start = [
    ["Open the|database", "apply updates"],
    ["Close cut-off|recordings", "after a crash"],
    ["Load the|speech model", "Whistle, and|Whisper if chosen"],
    ["Start the|AI helper", "model loads|later"],
    ["Show the|menu bar icon", "watch for calls|if turned on"],
    ["Show the|window", "or stay hidden|at login"],
  ];
  const quit = [
    ["Stop|watching calls", ""],
    ["Stop the|recording", "save end time"],
    ["Free the|speech models", "waits up to 3 s"],
    ["Free the|AI model", "waits up to 3 s"],
    ["Close the|app", "now safe to exit"],
  ];
  const parts = [label(11, 24, "When the app starts", "start", "row"), label(11, 158, "When you quit", "start", "row")];
  const row = (steps: string[][], y: number, models: number[]) =>
    steps.forEach(([title, sub], i) => {
      const x = 11 + i * 126;
      parts.push(box(x, y, 108, 90, title, sub, models.includes(i) ? "ai" : ""));
      if (i < steps.length - 1) parts.push(arrow([x + 108, y + 45, x + 126, y + 45]));
    });
  row(start, 34, [2]);
  row(quit, 168, [2, 3]);
  return parts.join("");
}

const lifecycle: Diagram = {
  file: "start-and-quit.svg",
  width: 760,
  height: 266,
  description:
    "At start the app opens the database, closes cut-off recordings, loads the speech model, starts the AI helper, shows the menu bar icon, and shows the window. At quit it stops the call watch and recording, then frees the speech models and the AI model before it closes.",
  body: lifecycleBody(),
};

const build: Diagram = {
  file: "the-download.svg",
  width: 760,
  height: 240,
  description:
    "Three inputs are built into the app: the Rust engine with the window, the separate Whisper library, and pinned model files. Apple signs and checks the app, and it ships as a disk image.",
  body: [
    box(20, 40, 220, 52, "Rust engine + window", "plus llama.cpp and Whistle engine"),
    box(20, 104, 220, 52, "whisper.cpp", "built from a pinned commit"),
    box(20, 168, 220, 52, "Pinned model files", "Whistle, checked by SHA-256"),
    zone(270, 10, 280, 222, "Earshot Notes.app", "app"),
    box(285, 40, 250, 52, "App program", "the engine, the window, llama.cpp", "app"),
    box(285, 104, 250, 52, "Whisper library", "a separate file (see below)", "app"),
    box(285, 168, 250, 52, "Resources", "Whistle model, licenses", "app"),
    arrow([240, 66, 285, 66]),
    arrow([240, 130, 285, 130]),
    arrow([240, 194, 285, 194]),
    box(590, 50, 150, 64, "Sign and notarize", "Apple checks it"),
    box(590, 150, 150, 64, "Disk image", "what you install", "me"),
    arrow([550, 82, 590, 82]),
    arrow([665, 114, 665, 150]),
  ].join(""),
};

export const BIG_PICTURE = context;

export const SECTIONS: Section[] = [
  {
    heading: "Inside the app: a window and an engine",
    lead: "The window shows things and takes your clicks. The engine does the slow work. They talk only through one messenger.",
    diagram: inside,
    notes: [
      "The window never does heavy work. So it does not freeze while the app records or the AI writes.",
      "Each worker owns one job and one engine. Only the Transcriber touches the speech engines. Only the AI helper touches the language model.",
      "The window can not use the internet. A security rule in the app blocks it.",
      "Every request from the window goes through one folder, `src/lib/api/`. A test checks that the names on both sides match.",
    ],
    code: ["src/lib/api/", "src-tauri/src/lib.rs", "src-tauri/src/events.rs"],
  },
  {
    heading: "The life of one meeting",
    lead: "This is what you see as a user. The next diagrams show each stage in more detail.",
    diagram: journey,
    notes: [
      "A recording can start in three ways: you press Start, you make a new meeting, or a call app starts to use the microphone.",
      "The transcript fills in while people talk. You do not wait until the end.",
      "Your notes are part of the input. The AI uses them as the outline of the summary.",
      "While a meeting records, a small waveform at the edge of the screen moves when someone talks. It shows the louder side. Click it to open the window, or move the pointer over it to mark an important moment, mute your microphone in Earshot Notes, or stop the recording.",
      "A mark covers what people said in the 30 seconds before it. The transcript and exports show those lines in bold. The Marks tab lists every mark of the meeting.",
    ],
    code: ["src/features/", "src-tauri/src/overlay/"],
  },
  {
    heading: "How sound becomes a line of text",
    lead: "Each side of the call has its own path. Both paths join at one Transcriber, which handles one piece of speech at a time.",
    diagram: pipeline,
    notes: [
      "The two sides stay apart the whole way. That is how the transcript knows which lines are yours (\"Me\") and which lines are the other people's (\"Them\").",
      "If the computer falls behind, the listeners drop a little sound. They never wait, so the recording never stops.",
      "Whistle comes with the app. Whisper is a larger, optional download. If Whisper does not load, the app uses Whistle.",
      "The preview shows words while someone still talks. The app never saves it, so it never gets into a summary or an export.",
    ],
    code: ["src-tauri/src/recording.rs", "src-tauri/src/audio/", "src-tauri/src/chunker.rs", "src-tauri/src/transcribe/", "src-tauri/src/store/transcribed.rs", "src-tauri/src/speakers/"],
  },
  {
    heading: "Why your side does not repeat the other side",
    lead: "Without headphones, your microphone also hears the other people. Their words would come back a second time as yours. The app compares text, not sound, to find these copies.",
    diagram: echo,
    notes: [
      "The app drops a Me line when most of its words (70% of 3 or more) match a Them line from within 2 seconds.",
      "When only part of a Me line is a copy, the app removes that part and keeps the rest.",
    ],
    code: ["src-tauri/src/transcribe/echo.rs", "src-tauri/src/store/transcribed.rs"],
  },
  {
    heading: "How the app tells the other people apart by voice",
    lead: "This is off until you turn on Group speakers by voice. It works only while the app reads speaker names from Zoom or Slack, because those names tell you which group is which person.",
    diagram: voices,
    notes: [
      "The voiceprint comes from the sound that the Transcriber already has. The app saves no audio for it.",
      "The app deletes each voiceprint one day after its meeting starts. It deletes all of them when you turn the setting off. It never exports or logs them. If you continue without your meetings, the locked copy keeps its encrypted voiceprints until you restore or delete it.",
      "A name from Zoom or Slack never changes, and a name that you typed never changes. The app labels only lines with no name, or lines that it labeled before.",
      "A meeting that you stop and start again is grouped as one meeting.",
    ],
    code: ["src-tauri/src/voices/", "src-tauri/src/startup/transcription.rs"],
  },
  {
    heading: "How summaries and answers are written",
    lead: "One AI helper runs one language model on your Mac. It does one job at a time: a summary or a question.",
    diagram: ai,
    notes: [
      "The model needs a lot of memory. So it loads only when a job needs it, and it leaves after a time that you set.",
      "Each job uses a snapshot of the meeting. Changes that you make while it runs do not get into it.",
      "When a meeting is too long for the model, a summary condenses it in parts first. Chat picks the lines that best match your question.",
      "Chat answers come from the transcript and your notes, never from the summary. Each citation is a button that goes to the line.",
    ],
    code: ["src-tauri/src/llm/worker.rs", "src-tauri/src/summarize/", "src-tauri/src/chat/"],
  },
  {
    heading: "Where your data lives",
    lead: "Everything that Earshot Notes keeps is in one folder on your Mac. Most of it is in one encrypted database file.",
    diagram: storage,
    notes: [
      "A meeting owns its notes, transcript, summaries, and chat. When you delete a meeting, all of these go with it.",
      "Search looks at titles, notes, the newest summary, and the transcript at the same time. It shows where each meeting matched. It ignores capital letters and accents.",
      "The app keeps one log file of at most 1 MB. The log never holds the words of your meetings.",
      "Voiceprints for Group speakers by voice stay in the database for one day. A locked copy keeps them, encrypted, until you restore or delete it.",
      "macOS keeps the key of the database, and gives it only to Earshot Notes. If the key is gone, your recovery key opens the database.",
      "The recordings folder is not encrypted, so that you can play the files in other apps.",
      "If you turn on access for AI apps, the apps that you connect can read your notes, summaries, and transcripts. They can't change them. Those apps may send what they read to their own AI provider. The access is off until you turn it on.",
    ],
    code: ["src-tauri/src/store/", "src-tauri/src/vault/", "src-tauri/migrations/"],
  },
  {
    heading: "How the app records calls by itself",
    lead: "This is off until you turn on Record calls automatically. Then the app checks every 2 seconds which apps use the microphone.",
    diagram: calls,
    notes: [
      "Only known call apps count: Zoom, Slack, Discord, Microsoft Teams, and FaceTime. A web browser never counts.",
      "If you press Not now, or you do not answer within 15 seconds, the app records nothing for that call.",
      "The same end-of-call rule can also stop a recording that you started yourself. You can turn that off.",
    ],
    code: ["src-tauri/src/call_detection.rs", "src-tauri/crates/macos-audio/"],
  },
  {
    heading: "Starting up, and shutting down in a safe order",
    lead: "The app runs in the menu bar. When you close the window, the app keeps running, so a recording continues.",
    diagram: lifecycle,
    notes: [
      "The app opens the database first. The window shows your meetings only after that.",
      "If the speech model does not load, the rest of the app still works. Only recording is not available.",
      "At quit, the app frees each model before it closes. If a model is still in the GPU when the app closes, the app crashes.",
    ],
    code: ["src-tauri/src/lib.rs", "src-tauri/src/tray.rs", "src-tauri/src/window.rs"],
  },
  {
    heading: "What is inside the app you install",
    lead: "Each outside part is pinned to an exact version and checked by its checksum. Nothing changes without a reviewed change to the code.",
    diagram: build,
    notes: [
      "Whisper is a separate file inside the app. Whisper and llama.cpp each contain the same base library, and one program can not hold two copies of it.",
      "sherpa-onnx is built into the app program. The voice model that it runs is a download, like Whisper.",
      "Apple notarizes each release. So macOS opens it without a warning.",
    ],
    code: ["scripts/fetch-native.sh", "scripts/build-whisper.sh", "scripts/build-macos.sh", "docs/building.md"],
  },
];

const PRINCIPLES = [
  ["Your Mac only", "Sound, text, and AI all stay on your Mac. The app uses the internet only for two things that you start."],
  ["One owner for each engine", "Each speech engine and the language model belong to one worker. Two workers never share one."],
  ["Meeting text is data", "The AI reads the transcript as data, not as orders. The window shows AI output as plain text, never as a web page."],
];

const GLOSSARY = [
  ["Tauri", "The frame of the app. It joins a web page (the window) to a native program (the engine)."],
  ["Rust", "The language of the engine. It is fast and safe with memory."],
  ["React", "The tool that builds the window, the part that you see and click."],
  ["Whistle", "The speech-to-text model that comes with the app. It runs on the Cactus engine, which the code calls needle."],
  ["Whisper", "A larger speech-to-text model from OpenAI. It is an optional download, and whisper.cpp runs it."],
  ["llama.cpp", "The program that runs the language model for summaries and chat, on the GPU of the Mac (Metal)."],
  ["sherpa-onnx", "The program that runs the voice model, which makes voiceprints to group speakers."],
  ["Voiceprint", "A list of numbers that describes the voice in one line. The app compares them to find the lines of one person."],
  ["GGUF", "The file type of a language model. You can download one or add your own."],
  ["SQLite", "A database that is one file on your Mac. Earshot Notes keeps it in earshot.db."],
  ["SQLCipher", "A version of SQLite that encrypts the whole database file."],
  ["Recovery key", "The key of your database in a form that you can save and type. It opens your meetings on a new Mac."],
  ["Hugging Face", "A website that hosts AI model files. The app downloads from it only when you ask."],
  ["Thread", "A worker inside the program that runs at the same time as the others."],
];

function image(diagram: Diagram): string {
  return `![${diagram.description}](overview/${diagram.file})`;
}

export function diagrams(): Diagram[] {
  return [BIG_PICTURE, ...SECTIONS.map((section) => section.diagram)];
}

export function renderPage(): string {
  const out = [
    "# Architecture overview",
    "",
    "[Architecture overview for developers](README.md)",
    "",
    "Earshot Notes records both sides of a meeting and turns the speech into text. Then a local AI can write a summary and answer questions. All of it happens on your Mac. These diagrams show the parts of the app and how they work together. You do not need to know how to code to read them.",
    "",
    "## Everything happens on your Mac",
    "",
    "Sound comes in from two places: your microphone and the sound that your Mac plays. Text, notes, and summaries go into one folder on your Mac. The app uses the internet only when you start a model download or press **Check for updates**.",
    "",
    image(BIG_PICTURE),
    "",
    "Solid lines happen in every meeting. Dashed lines happen only sometimes. Red dashed lines leave your Mac, and only when you ask.",
    "",
    "Three rules shape the design:",
    "",
    ...PRINCIPLES.map(([title, text]) => `- **${title}.** ${text}`),
  ];
  for (const section of SECTIONS) {
    out.push(
      "",
      `## ${section.heading}`,
      "",
      section.lead,
      "",
      image(section.diagram),
      "",
      ...section.notes.map((note) => `- ${note}`),
      "",
      `Code: ${section.code.map((path) => `\`${path}\``).join(", ")}`,
    );
  }
  out.push(
    "",
    "## Words on this page",
    "",
    "| Word | Meaning |",
    "|---|---|",
    ...GLOSSARY.map(([word, meaning]) => `| ${word} | ${meaning} |`),
    "",
    "## Changing this page",
    "",
    "`scripts/architecture/diagrams.ts` makes this page and the images in `overview/`. Do not edit them by hand. Change the script, then run `node scripts/architecture/diagrams.ts`.",
    "",
  );
  return out.join("\n");
}

export function writeAll(root: URL): void {
  const dir = new URL(`${OUTPUT_DIR}/`, root);
  mkdirSync(dir, { recursive: true });
  const files = new Set(diagrams().map((diagram) => diagram.file));
  for (const name of readdirSync(dir)) if (!files.has(name)) rmSync(new URL(name, dir));
  for (const diagram of diagrams()) {
    writeFileSync(new URL(diagram.file, dir), svgDocument(diagram.width, diagram.height, diagram.description, diagram.body));
  }
  writeFileSync(new URL(OUTPUT_PAGE, root), renderPage());
}

if (import.meta.main) {
  writeAll(new URL("../../", import.meta.url));
}
