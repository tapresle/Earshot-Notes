// @vitest-environment node
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { checkAll, checkCrate, checkFile, checkRelease, checkReleaseFolders, compareVersions, renderReport } from "./check";
import type { FetchJson } from "./network";
import {
  type FilePin,
  readCratePin,
  readCratePins,
  readModelPins,
  readNativePins,
  readReleasePin,
  type ReleaseFolders,
  type ReleasePin,
} from "./pins";
import { NOTHING_REVIEWED, type Reviewed } from "./reviewed";

const repoFile = (path: string) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

const NEEDLE_CHANGED = [
  {
    type: "file",
    path: "macos-arm64/libneedle.a",
    lfs: { oid: "98da47c15e1065b4cdc7ddc55e825be78414d4586832db3becaeded39a373df4", size: 1534232 },
    lastCommit: {
      id: "80896a6582ec288abc3f39d0026e931975926c60",
      title: "Replace binaries from production build",
      date: "2026-10-05T18:01:38.000Z",
    },
  },
];
const QWEN_UNCHANGED = [
  {
    type: "file",
    path: "Qwen3-8B-Q4_K_M.gguf",
    lfs: { oid: "120307ba529eb2439d6c430d94104dabd578497bc7bfe7e322b5d9933b449bd4", size: 5027784512 },
    lastCommit: {
      id: "14d6a0c6f786c9914abcc33c4c95c81439574020",
      title: "Add files using upload-large-folder tool",
      date: "2025-05-13T21:11:41.000Z",
    },
  },
];
const CACTUS_RELEASES = [
  { type: "directory", path: "releases/4.1.4" },
  { type: "directory", path: "releases/4.2.2" },
  { type: "directory", path: "releases/4.3.0" },
  { type: "directory", path: "releases/nightly" },
  { type: "file", path: "releases/README.md" },
];
const CACTUS_4_2_2_SHA = "752bbc33ebe4ddf0028d0aaec20f006800c79f90e96248aa888017823f4870d5";
const CACTUS_FILES = [
  {
    type: "file",
    path: "releases/4.1.4/macos-arm64/libcactus.a",
    lfs: { oid: "f00c3cf43e31db9399b7b1739146fa8ab293b6f3e71d7c7ab9c8a91042f8c5ef", size: 2072200 },
    lastCommit: {
      id: "f4ab2741203a282c6e7b89983de2b5e5b2e805a8",
      title: "Publish Cactus engine 4.1.4",
      date: "2026-11-18T16:41:25.000Z",
    },
  },
  {
    type: "file",
    path: "releases/4.2.2/macos-arm64/libcactus.a",
    lfs: { oid: CACTUS_4_2_2_SHA, size: 2369552 },
    lastCommit: {
      id: "7a7cdaecce37d83bea9060a1b8be81daba02c00c",
      title: "Publish Cactus engine 4.2.2",
      date: "2026-11-29T16:09:05.000Z",
    },
  },
];
const release = (tag: string) => ({
  tag_name: tag,
  html_url: `https://github.com/ggml-org/whisper.cpp/releases/tag/${tag}`,
  published_at: "2026-10-06T17:39:17Z",
});
const crate = (version: string) => ({
  crate: { max_stable_version: version, newest_version: version, repository: "https://github.com/utilityai/llama-cpp-rs" },
});

const NEEDLE: FilePin = {
  name: "Cactus engine",
  repo: "Cactus-Compute/needle3",
  revision: "c7c415a3d1b3d929014bc6e866d51ebb971f7089",
  path: "macos-arm64/libneedle.a",
  sha256: "a3b9163abe7b4bd52487c4005506cb35c5163bb9b9587af4ae07ed7587de697d",
};
const QWEN: FilePin = {
  name: "Qwen3 8B",
  repo: "unsloth/Qwen3-8B-GGUF",
  revision: "a6adef130ffb23ddaf1a62fec9dced968c9bc482",
  path: "Qwen3-8B-Q4_K_M.gguf",
  sha256: "120307ba529eb2439d6c430d94104dabd578497bc7bfe7e322b5d9933b449bd4",
};
const QWEN_3_5_9B: FilePin = {
  name: "Qwen3.5 9B",
  repo: "unsloth/Qwen3.5-9B-GGUF",
  revision: "99a1b2185534379e6e8b5ec869da25d3e7b3f73c",
  path: "Qwen3.5-9B-Q4_K_M.gguf",
  sha256: "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8",
};

