import { describe, expect, it } from "vitest";
import shared from "../../src-tauri/tests/fixtures/shared/sentence.json";
import { sentence } from "./sentence";

describe("sentence", () => {
  it("capitalizes the first letter and ends with a period", () => {
    expect(sentence("microphone isn't connected")).toBe("Microphone isn't connected.");
  });

  it("keeps the rest of the fragment as it is", () => {
    expect(sentence("couldn't reach GitHub: dns lookup failed")).toBe("Couldn't reach GitHub: dns lookup failed.");
  });

  it("adds no second period when the fragment already ends in one", () => {
    expect(sentence("the model file is missing.")).toBe("The model file is missing.");
  });

  it("adds no period when the fragment already ends in a question mark or an exclamation mark", () => {
    expect(sentence("is the microphone connected?")).toBe("Is the microphone connected?");
    expect(sentence("the download stopped!")).toBe("The download stopped!");
  });

  it("turns an empty fragment into a period", () => {
    expect(sentence("")).toBe(".");
  });

  it.each(shared)("writes '$fragment' the same as the menu bar", ({ fragment, sentence: expected }) => {
    expect(sentence(fragment)).toBe(expected);
  });
});
