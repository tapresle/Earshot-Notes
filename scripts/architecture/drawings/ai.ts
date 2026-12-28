import { arrow, box, type Diagram, zone } from "../svg.ts";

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

export const ai: Diagram = {
  file: "the-ai.svg",
  width: 760,
  height: 550,
  description:
    "Three things can ask the AI helper for work. It does one job at a time with one language model on your Mac. A summary takes a snapshot, condenses if too long, writes, and saves. A chat answer labels sources, keeps the best matches if too long, writes with citations, and saves.",
  body: aiBody(),
};
