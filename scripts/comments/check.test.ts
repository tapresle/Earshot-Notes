// @vitest-environment node
import { describe, expect, it } from "vitest";
import {
  compare,
  countedComments,
  findComments,
  isChecked,
  tighten,
} from "./check";

const texts = (file: string, source: string) => findComments(file, source).map((comment) => comment.text);

describe("findComments", () => {
  it("finds line, doc, and block comments with their lines", () => {
    const source = 'fn a() {}\n/// Docs.\nfn b() {} // Trailing.\n/* Block\n   two */\n';
    expect(findComments("src/lib.rs", source)).toEqual([
      { file: "src/lib.rs", line: 2, text: "/// Docs." },
      { file: "src/lib.rs", line: 3, text: "// Trailing." },
      { file: "src/lib.rs", line: 4, text: "/* Block\n   two */" },
    ]);
  });

  it("skips comment markers inside Rust strings, raw strings, and char literals", () => {
    const source = [
      'let url = "https://example.com"; let raw = r#"say "// hi"#;',
      "let slash = '/'; fn f<'a>(x: &'a str) {}",
      "let quote = '\"'; let star = \"/* no */\";",
    ].join("\n");
    expect(texts("src/lib.rs", source)).toEqual([]);
  });

  it("skips comment markers inside TypeScript strings, templates, and regular expressions", () => {
    const source = [
      'const url = "https://example.com";',
      "const path = `a//b ${'//'}`;",
      "const pattern = /\\/\\/[a-z]*/g;",
      "const halves = total / 2 / 3;",
    ].join("\n");
    expect(texts("src/a.ts", source)).toEqual([]);
  });

  it("finds a comment after a regular expression that holds a quote", () => {
    expect(texts("src/a.ts", "const quote = /\"/; // Real.")).toEqual(["// Real."]);
  });

  it("finds JSX comments", () => {
    expect(texts("src/A.tsx", "<div>{/* Hidden. */}</div>")).toEqual(["/* Hidden. */"]);
  });

  it("treats only block comments as comments in CSS", () => {
    expect(texts("src/a.css", 'a { background: url(//cdn.example/a.png); } /* Note. */')).toEqual(["/* Note. */"]);
  });

  it("finds hash comments, skipping shebangs, quoted hashes, and hashes inside words", () => {
    const source = ['#!/bin/bash', '# Comment.', 'echo "a #not" ${#items} # Trailing.', "x='#no'"].join("\n");
    expect(texts("scripts/a.sh", source)).toEqual(["# Comment.", "# Trailing."]);
  });

  it("finds HTML comments and comments inside script and style elements", () => {
    const source = "<!-- Note. -->\n<style>/* Style. */</style>\n<script>let a = 1; // Script.\n</script>";
    expect(texts("video/stage.html", source)).toEqual(["<!-- Note. -->", "/* Style. */", "// Script."]);
  });

  it("finds line and block comments in SQL, with their lines", () => {
    const source = "-- Marks.\nCREATE TABLE marks (id INTEGER); -- Trailing.\n/* Two\n   lines. */\n";
    expect(findComments("src-tauri/migrations/0099_new.sql", source)).toEqual([
      { file: "src-tauri/migrations/0099_new.sql", line: 1, text: "-- Marks." },
      { file: "src-tauri/migrations/0099_new.sql", line: 2, text: "-- Trailing." },
      { file: "src-tauri/migrations/0099_new.sql", line: 3, text: "/* Two\n   lines. */" },
    ]);
  });

  it("skips comment markers inside SQL strings and quoted names", () => {
    const source = `INSERT INTO a VALUES ('it''s -- text', '/* text */', 'C:\\'); SELECT "a--b", 3 - -2;`;
    expect(texts("src-tauri/migrations/0099_new.sql", source)).toEqual([]);
  });

  it("finds comments in property lists", () => {
    const source = "<dict>\n  <!-- Required. -->\n  <key>a//b # c</key>\n</dict>";
    expect(texts("src-tauri/Entitlements.plist", source)).toEqual(["<!-- Required. -->"]);
  });

  it("finds only whole-line comments in ignore files", () => {
    const source = "# Logs\n*.log\n\\#kept\nnotes #1.txt\n/vendor/*/lib.a\n";
    expect(texts(".gitignore", source)).toEqual(["# Logs"]);
  });
});

