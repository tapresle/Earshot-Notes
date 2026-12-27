import { execFileSync } from "node:child_process";
import { X509Certificate } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import {
  appProblems,
  buildSettings,
  entitlements,
  opensslVariables,
  profileProblems,
  type Profile,
  type SignedApp,
} from "./rules.ts";

const ROOT = join(import.meta.dirname, "..", "..");
const CRATE = join(ROOT, "src-tauri");

function output(file: string, args: string[], input?: string): string {
  return execFileSync(file, args, { encoding: "utf8", input, stdio: ["pipe", "pipe", "pipe"] });
}

function extract(plist: string, key: string, format: "raw" | "json"): string {
  return output("plutil", ["-extract", key, format, "-o", "-", "-"], plist).trim();
}

function fingerprint(certificate: Buffer): string {
  return new X509Certificate(certificate).fingerprint.replaceAll(":", "");
}

function readProfile(path: string): Profile {
  const plist = output("security", ["cms", "-D", "-i", path]);
  const allowed = JSON.parse(extract(plist, "Entitlements", "json"));
  const certificates = Array.from({ length: Number(extract(plist, "DeveloperCertificates", "raw")) }, (_, index) =>
    fingerprint(Buffer.from(extract(plist, `DeveloperCertificates.${index}`, "raw"), "base64")),
  );
  return {
    teamId: extract(plist, "TeamIdentifier.0", "raw"),
    applicationId: allowed["com.apple.application-identifier"],
    keychainGroups: allowed["keychain-access-groups"] ?? [],
    expires: new Date(extract(plist, "ExpirationDate", "raw")),
    certificates,
    allDevices: plist.includes("<key>ProvisionsAllDevices</key>"),
  };
}

function identityCertificates(identity: string): string[] {
  const identities = output("security", ["find-identity", "-v", "-p", "codesigning"]).split("\n");
  return identities.filter((line) => line.includes(identity)).flatMap((line) => line.match(/\b[0-9A-F]{40}\b/) ?? []);
}

function signingCertificate(app: string): string | null {
  const folder = mkdtempSync(join(tmpdir(), "earshot-signing-"));
  try {
    output("codesign", ["-d", `--extract-certificates=${join(folder, "certificate")}`, app]);
    const leaf = join(folder, "certificate0");
    return existsSync(leaf) ? fingerprint(readFileSync(leaf)) : null;
  } finally {
    rmSync(folder, { recursive: true });
  }
}

function readApp(app: string): SignedApp {
  const signed = output("codesign", ["-d", "--entitlements", "-", "--xml", app]);
  const granted = signed.trim() === "" ? {} : JSON.parse(output("plutil", ["-convert", "json", "-o", "-", "-"], signed));
  const profile = join(app, "Contents", "embedded.provisionprofile");
  return {
    applicationId: granted["com.apple.application-identifier"] ?? null,
    keychainGroups: granted["keychain-access-groups"] ?? [],
    certificate: signingCertificate(app),
    profile: existsSync(profile) ? readProfile(profile) : null,
  };
}

function appIdentifier(): string {
  return JSON.parse(readFileSync(join(CRATE, "tauri.conf.json"), "utf8")).identifier;
}

function stopOn(problems: string[]) {
  if (problems.length > 0) {
    console.error(problems.join("\n"));
    process.exit(1);
  }
}

function prepare(profilePath: string, identity: string, folder: string) {
  const profile = readProfile(profilePath);
  const identifier = appIdentifier();
  stopOn(profileProblems(profile, identifier, identityCertificates(identity), new Date()));
  mkdirSync(folder, { recursive: true });
  const entitlementsPath = resolve(folder, "Entitlements.plist");
  const base = readFileSync(join(CRATE, "Entitlements.plist"), "utf8");
  writeFileSync(entitlementsPath, entitlements(base, profile, identifier));
  const settings = buildSettings(entitlementsPath, resolve(profilePath));
  writeFileSync(join(folder, "tauri.json"), JSON.stringify(settings, null, 2));
}

function checkApp(app: string) {
  const signed = readApp(app);
  stopOn(appProblems(signed, appIdentifier(), new Date(), Boolean(process.env.EARSHOT_PROVISIONING_PROFILE)));
  const result = signed.profile
    ? "The keychain entitlement and the provisioning profile match"
    : "The app has no keychain entitlement and no provisioning profile";
  console.log(`${result}: ${app}`);
}

function checkEnvironment() {
  const names = opensslVariables(process.env);
  stopOn(names.map((name) => `Unset ${name}. With it, SQLCipher can use OpenSSL instead of the encryption in macOS.`));
}

const [command, ...args] = process.argv.slice(2);
if (command === "environment" && args.length === 0) checkEnvironment();
else if (command === "prepare" && args.length === 3) prepare(args[0], args[1], args[2]);
else if (command === "app" && args.length === 1) checkApp(args[0]);
else stopOn(["Usage: check.ts environment | prepare <profile> <identity> <folder> | app <path>"]);
