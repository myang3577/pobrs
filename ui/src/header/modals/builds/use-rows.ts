// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { RowAction, RowHandlers } from "./BuildRow";
import type { ListRow } from "./list-rules";
import type { SavedBuildList } from "../../../backend/types";
import type { SavedBuilds } from "../../../state/saved-builds/use-saved-builds";
import type { SavedList } from "./use-saved-list";
import { useState } from "react";

interface PendingAction {
  readonly kind: ListRow["kind"];
  readonly path: string;
  readonly action: RowAction;
}

interface RowsContext {
  readonly savedBuilds: SavedBuilds;
  readonly hasUnsavedChanges: () => boolean;
  readonly onGuardedLoad: (name: string) => void;
  readonly onClose: () => void;
}

interface RowsState {
  /** The action on the row that waits for the user. */
  readonly actionOn: (row: ListRow) => RowAction | undefined;
  readonly clearPending: () => void;
  readonly handlers: RowHandlers;
}

/** The rows of the list and the action on one of them. */
function useRows(
  { savedBuilds, hasUnsavedChanges, onGuardedLoad, onClose }: RowsContext,
  { attempt, change }: Pick<SavedList, "attempt" | "change">,
  openFolder: (path: string) => void,
): RowsState {
  const [pending, setPending] = useState<PendingAction>();
  function clearPending(): void {
    setPending(undefined);
  }
  async function changeRow(action: () => Promise<SavedBuildList>): Promise<void> {
    if (await change(action)) {
      clearPending();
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
  const handlers: RowHandlers = {
    onAction: ({ kind, path }, action) => {
      setPending({ action, kind, path });
    },
    onCancel: clearPending,
    onCopy: ({ kind, path }, to) => {
      void changeRow(async () => savedBuilds.copy(kind, path, to));
    },
    onDelete: ({ kind, path }) => {
      clearPending();
      void changeRow(async () => savedBuilds.remove(kind, path));
    },
    onOpen: ({ kind, path }) => {
      clearPending();
      if (kind === "folder") {
        openFolder(path);
      } else {
        void load(path);
      }
    },
    onRename: ({ kind, path }, to) => {
      void changeRow(async () => savedBuilds.rename(kind, path, to));
    },
  };
  function actionOn(row: ListRow): RowAction | undefined {
    if (pending?.kind === row.kind && pending.path === row.path) {
      return pending.action;
    }
    return undefined;
  }
  return { actionOn, clearPending, handlers };
}

export { useRows };
