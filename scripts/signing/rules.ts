export interface Profile {
  teamId: string;
  applicationId: string;
  keychainGroups: string[];
  expires: Date;
  certificates: string[];
  allDevices: boolean;
}

export interface SignedApp {
  applicationId: string | null;
  keychainGroups: string[];
  certificate: string | null;
  profile: Profile | null;
}

function appId(profile: Profile, identifier: string): string {
  return `${profile.teamId}.${identifier}`;
}

export function profileProblems(profile: Profile, identifier: string, certificates: string[], now: Date): string[] {
  const id = appId(profile, identifier);
  const problems = [];
  if (profile.applicationId !== id) {
    problems.push(`The provisioning profile is for a different app, not ${identifier}.`);
  }
  if (!profile.keychainGroups.some((group) => group === id || group === `${profile.teamId}.*`)) {
    problems.push("The provisioning profile doesn't allow the keychain group of this app.");
  }
  if (profile.expires <= now) {
    problems.push(`The provisioning profile expired on ${profile.expires.toISOString().slice(0, 10)}.`);
  }
  if (!profile.allDevices) {
    problems.push("The provisioning profile isn't a Developer ID profile, so the app starts only on registered Macs.");
  }
  if (!certificates.some((certificate) => profile.certificates.includes(certificate))) {
    problems.push("The provisioning profile doesn't have the certificate that signs the app.");
  }
  return problems;
}

export function appProblems(app: SignedApp, identifier: string, now: Date, needsProfile: boolean): string[] {
  const { profile } = app;
  const hasEntitlement = app.applicationId !== null || app.keychainGroups.length > 0;
  if (profile === null) {
    if (hasEntitlement) {
      return ["The app has the keychain entitlement but no provisioning profile, so it doesn't start on other Macs."];
    }
    return needsProfile ? ["The app has no provisioning profile, but EARSHOT_PROVISIONING_PROFILE is set."] : [];
  }
  const id = appId(profile, identifier);
  const problems = profileProblems(profile, identifier, app.certificate === null ? [] : [app.certificate], now);
  if (app.applicationId !== id || app.keychainGroups.join() !== id) {
    problems.push("The keychain entitlement of the app doesn't match its provisioning profile.");
  }
  return problems;
}

export function entitlements(base: string, profile: Profile, identifier: string): string {
  const end = base.lastIndexOf("</dict>");
  if (end === -1) {
    throw new Error("The entitlements file has no </dict>.");
  }
  const id = appId(profile, identifier);
  const added = `  <key>com.apple.application-identifier</key>
  <string>${id}</string>
  <key>com.apple.developer.team-identifier</key>
  <string>${profile.teamId}</string>
  <key>keychain-access-groups</key>
  <array>
    <string>${id}</string>
  </array>
`;
  return base.slice(0, end) + added + base.slice(end);
}

export function buildSettings(entitlementsPath: string, profilePath: string): object {
  return {
    bundle: {
      macOS: { entitlements: entitlementsPath, files: { "embedded.provisionprofile": profilePath } },
    },
  };
}

export function opensslVariables(environment: Record<string, string | undefined>): string[] {
  return Object.keys(environment).filter((name) => name.includes("OPENSSL_") && environment[name] !== undefined);
}
