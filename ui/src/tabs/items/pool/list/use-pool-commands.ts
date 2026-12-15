// Props carry readonly pool item lists and async callbacks.

import type { BuildItemView } from "../../../../backend/types";
import { useExclusiveEdit } from "../../editor-tools/item-edit-lock";

const EMPTY_IDS = 0;

function wrapExclusive<Args extends readonly unknown[]>(
  fn: ((...args: Args) => Promise<boolean>) | undefined,
  runExclusive: (edit: () => Promise<boolean>) => Promise<boolean>,
): ((...args: Args) => void) | undefined {
  if (fn === undefined) {
    return undefined;
  }
  return (...args) => {
    void runExclusive(async () => fn(...args));
  };
}

interface PoolCommandProps {
  readonly allItems: readonly BuildItemView[];
  readonly onAddItem: (rawText: string) => Promise<boolean>;
  readonly onAddSharedItem?: ((sharedId: number) => Promise<boolean>) | undefined;
  readonly onDeleteItem: (itemId: number) => Promise<boolean>;
  readonly onDeleteItems: (itemIds: readonly number[]) => Promise<boolean>;
  readonly onSortItems?: (() => Promise<boolean>) | undefined;
  readonly onEquipPoolItem?: ((itemId: number, slot: string) => Promise<boolean>) | undefined;
  readonly onUnequipSlot?: ((slot: string) => Promise<boolean>) | undefined;
  readonly onMoveItem?: ((itemId: number, beforeId: number) => Promise<boolean>) | undefined;
}

interface PoolCommands {
  readonly busy: boolean;
  readonly handleDropCatalog: ((rawText: string) => void) | undefined;
  readonly handleDropShared: ((sharedId: number) => void) | undefined;
  readonly handleEquipPoolItem: ((itemId: number, slot: string) => void) | undefined;
  readonly handleUnequipSlot: ((slot: string) => void) | undefined;
  readonly handleMoveItem: ((itemId: number, beforeId: number) => void) | undefined;
  readonly handleDeleteItem: (itemId: number) => void;
  readonly handleDeleteItems: (itemIds: readonly number[]) => void;
  readonly handleDeleteAll: () => void;
  readonly handleSortItems: () => void;
}

/** Wraps pool mutations behind the exclusive edit lock so concurrent clicks cannot race. */
function usePoolCommands(props: PoolCommandProps): PoolCommands {
  const { runExclusive, saving: busy } = useExclusiveEdit();
  return {
    busy,
    handleDeleteAll: () => {
      const ids = props.allItems.map((item) => item.id);
      if (ids.length > EMPTY_IDS) {
        void runExclusive(async () => props.onDeleteItems(ids));
      }
    },
    handleDeleteItem: (itemId) => {
      void runExclusive(async () => props.onDeleteItem(itemId));
    },
    handleDeleteItems: (itemIds) => {
      if (itemIds.length > EMPTY_IDS) {
        void runExclusive(async () => props.onDeleteItems(itemIds));
      }
    },
    handleDropCatalog: wrapExclusive(props.onAddItem, runExclusive),
    handleDropShared: wrapExclusive(props.onAddSharedItem, runExclusive),
    handleEquipPoolItem: wrapExclusive(props.onEquipPoolItem, runExclusive),
    handleMoveItem: wrapExclusive(props.onMoveItem, runExclusive),
    handleSortItems: () => {
      if (props.onSortItems !== undefined) {
        void runExclusive(props.onSortItems);
      }
    },
    handleUnequipSlot: wrapExclusive(props.onUnequipSlot, runExclusive),
  };
}

export { usePoolCommands };
export type { PoolCommands };
