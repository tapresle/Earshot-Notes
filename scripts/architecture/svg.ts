export type Tone = "" | "ui" | "me" | "them" | "ai" | "db" | "out" | "app";

export interface ArrowOptions {
  style?: string;
  both?: boolean;
  label?: string;
  at?: [number, number];
  anchor?: "start" | "middle" | "end";
}

export interface Diagram {
  file: string;
  width: number;
  height: number;
  description: string;
  body: string;
}

const TITLE_LINE = 18;
const SUB_LINE = 16;
const MARKER_COLORS = ["n", "x", "me", "them"] as const;

export function escapeXml(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

function lines(text: string): string[] {
  return text ? text.split("|") : [];
}

export function textBaselines(top: number, height: number, titles: number, subs: number): number[] {
  const block = titles * TITLE_LINE + subs * SUB_LINE;
  const first = top + (height - block) / 2 + 13;
  const baselines: number[] = [];
  for (let i = 0; i < titles; i++) baselines.push(first + i * TITLE_LINE);
  for (let i = 0; i < subs; i++) baselines.push(first + titles * TITLE_LINE + 1 + i * SUB_LINE);
  return baselines;
}

export function box(x: number, y: number, w: number, h: number, title: string, sub = "", tone: Tone = ""): string {
  const titles = lines(title);
  const subs = lines(sub);
  const baselines = textBaselines(y, h, titles.length, subs.length);
  const cx = x + w / 2;
  const text = [...titles.map((t) => ["t", t]), ...subs.map((s) => ["s", s])]
    .map(([cls, t], i) => `<text class="${cls}" x="${cx}" y="${baselines[i]}" text-anchor="middle">${escapeXml(t)}</text>`)
    .join("");
  return `<g class="n ${tone}"><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="10"/>${text}</g>`;
}

export function zone(x: number, y: number, w: number, h: number, title: string, tone: Tone = ""): string {
  return `<g class="z ${tone}"><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="14"/><text x="${x + 14}" y="${y + 19}">${escapeXml(title)}</text></g>`;
}

export function label(x: number, y: number, text: string, anchor: "start" | "middle" | "end" = "middle", cls = "al"): string {
  return `<text class="${cls}" x="${x}" y="${y}" text-anchor="${anchor}">${escapeXml(text)}</text>`;
}

export function markerColor(style: string): (typeof MARKER_COLORS)[number] {
  const classes = style.split(" ");
  if (classes.includes("x")) return "x";
  if (classes.includes("me")) return "me";
  if (classes.includes("them")) return "them";
  return "n";
}

export function arrow(points: number[], options: ArrowOptions = {}): string {
  const style = options.style ?? "";
  const marker = `url(#${markerColor(style)})`;
  const pairs: string[] = [];
  for (let i = 0; i < points.length; i += 2) pairs.push(`${points[i]},${points[i + 1]}`);
  const start = options.both ? ` marker-start="${marker}"` : "";
  const line = `<polyline class="a ${style}" points="${pairs.join(" ")}" marker-end="${marker}"${start}/>`;
  if (!options.label || !options.at) return line;
  return line + label(options.at[0], options.at[1], options.label, options.anchor);
}

export function line(points: number[]): string {
  const pairs: string[] = [];
  for (let i = 0; i < points.length; i += 2) pairs.push(`${points[i]},${points[i + 1]}`);
  return `<polyline class="a" points="${pairs.join(" ")}"/>`;
}

const STYLE = `
svg{--bg:#fbfaf8;--ink:#1f1e1c;--muted:#5f5e5a;--card:#ffffff;--edge:rgba(0,0,0,.24);--line:#6b6a65;--zone:rgba(0,0,0,.025);--zedge:rgba(0,0,0,.18);--accent:#185fa5;--me:#185fa5;--me-bg:#e6f0fa;--them:#a3561a;--them-bg:#fbeee2;--ai:#6b3fa0;--ai-bg:#f2ecfa;--db:#6b5a45;--db-bg:#f4efe7;--out:#a32d2d;--out-bg:#fcebeb}
@media (prefers-color-scheme: dark){svg{--bg:#181716;--ink:#ecebe8;--muted:#b4b2a9;--card:#24231f;--edge:rgba(255,255,255,.26);--line:#a3a199;--zone:rgba(255,255,255,.035);--zedge:rgba(255,255,255,.2);--accent:#85b7eb;--me:#85b7eb;--me-bg:#18293b;--them:#f0a868;--them-bg:#37261a;--ai:#c4b5fd;--ai-bg:#2a2338;--db:#cdbb9f;--db-bg:#2d2820;--out:#f09595;--out-bg:#3a1c1c}}
text{font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Helvetica,Arial,sans-serif}
.bg{fill:var(--bg)}
.n rect{fill:var(--card);stroke:var(--edge);stroke-width:1.2}
.n.ui rect,.n.me rect{fill:var(--me-bg);stroke:var(--me)}
.n.them rect{fill:var(--them-bg);stroke:var(--them)}
.n.ai rect{fill:var(--ai-bg);stroke:var(--ai)}
.n.db rect{fill:var(--db-bg);stroke:var(--db)}
.n.out rect{fill:var(--out-bg);stroke:var(--out)}
.n.app rect{fill:var(--card);stroke:var(--accent);stroke-width:2.4}
.n rect.chip{fill:var(--zone);stroke:var(--zedge);stroke-width:1}
.t{font-size:14px;font-weight:600;fill:var(--ink)}
.s{font-size:12px;fill:var(--muted)}
.z rect{fill:var(--zone);stroke:var(--zedge);stroke-dasharray:5 4}
.z text{font-size:12.5px;font-weight:600;fill:var(--muted)}
.z.me text{fill:var(--me)}.z.them text{fill:var(--them)}.z.ai text{fill:var(--ai)}.z.db text{fill:var(--db)}.z.out text{fill:var(--out)}.z.ui text,.z.app text{fill:var(--accent)}
.z.out rect{stroke:var(--out)}
.a{fill:none;stroke:var(--line);stroke-width:1.6}
.a.me{stroke:var(--me)}.a.them{stroke:var(--them)}.a.x{stroke:var(--out)}
.a.d{stroke-dasharray:6 5}
.ah{fill:var(--line)}.ah.me{fill:var(--me)}.ah.them{fill:var(--them)}.ah.x{fill:var(--out)}
.al{font-size:12px;fill:var(--muted);paint-order:stroke;stroke:var(--bg);stroke-width:4px;stroke-linejoin:round}
.row{font-size:13px;font-weight:600;fill:var(--ink)}
`;

export function svgDocument(width: number, height: number, description: string, body: string): string {
  const markers = MARKER_COLORS.map(
    (color) =>
      `<marker id="${color}" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path class="ah ${color}" d="M0,0 L10,5 L0,10 z"/></marker>`,
  ).join("");
  return [
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" width="${width}" height="${height}" role="img" aria-label="${escapeXml(description)}">`,
    `<title>${escapeXml(description)}</title>`,
    `<style>${STYLE}</style>`,
    `<defs>${markers}</defs>`,
    `<rect class="bg" width="${width}" height="${height}" rx="12"/>`,
    body,
    `</svg>`,
    "",
  ].join("\n");
}