const WHISPER: ReleasePin = {
  name: "whisper.cpp",
  repo: "ggml-org/whisper.cpp",
  tag: "v1.9.5",
  commit: "d1be6fde11ac6e0407606b4e42fe72d34add8037",
};

function recorded(responses: Record<string, unknown>) {
  const requests: { url: string; body?: unknown }[] = [];
  const fetchJson: FetchJson = async (url, body) => {
    requests.push({ url, body });
    if (!(url in responses)) throw new Error(`unexpected request to ${url}`);
    return responses[url];
  };
  return { fetchJson, requests };
}

const paths = (repo: string) => `https://huggingface.co/api/models/${repo}/paths-info/main`;
const CACTUS: ReleaseFolders = { repo: "Cactus-Compute/cactus", file: "macos-arm64/libcactus.a" };
const CACTUS_TREE_URL = "https://huggingface.co/api/models/Cactus-Compute/cactus/tree/main/releases";
const NEEDLE_RELEASED: FilePin = { ...NEEDLE, releases: CACTUS };
const CRATE_URL = "https://crates.io/api/v1/crates/llama-cpp-2";
const SHERPA_URL = "https://crates.io/api/v1/crates/sherpa-onnx";
const LOCK = ['name = "llama-cpp-2"', 'version = "0.1.158"', "", 'name = "sherpa-onnx"', 'version = "2.0.4"', ""].join("\n");
const RELEASE_URL = "https://api.github.com/repos/ggml-org/whisper.cpp/releases/latest";

describe("reading pins", () => {
  it("reads the shipped native pins and skips the test model", () => {
    const pins = readNativePins(repoFile("scripts/fetch-native.sh"));

    expect(pins.map((p) => [p.name, p.repo, p.path])).toEqual([
      ["Cactus engine", "Cactus-Compute/cactus", "releases/4.2.2/macos-arm64/libcactus.a"],
      ["Whistle", "Cactus-Compute/whistle", "whistle.cact"],
    ]);
    expect(pins.every((p) => /^[0-9a-f]{40}$/.test(p.revision) && /^[0-9a-f]{64}$/.test(p.sha256))).toBe(true);
  });

  it("watches the Cactus release folders for the engine, and nothing else", () => {
    const pins = readNativePins(repoFile("scripts/fetch-native.sh"));

    expect(pins.map((p) => [p.name, p.releases])).toEqual([
      ["Cactus engine", CACTUS],
      ["Whistle", undefined],
    ]);
  });

  it("refuses a native pin it can't name, so a new pin isn't silently skipped", () => {
    const script = [
      'OTHER_REPO="someone/other"',
      'OTHER_REV="0000000000000000000000000000000000000000"',
      `  "$OTHER_REPO $OTHER_REV file.bin $VENDOR/file.bin ${"a".repeat(64)}"`,
    ].join("\n");

    expect(() => readNativePins(script)).toThrow(/OTHER/);
  });

  it("reads every summary model in the registry", () => {
    const pins = readModelPins(repoFile("src-tauri/src/models/mod.rs"));

    expect(pins.length).toBeGreaterThanOrEqual(4);
    expect(pins).toContainEqual(QWEN_3_5_9B);
  });

  it("reads the shipped whisper.cpp tag and commit", () => {
    const pin = readReleasePin(repoFile("scripts/build-whisper.sh"));

    expect(pin.name).toBe("whisper.cpp");
    expect(pin.repo).toBe("ggml-org/whisper.cpp");
    expect(pin.tag).toMatch(/^v\d+\.\d+\.\d+$/);
    expect(pin.commit).toMatch(/^[0-9a-f]{40}$/);
  });

  it("refuses a whisper.cpp pin it can't read", () => {
    const script = (repo: string, tag: string, commit: string) =>
      [`WHISPER_REPO="${repo}"`, `WHISPER_TAG="${tag}"`, `WHISPER_COMMIT="${commit}"`].join("\n");
    const good = ["https://github.com/ggml-org/whisper.cpp.git", "v1.9.5", WHISPER.commit] as const;

    expect(readReleasePin(script(...good))).toEqual(WHISPER);
    expect(() => readReleasePin(script("https://gitlab.com/ggml-org/whisper.cpp.git", good[1], good[2]))).toThrow(/WHISPER_REPO/);
    expect(() => readReleasePin(script(good[0], "master", good[2]))).toThrow(/WHISPER_TAG/);
    expect(() => readReleasePin(script(good[0], good[1], "d1be6fde"))).toThrow(/WHISPER_COMMIT/);
  });

  it("reads the locked llama-cpp-2 and sherpa-onnx versions", () => {
    const pins = readCratePins(repoFile("src-tauri/Cargo.lock"));
    expect(pins.map((p) => p.name)).toEqual(["llama-cpp-2", "sherpa-onnx"]);
    expect(pins.every((p) => /^\d+\.\d+\.\d+$/.test(p.version))).toBe(true);
  });

  it("fails loudly when a file's format changes", () => {
    expect(() => readNativePins("")).toThrow();
    expect(() => readModelPins("")).toThrow();
    expect(() => readReleasePin("")).toThrow(/WHISPER_REPO/);
    expect(() => readCratePin("", "llama-cpp-2")).toThrow();
  });
});

