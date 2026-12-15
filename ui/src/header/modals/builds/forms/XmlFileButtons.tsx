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
  /** Imports a build XML file when no unsaved changes block it. Resolves to the result message. */
  readonly onOpen: (path: string) => Promise<string>;
  /** Imports a build XML file after the question about unsaved changes. */
  readonly onGuardedOpen: (path: string) => void;
  /** Writes the active build to a build XML file. Resolves to the result message. */
  readonly onSave: (path: string) => Promise<string>;
}

interface XmlFileButtonsProps {
  readonly files: BuildXmlFiles;
  /** Whether a build exists to save. */
  readonly canSave: boolean;
  readonly busy: boolean;
  /** Whether opening a file drops changes of the active build, so it needs the question first. */
  readonly hasUnsavedChanges: () => boolean;
  /** Runs an action and shows its result notice or error in the dialog's banner. */
  readonly report: SavedList["report"];
  readonly onClose: () => void;
}

/** Picks a path in a native file dialog. Resolves to `undefined` on cancel; throws on failure. */
async function pickPath(
  onPickPath: BuildXmlFiles["onPickPath"],
  request: PickRequest,
): Promise<string | undefined> {
  try {
    return await onPickPath(request);
  } catch (error_) {
    throw new Error(`The file dialog failed: ${errorMessage(error_)}`, { cause: error_ });
  }
}

/** Opens a build XML file. When clean, keeps the dialog open and shows the result or error. */
async function openXmlFile(props: XmlFileButtonsProps): Promise<void> {
  const { files, hasUnsavedChanges, onClose, report } = props;
  let guardedPath = "";
  await report(async () => {
    const path = await pickPath(files.onPickPath, {
      kind: "open-xml",
      title: "Open build XML file",
    });
    if (path === undefined) {
      return "";
    }
    if (hasUnsavedChanges()) {
      guardedPath = path;
      return "";
    }
    return files.onOpen(path);
  });
  if (guardedPath !== "") {
    onClose();
    files.onGuardedOpen(guardedPath);
  }
}

/** Saves the active build to a build XML file, keeping the dialog open to show the result. */
async function saveXmlFile({ files, report }: XmlFileButtonsProps): Promise<void> {
  await report(async () => {
    const path = await pickPath(files.onPickPath, {
      kind: "save-xml",
      title: "Save build XML file",
    });
    if (path === undefined) {
      return "";
    }
    return files.onSave(path);
  });
}

/** Opens and saves build XML files with native file dialogs, showing the result in the dialog. */
function XmlFileButtons(props: XmlFileButtonsProps): JSX.Element {
  const { canSave, busy } = props;
  return (
    <div className="builds-files">
      <button
        type="button"
        disabled={busy}
        onClick={() => {
          void openXmlFile(props);
        }}
      >
        Open XML file…
      </button>
      <button
        type="button"
        disabled={busy || !canSave}
        onClick={() => {
          void saveXmlFile(props);
        }}
      >
        Save XML file…
      </button>
    </div>
  );
}

export { XmlFileButtons };
export type { BuildXmlFiles };
