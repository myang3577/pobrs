// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { guardControlHandlers, useExclusiveEdit } from "../editor-tools/item-edit-lock";
import { DisplayItemControls } from "./DisplayItemControls";
import type { DisplayItemView } from "../../../backend/types";
import { ItemCard } from "../card/ItemCard";
import type { ItemsTabProps } from "../layout/items-tab-props";
import type { JSX } from "react";
import { anointRankingFor } from "../editor-tools/crafting/anoint/anoint-rank-settings";
import type { useItemsTabState } from "../../use-items-tab";
import { useSelectedItemCopyTarget } from "../card/clipboard/item-clipboard";
import { useTextComparisons } from "../card/computed/use-item-comparisons";

interface DisplayItemProps {
  readonly tab: ItemsTabProps;
  readonly view: ReturnType<typeof useItemsTabState>;
  readonly item: DisplayItemView;
  readonly onEdit: () => void;
}

/** The label of the save button: "Save" for an item of the build, else "Add to build". */
function saveLabel(item: DisplayItemView): string {
  if (item.saved_id === null) {
    return "Add to build";
  }
  return "Save";
}

/**
 * The open display item of upstream `ItemsTab`: Add to build or Save, Edit..., and Cancel, then
 * its controls, and its card below them.
 */
function DisplayItem({ tab, view, item, onEdit }: DisplayItemProps): JSX.Element {
  const { edits } = tab;
  const { runExclusive, saving } = useExclusiveEdit();
  const diffs = useTextComparisons(item.raw);
  useSelectedItemCopyTarget(item.raw);
  return (
    <>
      <div className="form-row">
        <button
          type="button"
          disabled={saving}
          onClick={() => {
            void runExclusive(edits.handleSaveDisplayItem);
          }}
        >
          {saveLabel(item)}
        </button>
        <button type="button" disabled={saving} onClick={onEdit}>
          Edit...
        </button>
        <button
          type="button"
          disabled={saving}
          onClick={() => {
            void runExclusive(edits.handleCloseDisplayItem);
          }}
        >
          Cancel
        </button>
      </div>
      <DisplayItemControls
        key={view.openers.openCount}
        game={view.activeGame}
        loaded={tab.loaded}
        buildRevision={tab.buildRevision}
        item={item}
        tree={tab.tree}
        listBaseItems={tab.listBaseItems}
        availableItemAffixes={tab.availableItemAffixes}
        anointRanking={anointRankingFor(
          item.equipped_slot,
          tab.rankAnoints,
          view.anointRankSettings,
        )}
        runesCatalog={view.runes}
        disabled={saving}
        handlers={guardControlHandlers(edits, runExclusive)}
      />
      <div className="item-card-preview">
        <ItemCard
          raw={item.raw}
          base={item.craft_state}
          itemId={item.id}
          diffs={diffs}
          toggleable
        />
      </div>
    </>
  );
}

export { DisplayItem };
