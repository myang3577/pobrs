// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, SharedItem, SharedItemCommands } from "../../../../backend/types";
import { useEffect, useState } from "react";
import { errorMessage } from "../../../../backend/ipc";

/** The shared item commands that do not change the build. */
type SharedItemQueries = Pick<
  SharedItemCommands,
  "deleteSharedItem" | "listSharedItems" | "shareItem"
>;

interface SharedItems {
  readonly items: readonly SharedItem[];
  readonly error: string;
  /** Adds a copy of an item of the build to the shared items. */
  readonly handleShare: (itemId: number) => void;
  readonly handleRemove: (id: number) => void;
}

interface ListEntry {
  readonly game: Game | undefined;
  readonly items: readonly SharedItem[];
  readonly error: string;
}

const NO_ITEMS: readonly SharedItem[] = [];

async function loadEntry(
  list: SharedItemQueries["listSharedItems"],
  game: Game | undefined,
): Promise<ListEntry> {
  if (game === undefined) {
    return { error: "", game, items: NO_ITEMS };
  }
  try {
    return { error: "", game, items: await list() };
  } catch (error) {
    return { error: errorMessage(error), game, items: NO_ITEMS };
  }
}

/** The items that all builds of the game share. `game` is `undefined` without a build. */
function useSharedItems(queries: SharedItemQueries, game: Game | undefined): SharedItems {
  const [entry, setEntry] = useState<ListEntry>();
  const { listSharedItems } = queries;
  let current: ListEntry = { error: "", game, items: NO_ITEMS };
  if (entry !== undefined && entry.game === game) {
    current = entry;
  }

  async function change(action: () => Promise<readonly SharedItem[]>): Promise<void> {
    let next = await loadEntry(action, game);
    // A failed change keeps the list.
    if (next.error !== "") {
      next = { ...current, error: next.error };
    }
    setEntry(next);
  }

  useEffect(() => {
    let open = true;
    async function load(): Promise<void> {
      const next = await loadEntry(listSharedItems, game);
      if (open) {
        setEntry(next);
      }
    }
    void load();
    return (): void => {
      open = false;
    };
  }, [game, listSharedItems]);

  return {
    error: current.error,
    handleRemove: (id) => {
      void change(async () => queries.deleteSharedItem(id));
    },
    handleShare: (itemId) => {
      void change(async () => queries.shareItem(itemId));
    },
    items: current.items,
  };
}

export { useSharedItems };
export type { SharedItemQueries, SharedItems };
