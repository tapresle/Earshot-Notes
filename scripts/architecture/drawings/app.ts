import { arrow, box, type Diagram, label, line, zone } from "../svg.ts";

export const bigPicture: Diagram = {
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

export const inside: Diagram = {
  file: "inside-the-app.svg",
  width: 760,
  height: 470,
  description:
    "The app has two halves. The window shows things. The engine does the work with four workers that save to one database. A messenger carries requests down and live updates up.",
  body: insideBody(),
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

export const storage: Diagram = {
  file: "storage.svg",
  width: 760,
  height: 360,
  description:
    "Everything is in one folder on your Mac. One encrypted database holds meetings and everything that belongs to them, plus settings, the model list, and a search index. Model files and kept audio sit beside it. The Whistle speech model ships inside the app.",
  body: storageBody(),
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

export const lifecycle: Diagram = {
  file: "start-and-quit.svg",
  width: 760,
  height: 266,
  description:
    "At start the app opens the database, closes cut-off recordings, loads the speech model, starts the AI helper, shows the menu bar icon, and shows the window. At quit it stops the call watch and recording, then frees the speech models and the AI model before it closes.",
  body: lifecycleBody(),
};

export const build: Diagram = {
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
