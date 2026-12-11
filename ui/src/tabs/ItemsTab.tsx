// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { EquipCustomItemForm } from "./items/EquipCustomItemForm";
import { EquipmentSlots } from "./items/doll/equipment-slots";
import { EquippedItemNavigator } from "./items/doll/EquippedItemNavigator";
import { ItemEditor } from "./items/ItemEditor";
import { ItemPool } from "./items/pool/ItemPool";
import { ItemSetControls } from "./sets/ItemSetControls";
import type { ItemsTabProps } from "./use-items-tab";
import type { JSX } from "react";
import { SharedItemList } from "./items/pool/shared/SharedItemList";
import { useItemsTabState } from "./use-items-tab";

/** Equipped items of the active item set, unequipped item/jewel pool, and stat-diff previews. */
function ItemsTab(props: ItemsTabProps): JSX.Element {
  const { build, buildRevision, edits, listBaseItems, listUniques, loaded, rankUniquesForSlot } =
    props;
  const view = useItemsTabState(props);
  return (
    <EquipmentSlots.Provider value={view.equipmentSlots}>
      <section aria-label="Items" className="tab-panel">
        <ItemSetControls build={build} edits={edits} />
        <EquipCustomItemForm
          buildRevision={buildRevision}
          game={view.activeGame}
          items={view.items}
          useSecondWeaponSet={build?.use_second_weapon_set ?? false}
          loaded={loaded}
          listBaseItems={listBaseItems}
          listUniques={listUniques}
          canEdit={build !== undefined}
          onEquip={edits.handleEquipCustomItem}
          onAddToPool={edits.handleAddItem}
          onEquipped={view.handleSelectSlot}
          onPreviewEquip={edits.handlePreviewEquipItem}
          onRankUniques={rankUniquesForSlot}
        />
        {view.items.length === 0 && <p className="muted">No items equipped.</p>}
        <div className="items-panel">
          <EquippedItemNavigator
            game={view.activeGame}
            slots={view.equipmentSlots}
            characterRunes={view.characterRunes}
            onSetCharacterRune={edits.handleSetCharacterRune}
            items={view.items}
            selected={view.selected}
            useSecondWeaponSet={build?.use_second_weapon_set ?? false}
            onSelect={view.handleSelectSlot}
            onToggleFlask={edits.handleToggleFlask}
            onUnequip={edits.handleUnequipSlot}
          />
          {view.selected !== undefined && (
            <ItemEditor
              key={`${view.selected.slot}:${view.selected.id}`}
              buildRevision={buildRevision}
              game={view.activeGame}
              loaded={loaded}
              item={view.selected}
              controls={view.selectedBuildItem?.controls}
              tree={props.tree}
              listBaseItems={listBaseItems}
              availableItemAffixes={props.availableItemAffixes}
              rankAnoints={props.rankAnoints}
              anointRankSettings={view.anointRankSettings}
              runesCatalog={view.runes}
              controlHandlers={edits}
              craftOpen={view.craftOpen}
              onCraftOpenChange={view.handleCraftOpenChange}
              affixOpen={view.affixOpen}
              onAffixOpenChange={view.handleAffixOpenChange}
              onSave={edits.handleUpdateItemText}
              onPreview={edits.handlePreviewUpdateItemText}
            />
          )}
        </div>
        <ItemPool
          buildRevision={buildRevision}
          game={view.activeGame}
          loaded={loaded}
          allItems={view.allItems}
          jewelSockets={build?.jewel_sockets ?? []}
          useSecondWeaponSet={build?.use_second_weapon_set ?? false}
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
          onShareItem={view.shared.handleShare}
          onPreviewEquip={edits.handlePreviewEquipItem}
        />
        {build !== undefined && (
          <SharedItemList shared={view.shared} onAdd={view.handleAddSharedItem} />
        )}
      </section>
    </EquipmentSlots.Provider>
  );
}

export { ItemsTab };
