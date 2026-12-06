// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Tauri payloads use null for Option::None.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game, TreeJewelSocketView } from "../../../backend/types";
import { AddPoolItemForm } from "./AddPoolItemForm";
import type { JSX } from "react";
import { PoolItemEditor } from "./PoolItemEditor";
import { useState } from "react";

type PoolFilter = "all" | "jewels" | "unequipped";

const FILTER_OPTIONS: readonly { readonly id: PoolFilter; readonly label: string }[] = [
  { id: "unequipped", label: "Unequipped & Jewels" },
  { id: "jewels", label: "Jewels" },
  { id: "all", label: "All Items" },
];

interface ItemPoolProps {
  readonly game: Game;
  readonly allItems: readonly BuildItemView[];
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly canEdit: boolean;
  readonly onAddItem: (rawText: string) => Promise<boolean>;
  readonly onUpdateItemById: (itemId: number, rawText: string) => Promise<boolean>;
  readonly onDeleteItem: (itemId: number) => Promise<boolean>;
}

function matchesFilter(item: BuildItemView, filter: PoolFilter): boolean {
  if (filter === "jewels") {
    return item.is_jewel;
  }
  if (filter === "unequipped") {
    return item.equipped_slot === null;
  }
  return true;
}

function statusLabelOf(item: BuildItemView, socketedIds: ReadonlySet<number>): string {
  if (item.equipped_slot !== null) {
    return `Equipped: ${item.equipped_slot}`;
  }
  if (socketedIds.has(item.id)) {
    return "Socketed";
  }
  return "Unequipped";
}

const EMPTY_LENGTH = 0;

function collectSocketedIds(jewelSockets: readonly TreeJewelSocketView[]): ReadonlySet<number> {
  const ids = new Set<number>();
  for (const socket of jewelSockets) {
    if (socket.item_id !== null) {
      ids.add(socket.item_id);
    }
  }
  return ids;
}

/** Unequipped item and tree jewel pool with create, edit-by-ID, and delete controls. */
function ItemPool({
  game,
  allItems,
  jewelSockets,
  canEdit,
  onAddItem,
  onUpdateItemById,
  onDeleteItem,
}: ItemPoolProps): JSX.Element {
  const [filter, setFilter] = useState<PoolFilter>("unequipped");
  const [editingId, setEditingId] = useState<number>();
  const socketedIds = collectSocketedIds(jewelSockets);
  const visible = allItems.filter((item) => matchesFilter(item, filter));
  const editingItem = allItems.find((item) => item.id === editingId);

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
          <li key={item.id} className="item-pool-row">
            <div className="item-pool-info">
              <strong>{item.title}</strong>
              <span className="item-pool-badge">{statusLabelOf(item, socketedIds)}</span>
              {item.is_jewel && <span className="item-pool-badge">Jewel</span>}
            </div>
            <div className="form-row">
              <button
                type="button"
                disabled={!canEdit}
                aria-label={`Edit ${item.title}`}
                onClick={() => {
                  setEditingId(item.id);
                }}
              >
                Edit
              </button>
              <button
                type="button"
                disabled={!canEdit}
                aria-label={`Delete ${item.title}`}
                onClick={() => {
                  void onDeleteItem(item.id);
                }}
              >
                Delete
              </button>
            </div>
          </li>
        ))}
      </ul>
      {editingItem !== undefined && (
        <PoolItemEditor
          key={`${editingItem.id}:${editingItem.raw}`}
          item={editingItem}
          onSave={onUpdateItemById}
          onClose={() => {
            setEditingId(undefined);
          }}
        />
      )}
    </section>
  );
}

export { ItemPool };
