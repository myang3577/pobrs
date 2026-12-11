import type { JSX } from "react";
import { SaveAndClose } from "./SaveAndClose";
import type { UnsavedGuard } from "../../state/saved-builds/use-unsaved-guard";
import { UnsavedQuestion } from "./UnsavedQuestion";
import type { Workbench } from "../../state/use-workbench";

interface UnsavedChangesProps {
  readonly guard: UnsavedGuard;
  readonly workbench: Workbench;
  readonly onGuardedLoad: (name: string) => void;
}

/** The dialogs that ask for a save before an action or the end of the app. */
function UnsavedChanges({ guard, workbench, onGuardedLoad }: UnsavedChangesProps): JSX.Element {
  return (
    <>
      {guard.pending !== undefined && (
        <UnsavedQuestion guard={guard} workbench={workbench} onGuardedLoad={onGuardedLoad} />
      )}
      <SaveAndClose workbench={workbench} onGuardedLoad={onGuardedLoad} />
    </>
  );
}

export { UnsavedChanges };
