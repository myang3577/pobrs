// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  BuildItemView,
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelCraftSpec,
  Game,
  TreeJewelSocketView,
} from "../../../backend/types";
import type { PoolFilter, PoolSort, PreviewEquipFn } from "./use-pool-actions";
import { AddPoolItemForm } from "./AddPoolItemForm";
import { CardLayout } from "../card/CardLayout";
import type { ItemEditContext } from "../ItemControls";
import type { JSX } from "react";
import { PoolItemEditor } from "./PoolItemEditor";
import { PoolItemRow } from "./list/PoolItemRow";
import { PoolListToolbar } from "./list/PoolListToolbar";
import { useExclusiveEdit } from "../editor-tools/item-edit-lock";
import { usePoolView } from "./use-pool-actions";
import { useState } from "react";

const FILTER_OPTIONS: readonly { readonly id: PoolFilter; readonly label: string }[] = [
  { id: "unequipped", label: "Unequipped" },
  { id: "jewels", label: "Jewels" },
  { id: "all", label: "All Items" },
];

const EMPTY_LENGTH = 0;
const INITIAL_REVISION = 0;

interface ItemPoolProps extends Omit<
  ItemEditContext,
  "affixOpen" | "craftOpen" | "onAffixOpenChange" | "onCraftOpenChange"
> {
  readonly buildRevision?: number | undefined;
  readonly game: Game;
  readonly allItems: readonly BuildItemView[];
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly useSecondWeaponSet?: boolean | undefined;
  readonly canEdit: boolean;
  readonly clusterCrafter?:
    | {
        readonly clusterJewelAffixes: (
          baseName: string,
          skillId: string,
        ) => Promise<ClusterJewelAffixPool>;
        readonly clusterJewelCatalog: () => Promise<ClusterJewelCatalog>;
        readonly handleCraftClusterJewel: (
          spec: ClusterJewelCraftSpec,
        ) => Promise<string | undefined>;
      }
    | undefined;
  readonly onAddItem: (rawText: string) => Promise<boolean>;
  readonly onUpdateItemById: (itemId: number, rawText: string) => Promise<boolean>;
  readonly onDeleteItem: (itemId: number) => Promise<boolean>;
  readonly onDeleteItems?: ((itemIds: readonly number[]) => Promise<boolean>) | undefined;
  readonly onEquipPoolItem?: ((itemId: number, slot: string) => Promise<boolean>) | undefined;
  readonly onDuplicatePoolItem?: ((itemId: number) => Promise<boolean>) | undefined;
  readonly onShareItem?: ((itemId: number) => void) | undefined;
  readonly onPreviewEquip?: PreviewEquipFn | undefined;
}

