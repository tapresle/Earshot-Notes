# Text for the next release notes

This file holds text that the notes of the next release must include. Move it into `vX.Y.Z.md` when you make the release, and then delete this file.

## Upgrading

- **The first start encrypts your meetings.** Earshot Notes makes an encrypted copy, compares it with the original, and only then replaces the original. This happens one time and usually takes a few seconds. It needs free disk space for a second copy of your meetings.
- **Older versions can't open your meetings after this update.** Don't go back to version 0.6.1 or earlier.
- **Save your recovery key.** Earshot Notes shows it after the update. If your Mac loses its key, or you move to a new Mac, only the recovery key opens your meetings. Nobody can get it back for you.

## New

- **Your meetings are encrypted.** Another app or a terminal tool can't open the meeting database. macOS gives the key only to Earshot Notes. ([#414](https://github.com/tapresle/Earshot-Notes/issues/414))

## Known limitations

- **What encryption doesn't cover:** kept audio recordings, Markdown exports, text that you copy, and backups from before this version. Time Machine can still hold the old, unencrypted database.
- **Models that you imported:** after **Continue without my meetings**, import your own GGUF models again. Models that you downloaded stay.
- **Voiceprints in a restore:** a restore of locked meetings doesn't bring back voiceprints. Speaker names and groups stay.
