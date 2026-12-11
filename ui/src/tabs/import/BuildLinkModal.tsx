// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { useEffect, useRef, useState } from "react";
import type { BuildLink } from "../../backend/types/build-files";
import type { JSX } from "react";
import { Modal } from "../../header/modals/Modal";
import { errorMessage } from "../../backend/ipc";

interface BuildLinkModalProps {
  readonly link: BuildLink;
  /** Downloads the build code of the link. */
  readonly onDownload: () => Promise<string>;
  readonly onDownloaded: (code: string) => void;
  readonly onClose: () => void;
}

/** Asks before the app downloads a build from a build site. */
function BuildLinkModal({
  link,
  onDownload,
  onDownloaded,
  onClose,
}: BuildLinkModalProps): JSX.Element {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  // A download that ends after the user closed the dialog must not import a build.
  const openRef = useRef(true);
  useEffect(() => {
    openRef.current = true;
    return (): void => {
      openRef.current = false;
    };
  }, []);

  async function download(): Promise<void> {
    setBusy(true);
    setError("");
    try {
      const code = await onDownload();
      if (openRef.current) {
        onDownloaded(code);
      }
    } catch (error_) {
      setError(errorMessage(error_));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal title={`Import from ${link.site}`} onClose={onClose}>
      <p>
        Download the build from <code>{link.url}</code>?
      </p>
      {error !== "" && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
      <div className="modal-actions">
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            void download();
          }}
        >
          {busy && "Downloading…"}
          {!busy && "Download"}
        </button>
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { BuildLinkModal };