describe("checking Hugging Face files", () => {
  it("reports a pinned file that changed, with the commit that changed it", async () => {
    const { fetchJson, requests } = recorded({ [paths(NEEDLE.repo)]: NEEDLE_CHANGED });

    const update = await checkFile(NEEDLE, fetchJson);

    expect(requests).toEqual([{ url: paths(NEEDLE.repo), body: { paths: [NEEDLE.path], expand: true } }]);
    expect(update?.name).toBe("Cactus engine");
    expect(update?.upstream).toContain("2026-10-05");
    expect(update?.upstream).toContain(
      "https://huggingface.co/Cactus-Compute/needle3/commit/80896a6582ec288abc3f39d0026e931975926c60",
    );
  });

  it("ignores newer commits that don't touch the pinned file", async () => {
    const { fetchJson } = recorded({ [paths(QWEN.repo)]: QWEN_UNCHANGED });

    expect(await checkFile(QWEN, fetchJson)).toBeNull();
  });

  it("reports a pinned file that's gone from main", async () => {
    const { fetchJson } = recorded({ [paths(QWEN.repo)]: [] });

    expect((await checkFile(QWEN, fetchJson))?.upstream).toMatch(/No longer on `main`/);
  });
});

describe("checking release folders", () => {
  const cactus = (files: unknown[] = CACTUS_FILES) =>
    recorded({ [CACTUS_TREE_URL]: CACTUS_RELEASES, [paths(CACTUS.repo)]: files });

  it("reports the newest version that has the file, linked at the commit that published it", async () => {
    const { fetchJson, requests } = cactus();

    const update = await checkReleaseFolders(NEEDLE, CACTUS, fetchJson);

    expect(requests).toEqual([
      { url: CACTUS_TREE_URL, body: undefined },
      {
        url: paths(CACTUS.repo),
        body: {
          paths: ["4.3.0", "4.2.2", "4.1.4"].map((v) => `releases/${v}/macos-arm64/libcactus.a`),
          expand: true,
        },
      },
    ]);
    expect(update?.name).toBe("Cactus engine");
    expect(update?.pinned).toContain("https://huggingface.co/Cactus-Compute/needle3/tree/c7c415a3d1b3d929014bc6e866d51ebb971f7089");
    expect(update?.upstream).toBe(
      "[`4.2.2`](https://huggingface.co/Cactus-Compute/cactus/tree/7a7cdaecce37d83bea9060a1b8be81daba02c00c/releases/4.2.2) in `Cactus-Compute/cactus`, published on 2026-11-29",
    );
  });

  it("reports nothing when the pin is the newest version's file", async () => {
    const pin = { ...NEEDLE, repo: CACTUS.repo, path: "releases/4.2.2/macos-arm64/libcactus.a", sha256: CACTUS_4_2_2_SHA };

    expect(await checkReleaseFolders(pin, CACTUS, cactus().fetchJson)).toBeNull();
  });

  it("doesn't report a declined version, but reports a newer one", async () => {
    const declined = (version: string): Reviewed => ({
      ...NOTHING_REVIEWED,
      files: [
        {
          repo: CACTUS.repo,
          path: `releases/${version}/macos-arm64/libcactus.a`,
          sha256: CACTUS_4_2_2_SHA,
          reason: "no gain on the fixtures",
          date: "2026-11-30",
        },
      ],
    });

    expect(await checkReleaseFolders(NEEDLE, CACTUS, cactus().fetchJson, declined("4.2.2"))).toBeNull();
    expect(await checkReleaseFolders(NEEDLE, CACTUS, cactus().fetchJson, declined("4.1.4"))).not.toBeNull();
  });

  it("fails loudly when the repository's layout changes", async () => {
    const empty = recorded({ [CACTUS_TREE_URL]: [{ type: "file", path: "releases/README.md" }] });
    await expect(checkReleaseFolders(NEEDLE, CACTUS, empty.fetchJson)).rejects.toThrow(/no releases\/<version>\/ folders/);

    await expect(checkReleaseFolders(NEEDLE, CACTUS, cactus([]).fetchJson)).rejects.toThrow(/no release folder .* has macos-arm64\/libcactus\.a/);
  });

  it("is how every check looks at a pin that has release folders", async () => {
    const { fetchJson, requests } = cactus();

    const updates = await checkAll([NEEDLE_RELEASED], [], [], fetchJson);

    expect(updates.map((u) => u.upstream)).toEqual([expect.stringContaining("[`4.2.2`]")]);
    expect(requests.map((r) => r.url)).not.toContain(paths(NEEDLE.repo));
  });
});

