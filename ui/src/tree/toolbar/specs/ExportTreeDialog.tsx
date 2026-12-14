import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import { useCallback } from "react";
import { useExportedTreeUrl } from "./use-tree-url";

interface ExportTreeDialogProps {
  readonly buildRevision: number;
  readonly onExportUrl: () => Promise<string>;
  readonly onClose: () => void;
}

function selectLink({ currentTarget }: { readonly currentTarget: HTMLInputElement }): void {
  currentTarget.select();
}

function ExportTreeDialog({
  buildRevision,
  onClose,
  onExportUrl,
}: ExportTreeDialogProps): JSX.Element {
  const exported = useExportedTreeUrl(buildRevision, onExportUrl);
  const error = exported.error || exported.copyError;
  const copy = useCallback(() => {
    void exported.handleCopy();
  }, [exported]);
  return (
    <Modal title="Export Tree" onClose={onClose} closeButton={false}>
      <label className="tree-url-field">
        Passive tree link:
        <input readOnly value={exported.url} onFocus={selectLink} />
      </label>
      {error !== "" && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="modal-actions">
        <button type="button" disabled={exported.url === ""} onClick={copy}>
          Copy
        </button>
        <button type="button" onClick={onClose}>
          Done
        </button>
      </div>
    </Modal>
  );
}

export { ExportTreeDialog };