describe("countedComments", () => {
  it("leaves out SAFETY comments on Rust unsafe code", () => {
    const source = "// SAFETY: the pointer is valid.\nunsafe { f() }\n// Ordinary.\n";
    expect(countedComments("src/lib.rs", source).map((comment) => comment.text)).toEqual(["// Ordinary."]);
  });

  it("leaves out every line of a SAFETY comment, but not an ordinary comment right after its code", () => {
    const source = "// SAFETY: the pointer is valid\n// for the whole call.\nunsafe { f() }\n// Ordinary.\n// Two lines.\n";
    expect(countedComments("src/lib.rs", source).map((comment) => comment.text)).toEqual(["// Ordinary.", "// Two lines."]);
  });

  it("leaves out the native contract headers", () => {
    expect(countedComments("src-tauri/crates/whisper-sys/native/earshot_whisper.h", "// Contract.\n")).toEqual([]);
  });

  it("leaves out tool directives", () => {
    const source = '// @vitest-environment node\n/// <reference types="vite/client" />\n// Note.\n';
    expect(countedComments("src/a.ts", source).map((comment) => comment.text)).toEqual(["// Note."]);
  });

  it("leaves out the version after a pinned action SHA, but not other workflow comments", () => {
    const sha = "3d3c42e5aac5ba805825da76410c181273ba90b1";
    const source = `steps:\n  - uses: actions/checkout@${sha} # v7.0.1\n  - run: npm ci # Installs.\n`;
    expect(countedComments(".github/workflows/ci.yml", source).map((comment) => comment.text)).toEqual(["# Installs."]);
  });
});

describe("countedComments in migrations", () => {
  const commented = "CREATE TABLE a (id INTEGER); -- Unix milliseconds\n";

  it("leaves out the shipped migrations that have comments", () => {
    expect(countedComments("src-tauri/migrations/0001_meetings_and_notes.sql", commented)).toEqual([]);
  });

  it("counts comments in every other migration", () => {
    for (const file of ["0014_marks.sql", "0099_new.sql"]) {
      expect(countedComments(`src-tauri/migrations/${file}`, commented).map((comment) => comment.text)).toEqual([
        "-- Unix milliseconds",
      ]);
    }
  });
});

describe("isChecked", () => {
  it("checks source and config files, and skips docs, vendored, and generated files", () => {
    expect(isChecked("src-tauri/src/lib.rs")).toBe(true);
    expect(isChecked(".github/workflows/ci.yml")).toBe(true);
    expect(isChecked("src-tauri/migrations/0014_marks.sql")).toBe(true);
    expect(isChecked("src-tauri/Entitlements.plist")).toBe(true);
    expect(isChecked(".gitignore")).toBe(true);
    expect(isChecked("src-tauri/.gitignore")).toBe(true);
    expect(isChecked("docs/decisions/log.md")).toBe(false);
    expect(isChecked("src-tauri/vendor/cactus/macos-arm64/cactus.h")).toBe(false);
    expect(isChecked("package.json")).toBe(false);
  });
});

describe("compare", () => {
  it("passes when every file matches its baseline", () => {
    expect(compare({ "a.rs": 2 }, { "a.rs": 2 })).toEqual([]);
  });

  it("fails when a file has more comments than its baseline", () => {
    expect(compare({ "a.rs": 3, "b.ts": 1 }, { "a.rs": 2 })).toEqual([
      "a.rs: 3 comments, but the baseline allows 2. Remove the new comments.",
      "b.ts: 1 comments, but the baseline allows 0. Remove the new comments.",
    ]);
  });

  it("fails when a file has fewer comments than its baseline, so the baseline is lowered", () => {
    expect(compare({}, { "a.rs": 2 })).toEqual([
      "a.rs: 0 comments, fewer than the baseline's 2. Run `node scripts/comments/check.ts --update` to lower the baseline.",
    ]);
  });
});

describe("tighten", () => {
  it("lowers counts, drops files with none left, and never raises a count or adds a file", () => {
    expect(tighten({ "a.rs": 1, "b.rs": 9, "c.rs": 4 }, { "a.rs": 3, "b.rs": 2, "d.rs": 1 })).toEqual({
      "a.rs": 1,
      "b.rs": 2,
    });
  });
});

