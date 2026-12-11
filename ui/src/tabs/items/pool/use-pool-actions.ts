// Props carry readonly pool item lists and delete callbacks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game, TreeJewelSocketView } from "../../../backend/types";
import {
  collectEquippedTitles,
  collectOccupiedSlots,
  collectSocketSlots,
  collectSocketedIds,
  isItemInUse,
  matchesPoolFilter,
  poolPreviewSlots,
  quickEquipSlot,
} from "./pool-slot";
import { sortPoolItems, unusedItemIds } from "./list/pool-order";
import type { PoolSort } from "./list/pool-order";
import type { PreviewEquipFn } from "./use-item-diff-preview";
import type { PreviewSlotContext } from "./pool-slot";
import { useEquipmentSlots } from "../doll/equipment-slots";
import { useItemDiffSections } from "./use-item-diff-preview";
import { useState } from "react";

type PoolFilterKind = "all" | "jewels" | "unequipped";

const INITIAL_REVISION = 0;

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

function previewHandlerWhenEditable(
  canEdit: boolean,
  onPreviewEquip: PreviewEquipFn | undefined,
): PreviewEquipFn | undefined {
  if (!canEdit) {
    return undefined;
  }
  return onPreviewEquip;
}

interface PoolViewInput {
  readonly allItems: readonly BuildItemView[];
  readonly buildRevision?: number | undefined;
  readonly canEdit: boolean;
  readonly game: Game;
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly useSecondWeaponSet?: boolean | undefined;
  readonly onDeleteItem: (itemId: number) => Promise<boolean>;
  readonly onPreviewEquip?: PreviewEquipFn | undefined;
}

/**
 * Derives filtered and sorted pool items, unused item IDs, selection actions, jewel socket
 * slots, quick-equip slots, and multi-slot hover stat-diff previews for `ItemPool`.
 */
function usePoolView(
  props: PoolViewInput,
  list: { readonly filter: PoolFilterKind; readonly sort: PoolSort },
): {
  readonly socketSlots: readonly string[];
  readonly actions: PoolActions;
  readonly hoverDiffs: ReturnType<typeof useItemDiffSections>;
  /** Slot that Ctrl+click equips an unequipped item into. */
  readonly quickEquipSlotOf: (item: BuildItemView) => string | undefined;
  readonly slots: readonly string[];
  readonly socketedIds: ReadonlySet<number>;
  /** IDs of the items that no item set or tree jewel socket uses. */
  readonly unusedIds: readonly number[];
  readonly visible: readonly BuildItemView[];
} {
  const { allItems, canEdit, game, jewelSockets, onDeleteItem, onPreviewEquip } = props;
  const slots = useEquipmentSlots(game);
  const socketedIds = collectSocketedIds(jewelSockets);
  const visible = sortPoolItems(
    allItems.filter((item) => matchesPoolFilter(item, list.filter, socketedIds)),
    list.sort,
  );
  const actions = usePoolActions(allItems, socketedIds, onDeleteItem);
  const socketSlots = collectSocketSlots(game, slots, allItems);
  const slotContext: PreviewSlotContext = {
    game,
    occupiedSlots: collectOccupiedSlots(allItems),
    slots,
    socketSlots,
    useSecondWeaponSet: props.useSecondWeaponSet,
  };
  const hoverDiffs = useItemDiffSections(previewHandlerWhenEditable(canEdit, onPreviewEquip), {
    rawText: actions.hoveredItem?.raw,
    replaced: collectEquippedTitles(allItems),
    revision: props.buildRevision ?? INITIAL_REVISION,
    slots: poolPreviewSlots(actions.hoveredItem, slotContext),
  });
  return {
    actions,
    hoverDiffs,
    quickEquipSlotOf: (item) => quickEquipSlot(item, slotContext),
    slots,
    socketSlots,
    socketedIds,
    unusedIds: unusedItemIds(allItems, socketedIds),
    visible,
  };
}

export { usePoolView };
export type { PoolFilter } from "./pool-slot";
export type { PoolSort } from "./list/pool-order";
export type { PreviewEquipFn } from "./use-item-diff-preview";
