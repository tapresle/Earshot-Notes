import { describe, expect, it } from "vitest";
import { sentence } from "./sentence";

describe("sentence", () => {
  it("capitalizes the first letter and ends with a period", () => {
    expect(sentence("microphone isn't connected")).toBe("Microphone isn't connected.");
  });

  it("keeps the rest of the fragment as it is", () => {
    expect(sentence("couldn't reach GitHub: dns lookup failed")).toBe("Couldn't reach GitHub: dns lookup failed.");
  });

  it("adds a period even when the fragment already ends in punctuation", () => {
    expect(sentence("is the microphone connected?")).toBe("Is the microphone connected?.");
  });

  it("turns an empty fragment into a period", () => {
    expect(sentence("")).toBe(".");
  });
});
