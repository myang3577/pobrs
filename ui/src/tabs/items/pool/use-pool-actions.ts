// Props carry readonly pool item lists and delete callbacks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ANY_LOADOUT, inLoadout, shownLoadout } from "./list/loadout-filter";
import type {
  BuildItemView,
  ComparedItem,
  Game,
  TreeJewelSocketView,
} from "../../../backend/types";
import { collectSocketedIds, deleteConfirmMessage, unusedItemIds } from "./pool-slot";
import type { SetNames } from "./list/set-names";
import { useItemComparisons } from "../card/computed/use-item-comparisons";
import { useState } from "react";

interface PendingConfirm {
  readonly title: string;
  readonly message: string;
  readonly handleConfirm: () => void;
}

interface PoolActions {
  readonly confirm: PendingConfirm | undefined;
  readonly editingItem: BuildItemView | undefined;
  readonly hoveredItem: BuildItemView | undefined;
  readonly selectedItem: BuildItemView | undefined;
  readonly handleCloseConfirm: () => void;
  readonly handleCloseEditor: () => void;
  readonly handleEdit: (itemId: number) => void;
  readonly handleHover: (item: BuildItemView) => void;
  readonly handleHoverEnd: () => void;
  readonly handleRequestDelete: (item: BuildItemView) => void;
  readonly handleRequestDeleteAll: () => void;
  readonly handleSelect: (itemId: number) => void;
}

function resolveIfPresent(
  items: readonly BuildItemView[],
  id: number | undefined,
): number | undefined {
  if (id === undefined || !items.some((item) => item.id === id)) {
    return undefined;
  }
  return id;
}

interface PoolSelectionState {
  readonly editingId: number | undefined;
  readonly hoveredId: number | undefined;
  readonly selectedId: number | undefined;
  readonly items: readonly BuildItemView[];
}

function pruneSelection(
  prev: PoolSelectionState,
  allItems: readonly BuildItemView[],
): PoolSelectionState {
  return {
    editingId: resolveIfPresent(allItems, prev.editingId),
    hoveredId: resolveIfPresent(allItems, prev.hoveredId),
    items: allItems,
    selectedId: resolveIfPresent(allItems, prev.selectedId),
  };
}

interface PoolActionHandlers {
  readonly game: Game;
  readonly allItems: readonly BuildItemView[];
  readonly visible: readonly BuildItemView[];
  readonly sets: SetNames;
  readonly socketedIds: ReadonlySet<number>;
  readonly onDeleteItem: (itemId: number) => void;
  readonly onDeleteAll: () => void;
}

function clearIfId(current: number | undefined, removedId: number): number | undefined {
  if (current === removedId) {
    return undefined;
  }
  return current;
}

function usePoolActions(input: PoolActionHandlers): PoolActions {
  const { allItems, game, onDeleteAll, onDeleteItem, sets, socketedIds, visible } = input;
  const [state, setState] = useState<PoolSelectionState>({
    editingId: undefined,
    hoveredId: undefined,
    items: allItems,
    selectedId: undefined,
  });
  const [confirm, setConfirm] = useState<PendingConfirm>();

  if (state.items !== allItems) {
    setState(pruneSelection(state, allItems));
  }

  function performDelete(itemId: number): void {
    setState({
      ...state,
      editingId: clearIfId(state.editingId, itemId),
      selectedId: clearIfId(state.selectedId, itemId),
    });
    onDeleteItem(itemId);
  }

  function handleRequestDelete(item: BuildItemView): void {
    const message = deleteConfirmMessage(item, { game, sets, socketedIds });
    if (message !== undefined) {
      setConfirm({
        handleConfirm: () => {
          performDelete(item.id);
        },
        message,
        title: "Delete Item",
      });
      return;
    }
    performDelete(item.id);
  }

  function handleRequestDeleteAll(): void {
    setConfirm({
      handleConfirm: () => {
        setState({ ...state, editingId: undefined, selectedId: undefined });
        onDeleteAll();
      },
      message: "Are you sure you want to delete all items in this build?",
      title: "Delete All",
    });
  }

  return {
    confirm,
    editingItem: allItems.find((item) => item.id === state.editingId),
    handleCloseConfirm: () => {
      setConfirm(undefined);
    },
    handleCloseEditor: () => {
      setState({ ...state, editingId: undefined });
    },
    handleEdit: (editingId) => {
      setState({ ...state, editingId, selectedId: editingId });
    },
    handleHover: (item) => {
      setState({ ...state, hoveredId: item.id });
    },
    handleHoverEnd: () => {
      setState({ ...state, hoveredId: undefined });
    },
    handleRequestDelete,
    handleRequestDeleteAll,
    handleSelect: (selectedId) => {
      setState({ ...state, selectedId });
    },
    hoveredItem: allItems.find((item) => item.id === state.hoveredId),
    selectedItem: visible.find((item) => item.id === state.selectedId),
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
  readonly onDeleteItem: (itemId: number) => void;
  readonly onDeleteAll: () => void;
}

/**
 * Derives filtered build items, unused item IDs, selection and confirm dialog state, and hover
 * stat-diff previews for `ItemPool`.
 */
function usePoolView(
  props: PoolViewInput,
  loadout: string,
): {
  readonly actions: PoolActions;
  /** IDs of all items of the build. */
  readonly allIds: readonly number[];
  /** Whether a drag can change the list order: Any Loadout, as upstream. */
  readonly canReorder: boolean;
  readonly hoverDiffs: ReturnType<typeof useItemComparisons>;
  readonly socketedIds: ReadonlySet<number>;
  /** IDs of the items that no item set or tree jewel socket uses. */
  readonly unusedIds: readonly number[];
  readonly visible: readonly BuildItemView[];
} {
  const { allItems, canEdit, game, jewelSockets, onDeleteAll, onDeleteItem, sets } = props;
  const socketedIds = collectSocketedIds(jewelSockets);
  const visible = allItems.filter((item) =>
    inLoadout(item, { choice: loadout, sets, socketedIds }),
  );
  const actions = usePoolActions({
    allItems,
    game,
    onDeleteAll,
    onDeleteItem,
    sets,
    socketedIds,
    visible,
  });
  const hoverDiffs = useItemComparisons(comparedItem(canEdit, actions.hoveredItem));
  return {
    actions,
    allIds: allItems.map((item) => item.id),
    canReorder: loadout === ANY_LOADOUT,
    hoverDiffs,
    socketedIds,
    unusedIds: unusedItemIds(allItems, socketedIds),
    visible,
  };
}

/** The loadout filter choice of the item list, which falls back to Any Loadout. */
function useLoadoutChoice(sets: SetNames): readonly [string, (loadout: string) => void] {
  const [choice, setChoice] = useState(ANY_LOADOUT);
  return [shownLoadout(sets, choice), setChoice];
}

export { useLoadoutChoice, usePoolView };
export type { PendingConfirm };
export type { SetNames } from "./list/set-names";
