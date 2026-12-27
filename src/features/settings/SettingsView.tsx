import { useState } from "react";
import { api, errorMessage } from "../../lib/api";
import { ExportAllButton } from "../export/ExportBar";
import { SpeakerNamesSection } from "./SpeakerNamesSection";
import { SummariesSection } from "./SummariesSection";
import { TranscriptionSection } from "./TranscriptionSection";
import { StartupSection } from "./StartupSection";
import { RecordingSection } from "./RecordingSection";
import { MicrophoneSection } from "./MicrophoneSection";
import { SpeechDetectionSection } from "./SpeechDetectionSection";
import { AudioRecordingsSection } from "./AudioRecordingsSection";
import { LockedMeetingsSection } from "./LockedMeetingsSection";
import { LocalModelSection } from "./LocalModelSection";
import { AiAccessSection } from "./AiAccessSection";
import { EncryptionSection } from "./EncryptionSection";
import { UpdatesSection } from "./UpdatesSection";
import { VocabularySection } from "./VocabularySection";

export function SettingsView({
  recording,
  onShowSetup,
  onMeetingsRestored,
}: {
  recording: boolean;
  onShowSetup: () => void;
  onMeetingsRestored: () => void;
}) {
  const [error, setError] = useState<string | null>(null);

  async function showSetup() {
    try {
      await api.setSetupComplete(false);
      onShowSetup();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <article className="settings">
      <h1>Settings</h1>
      <StartupSection />
      <RecordingSection />
      <MicrophoneSection />
      <SpeechDetectionSection />
      <TranscriptionSection recording={recording} />
      <SpeakerNamesSection />
      <VocabularySection />
      <AudioRecordingsSection recording={recording} />
      <LocalModelSection />
      <SummariesSection />
      <AiAccessSection />
      <EncryptionSection />
      <LockedMeetingsSection recording={recording} onRestored={onMeetingsRestored} />
      <UpdatesSection />
      <section className="settings-section" aria-labelledby="export-heading">
        <h2 id="export-heading">Export</h2>
        <p className="settings-help">Saves every meeting as a Markdown file in a folder you choose.</p>
        <ExportAllButton />
      </section>
      <section className="settings-section">
        <button type="button" className="link-button" onClick={() => void showSetup()}>
          Show the setup checklist again
        </button>
        {error && (
          <p className="field-error" role="alert">
            {error}
          </p>
        )}
      </section>
    </article>
  );
}