describe("checking crates", () => {
  it("reports a newer stable release", async () => {
    const { fetchJson } = recorded({ [CRATE_URL]: crate("0.1.160") });

    const update = await checkCrate({ name: "llama-cpp-2", version: "0.1.158" }, fetchJson);

    expect(update?.upstream).toContain("https://crates.io/crates/llama-cpp-2/0.1.160");
    expect(update?.upstream).toContain("https://github.com/utilityai/llama-cpp-rs/releases");
  });

  it("reports nothing when the locked version is current", async () => {
    const { fetchJson } = recorded({ [CRATE_URL]: crate("0.1.158") });

    expect(await checkCrate({ name: "llama-cpp-2", version: "0.1.158" }, fetchJson)).toBeNull();
  });

  it("reports a newer sherpa-onnx with the other locked crates", async () => {
    const { fetchJson } = recorded({ [CRATE_URL]: crate("0.1.158"), [SHERPA_URL]: crate("2.0.5") });

    const updates = await checkAll([], [], readCratePins(LOCK), fetchJson);

    expect(updates.map((u) => u.name)).toEqual(["`sherpa-onnx`"]);
    expect(updates[0].upstream).toContain("https://crates.io/crates/sherpa-onnx/2.0.5");
  });

  it("reports nothing when every locked crate is current", async () => {
    const { fetchJson } = recorded({ [CRATE_URL]: crate("0.1.158"), [SHERPA_URL]: crate("2.0.4") });

    expect(await checkAll([], [], readCratePins(LOCK), fetchJson)).toEqual([]);
  });

  it("compares versions numerically", () => {
    expect(compareVersions("0.1.160", "0.1.158")).toBe(1);
    expect(compareVersions("0.1.99", "0.1.158")).toBe(-1);
    expect(compareVersions("0.2.0", "0.2.0")).toBe(0);
  });
});

describe("checking GitHub releases", () => {
  it("reports a newer release, linking the pinned commit and the release", async () => {
    const { fetchJson, requests } = recorded({ [RELEASE_URL]: release("v1.10.0") });

    const update = await checkRelease(WHISPER, fetchJson);

    expect(requests).toEqual([{ url: RELEASE_URL, body: undefined }]);
    expect(update?.name).toBe("whisper.cpp");
    expect(update?.pinned).toContain("https://github.com/ggml-org/whisper.cpp/tree/d1be6fde11ac6e0407606b4e42fe72d34add8037");
    expect(update?.upstream).toContain("https://github.com/ggml-org/whisper.cpp/releases/tag/v1.10.0");
    expect(update?.upstream).toContain("2026-10-06");
  });

  it("reports nothing when the pinned tag is the latest release, or newer", async () => {
    expect(await checkRelease(WHISPER, recorded({ [RELEASE_URL]: release("v1.9.5") }).fetchJson)).toBeNull();
    expect(await checkRelease(WHISPER, recorded({ [RELEASE_URL]: release("v1.9.4") }).fetchJson)).toBeNull();
  });
});

