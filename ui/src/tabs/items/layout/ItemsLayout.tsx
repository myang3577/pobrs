import { EquipCustomItemForm } from "../EquipCustomItemForm";
import { EquipmentColumn } from "./EquipmentColumn";
import { EquippedItemEditor } from "./EquippedItemEditor";
import { ItemPool } from "../pool/ItemPool";
import type { ItemsTabProps } from "./items-tab-props";
import type { JSX } from "react";
import { SharedItemList } from "../pool/shared/SharedItemList";
import { UniqueBrowser } from "../uniques/UniqueBrowser";
import { useCustomFormView } from "../editor-tools/use-custom-form-view";
import type { useItemsTabState } from "../../use-items-tab";

const FIRST_WEAPON_SET = 1;
const NO_SOCKETS: NonNullable<ItemsTabProps["build"]>["jewel_sockets"] = [];

/**
 * The 3 columns of upstream `ItemsTab`: the equipment slots; the item list and the item databases;
 * the item editor and the shared items.
 */
function ItemsLayout({
  tab,
  view,
}: {
  readonly tab: ItemsTabProps;
  readonly view: ReturnType<typeof useItemsTabState>;
}): JSX.Element {
  const { build, buildRevision, edits, listBaseItems, loaded } = tab;
  const canEdit = build !== undefined;
  const creation = useCustomFormView({
    buildRevision,
    canEdit,
    game: view.activeGame,
    items: view.items,
    listBaseItems,
    loaded,
    onAddToPool: edits.handleAddItem,
    onEquip: edits.handleEquipCustomItem,
    onEquipped: view.handleSelectSlot,
    onMigrate: edits.handleMigrateItemText,
    onPreviewEquip: edits.handlePreviewEquipItem,
  });
  return (
    <section aria-label="Items" className="tab-panel">
      <div className="items-layout">
        <EquipmentColumn
          tab={tab}
          game={view.activeGame}
          build={build}
          slots={view.equipmentSlots}
          onSelect={view.handleSelectSlot}
        />
        <div className="items-inventory">
          <ItemPool
            buildRevision={buildRevision}
            game={view.activeGame}
            loaded={loaded}
            allItems={view.allItems}
            jewelSockets={build?.jewel_sockets ?? NO_SOCKETS}
            sets={view.setNames}
            weaponSet={build?.weapon_set ?? FIRST_WEAPON_SET}
            tree={tab.tree}
            listBaseItems={listBaseItems}
            availableItemAffixes={tab.availableItemAffixes}
            rankAnoints={tab.rankAnoints}
            anointRankSettings={view.anointRankSettings}
            runesCatalog={view.runes}
            controlHandlers={edits}
            canEdit={canEdit}
            clusterCrafter={view.clusterCrafter}
            onAddItem={edits.handleAddItem}
            onUpdateItemById={edits.handleUpdateItemById}
            onDeleteItem={edits.handleDeleteItem}
            onDeleteItems={edits.handleDeleteItems}
            onEquipPoolItem={edits.handleEquipPoolItem}
            onDuplicatePoolItem={edits.handleDuplicatePoolItem}
            onMoveItem={edits.handleMoveItem}
            onShareItem={view.shared.handleShare}
          />
          <UniqueBrowser
            game={view.activeGame}
            character={view.character}
            listRares={tab.listRares}
            loaded={loaded}
            listUniques={tab.listUniques}
            disabled={!canEdit}
            onPick={creation.form.handleMigratedPick}
            onDirectEquip={creation.handleDirectEquip}
            onAddToPool={creation.handleAddToPool}
          />
        </div>
        <div className="items-details">
          <EquipCustomItemForm canEdit={canEdit} view={creation} />
          <EquippedItemEditor tab={tab} view={view} />
          {build !== undefined && (
            <SharedItemList shared={view.shared} onAdd={view.handleAddSharedItem} />
          )}
        </div>
      </div>
    </section>
  );
}

export { ItemsLayout };
