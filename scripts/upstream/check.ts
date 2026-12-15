import { readFile } from "node:fs/promises";

export interface FilePin {
  name: string;
  repo: string;
  revision: string;
  path: string;
  sha256: string;
  releases?: ReleaseFolders;
}

export interface ReleaseFolders {
  repo: string;
  file: string;
}

export interface CratePin {
  name: string;
  version: string;
}

export interface ReleasePin {
  name: string;
  repo: string;
  tag: string;
  commit: string;
}

export interface Update {
  name: string;
  pinned: string;
  upstream: string;
}

export interface Reviewed {
  files: { repo: string; path: string; sha256: string; reason: string; date: string }[];
  crates: { name: string; version: string; reason: string; date: string }[];
  releases: { repo: string; tag: string; reason: string; date: string }[];
  models: ReviewedModel[];
}

export const MODEL_OUTCOMES = ["benchmarked", "rejected", "waiting for the runtime"] as const;

export interface ReviewedModel {
  repo: string;
  outcome: (typeof MODEL_OUTCOMES)[number];
  reason: string;
  date: string;
}

export const NOTHING_REVIEWED: Reviewed = { files: [], crates: [], releases: [], models: [] };

export type FetchJson = (url: string, body?: unknown) => Promise<unknown>;

const NATIVE_NAMES: Record<string, string> = {
  NEEDLE: "needle engine",
  WHISTLE: "Whistle",
};

const NATIVE_RELEASES: Record<string, ReleaseFolders> = {
  NEEDLE: { repo: "Cactus-Compute/cactus", file: "macos-arm64/libcactus.a" },
};

export function readNativePins(script: string): FilePin[] {
  const variables = new Map<string, string>();
  for (const [, name, value] of script.matchAll(/^(\w+)="([^"$]*)"/gm)) {
    variables.set(name, value);
  }
  const pins: FilePin[] = [];
  const entry = /^\s*"\$(\w+)_REPO \$\1_REV (\S+) \S+ ([0-9a-f]{64})"$/gm;
  for (const [, prefix, path, sha256] of script.matchAll(entry)) {
    if (prefix.startsWith("TEST_")) continue;
    const name = NATIVE_NAMES[prefix];
    if (!name) throw new Error(`fetch-native.sh pins ${prefix}, which this check doesn't know; add it to NATIVE_NAMES`);
    pins.push({
      name,
      repo: required(variables, `${prefix}_REPO`),
      revision: required(variables, `${prefix}_REV`),
      path,
      sha256,
      ...(NATIVE_RELEASES[prefix] && { releases: NATIVE_RELEASES[prefix] }),
    });
  }
  if (pins.length === 0) throw new Error("found no pins in fetch-native.sh; has its FILES format changed?");
  return pins;
}

export function readModelPins(registry: string): FilePin[] {
  const pins: FilePin[] = [];
  for (const [, body] of registry.matchAll(/^pub const \w+: KnownModel = KnownModel \{\n([\s\S]*?)^\};/gm)) {
    const field = (key: string) => {
      const match = body.match(new RegExp(`^\\s*${key}: "([^"]*)",`, "m"));
      if (!match) throw new Error(`a KnownModel in models/mod.rs has no ${key}`);
      return match[1];
    };
    pins.push({
      name: field("display_name"),
      repo: field("repo"),
      revision: field("revision"),
      path: field("file_name"),
      sha256: field("sha256"),
    });
  }
  if (pins.length === 0) throw new Error("found no KnownModel entries in models/mod.rs");
  return pins;
}

export function readCratePin(lock: string, name: string): CratePin {
  const match = lock.match(new RegExp(`^name = "${name}"\\nversion = "([^"]+)"`, "m"));
  if (!match) throw new Error(`Cargo.lock has no ${name}`);
  return { name, version: match[1] };
}

const WATCHED_CRATES = ["llama-cpp-2", "sherpa-onnx"];

export function readCratePins(lock: string): CratePin[] {
  return WATCHED_CRATES.map((name) => readCratePin(lock, name));
}

