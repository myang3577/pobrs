// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// One loadout cannot be deleted.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, LoadoutEdit } from "../../../backend/types";
import { useMemo, useState } from "react";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import type { JSX } from "react";
import { LoadoutManageList } from "./LoadoutManageList";
import { LoadoutSubDialog } from "./LoadoutSubDialog";
import type { LoadoutSubDialogKind } from "./LoadoutSubDialog";
import { Modal } from "../Modal";

interface ManageLoadoutsModalProps {
  readonly build: BuildView;
  readonly edits: Pick<BuildEdits, "handleEditLoadout" | "handleSwitchLoadout">;
  readonly onClose: () => void;
}

interface ToolbarProps {
  readonly busy: boolean;
  readonly hasSelection: boolean;
  readonly canDelete: boolean;
  readonly onOpen: (kind: LoadoutSubDialogKind) => void;
}

function renderToolbar({ busy, hasSelection, canDelete, onOpen }: ToolbarProps): JSX.Element {
  return (
    <div className="loadout-manage-toolbar">
      <button
        type="button"
        disabled={busy}
        onClick={() => {
          onOpen("new");
        }}
      >
        New
      </button>
      <button
        type="button"
        disabled={busy || !hasSelection}
        onClick={() => {
          onOpen("rename");
        }}
      >
        Rename
      </button>
      <button
        type="button"
        disabled={busy || !hasSelection}
        onClick={() => {
          onOpen("copy");
        }}
      >
        Copy
      </button>
      <button
        type="button"
        disabled={busy || !canDelete}
        onClick={() => {
          onOpen("delete");
        }}
      >
        Delete
      </button>
      <button
        type="button"
        disabled={busy}
        onClick={() => {
          onOpen("custom");
        }}
      >
        New/Copy Custom
      </button>
    </div>
  );
}

/** Whether a sub-dialog acts on the selected loadout. */
function needsSelection(kind: LoadoutSubDialogKind): boolean {
  return kind === "copy" || kind === "delete" || kind === "rename";
}

interface ManageUiState {
  readonly selectedName: string | undefined;
  readonly subDialog: LoadoutSubDialogKind | undefined;
  readonly busy: boolean;
  readonly error: string | undefined;
}

const INITIAL_UI_STATE: ManageUiState = {
  busy: false,
  error: undefined,
  selectedName: undefined,
  subDialog: undefined,
};

/** Upstream `Manage Loadouts` popup (`Build.lua:2808-2820`, `BuildSetListControl.lua`). */
function ManageLoadoutsModal({ build, edits, onClose }: ManageLoadoutsModalProps): JSX.Element {
  const manageable = useMemo(
    () => build.loadouts.filter((loadout) => !loadout.tagged),
    [build.loadouts],
  );
  const [ui, setUi] = useState<ManageUiState>(INITIAL_UI_STATE);
  const selected = manageable.find((loadout) => loadout.name === ui.selectedName);

  /** Applies `edit`. On success, selects `nextSelectedName` and closes the sub-dialog. */
  async function runEdit(edit: LoadoutEdit, nextSelectedName?: string): Promise<void> {
    setUi((prev) => ({ ...prev, busy: true, error: undefined }));
    const failure = await edits.handleEditLoadout(edit);
    if (failure !== undefined) {
      setUi((prev) => ({ ...prev, busy: false, error: failure }));
      return;
    }
    setUi((prev) => ({
      ...prev,
      busy: false,
      selectedName: nextSelectedName,
      subDialog: undefined,
    }));
  }

  if (ui.subDialog !== undefined && (selected !== undefined || !needsSelection(ui.subDialog))) {
    return (
      <LoadoutSubDialog
        kind={ui.subDialog}
        build={build}
        selected={selected}
        existingNames={
          new Set([
            ...build.tree_specs.map((spec) => spec.title),
            ...build.loadouts.map((loadout) => loadout.name),
          ])
        }
        busy={ui.busy}
        error={ui.error}
        onRunEdit={runEdit}
        onCancel={() => {
          setUi((prev) => ({ ...prev, error: undefined, subDialog: undefined }));
        }}
      />
    );
  }

  return (
    <Modal title="Manage Loadouts" onClose={onClose}>
      {renderToolbar({
        busy: ui.busy,
        canDelete: selected !== undefined && manageable.length > 1,
        hasSelection: selected !== undefined,
        onOpen: (kind) => {
          setUi((prev) => ({ ...prev, error: undefined, subDialog: kind }));
        },
      })}
      <LoadoutManageList
        build={build}
        loadouts={manageable}
        selectedName={selected?.name}
        busy={ui.busy}
        onSelect={(selectedName) => {
          setUi((prev) => ({ ...prev, selectedName }));
        }}
        onActivate={(target) => {
          void edits.handleSwitchLoadout({
            config_set: target.config_set,
            item_set: target.item_set,
            skill_set: target.skill_set,
            tree_spec: target.tree_spec,
          });
        }}
        onRenameKey={(name) => {
          setUi((prev) => ({ ...prev, error: undefined, selectedName: name, subDialog: "rename" }));
        }}
        onReorder={(from, to) => {
          void runEdit({ from, kind: "reorder", to }, ui.selectedName);
        }}
      />
      {ui.error !== undefined && (
        <p role="alert" className="banner error">
          {ui.error}
        </p>
      )}
      <div className="modal-actions">
        <button type="button" onClick={onClose}>
          Done
        </button>
      </div>
    </Modal>
  );
}

export { ManageLoadoutsModal };
