// The shared items of the in-memory backend.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/require-await */

import type { BuildView, Game, SharedItem, SharedItemCommands } from "../types";
import { addItem, itemTitleFromRaw } from "../mock-build/item-pool";
import type { SharedItemSetCommands } from "./item-sets/types";
import { createSharedItemSetMocks } from "./item-sets/mock";

interface SharedItemMockContext {
  readonly requireBuild: () => BuildView;
  readonly edit: (edit: (build: BuildView) => BuildView) => BuildView;
}

const ID_STEP = 1;

function createSharedItemMocks({
  requireBuild,
  edit,
}: SharedItemMockContext): SharedItemCommands & SharedItemSetCommands {
  const items: Record<Game, readonly SharedItem[]> = { poe1: [], poe2: [] };
  let lastId = 0;
  function find(id: number): SharedItem {
    const item = items[requireBuild().game].find((candidate) => candidate.id === id);
    if (item === undefined) {
      throw new Error(`shared item ${id} not found`);
    }
    return item;
  }
  return {
    ...createSharedItemSetMocks({ edit, requireBuild }),
    addSharedItem: async (id) => {
      const { raw } = find(id);
      return edit((build) => addItem(build, raw));
    },
    deleteSharedItem: async (id) => {
      find(id);
      const { game } = requireBuild();
      items[game] = items[game].filter((item) => item.id !== id);
      return items[game];
    },
    listSharedItems: async () => items[requireBuild().game],
    shareItem: async (itemId) => {
      const { all_items: pool, game } = requireBuild();
      const item = pool.find((candidate) => candidate.id === itemId);
      if (item === undefined) {
        throw new Error(`item ${itemId} not found in the active build`);
      }
      lastId += ID_STEP;
      items[game] = [...items[game], { id: lastId, raw: item.raw, title: item.title }];
      return items[game];
    },
    shareItemText: async (rawText) => {
      const trimmed = rawText.trim();
      if (trimmed === "") {
        throw new Error("item text is empty");
      }
      const { game } = requireBuild();
      lastId += ID_STEP;
      items[game] = [
        ...items[game],
        { id: lastId, raw: trimmed, title: itemTitleFromRaw(trimmed) },
      ];
      return items[game];
    },
  };
}

export { createSharedItemMocks };
export type { SharedItemMockContext };
