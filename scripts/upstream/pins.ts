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

const NATIVE_NAMES: Record<string, string> = {
  NEEDLE: "Cactus engine",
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

function required(variables: Map<string, string>, name: string): string {
  const value = variables.get(name);
  if (!value) throw new Error(`fetch-native.sh doesn't set ${name}`);
  return value;
}
