# Building Earshot Notes

To build Earshot Notes from source, you need:

- A Mac with Apple Silicon running macOS 26 or later
- Xcode, Rust, Node.js, and CMake

`AGENTS.md` lists every build, test, and lint command.

## Build and install

1. Fetch the native engine and models (checksums are verified), and build whisper.cpp from source:

   ```bash
   ./scripts/fetch-native.sh
   ```

2. Install JavaScript dependencies:

   ```bash
   npm install
   ```

3. Build the signed app and disk image:

   ```bash
   ./scripts/build-macos.sh
   ```

4. Open `src-tauri/target/release/bundle/dmg/Earshot Notes_<version>_aarch64.dmg` and drag the app to **Applications**. If an older version named `Earshot.app` is installed, delete it: both use the same meetings and models, so don't run them at the same time.

For development, run `npm run tauri dev` instead.

## Signing

`scripts/build-macos.sh` signs the app with the first of these it finds:

1. The identity in `APPLE_SIGNING_IDENTITY`, if you set it.
2. A "Developer ID Application" or "Apple Development" certificate in your keychain.
3. An ad-hoc signature.

A free **Apple Development** certificate is enough for your own Mac. To create one, open Xcode, choose **Xcode** > **Settings** > **Accounts**, sign in with your Apple ID, select your **Personal Team**, click **Manage Certificates**, and add an **Apple Development** certificate. If `security find-identity -v -p codesigning` reports no valid identities afterward, install Apple's [Worldwide Developer Relations G3 intermediate certificate](https://www.apple.com/certificateauthority/).

With an ad-hoc signature the app also runs, but macOS treats each build as a new app, so it asks for microphone and audio recording permission again after every rebuild.

## Provisioning profile

Earshot Notes keeps the key of its meeting database in the protected keychain. macOS allows this only for an app that has a provisioning profile inside it.

- **Without a profile,** the build works, but it uses its own data folder, `~/Library/Application Support/com.tedpresley.earshot.dev`. The key of that database is in a file in the same folder, so use it for test data only. The build never opens the meetings of the installed app. It can use the models that the installed app downloaded. `npm run tauri dev` works the same way.
- **With a profile,** the build opens the same meetings as the released app. Set `EARSHOT_PROVISIONING_PROFILE` to the path of the profile before you run `scripts/build-macos.sh`. The profile must be a Developer ID profile for the bundle identifier, with the keychain group of the app and the certificate that signs the app.

The script puts the profile inside the app. It then reads the finished app, and the copy in the disk image, and stops when the profile and the signature don't match. This check matters because an app without its profile still opens on a Mac that has the profile installed, but not on other Macs.

The profile, its path, and the team ID stay out of the repository.

The script also stops when a variable such as `OPENSSL_DIR` is set, because SQLCipher could then use OpenSSL instead of the encryption in macOS.

## Notarizing

Releases are notarized, so the disk image from a GitHub release opens on any Mac with Apple Silicon and macOS 26.

A build you make yourself is notarized only when it's signed with a **Developer ID Application** certificate and you set notarization credentials before running `scripts/build-macos.sh`. A notarized build also needs a provisioning profile. The credentials are an App Store Connect API key: set `APPLE_API_KEY` to the key ID, `APPLE_API_ISSUER` to the issuer ID, and `APPLE_API_KEY_PATH` to the path of the `.p8` key file. The script then notarizes and staples both the app and the disk image, and checks them with Gatekeeper.

Without an API key, the build isn't notarized, and Gatekeeper blocks it on other Macs. Open it once, then choose **System Settings** > **Privacy & Security** > **Open Anyway**, or remove the quarantine flag:

```bash
xattr -dr com.apple.quarantine "/Applications/Earshot Notes.app"
```

## Permissions after a rebuild

If recording goes silent after you install a new build, open **System Settings** > **Privacy & Security**, and turn **Earshot Notes** off and on again under **Microphone** and **Screen & System Audio Recording**.
