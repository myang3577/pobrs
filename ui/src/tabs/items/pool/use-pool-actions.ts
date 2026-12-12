// Props carry readonly pool item lists and delete callbacks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ANY_LOADOUT, inLoadout, shownLoadout } from "./list/loadout-filter";
import type {
  BuildItemView,
  ComparedItem,
  Game,
  TreeJewelSocketView,
} from "../../../backend/types";
import {
  collectOccupiedSlots,
  collectSocketedIds,
  isItemInUse,
  matchesPoolFilter,
  quickEquipSlot,
} from "./pool-slot";
import { sortPoolItems, unusedItemIds } from "./list/pool-order";
import type { PoolSort } from "./list/pool-order";
import type { PreviewSlotContext } from "./pool-slot";
import type { SetNames } from "./list/set-names";
import { useEquipmentSlots } from "../doll/slots/equipment-slots";
import { useItemComparisons } from "../card/computed/use-item-comparisons";
import { useState } from "react";

type PoolFilterKind = "all" | "jewels" | "unequipped";

interface PoolActions {
  readonly confirmDeleteId: number | undefined;
  readonly editingItem: BuildItemView | undefined;
  readonly hoveredItem: BuildItemView | undefined;
  readonly handleCancelDelete: () => void;
  readonly handleCloseEditor: () => void;
  readonly handleConfirmDelete: (itemId: number) => void;
  readonly handleEdit: (itemId: number) => void;
  readonly handleHover: (item: BuildItemView) => void;
  readonly handleHoverEnd: () => void;
  readonly handleRequestDelete: (item: BuildItemView) => void;
}

function resolveIfPresent(
  allItems: readonly BuildItemView[],
  id: number | undefined,
): number | undefined {
  if (id === undefined || !allItems.some((item) => item.id === id)) {
    return undefined;
  }
  return id;
}

interface PoolSelectionState {
  readonly confirmDeleteId: number | undefined;
  readonly editingId: number | undefined;
  readonly hoveredId: number | undefined;
  readonly items: readonly BuildItemView[];
}

function pruneSelection(
  prev: PoolSelectionState,
  allItems: readonly BuildItemView[],
): PoolSelectionState {
  return {
    confirmDeleteId: resolveIfPresent(allItems, prev.confirmDeleteId),
    editingId: resolveIfPresent(allItems, prev.editingId),
    hoveredId: resolveIfPresent(allItems, prev.hoveredId),
    items: allItems,
  };
}

function usePoolActions(
  allItems: readonly BuildItemView[],
  socketedIds: ReadonlySet<number>,
  onDeleteItem: (itemId: number) => Promise<boolean>,
): PoolActions {
  const [state, setState] = useState<PoolSelectionState>({
    confirmDeleteId: undefined,
    editingId: undefined,
    hoveredId: undefined,
    items: allItems,
  });
  if (state.items !== allItems) {
    setState(pruneSelection(state, allItems));
  }

  function performDelete(itemId: number): void {
    let nextEdit = state.editingId;
    if (nextEdit === itemId) {
      nextEdit = undefined;
    }
    setState({ ...state, confirmDeleteId: undefined, editingId: nextEdit });
    void onDeleteItem(itemId);
  }

  function handleRequestDelete(item: BuildItemView): void {
    if (isItemInUse(item, socketedIds)) {
      setState({ ...state, confirmDeleteId: item.id });
      return;
    }
    performDelete(item.id);
  }

  return {
    confirmDeleteId: state.confirmDeleteId,
    editingItem: allItems.find((item) => item.id === state.editingId),
    handleCancelDelete: () => {
      setState({ ...state, confirmDeleteId: undefined });
    },
    handleCloseEditor: () => {
      setState({ ...state, editingId: undefined });
    },
    handleConfirmDelete: performDelete,
    handleEdit: (editingId) => {
      setState({ ...state, editingId });
    },
    handleHover: (item) => {
      setState({ ...state, hoveredId: item.id });
    },
    handleHoverEnd: () => {
      setState({ ...state, hoveredId: undefined });
    },
    handleRequestDelete,
    hoveredItem: allItems.find((item) => item.id === state.hoveredId),
  };
}

/** The hovered item while the build can change, as the item of a comparison. */
function comparedItem(canEdit: boolean, item: BuildItemView | undefined): ComparedItem | undefined {
  if (!canEdit || item === undefined) {
    return undefined;
  }
  return { id: item.id };
}

interface PoolViewInput {
  readonly allItems: readonly BuildItemView[];
  readonly canEdit: boolean;
  readonly game: Game;
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly sets: SetNames;
  readonly useSecondWeaponSet?: boolean | undefined;
  readonly onDeleteItem: (itemId: number) => Promise<boolean>;
}

/**
 * Derives filtered and sorted pool items, unused item IDs, selection actions, jewel socket
 * slots, quick-equip slots, and multi-slot hover stat-diff previews for `ItemPool`.
 */
function usePoolView(
  props: PoolViewInput,
  list: { readonly filter: PoolFilterKind; readonly loadout: string; readonly sort: PoolSort },
): {
  readonly actions: PoolActions;
  /** IDs of all items of the build. */
  readonly allIds: readonly number[];
  /** Whether a drag can change the list order: the default order of all loadouts, as upstream. */
  readonly canReorder: boolean;
  readonly hoverDiffs: ReturnType<typeof useItemComparisons>;
  /** Slot that Ctrl+click equips an unequipped item into. */
  readonly quickEquipSlotOf: (item: BuildItemView) => string | undefined;
  readonly slots: readonly string[];
  readonly socketedIds: ReadonlySet<number>;
  /** IDs of the items that no item set or tree jewel socket uses. */
  readonly unusedIds: readonly number[];
  readonly visible: readonly BuildItemView[];
} {
  const { allItems, canEdit, game, jewelSockets, onDeleteItem } = props;
  const slots = useEquipmentSlots(game);
  const socketedIds = collectSocketedIds(jewelSockets);
  const visible = sortPoolItems(
    allItems.filter(
      (item) =>
        matchesPoolFilter(item, list.filter, socketedIds) &&
        inLoadout(item, props.sets, list.loadout),
    ),
    list.sort,
  );
  const actions = usePoolActions(allItems, socketedIds, onDeleteItem);
  const slotContext: PreviewSlotContext = {
    occupiedSlots: collectOccupiedSlots(allItems),
    slots,
    useSecondWeaponSet: props.useSecondWeaponSet,
  };
  const hoverDiffs = useItemComparisons(comparedItem(canEdit, actions.hoveredItem));
  return {
    actions,
    allIds: allItems.map((item) => item.id),
    canReorder: list.sort === "default" && list.loadout === ANY_LOADOUT,
    hoverDiffs,
    quickEquipSlotOf: (item) => quickEquipSlot(item, slotContext),
    slots,
    socketedIds,
    unusedIds: unusedItemIds(allItems, socketedIds),
    visible,
  };
}

/** The loadout filter choice of the item list, which falls back to any loadout. */
function useLoadoutChoice(sets: SetNames): readonly [string, (loadout: string) => void] {
  const [choice, setChoice] = useState(ANY_LOADOUT);
  return [shownLoadout(sets, choice), setChoice];
}

export { useLoadoutChoice, usePoolView };
export type { PoolFilter } from "./pool-slot";
export type { PoolSort } from "./list/pool-order";
export type { SetNames } from "./list/set-names";
