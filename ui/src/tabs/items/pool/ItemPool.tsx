// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game, RuneOption, TreeJewelSocketView } from "../../../backend/types";
import { AddPoolItemForm } from "./AddPoolItemForm";
import type { ItemControlHandlers } from "../ItemControls";
import type { JSX } from "react";
import { PoolItemEditor } from "./PoolItemEditor";
import { PoolItemRow } from "./PoolItemRow";
import { useState } from "react";

type PoolFilter = "all" | "jewels" | "unequipped";

const FILTER_OPTIONS: readonly { readonly id: PoolFilter; readonly label: string }[] = [
  { id: "unequipped", label: "Unequipped" },
  { id: "jewels", label: "Jewels" },
  { id: "all", label: "All Items" },
];

interface ItemPoolProps {
  readonly game: Game;
  readonly allItems: readonly BuildItemView[];
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly runesCatalog?: readonly RuneOption[] | undefined;
  readonly controlHandlers?: ItemControlHandlers | undefined;
  readonly canEdit: boolean;
  readonly onAddItem: (rawText: string) => Promise<boolean>;
  readonly onUpdateItemById: (itemId: number, rawText: string) => Promise<boolean>;
  readonly onDeleteItem: (itemId: number) => Promise<boolean>;
}

const EMPTY_LENGTH = 0;

function isItemInUse(item: BuildItemView, socketedIds: ReadonlySet<number>): boolean {
  return item.used_in_sets.length > EMPTY_LENGTH || socketedIds.has(item.id);
}

function matchesFilter(
  item: BuildItemView,
  filter: PoolFilter,
  socketedIds: ReadonlySet<number>,
): boolean {
  if (filter === "jewels") {
    return item.is_jewel;
  }
  if (filter === "unequipped") {
    return !isItemInUse(item, socketedIds);
  }
  return true;
}

function collectSocketedIds(jewelSockets: readonly TreeJewelSocketView[]): ReadonlySet<number> {
  const ids = new Set<number>();
  for (const socket of jewelSockets) {
    if (socket.item_id !== null) {
      ids.add(socket.item_id);
    }
  }
  return ids;
}

interface PoolActions {
  readonly confirmDeleteId: number | undefined;
  readonly editingItem: BuildItemView | undefined;
  readonly handleCancelDelete: () => void;
  readonly handleCloseEditor: () => void;
  readonly handleConfirmDelete: (itemId: number) => void;
  readonly handleEdit: (itemId: number) => void;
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

function usePoolActions(
  allItems: readonly BuildItemView[],
  socketedIds: ReadonlySet<number>,
  onDeleteItem: (itemId: number) => Promise<boolean>,
): PoolActions {
  const [editingId, setEditingId] = useState<number>();
  const [confirmDeleteId, setConfirmDeleteId] = useState<number>();
  const [trackedItems, setTrackedItems] = useState(allItems);

  if (trackedItems !== allItems) {
    setTrackedItems(allItems);
    setEditingId(resolveIfPresent(allItems, editingId));
    setConfirmDeleteId(resolveIfPresent(allItems, confirmDeleteId));
  }

  function performDelete(itemId: number): void {
    if (editingId === itemId) {
      setEditingId(undefined);
    }
    setConfirmDeleteId(undefined);
    void onDeleteItem(itemId);
  }

  function handleRequestDelete(item: BuildItemView): void {
    if (isItemInUse(item, socketedIds)) {
      setConfirmDeleteId(item.id);
      return;
    }
    performDelete(item.id);
  }

  return {
    confirmDeleteId,
    editingItem: allItems.find((item) => item.id === editingId),
    handleCancelDelete: () => {
      setConfirmDeleteId(undefined);
    },
    handleCloseEditor: () => {
      setEditingId(undefined);
    },
    handleConfirmDelete: performDelete,
    handleEdit: setEditingId,
    handleRequestDelete,
  };
}

/** Unequipped item and tree jewel pool with create, edit-by-ID, and delete controls. */
function ItemPool({
  game,
  allItems,
  jewelSockets,
  runesCatalog,
  controlHandlers,
  canEdit,
  onAddItem,
  onUpdateItemById,
  onDeleteItem,
}: ItemPoolProps): JSX.Element {
  const [filter, setFilter] = useState<PoolFilter>("unequipped");
  const socketedIds = collectSocketedIds(jewelSockets);
  const visible = allItems.filter((item) => matchesFilter(item, filter, socketedIds));
  const actions = usePoolActions(allItems, socketedIds, onDeleteItem);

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
      <AddPoolItemForm game={game} disabled={!canEdit} onAddItem={onAddItem} />
      {visible.length === EMPTY_LENGTH && <p className="muted">No matching items in pool.</p>}
      <ul className="item-pool-list" aria-label="Pool items">
        {visible.map((item) => (
          <PoolItemRow
            key={item.id}
            item={item}
            canEdit={canEdit}
            confirming={actions.confirmDeleteId === item.id}
            socketedIds={socketedIds}
            onEdit={actions.handleEdit}
            onRequestDelete={actions.handleRequestDelete}
            onConfirmDelete={actions.handleConfirmDelete}
            onCancelDelete={actions.handleCancelDelete}
          />
        ))}
      </ul>
      {actions.editingItem !== undefined && (
        <PoolItemEditor
          key={`${actions.editingItem.id}:${actions.editingItem.raw}`}
          game={game}
          item={actions.editingItem}
          runesCatalog={runesCatalog}
          controlHandlers={controlHandlers}
          onSave={onUpdateItemById}
          onClose={actions.handleCloseEditor}
        />
      )}
    </section>
  );
}

export { ItemPool };
