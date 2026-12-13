import { describe, expect, it } from "vitest";
import contractFile from "../../src-tauri/ipc-contract.json";
import api from "./api.ts?raw";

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

function argumentNames(object: string): string[] {
  return topLevelParts(object).map((part) => {
    const [label = ""] = part.split(":");
    const name = label.trim();
    if (!IDENTIFIER.test(name)) throw new Error(`can't read the argument "${part}" in api.ts`);
    return name;
  });
}

function calls(name: "invoke" | "listen", pattern: RegExp): RegExpMatchArray[] {
  const found = [...api.matchAll(pattern)];
  const written = api.match(new RegExp(`\\b${name}(?=[<(])`, "g"))?.length ?? 0;
  if (found.length !== written) {
    throw new Error(`api.ts calls ${name} ${written} times, but the test can read only ${found.length} of them`);
  }
  return found;
}

const invoked = new Map<string, string[]>(
  calls("invoke", /\binvoke(?:<[^(]*>)?\(\s*"([^"]+)"\s*(?:,\s*\{([^}]*)\}\s*)?\)/g).map(([, command = "", object]) => [
    command,
    object === undefined ? [] : argumentNames(object),
  ]),
);

const listened = calls("listen", /\blisten(?:<[^(]*>)?\(\s*"([^"]+)"/g).map(([, event]) => event);

describe("the command contract with the Rust backend", () => {
  it("finds the calls in api.ts", () => {
    expect(invoked.size).toBeGreaterThan(0);
    expect(listened.length).toBeGreaterThan(0);
  });

  it.each([...invoked])("registers %s with the arguments api.ts sends", (command, args) => {
    expect(contract.commands, `Rust registers no command named ${command}`).toHaveProperty([command]);
    expect([...args].sort()).toEqual([...(contract.commands[command] ?? [])].sort());
  });

  it("calls every command Rust registers", () => {
    const unused = Object.keys(contract.commands).filter(
      (command) => !invoked.has(command) && !(command in NOT_CALLED_BY_API),
    );
    expect(unused, "add a call to api.ts, or list the command in NOT_CALLED_BY_API with a reason").toEqual([]);
  });

  it("lists only commands that Rust registers and api.ts doesn't call in NOT_CALLED_BY_API", () => {
    const stale = Object.keys(NOT_CALLED_BY_API).filter(
      (command) => !(command in contract.commands) || invoked.has(command),
    );
    expect(stale).toEqual([]);
  });

  it.each(listened)("emits %s from Rust", (event) => {
    expect(contract.events).toContain(event);
  });
});
