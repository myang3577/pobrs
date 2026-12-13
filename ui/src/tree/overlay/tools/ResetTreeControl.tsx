import { ConfirmButton } from "../../../shared/confirm-button/ConfirmButton";
import type { JSX } from "react";

/** The Reset Tree button with its inline confirm step. Undo restores the tree. */
function ResetTreeControl({ onReset }: { readonly onReset: () => void }): JSX.Element {
  return (
    <div className="tree-reset">
      <ConfirmButton
        label="Reset Tree"
        confirmLabel="Confirm Reset?"
        confirmAriaLabel="Confirm reset tree"
        hint="Ctrl+Z undoes the reset."
        onConfirm={onReset}
      />
    </div>
  );
}

export { ResetTreeControl };
