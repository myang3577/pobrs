// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable unicorn/no-null */

import { useEffect, useState } from "react";
import { BuildsModal } from "./builds/BuildsModal";
import type { JSX } from "react";
import type { Workbench } from "../../state/use-workbench";
import { hasUnsavedChanges } from "../../state/saved-builds/use-unsaved-guard";

interface SaveAndCloseProps {
  readonly workbench: Workbench;
  readonly onGuardedLoad: (name: string) => void;
}

/** Event of the desktop shell: the user chose to save a build without a name and then quit. */
const SAVE_AND_CLOSE_EVENT = "pobrs-save-and-close";

/** Opens the saved builds dialog when the desktop shell asks to, and quits after the save. */
function SaveAndClose({ workbench, onGuardedLoad }: SaveAndCloseProps): JSX.Element | undefined {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    function onRequest(): void {
      setOpen(true);
    }
    globalThis.addEventListener(SAVE_AND_CLOSE_EVENT, onRequest);
    return (): void => {
      globalThis.removeEventListener(SAVE_AND_CLOSE_EVENT, onRequest);
    };
  }, []);
  if (!open) {
    return undefined;
  }
  return (
    <BuildsModal
      game={workbench.status?.active_game ?? "poe1"}
      savedBuilds={workbench.savedBuilds}
      canSave={workbench.build !== undefined}
      activeBuildName={workbench.build?.active_build_name ?? null}
      hasUnsavedChanges={() => hasUnsavedChanges(workbench)}
      onGuardedLoad={onGuardedLoad}
      onSaved={() => {
        void workbench.closeApp();
      }}
      onClose={() => {
        setOpen(false);
      }}
    />
  );
}

export { SAVE_AND_CLOSE_EVENT, SaveAndClose };
