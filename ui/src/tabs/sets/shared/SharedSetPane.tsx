import type { SharedItemSets, SharedSetQueries } from "./use-shared-item-sets";
import { useCallback, useState } from "react";
import type { JSX } from "react";
import type { SetDrag } from "../manager/set-drag";
import { SetList } from "../manager/SetList";
import type { SetPromptInput } from "../manager/SetPrompt";
import type { SharedItemSet } from "../../../backend/build-files/item-sets/types";
import { slotsTooltip } from "./use-shared-item-sets";
import { usePaneShortcuts } from "../manager/use-set-list";

interface SharedSetControls {
  readonly library: SharedItemSets;
  readonly commands: SharedSetQueries;
  readonly onAdd: (id: number, position: number) => Promise<boolean>;
}

interface SharedSetPaneProps {
  readonly controls: SharedSetControls;
  readonly onPrompt: (prompt: SetPromptInput) => void;
}

interface SharedPaneState {
  readonly bindPane: (element: HTMLElement | null) => void;
  readonly selectedId: number | undefined;
  readonly handleSelect: (id: number) => void;
  readonly handleRename: (id: number) => void;
  readonly handleRemove: (id: number) => void;
  readonly handleRenameSelected: () => void;
  readonly handleRemoveSelected: () => void;
  readonly handleDrop: (drag: SetDrag, target: number | undefined) => void;
  readonly tooltip: (id: number) => string | undefined;
}

const FIRST_POSITION = 1;
const EMPTY_SETS: readonly SharedItemSet[] = [];
const EMPTY_TEXT =
  "This is a list of item sets that will be shared between all of your builds. You can add sets to this list by dragging them from the build's set list.";

function dropPosition(position: number, length: number, end: boolean): number {
  if (end) {
    return length;
  }
  return position;
}

async function dropSet(
  controls: SharedSetControls,
  drag: SetDrag,
  target: number | undefined,
): Promise<void> {
  const { commands, library } = controls;
  const sets = library.sets ?? EMPTY_SETS;
  const position = sets.findIndex((set) => set.id === target) + FIRST_POSITION;
  if (drag.source === "build") {
    await library.edit(async () =>
      commands.shareItemSet(drag.id, position || sets.length + FIRST_POSITION),
    );
  } else if (drag.id !== target) {
    const end = target === undefined;
    await library.edit(async () =>
      commands.editSharedItemSet({
        action: "move",
        id: drag.id,
        position: dropPosition(position, sets.length, end),
      }),
    );
  }
}

function useSharedPrompts({ controls, onPrompt }: SharedSetPaneProps): {
  readonly handleRename: (id: number) => void;
  readonly handleRemove: (id: number) => void;
} {
  const { commands, library } = controls;
  const sets = library.sets ?? EMPTY_SETS;
  const handleRename = useCallback(
    (id: number) => {
      const set = sets.find((entry) => entry.id === id);
      if (set !== undefined) {
        onPrompt({
          initialValue: set.title,
          label: "Enter name for this item set:",
          save: async (title) =>
            library.edit(async () => commands.editSharedItemSet({ action: "rename", id, title })),
          title: "Rename",
        });
      }
    },
    [commands, library, onPrompt, sets],
  );
  const handleRemove = useCallback(
    (id: number) => {
      const set = sets.find((entry) => entry.id === id);
      if (set !== undefined) {
        onPrompt({
          question: `Are you sure you want to delete '${set.title}' from the shared item set list?`,
          remove: async () =>
            library.edit(async () => commands.editSharedItemSet({ action: "delete", id })),
          title: "Delete Item Set",
        });
      }
    },
    [commands, library, onPrompt, sets],
  );
  return { handleRemove, handleRename };
}

function useSharedPane(props: SharedSetPaneProps): SharedPaneState {
  const [selectedId, setSelectedId] = useState<number>();
  const sets = props.controls.library.sets ?? EMPTY_SETS;
  const { handleRemove, handleRename } = useSharedPrompts(props);
  const handleRenameSelected = useCallback(() => {
    if (selectedId !== undefined) {
      handleRename(selectedId);
    }
  }, [handleRename, selectedId]);
  const handleRemoveSelected = useCallback(() => {
    if (selectedId !== undefined) {
      handleRemove(selectedId);
    }
  }, [handleRemove, selectedId]);
  const tooltip = useCallback((id: number) => slotsTooltip(sets, id), [sets]);
  const bindPane = usePaneShortcuts({
    onDelete: handleRemove,
    onRename: handleRename,
    selected: selectedId,
  });
  const handleDrop = useCallback(
    (drag: SetDrag, target: number | undefined) => {
      void dropSet(props.controls, drag, target);
    },
    [props.controls],
  );
  return {
    bindPane,
    handleDrop,
    handleRemove,
    handleRemoveSelected,
    handleRename,
    handleRenameSelected,
    handleSelect: setSelectedId,
    selectedId,
    tooltip,
  };
}

function SharedSetPane(props: SharedSetPaneProps): JSX.Element {
  const { bindPane, ...state } = useSharedPane(props);
  const { error, sets } = props.controls.library;
  return (
    <div ref={bindPane} className="set-manager-pane">
      <div className="set-actions">
        <button
          type="button"
          disabled={state.selectedId === undefined}
          onClick={state.handleRemoveSelected}
        >
          Delete
        </button>
        <button
          type="button"
          disabled={state.selectedId === undefined}
          onClick={state.handleRenameSelected}
        >
          Rename
        </button>
      </div>
      {error !== undefined && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <SetList
        label="Shared item sets"
        source="shared"
        sets={sets ?? EMPTY_SETS}
        selected={state.selectedId}
        tooltip={state.tooltip}
        emptyText={sets && EMPTY_TEXT}
        onSelect={state.handleSelect}
        onRename={state.handleRename}
        onDelete={state.handleRemove}
        onDrop={state.handleDrop}
      />
    </div>
  );
}

export { SharedSetPane };
export type { SharedSetControls };
