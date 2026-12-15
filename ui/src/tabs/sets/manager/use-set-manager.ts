import type { NamedSetSummary, SetKind } from "../../../backend/types";
import { SET_NAMES, deletePrompt, namePrompt } from "./set-prompts";
import { useCallback, useState } from "react";
import type { SetDrag } from "./set-drag";
import type { SetOperations } from "./set-prompts";
import type { SetPromptInput } from "./SetPrompt";

interface SetManagerOptions {
  readonly kind: SetKind;
  readonly sets: readonly NamedSetSummary[];
  readonly active: number;
  readonly operations: SetOperations;
  readonly onSelect: (id: number) => Promise<boolean>;
  readonly handleClose: () => void;
}

type AddShared = (id: number, position: number) => Promise<boolean>;
type SetPrompt = (prompt: SetPromptInput | undefined) => void;

interface SetActions {
  readonly handleAdd: () => void;
  readonly handleCopy: () => void;
  readonly handleRenameSelected: () => void;
  readonly handleRemoveSelected: () => void;
}

interface ManagerSelection {
  readonly selectedId: number | undefined;
  readonly setSelectedId: (id: number | undefined) => void;
  readonly setPrompt: SetPrompt;
}

type ManagerState = ManagerSelection &
  SetActions & {
    readonly title: string;
    readonly canDelete: boolean;
    readonly prompt: SetPromptInput | undefined;
    readonly handleSelect: ManagerSelection["setSelectedId"];
    readonly handlePrompt: ManagerSelection["setPrompt"];
    readonly handleClosePrompt: () => void;
    readonly handleRename: (id: number) => void;
    readonly handleRemove: (id: number) => void;
    readonly handleActivate: (id: number) => void;
    readonly handleDrop: (drag: SetDrag, target: number | undefined) => void;
  };

const FIRST_POSITION = 1;

function managerTitle(kind: SetKind): string {
  if (kind === "tree_spec") {
    return "Passive Trees";
  }
  return `${SET_NAMES[kind]}s`;
}

async function moveSet(
  manager: SetManagerOptions,
  id: number,
  to: number,
): Promise<number | undefined> {
  const { kind, operations, sets } = manager;
  const from = sets.findIndex((set) => set.id === id) + FIRST_POSITION;
  if (from < FIRST_POSITION || to === from || !(await operations.onMove(kind, from, to))) {
    return undefined;
  }
  if (kind === "tree_spec") {
    return to;
  }
  return id;
}

async function dropSet(
  manager: SetManagerOptions,
  { drag, target }: { readonly drag: SetDrag; readonly target: number | undefined },
  onAdd: AddShared | undefined,
): Promise<number | undefined> {
  const { sets } = manager;
  const position = sets.findIndex((set) => set.id === target) + FIRST_POSITION;
  if (drag.source === "shared") {
    await onAdd?.(drag.id, position || sets.length + FIRST_POSITION);
    return undefined;
  }
  if (position < FIRST_POSITION) {
    return moveSet(manager, drag.id, sets.length);
  }
  return moveSet(manager, drag.id, position);
}

function useNameActions(
  manager: SetManagerOptions,
  selection: ManagerSelection,
): Pick<ManagerState, "handleAdd" | "handleCopy" | "handleRename" | "handleRenameSelected"> {
  const { kind, operations, sets } = manager;
  const { selectedId, setPrompt, setSelectedId } = selection;
  const addSet = useCallback(
    (action: "New" | "Copy", set?: NamedSetSummary) => {
      const naming = namePrompt(kind, operations, { action, set });
      setPrompt({
        ...naming,
        save: async (title) => {
          const ok = await naming.save(title);
          if (ok && kind === "tree_spec") {
            setSelectedId(sets.length + FIRST_POSITION);
          }
          return ok;
        },
      });
    },
    [kind, operations, setPrompt, setSelectedId, sets.length],
  );
  const handleAdd = useCallback(() => {
    addSet("New");
  }, [addSet]);
  const handleCopy = useCallback(() => {
    const set = sets.find((entry) => entry.id === selectedId);
    if (set !== undefined) {
      addSet("Copy", set);
    }
  }, [addSet, selectedId, sets]);
  const handleRename = useCallback(
    (id: number) => {
      const set = sets.find((entry) => entry.id === id);
      if (set !== undefined) {
        setPrompt(namePrompt(kind, operations, { action: "Rename", set }));
      }
    },
    [kind, operations, setPrompt, sets],
  );
  const handleRenameSelected = useCallback(() => {
    if (selectedId !== undefined) {
      handleRename(selectedId);
    }
  }, [handleRename, selectedId]);
  return { handleAdd, handleCopy, handleRename, handleRenameSelected };
}

function useDeleteActions(
  manager: SetManagerOptions,
  selection: ManagerSelection,
): Pick<ManagerState, "canDelete" | "handleRemove" | "handleRemoveSelected"> {
  const { kind, operations, sets } = manager;
  const { selectedId, setSelectedId, setPrompt } = selection;
  const canDelete = sets.length > FIRST_POSITION;
  const handleRemove = useCallback(
    (id: number) => {
      const set = sets.find((entry) => entry.id === id);
      if (canDelete && set !== undefined) {
        const confirmation = deletePrompt(kind, operations, set);
        setPrompt({
          ...confirmation,
          remove: async () => {
            const ok = await confirmation.remove();
            if (ok) {
              setSelectedId(undefined);
            }
            return ok;
          },
        });
      }
    },
    [canDelete, kind, operations, setPrompt, setSelectedId, sets],
  );
  const handleRemoveSelected = useCallback(() => {
    if (selectedId !== undefined) {
      handleRemove(selectedId);
    }
  }, [handleRemove, selectedId]);
  return { canDelete, handleRemove, handleRemoveSelected };
}

function useSetManager(manager: SetManagerOptions, onAdd: AddShared | undefined): ManagerState {
  const [selectedId, setSelectedId] = useState<number>();
  const [prompt, setPrompt] = useState<SetPromptInput>();
  const selection = {
    selectedId: manager.sets.find((set) => set.id === selectedId)?.id,
    setPrompt,
    setSelectedId,
  };
  const handleClosePrompt = useCallback(() => {
    setPrompt(undefined);
  }, []);
  const handleActivate = useCallback(
    (id: number) => {
      if (id !== manager.active) {
        void manager.onSelect(id);
      }
    },
    [manager],
  );
  const handleDrop = useCallback(
    (drag: SetDrag, target: number | undefined) => {
      async function move(): Promise<void> {
        const next = await dropSet(manager, { drag, target }, onAdd);
        if (next !== undefined) {
          setSelectedId(next);
        }
      }
      void move();
    },
    [manager, onAdd],
  );
  return {
    ...selection,
    ...useNameActions(manager, selection),
    ...useDeleteActions(manager, selection),
    handleActivate,
    handleClosePrompt,
    handleDrop,
    handlePrompt: setPrompt,
    handleSelect: setSelectedId,
    prompt,
    title: managerTitle(manager.kind),
  };
}

export { useSetManager };
export type { SetActions, SetManagerOptions };
