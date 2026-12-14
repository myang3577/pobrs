import type { BaseItemOption, Game, ItemCraftPatch, ItemCraftState } from "../../../backend/types";
import { BaseSwapPicker } from "../editor-tools/crafting/BaseSwapPicker";
import { CatalystSection } from "../editor-tools/crafting/sections/CatalystSection";
import { ClusterSection } from "../editor-tools/crafting/sections/ClusterSection";
import { IdentityFlagsSection } from "../editor-tools/crafting/IdentityFlagsSection";
import { InfluenceSection } from "../editor-tools/crafting/sections/InfluenceSection";
import type { JSX } from "react";

interface ItemPropertySectionsProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly craftState: ItemCraftState;
  readonly listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** The influence, quality, base, catalyst, and cluster jewel sections of the display item. */
function ItemPropertySections({
  game,
  loaded,
  craftState,
  listBaseItems,
  disabled,
  onPatch,
}: ItemPropertySectionsProps): JSX.Element {
  return (
    <>
      {game === "poe1" && craftState.can_influence && (
        <InfluenceSection craftState={craftState} disabled={disabled} onPatch={onPatch} />
      )}
      <IdentityFlagsSection
        game={game}
        craftState={craftState}
        disabled={disabled}
        onPatch={onPatch}
      />
      <BaseSwapPicker
        game={game}
        loaded={loaded}
        currentBase={craftState.base_name}
        disabled={disabled}
        listBaseItems={listBaseItems}
        onSelectBase={onPatch}
      />
      {craftState.can_catalyst && (
        <CatalystSection
          game={game}
          craftState={craftState}
          disabled={disabled}
          onPatch={onPatch}
        />
      )}
      {craftState.cluster !== null && (
        <ClusterSection cluster={craftState.cluster} disabled={disabled} onPatch={onPatch} />
      )}
    </>
  );
}

export { ItemPropertySections };
