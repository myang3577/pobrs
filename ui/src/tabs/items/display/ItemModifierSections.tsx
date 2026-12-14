import type {
  AffixQuery,
  DisplayItemView,
  Game,
  ItemAffixPool,
  ItemCraftPatch,
} from "../../../backend/types";
import { AffixSlotControls } from "../editor-tools/crafting/affix/AffixSlotControls";
import { ClusterPositions } from "../editor-tools/crafting/sections/ClusterPositions";
import { CustomModifierSection } from "../editor-tools/crafting/custom/CustomModifierSection";
import { FoulbornSection } from "../editor-tools/crafting/sections/FoulbornSection";
import type { ItemControlHandlers } from "../editor-tools/item-edit-lock";
import type { JSX } from "react";
import { ModRangeControls } from "../editor-tools/ModRangeControls";

const NONE = 0;

interface ItemModifierSectionsProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly buildRevision: number;
  readonly item: DisplayItemView;
  readonly availableItemAffixes:
    | ((itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>)
    | undefined;
  readonly disabled: boolean;
  readonly handlers: ItemControlHandlers;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/**
 * The affix drop-downs of a crafted item, the custom modifiers with "Add modifier..." and "Add
 * Crucible mod...", the cluster notable positions, the Foulborn modifiers, and the roll sections
 * of the display item.
 */
function ItemModifierSections({
  game,
  loaded,
  buildRevision,
  item,
  availableItemAffixes,
  disabled,
  handlers,
  onPatch,
}: ItemModifierSectionsProps): JSX.Element {
  const { controls, craft_state: craftState, id } = item;
  const crafted = craftState.affix_slots.length !== NONE;
  return (
    <>
      {crafted && loaded && availableItemAffixes !== undefined && (
        <AffixSlotControls
          game={game}
          itemId={id}
          buildRevision={buildRevision}
          craftState={craftState}
          disabled={disabled}
          availableItemAffixes={availableItemAffixes}
          onSetAffixSlot={handlers.handleSetItemAffixSlot}
        />
      )}
      <CustomModifierSection
        game={game}
        loaded={loaded}
        itemId={id}
        craftState={craftState}
        crafted={crafted}
        disabled={disabled}
        availableItemAffixes={availableItemAffixes}
        onApplyAffix={handlers.handleApplyItemAffix}
        onPatch={onPatch}
      />
      <ClusterPositions positions={craftState.cluster_notable_positions} />
      <FoulbornSection mods={craftState.foulborn} disabled={disabled} onPatch={onPatch} />
      <ModRangeControls
        itemId={id}
        mods={controls.rollable_mods}
        disabled={disabled}
        onSetModRange={handlers.handleSetItemModRange}
      />
    </>
  );
}

export { ItemModifierSections };
