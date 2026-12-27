import { useEffect, useState } from "react";
import { api, errorMessage, type AiAccess, type AiSetup } from "../../lib/api";
import { CopyButton } from "./CopyButton";

export function AiAccessSection() {
  const [access, setAccess] = useState<AiAccess | null>(null);
  const [asking, setAsking] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .aiAccess()
      .then(setAccess)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  async function toggle(enabled: boolean) {
    setAsking(true);
    setError(null);
    try {
      setAccess(await api.setAiAccess(enabled));
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setAsking(false);
    }
  }

  return (
    <section className="settings-section" aria-labelledby="ai-access-heading">
      <h2 id="ai-access-heading">AI apps</h2>
      {access !== null && (
        <label className="settings-row">
          <input
            type="checkbox"
            checked={access.state !== "off"}
            disabled={asking}
            onChange={(e) => void toggle(e.target.checked)}
          />
          Let AI apps read your meetings
        </label>
      )}
      <p className="settings-help">
        AI apps that you connect can read the notes, summaries, and transcripts of all your meetings, and may send what
        they read to their own AI provider. They can't change anything. While this is on, any program that you run on
        this Mac can read your meetings this way, because Earshot Notes can't tell which program asks.
      </p>
      {access?.state === "onFromTemporaryFolder" && (
        <p className="settings-help">
          Move Earshot Notes to your Applications folder and open it again to connect an AI app. macOS runs it from a
          temporary folder now.
        </p>
      )}
      {access?.state === "on" && <SetupOptions setup={access.setup} />}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}

function SetupOptions({ setup }: { setup: AiSetup }) {
  const [copyFailed, setCopyFailed] = useState(false);

  return (
    <div className="ai-setup">
      <h3>Connect an AI app</h3>
      <p className="settings-help">
        Paste this prompt into an AI agent, such as Claude Code or Cursor. The agent connects itself to Earshot Notes.
      </p>
      <div className="settings-row">
        <CopyButton label="Copy setup prompt" value={setup.prompt} onFailureChange={setCopyFailed} />
      </div>
      <p className="settings-help">
        If your app can't set itself up, add a local MCP server (stdio) in its settings, with this program and argument.
      </p>
      <dl className="ai-setup-values">
        <dt>Program</dt>
        <dd>
          <code>{setup.program}</code>
          <CopyButton label="Copy" name="Copy program" value={setup.program} onFailureChange={setCopyFailed} />
        </dd>
        <dt>Argument</dt>
        <dd>
          <code>{setup.argument}</code>
          <CopyButton label="Copy" name="Copy argument" value={setup.argument} onFailureChange={setCopyFailed} />
        </dd>
      </dl>
      <div className="settings-row">
        <CopyButton
          label="Copy JSON configuration"
          value={setup.jsonConfiguration}
          onFailureChange={setCopyFailed}
        />
        <CopyButton
          label="Copy Claude Code command"
          value={setup.claudeCodeCommand}
          onFailureChange={setCopyFailed}
        />
      </div>
      {copyFailed && (
        <p className="field-error" role="alert">
          Earshot Notes couldn't copy this. Try again.
        </p>
      )}
    </div>
  );
}
