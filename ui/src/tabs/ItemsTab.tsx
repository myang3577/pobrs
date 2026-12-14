// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { EquipCustomItemForm } from "./items/EquipCustomItemForm";
import { EquipmentSlots } from "./items/doll/slots/equipment-slots";
import { EquippedItemNavigator } from "./items/doll/EquippedItemNavigator";
import { ItemPool } from "./items/pool/ItemPool";
import { ItemSetControls } from "./sets/ItemSetControls";
import type { ItemsTabProps } from "./use-items-tab";
import type { JSX } from "react";
import { SelectedSlot } from "./items/doll/slots/SelectedSlot";
import { SharedItemList } from "./items/pool/shared/SharedItemList";
import { SlotNoteButton } from "./items/doll/SlotNoteButton";
import { useItemsTabState } from "./use-items-tab";

/** Equipped items of the active item set, unequipped item/jewel pool, and stat-diff previews. */
function ItemsTab(props: ItemsTabProps): JSX.Element {
  const { build, buildRevision, edits, listBaseItems, listUniques, loaded } = props;
  const view = useItemsTabState(props);
  return (
    <EquipmentSlots.Provider value={view.equipmentSlots}>
      <section aria-label="Items" className="tab-panel">
        {build !== undefined && (
          <ItemSetControls build={build} edits={edits} sharedSets={props.sharedItems} />
        )}
        <EquipCustomItemForm
          buildRevision={buildRevision}
          game={view.activeGame}
          items={view.items}
          loaded={loaded}
          listBaseItems={listBaseItems}
          listUniques={listUniques}
          canEdit={build !== undefined}
          onEquip={edits.handleEquipCustomItem}
          onAddToPool={edits.handleAddItem}
          onEquipped={view.handleSelectSlot}
          onMigrate={edits.handleMigrateItemText}
          onPreviewEquip={edits.handlePreviewEquipItem}
          listRares={props.listRares}
          character={view.character}
        />
        {view.items.length === 0 && <p className="muted">No items equipped.</p>}
        <div className="items-panel">
          <EquippedItemNavigator
            game={view.activeGame}
            slots={view.equipmentSlots}
            characterRunes={view.characterRunes}
            onSetCharacterRune={edits.handleSetCharacterRune}
            items={view.items}
            selectedSlot={view.selectedSlot}
            weaponSet={build?.weapon_set ?? 1}
            weaponSetCount={build?.weapon_set_count ?? 2}
            onSelect={view.handleSelectSlot}
            onToggleFlask={edits.handleToggleFlask}
            onDropItem={edits.handleEquipPoolItem}
            onUnequip={edits.handleUnequipSlot}
          >
            {build?.game === "poe2" && <SlotNoteButton slot={view.selectedSlot} edits={edits} />}
          </EquippedItemNavigator>
          <SelectedSlot tab={props} view={view} />
        </div>
        <ItemPool
          buildRevision={buildRevision}
          game={view.activeGame}
          loaded={loaded}
          allItems={view.allItems}
          jewelSockets={build?.jewel_sockets ?? []}
          sets={view.setNames}
          weaponSet={build?.weapon_set ?? 1}
          tree={props.tree}
          listBaseItems={listBaseItems}
          availableItemAffixes={props.availableItemAffixes}
          rankAnoints={props.rankAnoints}
          anointRankSettings={view.anointRankSettings}
          runesCatalog={view.runes}
          controlHandlers={edits}
          canEdit={build !== undefined}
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
        {build !== undefined && (
          <SharedItemList shared={view.shared} onAdd={view.handleAddSharedItem} />
        )}
      </section>
    </EquipmentSlots.Provider>
  );
}

export { ItemsTab };
