import type {
  AffixQuery,
  DisplayItemView,
  Game,
  ItemAffixPool,
  ItemCraftPatch,
} from "../../../backend/types";
import { AffixPicker } from "../editor-tools/crafting/affix/AffixPicker";
import { ClusterPositions } from "../editor-tools/crafting/sections/ClusterPositions";
import { CruciblePicker } from "../editor-tools/crafting/crucible/CruciblePicker";
import { CustomModBuilder } from "../editor-tools/crafting/CustomModBuilder";
import { FoulbornSection } from "../editor-tools/crafting/sections/FoulbornSection";
import type { ItemControlHandlers } from "../editor-tools/item-edit-lock";
import type { JSX } from "react";
import { ModRangeControls } from "../editor-tools/ModRangeControls";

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
 * The affix, custom modifier, Crucible, cluster notable position, Foulborn, and roll sections of
 * the display item.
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
  return (
    <>
      {availableItemAffixes !== undefined && (
        <AffixPicker
          game={game}
          loaded={loaded}
          buildRevision={buildRevision}
          itemId={id}
          craftState={craftState}
          disabled={disabled}
          availableItemAffixes={availableItemAffixes}
          onApplyAffix={handlers.handleApplyItemAffix}
        />
      )}
      <CustomModBuilder mods={craftState.mods} disabled={disabled} onPatch={onPatch} />
      {loaded && game === "poe1" && (
        <CruciblePicker itemId={id} disabled={disabled} onPatch={onPatch} />
      )}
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
