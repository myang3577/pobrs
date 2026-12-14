import type { ImportMode } from "./import-mode";
import type { ImportTarget } from "../../backend/types";
import type { ImportedCode } from "./code/use-import-code";
import { errorMessage } from "../../backend/ipc";
import { useState } from "react";

const COMPARED = "Added the imported build to the Compare tab.";

interface BuildSenderProps {
  readonly onError: (message: string) => void;
  /** Imports a build. `importLink` is the build site link that it came from. */
  readonly onImport: (input: string, target: ImportTarget, importLink: string | undefined) => void;
  /** Adds a build to the Compare tab. */
  readonly onCompare: (input: string) => Promise<void>;
}

interface BuildSender {
  /** Sends a build that the import box read. */
  readonly send: (imported: ImportedCode) => void;
  /** Whether an import to the active build waits for its confirmation. */
  readonly confirming: boolean;
  readonly handleConfirm: () => void;
  readonly handleCancel: () => void;
  /** The result of an import as comparison. */
  readonly notice: string;
}

/** Sends a pasted or downloaded build to the import mode of upstream `ImportTab.lua`. */
function useBuildSender(props: BuildSenderProps, mode: ImportMode): BuildSender {
  const [pending, setPending] = useState<ImportedCode>();
  const [notice, setNotice] = useState("");

  async function compare(code: string): Promise<void> {
    try {
      await props.onCompare(code);
      setNotice(COMPARED);
    } catch (error_) {
      props.onError(errorMessage(error_));
    }
  }
  return {
    confirming: pending !== undefined,
    handleCancel: () => {
      setPending(undefined);
    },
    handleConfirm: () => {
      if (pending !== undefined) {
        props.onImport(pending.code, "active", pending.importLink);
      }
      setPending(undefined);
    },
    notice,
    send: (imported) => {
      setNotice("");
      if (mode === "active") {
        setPending(imported);
      } else if (mode === "new") {
        props.onImport(imported.code, "new", imported.importLink);
      } else {
        void compare(imported.code);
      }
    },
  };
}

export { useBuildSender };
export type { BuildSenderProps };