export function readReleasePin(script: string): ReleasePin {
  const variable = (name: string) => {
    const match = script.match(new RegExp(`^${name}="([^"$]*)"`, "m"));
    if (!match) throw new Error(`build-whisper.sh doesn't set ${name}; has its format changed?`);
    return match[1];
  };
  const url = variable("WHISPER_REPO");
  const repo = url.match(/^https:\/\/github\.com\/([\w.-]+\/[\w.-]+?)(?:\.git)?$/)?.[1];
  if (!repo) throw new Error(`build-whisper.sh's WHISPER_REPO isn't a GitHub repository: ${url}`);
  const tag = variable("WHISPER_TAG");
  if (!/^v\d+(\.\d+)*$/.test(tag)) throw new Error(`build-whisper.sh's WHISPER_TAG isn't a version tag: ${tag}`);
  const commit = variable("WHISPER_COMMIT");
  if (!/^[0-9a-f]{40}$/.test(commit)) throw new Error(`build-whisper.sh's WHISPER_COMMIT isn't a full commit: ${commit}`);
  return { name: "whisper.cpp", repo, tag, commit };
}

interface PathInfo {
  path: string;
  lfs?: { oid: string };
  lastCommit?: { id: string; title: string; date: string };
}

export async function checkFile(
  pin: FilePin,
  fetchJson: FetchJson,
  reviewed: Reviewed = NOTHING_REVIEWED,
): Promise<Update | null> {
  const url = `https://huggingface.co/api/models/${pin.repo}/paths-info/main`;
  const [info] = (await fetchJson(url, { paths: [pin.path], expand: true })) as PathInfo[];
  const pinned = pinnedFile(pin);
  if (!info) {
    return {
      name: pin.name,
      pinned,
      upstream: `No longer on \`main\`. See [the history](https://huggingface.co/${pin.repo}/commits/main).`,
    };
  }
  if (info.lfs?.oid === pin.sha256) return null;
  const declined = reviewed.files.some(
    (r) => r.repo === pin.repo && r.path === pin.path && r.sha256 === info.lfs?.oid,
  );
  if (declined) return null;
  const commit = info.lastCommit;
  return {
    name: pin.name,
    pinned,
    upstream: commit
      ? `Changed on ${commit.date.slice(0, 10)} in [\`${short(commit.id)}\`](https://huggingface.co/${pin.repo}/commit/${commit.id}): ${commit.title}`
      : `Changed. See [the history](https://huggingface.co/${pin.repo}/commits/main).`,
  };
}

