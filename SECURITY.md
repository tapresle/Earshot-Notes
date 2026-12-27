# Security policy

Earshot Notes records and stores private conversations, so security problems matter even when they seem small.

## Report a vulnerability

Report it privately through GitHub: on the repository's **Security** tab, select **Report a vulnerability**. Don't open a public issue, and don't include real meeting content in the report.

Include what you found, the steps to reproduce it, the Earshot Notes and macOS versions, and what an attacker could do with it. You'll get an answer within a week. Once a fix is released, the advisory credits you unless you'd rather stay anonymous.

## Supported versions

Only the [latest release](https://github.com/tapresle/Earshot-Notes/releases/latest) gets security fixes. Releases before 0.1.6 aren't notarized by Apple.

## What encryption protects

Earshot Notes encrypts the meeting database, `earshot.db`, with [SQLCipher](https://www.zetetic.net/sqlcipher/) (AES-256). The key is in the protected keychain of macOS. macOS gives it only to a program that is signed with the certificate of Earshot Notes and has its provisioning profile. The recovery key that you save is the same key in a form that you can type.

The app that you download from a GitHub release works this way. A build that you make without a provisioning profile can't use the protected keychain. It uses its own data folder for test data, with the key in a file beside the database.

## In scope

- Anything that sends meeting audio, transcripts, notes, summaries, or chats off your Mac.
- Network requests the app makes beyond the model downloads you start and the update check.
- Model downloads that skip their pinned checksum, or that can be pointed at another file.
- Model output, or a transcript, that injects HTML or script into the app.
- Ways for another app or user on your Mac to read Earshot Notes' data without your permission. This includes a way to get the key of the meeting database, or to see the recovery key without Touch ID or your Mac password.

## Out of scope

- Someone who uses your unlocked Mac, opens Earshot Notes, and reads your meetings.
- A program that can see your screen, or that has administrator control of your Mac.
- Files that Earshot Notes doesn't encrypt: kept audio recordings, Markdown exports, and backups from before Earshot Notes encrypted your meetings.
- A local AI model writing inaccurate notes. That's a quality bug, so open an issue.