function previewWhenIdle(
  editing: BuildItemView | undefined,
  hovered: BuildItemView | undefined,
): BuildItemView | undefined {
  if (editing !== undefined) {
    return undefined;
  }
  return hovered;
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

/** Deletes the items sequentially and stops on the first failure. */
async function deleteItems(
  itemIds: readonly number[],
  onDeleteItem: (itemId: number) => Promise<boolean>,
): Promise<boolean> {
  for (const itemId of itemIds) {
    try {
      // Deletes must run one at a time so an early failure halts the rest.
      // oxlint-disable-next-line eslint/no-await-in-loop
      if (!(await onDeleteItem(itemId))) {
        return false;
      }
    } catch {
      return false;
    }
  }
  return true;
}

function deleteUnusedAction(
  itemIds: readonly number[],
  onDeleteItems: ItemPoolProps["onDeleteItems"],
  onDeleteItem: ItemPoolProps["onDeleteItem"],
): () => Promise<boolean> {
  if (onDeleteItems !== undefined) {
    return async () => onDeleteItems(itemIds);
  }
  return async () => deleteItems(itemIds, onDeleteItem);
}

function renderFilterButtons(
  filter: PoolFilter,
  onFilterChange: (filter: PoolFilter) => void,
): JSX.Element {
  return (
    <div className="form-row" role="group" aria-label="Filter item pool">
      {FILTER_OPTIONS.map((option) => (
        <button
          key={option.id}
          type="button"
          aria-pressed={filter === option.id}
          onClick={() => {
            onFilterChange(option.id);
          }}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

/**
 * Unequipped item and tree jewel pool with sort, `Delete Unused`, equip, Ctrl+click quick-equip,
 * duplicate, craft/edit, and hover preview.
 */
function ItemPool(props: ItemPoolProps): JSX.Element {
  const [filter, setFilter] = useState<PoolFilter>("unequipped");
  const [sort, setSort] = useState<PoolSort>("default");
  const [craftOpen, setCraftOpen] = useState(false);
  const [affixOpen, setAffixOpen] = useState(false);
  const { runExclusive, saving: busy } = useExclusiveEdit();
  const view = usePoolView(props, { filter, sort });
  const { socketSlots, actions, hoverDiffs, slots, socketedIds, unusedIds } = view;
  const previewed = previewWhenIdle(actions.editingItem, actions.hoveredItem);

  return (
    <section aria-label="Item and jewel pool" className="item-pool">
      <div className="item-pool-header">
        <h2>Item &amp; Jewel Pool</h2>
        {renderFilterButtons(filter, setFilter)}
        <PoolListToolbar
          sort={sort}
          confirmKey={unusedIds.join(",")}
          unusedCount={unusedIds.length}
          canEdit={props.canEdit && !busy}
          onSortChange={setSort}
          onDeleteUnused={() => {
            void runExclusive(
              deleteUnusedAction(unusedIds, props.onDeleteItems, props.onDeleteItem),
            );
          }}
        />
      </div>
      <AddPoolItemForm
        clusterCrafter={props.clusterCrafter}
        game={props.game}
        jewelSockets={props.jewelSockets}
        loaded={props.loaded}
        disabled={!props.canEdit}
        onAddItem={props.onAddItem}
      />
      {view.visible.length === EMPTY_LENGTH && <p className="muted">No matching items in pool.</p>}
      <CardLayout
        raw={previewed?.raw}
        base={previewed?.craft_state}
        itemId={previewed?.id}
        diffs={hoverDiffs}
      >
        <ul className="item-pool-list" aria-label="Pool items">
          {view.visible.map((item) => (
            <PoolItemRow
              key={item.id}
              item={item}
              game={props.game}
              quickEquipSlot={view.quickEquipSlotOf(item)}
              slots={slots}
              socketSlots={socketSlots}
              canEdit={props.canEdit && !busy}
              confirming={actions.confirmDeleteId === item.id}
              socketedIds={socketedIds}
              onHover={actions.handleHover}
              onHoverEnd={actions.handleHoverEnd}
              onEdit={actions.handleEdit}
              onEquipToSlot={wrapRowAction(props.onEquipPoolItem, runExclusive)}
              onDuplicate={wrapRowAction(props.onDuplicatePoolItem, runExclusive)}
              onShare={props.onShareItem}
              onRequestDelete={actions.handleRequestDelete}
              onConfirmDelete={actions.handleConfirmDelete}
              onCancelDelete={actions.handleCancelDelete}
            />
          ))}
        </ul>
      </CardLayout>
      {actions.editingItem !== undefined && (
        <PoolItemEditor
          key={actions.editingItem.id}
          affixOpen={affixOpen}
          availableItemAffixes={props.availableItemAffixes}
          buildRevision={props.buildRevision ?? INITIAL_REVISION}
          controlHandlers={props.controlHandlers}
          craftOpen={craftOpen}
          game={props.game}
          item={actions.editingItem}
          listBaseItems={props.listBaseItems}
          loaded={props.loaded ?? false}
          onAffixOpenChange={setAffixOpen}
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