export async function checkReleaseFolders(
  pin: FilePin,
  folders: ReleaseFolders,
  fetchJson: FetchJson,
  reviewed: Reviewed = NOTHING_REVIEWED,
): Promise<Update | null> {
  const api = `https://huggingface.co/api/models/${folders.repo}`;
  const entries = (await fetchJson(`${api}/tree/main/releases`)) as { path: string }[];
  const versions = entries
    .map((e) => e.path.replace(/^releases\//, ""))
    .filter((v) => /^\d+(\.\d+)*$/.test(v))
    .sort((a, b) => compareVersions(b, a));
  if (versions.length === 0) throw new Error(`${folders.repo} has no releases/<version>/ folders; has its layout changed?`);
  const pathOf = (version: string) => `releases/${version}/${folders.file}`;
  const infos = (await fetchJson(`${api}/paths-info/main`, { paths: versions.map(pathOf), expand: true })) as PathInfo[];
  const byPath = new Map(infos.map((i) => [i.path, i]));
  const version = versions.find((v) => byPath.has(pathOf(v)));
  const info = version && byPath.get(pathOf(version));
  if (!version || !info) throw new Error(`no release folder in ${folders.repo} has ${folders.file}`);
  if (info.lfs?.oid === pin.sha256) return null;
  const declined = reviewed.files.some(
    (r) => r.repo === folders.repo && r.path === pathOf(version) && r.sha256 === info.lfs?.oid,
  );
  if (declined) return null;
  const commit = info.lastCommit;
  const folder = `https://huggingface.co/${folders.repo}/tree/${commit?.id ?? "main"}/releases/${version}`;
  const published = commit ? `, published on ${commit.date.slice(0, 10)}` : "";
  return {
    name: pin.name,
    pinned: pinnedFile(pin),
    upstream: `[\`${version}\`](${folder}) in \`${folders.repo}\`${published}`,
  };
}

interface CrateInfo {
  crate: { max_stable_version: string; repository?: string };
}

export async function checkCrate(
  pin: CratePin,
  fetchJson: FetchJson,
  reviewed: Reviewed = NOTHING_REVIEWED,
): Promise<Update | null> {
  const { crate } = (await fetchJson(`https://crates.io/api/v1/crates/${pin.name}`)) as CrateInfo;
  if (compareVersions(crate.max_stable_version, pin.version) <= 0) return null;
  if (reviewed.crates.some((r) => r.name === pin.name && r.version === crate.max_stable_version)) return null;
  const releases = crate.repository ? `, see [the releases](${crate.repository}/releases)` : "";
  return {
    name: `\`${pin.name}\``,
    pinned: `\`${pin.version}\``,
    upstream: `[\`${crate.max_stable_version}\`](https://crates.io/crates/${pin.name}/${crate.max_stable_version})${releases}`,
  };
}

interface Release {
  tag_name: string;
  html_url: string;
  published_at: string;
}

export async function checkRelease(
  pin: ReleasePin,
  fetchJson: FetchJson,
  reviewed: Reviewed = NOTHING_REVIEWED,
): Promise<Update | null> {
  const release = (await fetchJson(`https://api.github.com/repos/${pin.repo}/releases/latest`)) as Release;
  const version = (tag: string) => tag.replace(/^v/, "");
  if (compareVersions(version(release.tag_name), version(pin.tag)) <= 0) return null;
  if (reviewed.releases.some((r) => r.repo === pin.repo && r.tag === release.tag_name)) return null;
  return {
    name: pin.name,
    pinned: `[\`${pin.tag}\`](https://github.com/${pin.repo}/tree/${pin.commit}) (\`${short(pin.commit)}\`)`,
    upstream: `[\`${release.tag_name}\`](${release.html_url}), released on ${release.published_at.slice(0, 10)}`,
  };
}

export function compareVersions(a: string, b: string): number {
  const parts = (v: string) => v.split(".").map(Number);
  const [x, y] = [parts(a), parts(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const diff = (x[i] ?? 0) - (y[i] ?? 0);
    if (diff !== 0) return Math.sign(diff);
  }
  return 0;
}

export function renderReport(updates: Update[]): string {
  if (updates.length === 0) return "";
  const cell = (text: string) => text.replaceAll("|", "\\|").replaceAll("\n", " ");
  return [
    "The weekly upstream check (`.github/workflows/upstream.yml`) found newer versions of what Earshot pins. The update policy in `AGENTS.md` says when a release takes each one. This issue updates itself each week and closes when everything is current.",
    "",
    "| Pin | Pinned | Upstream |",
    "| --- | --- | --- |",
    ...updates.map((u) => `| ${cell(u.name)} | ${cell(u.pinned)} | ${cell(u.upstream)} |`),
    "",
  ].join("\n");
}

export async function checkAll(
  files: FilePin[],
  releases: ReleasePin[],
  crates: CratePin[],
  fetchJson: FetchJson,
  reviewed: Reviewed = NOTHING_REVIEWED,
): Promise<Update[]> {
  const updates: Update[] = [];
  for (const pin of files) {
    const update = pin.releases
      ? await checkReleaseFolders(pin, pin.releases, fetchJson, reviewed)
      : await checkFile(pin, fetchJson, reviewed);
    if (update) updates.push(update);
  }
  for (const pin of releases) {
    const update = await checkRelease(pin, fetchJson, reviewed);
    if (update) updates.push(update);
  }
  for (const pin of crates) {
    const update = await checkCrate(pin, fetchJson, reviewed);
    if (update) updates.push(update);
  }
  return updates;
}

function required(variables: Map<string, string>, name: string): string {
  const value = variables.get(name);
  if (!value) throw new Error(`fetch-native.sh doesn't set ${name}`);
  return value;
}

function pinnedFile(pin: FilePin): string {
  return `\`${pin.path}\` at [\`${short(pin.revision)}\`](https://huggingface.co/${pin.repo}/tree/${pin.revision})`;
}

function short(revision: string): string {
  return revision.slice(0, 7);
}

export const USER_AGENT = "Earshot upstream check (github.com/tapresle/Earshot-Notes)";

export const fetchJson: FetchJson = async (url, body) => {
  const response = await fetch(url, {
    method: body === undefined ? "GET" : "POST",
    headers: { "User-Agent": USER_AGENT, "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!response.ok) throw new Error(`${url} returned ${response.status}`);
  return response.json();
};

async function main() {
  const root = new URL("../../", import.meta.url);
  const read = (path: string) => readFile(new URL(path, root), "utf8");
  const files = [
    ...readNativePins(await read("scripts/fetch-native.sh")),
    ...readModelPins(await read("src-tauri/src/models/mod.rs")),
  ];
  const releases = [readReleasePin(await read("scripts/build-whisper.sh"))];
  const crates = readCratePins(await read("src-tauri/Cargo.lock"));
  const reviewed = JSON.parse(await read("scripts/upstream/reviewed.json")) as Reviewed;
  process.stdout.write(renderReport(await checkAll(files, releases, crates, fetchJson, reviewed)));
}

if (import.meta.main) {
  await main();
}
