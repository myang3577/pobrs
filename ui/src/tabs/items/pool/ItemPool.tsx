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
import { AddPoolItemForm } from "./AddPoolItemForm";
import { CardLayout } from "../card/CardLayout";
import type { ItemEditContext } from "../ItemControls";
import type { JSX } from "react";
import type { PoolFilter } from "./use-pool-actions";
import { PoolItemEditor } from "./PoolItemEditor";
import { PoolItemRow } from "./PoolItemRow";
import type { PreviewEquipFn } from "./use-item-diff-preview";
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
  readonly onEquipPoolItem?: ((itemId: number, slot: string) => Promise<boolean>) | undefined;
  readonly onDuplicatePoolItem?: ((itemId: number) => Promise<boolean>) | undefined;
  readonly onPreviewEquip?: PreviewEquipFn | undefined;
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

/** Unequipped item and tree jewel pool with equip, duplicate, craft/edit, and hover preview. */
function ItemPool(props: ItemPoolProps): JSX.Element {
  const [filter, setFilter] = useState<PoolFilter>("unequipped");
  const [craftOpen, setCraftOpen] = useState(false);
  const [affixOpen, setAffixOpen] = useState(false);
  const { runExclusive, saving: busy } = useExclusiveEdit();
  const { abyssalSlots, actions, hoverDiffs, slots, socketedIds, visible } = usePoolView(
    props,
    filter,
  );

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
      <AddPoolItemForm
        clusterCrafter={props.clusterCrafter}
        game={props.game}
        jewelSockets={props.jewelSockets}
        loaded={props.loaded}
        disabled={!props.canEdit}
        onAddItem={props.onAddItem}
      />
      {visible.length === EMPTY_LENGTH && <p className="muted">No matching items in pool.</p>}
      <CardLayout
        raw={previewWhenIdle(actions.editingItem, actions.hoveredItem)}
        diffs={hoverDiffs}
      >
        <ul className="item-pool-list" aria-label="Pool items">
          {visible.map((item) => (
            <PoolItemRow
              key={item.id}
              item={item}
              slots={slots}
              abyssalSlots={abyssalSlots}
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
