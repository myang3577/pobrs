// Props carry readonly build data.

import { ItemEditor } from "../ItemEditor";
import type { ItemsTabProps } from "./items-tab-props";
import type { JSX } from "react";
import type { useItemsTabState } from "../../use-items-tab";

interface EquippedItemEditorProps {
  readonly tab: ItemsTabProps;
  readonly view: ReturnType<typeof useItemsTabState>;
}

/** The list of the selected slot and the editor of its item. */
function EquippedItemEditor({ tab, view }: EquippedItemEditorProps): JSX.Element {
  const { buildRevision, edits, listBaseItems, loaded } = tab;
  return (
    <div className="items-selected">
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

export { EquippedItemEditor };
