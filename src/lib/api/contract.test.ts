import { describe, expect, it } from "vitest";
import contractFile from "../../../src-tauri/ipc-contract.json";
import { api } from "./index";

const sources = Object.entries(
  import.meta.glob<string>(["./*.ts", "!./*.test.ts"], { query: "?raw", import: "default", eager: true }),
).map(([path, text]) => ({ file: path.replace("./", "src/lib/api/"), text }));

interface Contract {
  commands: Record<string, string[]>;
  events: string[];
}

const contract: Contract = contractFile;

const NOT_CALLED_BY_API: Record<string, string> = {};

const IDENTIFIER = /^[A-Za-z_$][\w$]*$/;

function topLevelParts(text: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const char = text.charAt(i);
    if ("([{".includes(char)) depth++;
    else if (")]}".includes(char)) depth--;
    else if (char === "," && depth === 0) {
      parts.push(text.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map((part) => part.trim()).filter((part) => part !== "");
}

function argumentNames(object: string, command: string, file: string): string[] {
  return topLevelParts(object).map((part) => {
    const [label = ""] = part.split(":");
    const name = label.trim();
    if (!IDENTIFIER.test(name)) throw new Error(`can't read the argument "${part}" of ${command} in ${file}`);
    return name;
  });
}

function calls(name: "invoke" | "listen", pattern: RegExp): { file: string; match: RegExpMatchArray }[] {
  return sources.flatMap(({ file, text }) => {
    const found = [...text.matchAll(pattern)];
    const written = text.match(new RegExp(`\\b${name}(?=[<(])`, "g"))?.length ?? 0;
    if (found.length !== written) {
      throw new Error(`${file} calls ${name} ${written} times, but the test can read only ${found.length} of them`);
    }
    return found.map((match) => ({ file, match }));
  });
}

const invoked = new Map<string, string[]>(
  calls("invoke", /\binvoke(?:<[^(]*>)?\(\s*"([^"]+)"\s*(?:,\s*\{([^}]*)\}\s*)?\)/g).map(
    ({ file, match: [, command = "", object] }) => [
      command,
      object === undefined ? [] : argumentNames(object, command, file),
    ],
  ),
);

const listened = calls("listen", /\blisten(?:<[^(]*>)?\(\s*"([^"]+)"/g).map(({ match: [, event] }) => event);

describe("the command contract with the Rust backend", () => {
  it("finds the calls in src/lib/api", () => {
    expect(invoked.size).toBeGreaterThan(0);
    expect(listened.length).toBeGreaterThan(0);
  });

  it.each([...invoked])("registers %s with the arguments src/lib/api sends", (command, args) => {
    expect(contract.commands, `Rust registers no command named ${command}`).toHaveProperty([command]);
    expect([...args].sort()).toEqual([...(contract.commands[command] ?? [])].sort());
  });

  it("calls every command Rust registers", () => {
    const unused = Object.keys(contract.commands).filter(
      (command) => !invoked.has(command) && !(command in NOT_CALLED_BY_API),
    );
    expect(unused, "add a call to src/lib/api, or list the command in NOT_CALLED_BY_API with a reason").toEqual([]);
  });

  it("lists only commands that Rust registers and src/lib/api doesn't call in NOT_CALLED_BY_API", () => {
    const stale = Object.keys(NOT_CALLED_BY_API).filter(
      (command) => !(command in contract.commands) || invoked.has(command),
    );
    expect(stale).toEqual([]);
  });

  it("has one function in api for each call", () => {
    expect(Object.keys(api)).toHaveLength(invoked.size + listened.length);
  });

  it.each(listened)("emits %s from Rust", (event) => {
    expect(contract.events).toContain(event);
  });
});