describe("reviewed versions", () => {
  const declined = (sha256: string, version: string): Reviewed => ({
    files: [{ repo: NEEDLE.repo, path: NEEDLE.path, sha256, reason: "no gain on the fixtures", date: "2026-10-08" }],
    crates: [{ name: "llama-cpp-2", version, reason: "waiting for a model that needs it", date: "2026-10-08" }],
    releases: [],
    models: [],
  });

  it("doesn't report a file version that was reviewed and declined", async () => {
    const { fetchJson } = recorded({ [paths(NEEDLE.repo)]: NEEDLE_CHANGED });

    const reviewed = declined("98da47c15e1065b4cdc7ddc55e825be78414d4586832db3becaeded39a373df4", "0.0.0");
    expect(await checkFile(NEEDLE, fetchJson, reviewed)).toBeNull();
  });

  it("reports a file that changed again after the declined version", async () => {
    const { fetchJson } = recorded({ [paths(NEEDLE.repo)]: NEEDLE_CHANGED });

    expect(await checkFile(NEEDLE, fetchJson, declined("0".repeat(64), "0.0.0"))).not.toBeNull();
  });

  it("doesn't report a declined crate version, but reports a newer one", async () => {
    const { fetchJson } = recorded({ [CRATE_URL]: crate("0.1.160") });
    const pin = { name: "llama-cpp-2", version: "0.1.158" };

    expect(await checkCrate(pin, fetchJson, declined("0".repeat(64), "0.1.160"))).toBeNull();
    expect(await checkCrate(pin, fetchJson, declined("0".repeat(64), "0.1.159"))).not.toBeNull();
  });

  it("doesn't report a declined release, but reports a newer one", async () => {
    const { fetchJson } = recorded({ [RELEASE_URL]: release("v1.10.0") });
    const declinedRelease = (tag: string): Reviewed => ({
      ...NOTHING_REVIEWED,
      releases: [{ repo: WHISPER.repo, tag, reason: "no accuracy gain", date: "2026-10-20" }],
    });

    expect(await checkRelease(WHISPER, fetchJson, declinedRelease("v1.10.0"))).toBeNull();
    expect(await checkRelease(WHISPER, fetchJson, declinedRelease("v1.9.6"))).not.toBeNull();
  });

  it("reads the committed reviewed list", () => {
    const reviewed = JSON.parse(repoFile("scripts/upstream/reviewed.json")) as Reviewed;

    expect([reviewed.files, reviewed.crates, reviewed.releases].every(Array.isArray)).toBe(true);
  });
});

describe("the report", () => {
  it("is empty when everything is current", async () => {
    const { fetchJson } = recorded({ [paths(QWEN.repo)]: QWEN_UNCHANGED, [CRATE_URL]: crate("0.1.158") });

    const updates = await checkAll([QWEN], [], [{ name: "llama-cpp-2", version: "0.1.158" }], fetchJson);

    expect(renderReport(updates)).toBe("");
  });

  it("lists each update in one table", async () => {
    const { fetchJson } = recorded({
      [paths(NEEDLE.repo)]: NEEDLE_CHANGED,
      [paths(QWEN.repo)]: QWEN_UNCHANGED,
      [RELEASE_URL]: release("v1.10.0"),
      [CRATE_URL]: crate("0.1.160"),
    });

    const report = renderReport(
      await checkAll([NEEDLE, QWEN], [WHISPER], [{ name: "llama-cpp-2", version: "0.1.158" }], fetchJson),
    );

    const rows = report.split("\n").filter((line) => line.startsWith("| ") && !line.startsWith("| Pin") && !line.startsWith("| ---"));
    expect(rows).toHaveLength(3);
    expect(rows[0]).toMatch(/^\| Cactus engine \|/);
    expect(rows[1]).toMatch(/^\| whisper\.cpp \|/);
    expect(rows[2]).toMatch(/^\| `llama-cpp-2` \|/);
  });

  it("keeps a commit title from breaking the table", () => {
    const report = renderReport([{ name: "Whistle", pinned: "a", upstream: "Fix a | b\nand c" }]);

    expect(report).toContain("| Whistle | a | Fix a \\| b and c |");
  });
});
