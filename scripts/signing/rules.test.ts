// @vitest-environment node
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { appProblems, buildSettings, entitlements, opensslVariables, profileProblems, type Profile, type SignedApp } from "./rules";

const IDENTIFIER = "com.example.notes";
const NOW = new Date("2026-12-27T12:00:00Z");
const PROFILE: Profile = {
  teamId: "EXAMPLE000",
  applicationId: "EXAMPLE000.com.example.notes",
  keychainGroups: ["EXAMPLE000.*"],
  expires: new Date("2044-01-01T00:00:00Z"),
  certificates: ["AA11", "BB22"],
  allDevices: true,
};
const APP: SignedApp = {
  applicationId: "EXAMPLE000.com.example.notes",
  keychainGroups: ["EXAMPLE000.com.example.notes"],
  certificate: "BB22",
  profile: PROFILE,
};

describe("a provisioning profile before the build", () => {
  const problems = (change: Partial<Profile>, certificates = ["BB22"]) =>
    profileProblems({ ...PROFILE, ...change }, IDENTIFIER, certificates, NOW);

  it("accepts a current profile for this app and certificate", () => {
    expect(problems({})).toEqual([]);
    expect(problems({ keychainGroups: ["EXAMPLE000.com.example.notes"] })).toEqual([]);
  });

  it.each<[string, Partial<Profile>, RegExp]>([
    ["is for a different app", { applicationId: "EXAMPLE000.com.example.other" }, /different app/],
    ["has expired", { expires: NOW }, /expired/],
    ["allows no keychain group for this app", { keychainGroups: ["OTHER00000.*"] }, /keychain group/],
    ["works only on registered Macs", { allDevices: false }, /Developer ID/],
  ])("stops when the profile %s", (_reason, change, message) => {
    expect(problems(change)).toEqual([expect.stringMatching(message)]);
  });

  it("stops when the profile doesn't have the signing certificate", () => {
    expect(problems({}, ["CC33"])).toEqual([expect.stringMatching(/certificate/)]);
    expect(problems({}, [])).toEqual([expect.stringMatching(/certificate/)]);
  });
});

describe("a finished app", () => {
  const problems = (change: Partial<SignedApp>) => appProblems({ ...APP, ...change }, IDENTIFIER, NOW, true);

  it("accepts an app whose profile matches its signature", () => {
    expect(problems({})).toEqual([]);
  });

  it("accepts an app with neither the entitlement nor a profile", () => {
    const app = { ...APP, applicationId: null, keychainGroups: [], profile: null };
    expect(appProblems(app, IDENTIFIER, NOW, false)).toEqual([]);
  });

  it("stops when the build asked for a profile and the app has none", () => {
    expect(problems({ applicationId: null, keychainGroups: [], profile: null })).toEqual([
      expect.stringMatching(/no provisioning profile/),
    ]);
  });

  it("stops when the app has the entitlement but no profile", () => {
    expect(problems({ profile: null })).toEqual([expect.stringMatching(/no provisioning profile/)]);
  });

  it("stops when the app has a profile but not the entitlement", () => {
    expect(problems({ keychainGroups: [] })).toEqual([expect.stringMatching(/entitlement/)]);
    expect(problems({ applicationId: null })).toEqual([expect.stringMatching(/entitlement/)]);
  });

  it("stops when the app uses the keychain group of a different app", () => {
    expect(problems({ keychainGroups: ["EXAMPLE000.com.example.other"] })).toEqual([
      expect.stringMatching(/entitlement/),
    ]);
  });

  it("stops when the profile inside has a problem of its own", () => {
    expect(problems({ profile: { ...PROFILE, expires: NOW } })).toEqual([expect.stringMatching(/expired/)]);
    expect(problems({ certificate: "CC33" })).toEqual([expect.stringMatching(/certificate/)]);
    expect(problems({ certificate: null })).toEqual([expect.stringMatching(/certificate/)]);
  });
});

describe("the generated build settings", () => {
  const base = readFileSync("src-tauri/Entitlements.plist", "utf8");

  it("adds the keychain entitlements and keeps the microphone", () => {
    const generated = entitlements(base, PROFILE, IDENTIFIER);

    expect(generated).toContain("<key>com.apple.security.device.audio-input</key>");
    expect(generated).toMatch(
      /<key>com\.apple\.application-identifier<\/key>\s*<string>EXAMPLE000\.com\.example\.notes<\/string>/,
    );
    expect(generated).toMatch(/<key>com\.apple\.developer\.team-identifier<\/key>\s*<string>EXAMPLE000<\/string>/);
    expect(generated).toMatch(
      /<key>keychain-access-groups<\/key>\s*<array>\s*<string>EXAMPLE000\.com\.example\.notes<\/string>\s*<\/array>/,
    );
    expect(generated.trimEnd()).toMatch(/<\/dict>\s*<\/plist>$/);
  });

  it("keeps the entitlement and every team ID out of the committed file", () => {
    expect(base).not.toContain("keychain-access-groups");
    expect(base).not.toContain("application-identifier");
  });

  it("refuses a base file that isn't an entitlements file", () => {
    expect(() => entitlements("", PROFILE, IDENTIFIER)).toThrow(/dict/);
  });

  it("puts the profile inside the app", () => {
    expect(buildSettings("/build/Entitlements.plist", "/keys/notes.provisionprofile")).toEqual({
      bundle: {
        macOS: {
          entitlements: "/build/Entitlements.plist",
          files: { "embedded.provisionprofile": "/keys/notes.provisionprofile" },
        },
      },
    });
  });
});

it("finds the variables that could switch SQLCipher to OpenSSL", () => {
  expect(opensslVariables({ PATH: "/bin", OPENSSL_DIR: "/x", AARCH64_APPLE_DARWIN_OPENSSL_LIB_DIR: "/y" })).toEqual([
    "OPENSSL_DIR",
    "AARCH64_APPLE_DARWIN_OPENSSL_LIB_DIR",
  ]);
  expect(opensslVariables({ PATH: "/bin", OPENSSL_DIR: undefined })).toEqual([]);
});
