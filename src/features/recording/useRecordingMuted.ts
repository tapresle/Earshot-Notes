import { useEffect, useState } from "react";
import { api } from "../../lib/api";

export function useRecordingMuted() {
  const [muted, setMuted] = useState(false);

  useEffect(() => {
    let heardMute = false;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    api
      .onRecordingMuted((change) => {
        heardMute = true;
        setMuted(change.muted);
      })
      .then((stop) => (cancelled ? stop() : (unlisten = stop)))
      .catch((e) => console.error("couldn't subscribe to the mute", e));
    api
      .recordingMuted()
      .then((current) => {
        if (!heardMute && !cancelled) setMuted(current);
      })
      .catch((e) => console.error("couldn't read whether your microphone is muted", e));
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  return muted;
}
