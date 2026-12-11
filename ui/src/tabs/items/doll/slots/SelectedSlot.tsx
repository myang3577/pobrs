// Props carry readonly build data.

import type { ItemsTabProps, useItemsTabState } from "../../../use-items-tab";
import { ItemEditor } from "../../ItemEditor";
import type { JSX } from "react";
import { SlotItemSelect } from "./SlotItemSelect";

interface SelectedSlotProps {
  readonly tab: ItemsTabProps;
  readonly view: ReturnType<typeof useItemsTabState>;
}

/** The list of the selected slot and the editor of its item. */
function SelectedSlot({ tab, view }: SelectedSlotProps): JSX.Element {
  const { buildRevision, edits, listBaseItems, loaded } = tab;
  return (
    <div className="items-selected">
      <SlotItemSelect
        game={view.activeGame}
        slot={view.selectedSlot}
        allItems={view.allItems}
        itemId={view.selected?.id}
        onEquip={edits.handleEquipPoolItem}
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
          tree={tab.tree}
          listBaseItems={listBaseItems}
          availableItemAffixes={tab.availableItemAffixes}
          rankAnoints={tab.rankAnoints}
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
  );
}

export { SelectedSlot };
