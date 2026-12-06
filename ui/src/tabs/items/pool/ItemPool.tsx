// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game, TreeJewelSocketView } from "../../../backend/types";
import {
  collectOccupiedSlots,
  collectSocketedIds,
  inferPoolPreviewSlot,
  isItemInUse,
  matchesPoolFilter,
  poolSlotsForGame,
} from "./pool-slot";
import { AddPoolItemForm } from "./AddPoolItemForm";
import { CardLayout } from "../card/CardLayout";
import type { ItemEditContext } from "../ItemControls";
import type { JSX } from "react";
import type { PoolFilter } from "./pool-slot";
import { PoolItemEditor } from "./PoolItemEditor";
import { PoolItemRow } from "./PoolItemRow";
import type { PreviewEquipFn } from "./use-item-diff-preview";
import { useExclusiveEdit } from "../editor-tools/item-edit-lock";
import { useItemDiffPreview } from "./use-item-diff-preview";
import { useState } from "react";

const FILTER_OPTIONS: readonly { readonly id: PoolFilter; readonly label: string }[] = [
  { id: "unequipped", label: "Unequipped" },
  { id: "jewels", label: "Jewels" },
  { id: "all", label: "All Items" },
];

const EMPTY_LENGTH = 0;
const INITIAL_REVISION = 0;

interface ItemPoolProps extends Omit<ItemEditContext, "craftOpen" | "onCraftOpenChange"> {
  readonly buildRevision?: number | undefined;
  readonly game: Game;
  readonly allItems: readonly BuildItemView[];
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly canEdit: boolean;
  readonly onAddItem: (rawText: string) => Promise<boolean>;
  readonly onUpdateItemById: (itemId: number, rawText: string) => Promise<boolean>;
  readonly onDeleteItem: (itemId: number) => Promise<boolean>;
  readonly onEquipPoolItem?: ((itemId: number, slot: string) => Promise<boolean>) | undefined;
  readonly onDuplicatePoolItem?: ((itemId: number) => Promise<boolean>) | undefined;
  readonly onPreviewEquip?: PreviewEquipFn | undefined;
}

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

function previewWhenIdle(
  editing: BuildItemView | undefined,
  hovered: BuildItemView | undefined,
): string | undefined {
  if (editing !== undefined) {
    return undefined;
  }
  return hovered?.raw;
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

function wrapRowAction<Args extends readonly unknown[]>(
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

function usePoolView(
  props: ItemPoolProps,
  filter: PoolFilter,
): {
  readonly actions: PoolActions;
  readonly hoverDiff: ReturnType<typeof useItemDiffPreview>;
  readonly slots: readonly string[];
  readonly socketedIds: ReadonlySet<number>;
  readonly visible: readonly BuildItemView[];
} {
  const { allItems, canEdit, game, jewelSockets, onDeleteItem, onPreviewEquip } = props;
  const slots = poolSlotsForGame(game);
  const socketedIds = collectSocketedIds(jewelSockets);
  const visible = allItems.filter((item) => matchesPoolFilter(item, filter, socketedIds));
  const actions = usePoolActions(allItems, socketedIds, onDeleteItem);
  const hoverDiff = useItemDiffPreview(previewHandlerWhenEditable(canEdit, onPreviewEquip), {
    rawText: actions.hoveredItem?.raw,
    revision: props.buildRevision ?? INITIAL_REVISION,
    slot: inferPoolPreviewSlot(actions.hoveredItem, {
      game,
      occupiedSlots: collectOccupiedSlots(allItems),
      slots,
    }),
  });
  return { actions, hoverDiff, slots, socketedIds, visible };
}

/** Unequipped item and tree jewel pool with equip, duplicate, craft/edit, and hover preview. */
function ItemPool(props: ItemPoolProps): JSX.Element {
  const [filter, setFilter] = useState<PoolFilter>("unequipped");
  const [craftOpen, setCraftOpen] = useState(false);
  const { runExclusive, saving: busy } = useExclusiveEdit();
  const { actions, hoverDiff, slots, socketedIds, visible } = usePoolView(props, filter);

  return (
    <section aria-label="Item and jewel pool" className="item-pool">
      <div className="item-pool-header">
        <h2>Item &amp; Jewel Pool</h2>
        <div className="form-row" role="group" aria-label="Filter item pool">
          {FILTER_OPTIONS.map((option) => (
            <button
              key={option.id}
              type="button"
              aria-pressed={filter === option.id}
              onClick={() => {
                setFilter(option.id);
              }}
            >
              {option.label}
            </button>
          ))}
        </div>
      </div>
      <AddPoolItemForm game={props.game} disabled={!props.canEdit} onAddItem={props.onAddItem} />
      {visible.length === EMPTY_LENGTH && <p className="muted">No matching items in pool.</p>}
      <CardLayout
        raw={previewWhenIdle(actions.editingItem, actions.hoveredItem)}
        deltas={hoverDiff?.deltas}
        diffSlot={hoverDiff?.slot}
      >
        <ul className="item-pool-list" aria-label="Pool items">
          {visible.map((item) => (
            <PoolItemRow
              key={item.id}
              item={item}
              slots={slots}
              canEdit={props.canEdit && !busy}
              confirming={actions.confirmDeleteId === item.id}
              socketedIds={socketedIds}
              onHover={actions.handleHover}
              onHoverEnd={actions.handleHoverEnd}
              onEdit={actions.handleEdit}
              onEquipToSlot={wrapRowAction(props.onEquipPoolItem, runExclusive)}
              onDuplicate={wrapRowAction(props.onDuplicatePoolItem, runExclusive)}
              onRequestDelete={actions.handleRequestDelete}
              onConfirmDelete={actions.handleConfirmDelete}
              onCancelDelete={actions.handleCancelDelete}
            />
          ))}
        </ul>
      </CardLayout>
      {actions.editingItem !== undefined && (
        <PoolItemEditor
          key={`${actions.editingItem.id}:${actions.editingItem.raw}`}
          buildRevision={props.buildRevision ?? INITIAL_REVISION}
          controlHandlers={props.controlHandlers}
          craftOpen={craftOpen}
          game={props.game}
          item={actions.editingItem}
          listBaseItems={props.listBaseItems}
          loaded={props.loaded ?? false}
          onClose={actions.handleCloseEditor}
          onCraftOpenChange={setCraftOpen}
          onSave={props.onUpdateItemById}
          rankAnoints={props.rankAnoints}
          anointRankSettings={props.anointRankSettings}
          runesCatalog={props.runesCatalog}
          tree={props.tree}
        />
      )}
    </section>
  );
}

export { ItemPool };
