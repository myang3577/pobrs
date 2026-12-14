import "../sets.css";
import type { JSX, ReactNode } from "react";
import { Modal } from "../../../header/modals/Modal";
import type { NamedSetSummary } from "../../../backend/types";
import { SetActionButtons } from "./SetActionButtons";
import { SetList } from "./SetList";
import type { SetManagerOptions } from "./use-set-manager";
import { SetPrompt } from "./SetPrompt";
import type { SharedSetControls } from "../shared/SharedSetPane";
import { SharedSetPane } from "../shared/SharedSetPane";
import { usePaneShortcuts } from "./use-set-list";
import { useSetManager } from "./use-set-manager";

interface SetManagerProps {
  readonly manager: SetManagerOptions;
  readonly rowTitle?: ((set: NamedSetSummary) => string) | undefined;
  readonly tooltip?: ((id: number) => string | undefined) | undefined;
  readonly children?: ReactNode;
  readonly hidden?: boolean | undefined;
  readonly shared?: SharedSetControls | undefined;
}

function SetManager({
  manager,
  rowTitle,
  tooltip,
  hidden,
  shared,
  children,
}: SetManagerProps): JSX.Element | undefined {
  const state = useSetManager(manager, shared?.onAdd);
  const bindPane = usePaneShortcuts({
    onDelete: state.handleRemove,
    onRename: state.handleRename,
    selected: state.selectedId,
  });
  if (hidden === true) {
    return undefined;
  }
  if (state.prompt !== undefined) {
    return (
      <SetPrompt
        prompt={state.prompt}
        error={shared?.library.error}
        onClose={state.handleClosePrompt}
      />
    );
  }

  return (
    <Modal title={`Manage ${state.title}`} onClose={manager.handleClose} closeButton={false}>
      <div className="set-manager-lists">
        <div ref={bindPane} className="set-manager-pane">
          <SetActionButtons
            actions={state}
            hasSelection={state.selectedId !== undefined}
            canDelete={state.canDelete}
          />
          <SetList
            label={state.title}
            source="build"
            sets={manager.sets}
            rowTitle={rowTitle}
            tooltip={tooltip}
            selected={state.selectedId}
            current={manager.active}
            onSelect={state.handleSelect}
            onActivate={state.handleActivate}
            onRename={state.handleRename}
            onDelete={state.handleRemove}
            onDrop={state.handleDrop}
          />
        </div>
        {shared !== undefined && <SharedSetPane controls={shared} onPrompt={state.handlePrompt} />}
      </div>
      <div className="modal-actions">
        {children}
        <button type="button" onClick={manager.handleClose}>
          Done
        </button>
      </div>
    </Modal>
  );
}

export { SetManager };
