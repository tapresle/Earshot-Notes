import { useEffect, useId, useRef, useState } from "react";
import { api, errorMessage, type TranscriptSegment, type VocabularyOffer } from "../../lib/api";
import { EditLineForm } from "./EditLineForm";
import { VocabularyOfferStep } from "./VocabularyOfferStep";

interface EditLineDialogProps {
  line: TranscriptSegment;
  onSaved: (line: TranscriptSegment) => void;
  onVocabularyChanged: () => void;
  onClose: () => void;
}

export function EditLineDialog({ line, onSaved, onVocabularyChanged, onClose }: EditLineDialogProps) {
  const titleId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const [offer, setOffer] = useState<VocabularyOffer | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => dialog.current?.showModal(), []);

  const close = () => dialog.current?.close();

  async function run(change: () => Promise<void>) {
    setSaving(true);
    setError(null);
    try {
      await change();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  }

  function save(text: string) {
    if (!text) {
      setError("Type what was said.");
      return;
    }
    if (text === line.text) {
      close();
      return;
    }
    void run(async () => {
      const edited = await api.editTranscriptLine(line.id, text);
      onSaved(edited.line);
      if (edited.offer) setOffer(edited.offer);
      else close();
    });
  }

  function restore() {
    void run(async () => {
      onSaved(await api.restoreTranscriptLine(line.id));
      close();
    });
  }

  function teach({ term, heardAs }: VocabularyOffer) {
    void run(async () => {
      await api.addMishearing(term, heardAs);
      onVocabularyChanged();
      close();
    });
  }

  return (
    <dialog
      ref={dialog}
      className="confirm-dialog"
      aria-labelledby={titleId}
      onClose={onClose}
      onCancel={(event) => saving && event.preventDefault()}
    >
      {offer ? (
        <VocabularyOfferStep
          titleId={titleId}
          offer={offer}
          saving={saving}
          error={error}
          onAccept={() => teach(offer)}
          onClose={close}
        />
      ) : (
        <EditLineForm
          titleId={titleId}
          line={line}
          saving={saving}
          error={error}
          onSave={save}
          onRestore={restore}
          onCancel={close}
        />
      )}
    </dialog>
  );
}
