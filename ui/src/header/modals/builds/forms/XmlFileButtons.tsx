// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { PickRequest } from "../../../../backend/types";
import type { SavedList } from "../use-saved-list";
import { errorMessage } from "../../../../backend/ipc";

/** The build XML files outside the builds directory. */
interface BuildXmlFiles {
  /** Opens a native file dialog. Resolves to `undefined` when the user cancels it. */
  readonly onPickPath: (request: PickRequest) => Promise<string | undefined>;
  /** Imports a build XML file, after the question about unsaved changes. */
  readonly onOpen: (path: string) => void;
  /** Writes the active build to a build XML file. */
  readonly onSave: (path: string) => Promise<void>;
}

interface XmlFileButtonsProps {
  readonly files: BuildXmlFiles;
  /** Whether a build exists to save. */
  readonly canSave: boolean;
  readonly busy: boolean;
  /** Shows a failure of the file dialog in the dialog. */
  readonly showError: SavedList["showError"];
  readonly onClose: () => void;
}

/**
 * Picks a path in a native file dialog. Resolves to `undefined` when the user cancels it or it
 * fails: the dialog shows the failure.
 */
async function pickPath(
  { files, showError }: XmlFileButtonsProps,
  request: PickRequest,
): Promise<string | undefined> {
  showError("");
  try {
    return await files.onPickPath(request);
  } catch (error_) {
    showError(`The file dialog failed: ${errorMessage(error_)}`);
    return undefined;
  }
}

/** Opens and saves build XML files with native file dialogs. Each closes the dialog. */
function XmlFileButtons(props: XmlFileButtonsProps): JSX.Element {
  const { files, canSave, busy, onClose } = props;
  return (
    <div className="builds-files">
      <button
        type="button"
        disabled={busy}
        onClick={() => {
          void (async (): Promise<void> => {
            const path = await pickPath(props, { kind: "open-xml", title: "Open build XML file" });
            if (path !== undefined) {
              onClose();
              files.onOpen(path);
            }
          })();
        }}
      >
        Open XML file…
      </button>
      <button
        type="button"
        disabled={busy || !canSave}
        onClick={() => {
          void (async (): Promise<void> => {
            const path = await pickPath(props, { kind: "save-xml", title: "Save build XML file" });
            if (path !== undefined) {
              onClose();
              await files.onSave(path);
            }
          })();
        }}
      >
        Save XML file…
      </button>
    </div>
  );
}

export { XmlFileButtons };
export type { BuildXmlFiles };
