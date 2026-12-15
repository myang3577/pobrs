import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import { useCallback } from "react";
import { useTreeUrlImport } from "./use-tree-url";

interface ImportTreeDialogProps {
  readonly onImportUrl: (url: string, title: string) => Promise<string | undefined>;
  readonly onClose: () => void;
}

interface TextInputEvent {
  readonly currentTarget: { readonly value: string };
}

function ImportTreeDialog({ onClose, onImportUrl }: ImportTreeDialogProps): JSX.Element {
  const importer = useTreeUrlImport(onImportUrl);
  const submit = useCallback(
    (event: { readonly preventDefault: () => void }) => {
      event.preventDefault();
      async function finish(): Promise<void> {
        if (await importer.handleImport()) {
          onClose();
        }
      }
      void finish();
    },
    [importer, onClose],
  );
  const updateTitle = useCallback(
    (event: TextInputEvent) => {
      importer.setTitle(event.currentTarget.value);
    },
    [importer],
  );
  const updateLink = useCallback(
    (event: TextInputEvent) => {
      importer.setInput(event.currentTarget.value);
    },
    [importer],
  );

  return (
    <Modal title="Import Tree" onClose={onClose} closeButton={false}>
      <form className="set-prompt" onSubmit={submit}>
        <label>
          Enter name for this passive tree:
          <input value={importer.title} disabled={importer.importing} onChange={updateTitle} />
        </label>
        <label>
          Enter passive tree link:
          <input value={importer.input} disabled={importer.importing} onChange={updateLink} />
        </label>
        {importer.error !== "" && (
          <p className="error" role="alert">
            {importer.error}
          </p>
        )}
        <div className="modal-actions">
          <button
            type="submit"
            disabled={
              importer.importing || importer.title.trim() === "" || importer.input.trim() === ""
            }
          >
            Import
          </button>
          <button type="button" onClick={onClose}>
            Cancel
          </button>
        </div>
      </form>
    </Modal>
  );
}

export { ImportTreeDialog };
