// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { RowAction, RowHandlers } from "./list/BuildRow";
import type { ListRow } from "./list-rules";
import type { SavedBuildList } from "../../../backend/types";
import type { SavedBuilds } from "../../../state/saved-builds/use-saved-builds";
import type { SavedList } from "./use-saved-list";
import { isEmptyFolder } from "./list-rules";
import { useState } from "react";

/** A saved build or folder: the part of a row that stays the same after the list changes. */
type EntryKey = Pick<ListRow, "kind" | "path">;

/** The action that waits for the user: a form or a question, as an upstream popup. */
type PendingAction =
  | { readonly action: RowAction; readonly row: ListRow }
  | { readonly action: "newFolder" };

/** The answers to the pending action. */
interface PendingHandlers {
  /** Starts the New Folder form. */
  readonly onNewFolder: () => void;
  /** Creates a folder at the path. */
  readonly onCreateFolder: (path: string) => void;
  readonly onRename: (row: ListRow, path: string) => void;
  readonly onCopy: (row: ListRow, path: string) => void;
  readonly onDelete: (row: ListRow) => void;
  /** Ends the action without a change. */
  readonly onCancel: () => void;
}

interface RowsContext {
  readonly savedBuilds: SavedBuilds;
  /** Path of the saved build that is active, which is selected when the dialog opens. */
  readonly activeBuildName: string | null;
  readonly hasUnsavedChanges: () => boolean;
  readonly onGuardedLoad: (name: string) => void;
  readonly onClose: () => void;
}

interface RowsState {
  readonly isSelected: (row: ListRow) => boolean;
  readonly select: (entry: EntryKey) => void;
  readonly clearSelection: () => void;
  readonly pending: PendingAction | undefined;
  readonly clearPending: () => void;
  readonly handlers: RowHandlers;
  readonly pendingHandlers: PendingHandlers;
}

function sameEntry(left: EntryKey | undefined, right: EntryKey): boolean {
  return left?.kind === right.kind && left.path === right.path;
}

/** The entry that the dialog selects when it opens: the active build, as `listMode:Init`. */
function firstSelection(activeBuildName: string | null): EntryKey | undefined {
  if (activeBuildName === null) {
    return undefined;
  }
  return { kind: "build", path: activeBuildName };
}

/** The selected row of the list, the action that waits for the user, and their handlers. */
function useRows(
  context: RowsContext,
  { attempt, change, list }: Pick<SavedList, "attempt" | "change" | "list">,
  openFolder: (path: string) => void,
): RowsState {
  const { savedBuilds, hasUnsavedChanges, onGuardedLoad, onClose } = context;
  const [selected, setSelected] = useState(() => firstSelection(context.activeBuildName));
  const [pending, setPending] = useState<PendingAction>();
  function clearPending(): void {
    setPending(undefined);
  }
  /**
   * Runs a change of the list. When it succeeds, it ends the action and selects `next`, or no
   * entry when `next` is absent.
   */
  async function changeList(action: () => Promise<SavedBuildList>, next?: EntryKey): Promise<void> {
    if (await change(action)) {
      clearPending();
      setSelected(next);
    }
  }
  /** A load that asks first closes the dialog. Another load shows its error in the dialog. */
  async function load(path: string): Promise<void> {
    if (hasUnsavedChanges()) {
      onClose();
      onGuardedLoad(path);
    } else if (await attempt(async () => savedBuilds.load(path))) {
      onClose();
    }
  }
  function remove({ kind, path }: EntryKey): void {
    void changeList(async () => savedBuilds.remove(kind, path));
  }
  const handlers: RowHandlers = {
    onAction: (row, action) => {
      setSelected(row);
      // Upstream deletes an empty folder without the question.
      if (action === "delete" && row.kind === "folder" && isEmptyFolder(list, row.path)) {
        clearPending();
        remove(row);
      } else {
        setPending({ action, row });
      }
    },
    onOpen: ({ kind, path }) => {
      clearPending();
      if (kind === "folder") {
        setSelected(undefined);
        openFolder(path);
      } else {
        void load(path);
      }
    },
    // Another selection ends the pending action, which belongs to the row selected before.
    onSelect: (row) => {
      if (!sameEntry(selected, row)) {
        clearPending();
        setSelected(row);
      }
    },
  };
  const pendingHandlers: PendingHandlers = {
    onCancel: clearPending,
    onCopy: ({ kind, path }, to) => {
      void changeList(async () => savedBuilds.copy(kind, path, to), { kind, path: to });
    },
    onCreateFolder: (path) => {
      void changeList(async () => savedBuilds.createFolder(path), selected);
    },
    onDelete: remove,
    onNewFolder: () => {
      setPending({ action: "newFolder" });
    },
    onRename: ({ kind, path }, to) => {
      void changeList(async () => savedBuilds.rename(kind, path, to), { kind, path: to });
    },
  };
  return {
    clearPending,
    clearSelection: () => {
      setSelected(undefined);
    },
    handlers,
    isSelected: (row) => sameEntry(selected, row),
    pending,
    pendingHandlers,
    select: setSelected,
  };
}

export { useRows };
export type { PendingAction, PendingHandlers };
