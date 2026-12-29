# Earshot Notes

**Meeting notes that never leave your Mac.**

Earshot Notes transcribes your calls, gives you a notepad while you talk, and turns your notes and the transcript into meeting notes. All of it runs on your Mac.

**[Download the latest release](https://github.com/tapresle/Earshot-Notes/releases/latest)** for Macs with Apple Silicon and macOS 26 or later.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/meeting-dark.png">
  <img alt="Earshot Notes showing a meeting's notes beside its live transcript" src="docs/screenshots/meeting-light.png">
</picture>

## Private by design

Earshot Notes never sends your meetings anywhere. If you turn on access for AI apps, the apps you connect can read them, and may send them to their own AI provider.

- **On-device:** transcription, summaries, and chat run on your Mac. Earshot Notes stores audio, transcripts, notes, summaries, and chats only there.
- **Nothing to sign up for:** no account, no cloud service, no subscription, and no analytics. The app's logs stay on your Mac too.
- **Works offline:** once a local AI model is downloaded, Earshot Notes makes no network requests on its own. The only ones it ever makes are the model downloads you start, and a check for a newer version when you press **Check for updates** in **Settings**.
- **Encrypted:** Earshot Notes encrypts the database that holds your meetings, and macOS gives the key only to Earshot Notes. So another app or a terminal tool can't open it. While you let AI apps read your meetings, any program on your Mac that connects to Earshot Notes through the Model Context Protocol (MCP) can read them. Encryption doesn't cover kept audio recordings, Markdown exports, text that you copy, or backups from before the encryption. It also can't stop a program that sees your screen or that has administrator control of your Mac.
- **AI apps only if you ask:** **Let AI apps read your meetings** is off by default, and you confirm it with Touch ID or your Mac password. You can turn it off at any time, and that works at once. See [Let AI apps read your meetings](#let-ai-apps-read-your-meetings).
- **No recordings by default:** audio is transcribed and discarded. It's kept only if you turn on **Keep audio recordings** in **Settings**.
- **Voiceprints only if you ask:** **Group speakers by voice** is off by default. When you turn it on, Earshot Notes keeps a voiceprint of each participant's line on your Mac for about one day, so it can compare voices. If the app is closed then, it deletes them the next time it opens. It never exports or logs them, and it deletes them all when you turn the setting off. If you continue without your meetings, the locked copy keeps its encrypted voiceprints until you restore or delete it.
- **Free and open source:** licensed under the GNU General Public License, version 3, so anyone can check these claims in the code.

## How it's different

| Most AI note takers | Earshot Notes |
|---|---|
| Upload your audio to their servers | Transcribes and summarizes on your Mac |
| Need an account and a subscription | Needs neither, and it's free and open source |
| Use whichever model the vendor picked | Lets you choose the model, or bring your own |
| Stop working without a connection | Works offline once a model is downloaded |
| Ask you to trust their privacy policy | Lets anyone check the code |

## What it does

- **Both sides of the call:** a live transcript of your microphone and the other participants, labeled **Me** and **Meeting Participants**. In Zoom calls and Slack huddles, the settings **Name speakers in Zoom calls** and **Name speakers in Slack huddles** put each participant's name on their lines.
- **Who said what:** when Zoom or Slack names speakers, you can also turn on **Group speakers by voice**. After you stop the recording, it groups the lines that got no name by the sound of each voice. Click a name in the transcript to rename that speaker or join two speakers. You can also give each speaker a color. These settings are off by default.
- **A notepad during the meeting:** type rough notes as you go. They become the outline of the summary.
- **Summaries on request:** during or after the meeting, notes grouped by topic, with the specifics kept, personal news people shared, and next steps with their owners. To fit summaries to your own meetings, replace their instructions in **Settings**.
- **Ask about a meeting:** in the **Chat** tab, ask a question such as "What did we decide about the launch date?" The local model answers from the meeting's transcript and your notes, and each answer links to the lines it came from.
- **Your vocabulary:** list the names your meetings use, and what transcription mishears them as, so transcripts and summaries spell them right. You can also correct a transcript line, and add the fix to your vocabulary for every meeting.
- **Find, copy, and export:** search titles, notes, summaries, and transcripts, see where each meeting matched, and open it at that place. Copy a summary with one click, correct it before you share it, and export any meeting to Markdown. Untitled meetings are named from their summaries.
- **Follows your calls:** when a call in Zoom, Slack, Discord, Microsoft Teams, or FaceTime ends, the recording stops by itself. To know this, Earshot Notes checks which apps use your microphone while it records. For recordings that you start, you can turn off **Stop recording when a call ends** in **Settings**. **Record calls automatically** is off by default. When you turn it on, Earshot Notes also checks between recordings. When one of those apps starts a call, Earshot Notes asks if you want to record, or records right away if you choose that. Those recordings always stop when the call ends. Earshot Notes doesn't notice calls in a browser or in other apps.
- **Out of the way:** Earshot Notes lives in the menu bar, keeps recording with its window closed, and can open at login. While it records, a small waveform at the edge of the screen moves when you or the people on the call talk, even over a full-screen call. Move the pointer over the waveform to mark an important moment, mute your microphone in Earshot Notes, or stop recording. The lines that you mark are bold in the transcript and in exports. The **Marks** tab of a meeting lists every mark, and a click on one shows it in the transcript. The overlay can show in a screen share or a screen recording, and you can turn it off in **Settings**.

## Choose your transcription model

Two models transcribe on your Mac. Choose one in **Settings** > **Transcription**; the choice applies from the next recording.

| | Whistle | Whisper large-v3-turbo |
|---|---|---|
| **Get it** | Included, and works from the first launch | A 574 MB download from **Settings** |
| **Accuracy** | Good with clear audio, such as your own microphone | About half the errors, and far more technical terms right |
| **The other side of a call** | Struggles when the call app reduces audio to phone quality | Much better |
| **Speed and memory** | Very fast, a fraction of a second per phrase, and very little memory | About 40 times faster than real time on Apple Silicon. Heavier: stays loaded while the app is open, using about 1 GB of memory |
| **Your vocabulary** | Listens for your terms as it transcribes | Doesn't listen for terms; **Heard as** corrections and summary spellings still apply |

Whistle is the default. The measurements are in [the transcription model comparison](docs/benchmarks/20261009-transcription-models.md).

## Bring your own local AI model

You decide which model writes your notes.

- **Choose from the list:** in **Settings**, download Qwen3.5 4B (recommended), Gemma 4 E4B, Ministral 3 8B, or Qwen3.5 9B. Each download is pinned to a checksum and verified before use.
- **Or import your own:** import a GGUF model file you already have. The file and its working memory must fit in 10.7 GB. Earshot Notes checks this before it copies the file. You can see the progress and cancel.
- **Built for Apple Silicon:** summaries run through [llama.cpp](https://github.com/ggml-org/llama.cpp) with Metal. Every listed model is sized to leave room for your call on a Mac with 16 GB of memory.
- **One model for summaries and chat:** the selected model writes summaries and answers questions.
- **Loaded when you need it:** the model loads on your first summary or question and stays loaded for five minutes after the last one, so the next one starts sooner. In **Settings**, choose **Never**, **15 minutes**, or **Always** instead.

## How it works

1. Earshot Notes listens to your microphone and to your Mac's audio output.
2. Whistle or Whisper transcribes each source on your Mac as you talk.
3. When you ask for a summary, your notes and the transcript go to the local model you chose.
4. The model writes your meeting notes, and Earshot Notes stores them on your Mac with the transcript.

## Get started

1. Check that your Mac has Apple Silicon and macOS 26 or later.
2. Download the disk image from the [latest release](https://github.com/tapresle/Earshot-Notes/releases/latest), open it, and drag **Earshot Notes** to **Applications**.
3. Open Earshot Notes. A checklist asks for two permissions:
   - **Microphone:** for your side of the conversation.
   - **Screen & System Audio Recording:** for the other side of your calls. Earshot Notes records only audio, never your screen. If you decline, recording continues with only your microphone.

   Earshot Notes asks for a third permission, **Accessibility**, only if you turn on **Name speakers in Zoom calls** or **Name speakers in Slack huddles** in **Settings**. It lets Earshot Notes read who is speaking in the Zoom or Slack window. The names stay on your Mac.
4. Download a local AI model from the checklist or from **Settings**. Qwen3.5 4B, the recommended model, is 2.7 GB.

The first time that Earshot Notes opens, it shows a recovery key. Save it somewhere safe, such as a password manager. If your Mac loses its key, or you move to a new Mac, only the recovery key opens your meetings. Nobody can get it back for you.

## Let AI apps read your meetings

An AI app on your Mac, such as Claude Code or Claude Desktop, can find your meetings and read your notes, summaries, and transcripts. Then you can ask it questions across meetings, such as "What did Earshot hear about the launch this month?" Earshot Notes has a local [Model Context Protocol](https://modelcontextprotocol.io) (MCP) server for this. The server only reads. It can't change, record, or delete anything, and it opens no network port.

**Before you turn it on:**

- The apps that you connect can read all your meetings, and may send what they read to their own AI provider. The rules of that provider then apply.
- While access is on, any program on your Mac that connects through MCP can read your meetings, not only the apps that you set up. An MCP server can't know which program started it.
- People in a meeting can say things that try to steer an AI app. Earshot Notes marks meeting text as information, but the AI app decides what to do with it.

**To connect an AI app:**

1. In **Settings** > **AI apps**, turn on **Let AI apps read your meetings**, and confirm with Touch ID or your Mac password.
2. Click **Copy setup prompt**, and paste the prompt into your AI app. An app that can change its own configuration then makes the connection.
3. If your app can't do that, add a local (stdio) MCP server in its settings. Copy the program and the argument from **Settings** > **AI apps**.

For example:

- **Claude Code:** paste the setup prompt. Claude Code adds the server itself.
- **Claude Desktop:** in its settings, open **Developer** and click **Edit Config**. Click **Copy JSON configuration** in Earshot Notes, and add it to the file. Keep the servers that are already there. Then restart Claude Desktop.

**Say "Earshot" in your question.** Earshot Notes asks AI apps to read your meetings only when you name Earshot or Earshot Notes, or continue a question that did. This is a request, and an AI app can ignore it. For a firm limit, set the app to ask you before it uses a tool, if it can.

This works with every AI app that can start a local MCP server. AI apps that can connect only to a server on the internet can't use it.

If you move Earshot Notes to another folder, connect your AI apps again, because the path of the program changes.

## Move to a new Mac

1. On the old Mac, check that you have your recovery key. **Settings** > **Encryption** > **Show recovery key** shows it.
2. Quit Earshot Notes on both Macs.
3. Move the folder `~/Library/Application Support/com.tedpresley.earshot` to the same place on the new Mac. Migration Assistant and a full backup do this for you. If you copy it yourself, copy the whole folder. If the new Mac already has that folder, replace it. This deletes the meetings that you made on the new Mac.
4. Open Earshot Notes on the new Mac, and enter the recovery key. You do this one time.
5. If you let AI apps read your meetings on the old Mac, turn that on again in **Settings** > **AI apps**.

Keep the old Mac's folder until you see your meetings on the new Mac.

What's new in each version is on the [releases page](https://github.com/tapresle/Earshot-Notes/releases).

## Build from source

With Xcode, Rust, Node.js, and CMake installed, run `./scripts/fetch-native.sh`, `npm install`, and `./scripts/build-macos.sh`. [Building Earshot Notes](docs/building.md) covers each step, signing, and notarizing.

## Contributing

Bug reports, ideas, and pull requests are welcome. [Contributing to Earshot Notes](CONTRIBUTING.md) covers setup, the checks, and the one firm rule: never share real meeting content. To report a security problem privately, see the [security policy](SECURITY.md).

## License

Earshot Notes is free software, licensed under the [GNU General Public License, version 3](LICENSE) only (`GPL-3.0-only`).

The app includes these parts:

- **Transcription:** the Cactus engine, once called needle (Apache 2.0), the [Whistle model](https://huggingface.co/Cactus-Compute/whistle) (Apache 2.0), and whisper.cpp (MIT).
- **Summaries and chat:** llama.cpp (MIT).
- **Voice groups:** sherpa-onnx (Apache 2.0) and ONNX Runtime (MIT).
- **Storage:** SQLCipher (BSD-3-Clause).

Two more models download when you ask:

- [Whisper large-v3-turbo](https://huggingface.co/ggerganov/whisper.cpp) (MIT), for transcription.
- The [CAM++ voice model](https://modelscope.cn/models/iic/speech_campplus_sv_en_voxceleb_16k) (Apache 2.0), for **Group speakers by voice**.

Each local AI model that you download has its own license, on its Hugging Face page.

The licenses of the included parts, and the notices for every Rust crate and JavaScript package compiled into the app, are in the app bundle under `Contents/Resources/licenses`.
