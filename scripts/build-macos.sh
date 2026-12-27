#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

first_identity() {
  security find-identity -v -p codesigning | grep -Eo "\"$1: [^\"]+\"" | head -n 1 | tr -d '"' || true
}

if [[ -z "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  APPLE_SIGNING_IDENTITY="$(first_identity "Developer ID Application")"
fi
if [[ -z "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  APPLE_SIGNING_IDENTITY="$(first_identity "Apple Development")"
fi
export APPLE_SIGNING_IDENTITY="${APPLE_SIGNING_IDENTITY:--}"
echo "Signing with: $APPLE_SIGNING_IDENTITY"

if [[ -n "${APPLE_ID:-}${APPLE_PASSWORD:-}" ]]; then
  echo "APPLE_ID and APPLE_PASSWORD are no longer used, because they put the password in the notarytool command line, where other processes can read it." >&2
  echo "Unset them, and notarize with an App Store Connect API key: set APPLE_API_KEY, APPLE_API_ISSUER, and APPLE_API_KEY_PATH." >&2
  echo "See docs/building.md." >&2
  exit 1
fi

NOTARY_AUTH=()
if [[ -n "${APPLE_API_KEY:-}${APPLE_API_ISSUER:-}${APPLE_API_KEY_PATH:-}" ]]; then
  : "${APPLE_API_KEY:?set APPLE_API_KEY, APPLE_API_ISSUER, and APPLE_API_KEY_PATH together}"
  : "${APPLE_API_ISSUER:?set APPLE_API_KEY, APPLE_API_ISSUER, and APPLE_API_KEY_PATH together}"
  : "${APPLE_API_KEY_PATH:?set APPLE_API_KEY, APPLE_API_ISSUER, and APPLE_API_KEY_PATH together}"
  if [[ ! -f "$APPLE_API_KEY_PATH" ]]; then
    echo "APPLE_API_KEY_PATH doesn't point to a file: $APPLE_API_KEY_PATH" >&2
    exit 1
  fi
  NOTARY_AUTH=(--key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER")
fi

NOTARIZE=false
if [[ ${#NOTARY_AUTH[@]} -gt 0 ]]; then
  if [[ "$APPLE_SIGNING_IDENTITY" != "Developer ID Application:"* ]]; then
    echo "Notarization credentials are set, but only a Developer ID Application identity can be notarized." >&2
    echo "Signing identity: $APPLE_SIGNING_IDENTITY" >&2
    exit 1
  fi
  NOTARIZE=true
fi

node scripts/signing/check.ts environment
SIGNING="$ROOT/src-tauri/target/signing"
TAURI_ARGS=()
if [[ -n "${EARSHOT_PROVISIONING_PROFILE:-}" ]]; then
  if [[ ! -f "$EARSHOT_PROVISIONING_PROFILE" ]]; then
    echo "EARSHOT_PROVISIONING_PROFILE doesn't point to a file." >&2
    exit 1
  fi
  node scripts/signing/check.ts prepare "$EARSHOT_PROVISIONING_PROFILE" "$APPLE_SIGNING_IDENTITY" "$SIGNING"
  TAURI_ARGS=(-- --config "$SIGNING/tauri.json")
elif [[ "$NOTARIZE" == true ]]; then
  echo "A notarized build needs EARSHOT_PROVISIONING_PROFILE, the path of the provisioning profile." >&2
  echo "Without it, the app can't use the protected keychain, and it opens an empty development folder instead of your meetings." >&2
  echo "See docs/building.md." >&2
  exit 1
fi

./scripts/fetch-native.sh
./scripts/generate-notices.sh --check
npm run tauri build ${TAURI_ARGS[@]+"${TAURI_ARGS[@]}"}

APP="$(ls -d src-tauri/target/release/bundle/macos/*.app)"
DMG="$(ls src-tauri/target/release/bundle/dmg/*.dmg)"

echo
node scripts/signing/check.ts app "$APP"
MOUNT="$(mktemp -d)"
detach() {
  hdiutil detach -quiet "$MOUNT" 2>/dev/null || true
}
trap detach EXIT
hdiutil attach -nobrowse -readonly -quiet -mountpoint "$MOUNT" "$DMG"
node scripts/signing/check.ts app "$MOUNT/$(basename "$APP")"
hdiutil detach -quiet "$MOUNT"

if [[ "$NOTARIZE" == true ]]; then
  echo
  echo "Notarizing the disk image"
  codesign --force --sign "$APPLE_SIGNING_IDENTITY" --timestamp "$DMG"
  result="$(xcrun notarytool submit "$DMG" "${NOTARY_AUTH[@]}" --wait --output-format json)"
  status="$(plutil -extract status raw -o - - <<<"$result")"
  if [[ "$status" != "Accepted" ]]; then
    id="$(plutil -extract id raw -o - - <<<"$result" || true)"
    echo "Notarization of the disk image ended with status \"$status\"." >&2
    echo "For Apple's reasons, run: xcrun notarytool log $id <credentials>" >&2
    exit 1
  fi
  xcrun stapler staple "$DMG"

  echo
  echo "Checking with Gatekeeper"
  xcrun stapler validate "$APP"
  spctl --assess --type exec -vv "$APP"
  xcrun stapler validate "$DMG"
  spctl --assess --type open --context context:primary-signature -vv "$DMG"
  hdiutil attach -nobrowse -readonly -quiet -mountpoint "$MOUNT" "$DMG"
  xcrun stapler validate "$MOUNT/$(basename "$APP")"
  spctl --assess --type exec -vv "$MOUNT/$(basename "$APP")"
fi

echo
echo "Built:"
echo "$APP"
echo "$DMG"
if [[ -z "${EARSHOT_PROVISIONING_PROFILE:-}" ]]; then
  echo "No provisioning profile: this build uses the development data folder, not the meetings of the installed app."
fi
if [[ "$NOTARIZE" == true ]]; then
  echo "Notarized and stapled: the app and the disk image."
else
  echo "Not notarized: Gatekeeper blocks this build on other Macs until you choose Open Anyway."
  echo "To notarize, sign with a Developer ID Application certificate and set APPLE_API_KEY, APPLE_API_ISSUER, and APPLE_API_KEY_PATH, as docs/building.md describes."
fi
