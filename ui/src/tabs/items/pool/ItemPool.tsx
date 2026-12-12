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
import type { PoolFilter, PoolSort, SetNames } from "./use-pool-actions";
import { useLoadoutChoice, usePoolView } from "./use-pool-actions";
import { AddPoolItemForm } from "./AddPoolItemForm";
import { CardLayout } from "../card/CardLayout";
import type { ItemEditContext } from "../ItemControls";
import type { JSX } from "react";
import { PoolItemEditor } from "./PoolItemEditor";
import { PoolItemRow } from "./list/PoolItemRow";
import { PoolListToolbar } from "./list/PoolListToolbar";
import { useExclusiveEdit } from "../editor-tools/item-edit-lock";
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
  /** The item sets and tree specs of the build, for their names. */
  readonly sets: SetNames;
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
  readonly onDeleteItems: (itemIds: readonly number[]) => Promise<boolean>;
  readonly onEquipPoolItem?: ((itemId: number, slot: string) => Promise<boolean>) | undefined;
  readonly onDuplicatePoolItem?: ((itemId: number) => Promise<boolean>) | undefined;
  /** Moves an item before another in the item list (`beforeId`), as a drag in the list does. */
  readonly onMoveItem?: ((itemId: number, beforeId: number) => Promise<boolean>) | undefined;
  readonly onShareItem?: ((itemId: number) => void) | undefined;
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

/** The move of a dropped item, while a drag can change the list order. */
function movableOrder(
  canReorder: boolean,
  onMoveItem: ItemPoolProps["onMoveItem"],
  runExclusive: (edit: () => Promise<boolean>) => Promise<boolean>,
): ((itemId: number, beforeId: number) => void) | undefined {
  if (!canReorder) {
    return undefined;
  }
  return wrapRowAction(onMoveItem, runExclusive);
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
 * Unequipped item and tree jewel pool with sort, bulk delete, equip, Ctrl+click quick-equip,
 * duplicate, craft/edit, and hover preview.
 */
function ItemPool(props: ItemPoolProps): JSX.Element {
  const [filter, setFilter] = useState<PoolFilter>("unequipped");
  const [sort, setSort] = useState<PoolSort>("default");
  const [loadout, setLoadout] = useLoadoutChoice(props.sets);
  const [craftOpen, setCraftOpen] = useState(false);
  const [affixOpen, setAffixOpen] = useState(false);
  const { runExclusive, saving: busy } = useExclusiveEdit();
  const view = usePoolView(props, { filter, loadout, sort });
  const { actions, hoverDiffs, slots, socketedIds, unusedIds } = view;
  const previewed = previewWhenIdle(actions.editingItem, actions.hoveredItem);

  return (
    <section aria-label="Item and jewel pool" className="item-pool">
      <div className="item-pool-header">
        <h2>Item &amp; Jewel Pool</h2>
        {renderFilterButtons(filter, setFilter)}
        <PoolListToolbar
          loadout={loadout}
          sets={props.sets}
          onLoadoutChange={setLoadout}
          sort={sort}
          allIds={view.allIds}
          unusedIds={unusedIds}
          canEdit={props.canEdit && !busy}
          onSortChange={setSort}
          onDelete={(ids) => {
            void runExclusive(async () => props.onDeleteItems(ids));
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
              quickEquipSlot={view.quickEquipSlotOf(item)}
              slots={slots}
              canEdit={props.canEdit && !busy}
              confirming={actions.confirmDeleteId === item.id}
              socketedIds={socketedIds}
              sets={props.sets}
              onHover={actions.handleHover}
              onHoverEnd={actions.handleHoverEnd}
              onEdit={actions.handleEdit}
              onEquipToSlot={wrapRowAction(props.onEquipPoolItem, runExclusive)}
              onDuplicate={wrapRowAction(props.onDuplicatePoolItem, runExclusive)}
              onMoveBefore={movableOrder(view.canReorder, props.onMoveItem, runExclusive)}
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
