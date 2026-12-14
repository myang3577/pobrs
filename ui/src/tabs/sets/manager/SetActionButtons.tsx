import type { JSX } from "react";
import type { SetActions } from "./use-set-manager";

interface SetActionButtonsProps {
  readonly actions: SetActions;
  readonly hasSelection: boolean;
  readonly canDelete: boolean;
}

function SetActionButtons({
  actions,
  canDelete,
  hasSelection,
}: SetActionButtonsProps): JSX.Element {
  return (
    <div className="set-actions">
      <button type="button" disabled={!hasSelection} onClick={actions.handleCopy}>
        Copy
      </button>
      <button
        type="button"
        disabled={!canDelete || !hasSelection}
        onClick={actions.handleRemoveSelected}
      >
        Delete
      </button>
      <button type="button" onClick={actions.handleAdd}>
        New
      </button>
      <button type="button" disabled={!hasSelection} onClick={actions.handleRenameSelected}>
        Rename
      </button>
    </div>
  );
}

export { SetActionButtons };
