// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game, TreeJewelSocketView } from "../../../backend/types";
import { allowItemDrop, takeDraggedItem } from "./list/item-drag";
import { useLoadoutChoice, usePoolView } from "./use-pool-actions";
import type { DraggedItem } from "./list/item-drag";
import type { ItemEditContext } from "../ItemControls";
import type { JSX } from "react";
import type { PoolCommands } from "./list/use-pool-commands";
import { PoolItemOverlays } from "./PoolItemOverlays";
import { PoolListRows } from "./list/PoolListRows";
import { PoolListToolbar } from "./list/PoolListToolbar";
import type { SetNames } from "./use-pool-actions";
import { usePoolCommands } from "./list/use-pool-commands";

const DEFAULT_WEAPON_SET = 1;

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
  readonly weaponSet?: number | undefined;
  readonly canEdit: boolean;
  readonly onAddItem: (rawText: string) => Promise<boolean>;
  readonly onAddSharedItem?: ((sharedId: number) => Promise<boolean>) | undefined;
  readonly onUpdateItemById: (itemId: number, rawText: string) => Promise<boolean>;
  readonly onDeleteItem: (itemId: number) => Promise<boolean>;
  readonly onDeleteItems: (itemIds: readonly number[]) => Promise<boolean>;
  readonly onSortItems?: (() => Promise<boolean>) | undefined;
  readonly onEquipPoolItem?: ((itemId: number, slot: string) => Promise<boolean>) | undefined;
  readonly onUnequipSlot?: ((slot: string) => Promise<boolean>) | undefined;
  /** Moves an item before another in the item list (`beforeId`), as a drag in the list does. */
  readonly onMoveItem?: ((itemId: number, beforeId: number) => Promise<boolean>) | undefined;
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

function acceptsExternalDrop(
  dropped: DraggedItem,
  canEdit: boolean,
  commands: PoolCommands,
): boolean {
  if (!canEdit) {
    return false;
  }
  return (
    (dropped.kind === "catalog" && commands.handleDropCatalog !== undefined) ||
    (dropped.kind === "shared" && commands.handleDropShared !== undefined)
  );
}

function dispatchExternalDrop(dropped: DraggedItem, commands: PoolCommands): void {
  if (dropped.kind === "catalog") {
    commands.handleDropCatalog?.(dropped.raw);
    return;
  }
  if (dropped.kind === "shared") {
    commands.handleDropShared?.(dropped.id);
  }
}

/**
 * Upstream `ItemListControl`: loadout filter, Sort, Del Unused, Del All, Delete, and the build's
 * all-items list with drag-and-drop, Ctrl+click equip/unequip, double-click edit, and hover diffs.
 */
function ItemPool(props: ItemPoolProps): JSX.Element {
  const [loadout, setLoadout] = useLoadoutChoice(props.sets);
  const commands = usePoolCommands(props);
  const canEdit = props.canEdit && !commands.busy;
  const view = usePoolView(
    {
      allItems: props.allItems,
      canEdit: props.canEdit,
      game: props.game,
      jewelSockets: props.jewelSockets,
      onDeleteAll: commands.handleDeleteAll,
      onDeleteItem: commands.handleDeleteItem,
      sets: props.sets,
    },
    loadout,
  );
  const { actions } = view;

  function accepts(dropped: DraggedItem): boolean {
    return acceptsExternalDrop(dropped, canEdit, commands);
  }

  return (
    // Drop zone accepts items dragged from databases or the shared list into the build.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <section
      aria-label="Item and jewel pool"
      className="item-pool"
      onDragOver={(event) => {
        allowItemDrop(event, accepts);
      }}
      onDrop={(event) => {
        const dropped = takeDraggedItem(event, accepts);
        if (dropped !== undefined) {
          dispatchExternalDrop(dropped, commands);
        }
      }}
    >
      <PoolListToolbar
        loadout={loadout}
        sets={props.sets}
        onLoadoutChange={setLoadout}
        itemCount={view.allIds.length}
        unusedCount={view.unusedIds.length}
        hasSelection={actions.selectedItem !== undefined}
        canEdit={canEdit}
        onSort={commands.handleSortItems}
        onDeleteUnused={() => {
          commands.handleDeleteItems(view.unusedIds);
        }}
        onDeleteAll={actions.handleRequestDeleteAll}
        onDeleteSelected={() => {
          if (actions.selectedItem !== undefined) {
            actions.handleRequestDelete(actions.selectedItem);
          }
        }}
      />
      <PoolListRows
        game={props.game}
        totalItems={props.allItems.length}
        visible={view.visible}
        selectedId={actions.selectedItem?.id}
        previewed={previewWhenIdle(actions.editingItem, actions.hoveredItem)}
        hoverDiffs={view.hoverDiffs}
        weaponSet={props.weaponSet ?? DEFAULT_WEAPON_SET}
        canEdit={canEdit}
        canReorder={view.canReorder}
        socketedIds={view.socketedIds}
        sets={props.sets}
        commands={commands}
        onSelect={actions.handleSelect}
        onHover={actions.handleHover}
        onHoverEnd={actions.handleHoverEnd}
        onEdit={actions.handleEdit}
        onRequestDelete={actions.handleRequestDelete}
      />
      <PoolItemOverlays
        confirm={actions.confirm}
        edit={props}
        editingItem={actions.editingItem}
        game={props.game}
        onCloseConfirm={actions.handleCloseConfirm}
        onCloseEditor={actions.handleCloseEditor}
        onSave={props.onUpdateItemById}
      />
    </section>
  );
}

export { ItemPool };
