import type { Game, ItemCraftPatch, ItemCraftState } from "../../../backend/types";
import { CatalystSection } from "../editor-tools/crafting/sections/CatalystSection";
import { ClusterSection } from "../editor-tools/crafting/sections/ClusterSection";
import { FlagsSection } from "../editor-tools/crafting/FlagsSection";
import { InfluenceSection } from "../editor-tools/crafting/sections/InfluenceSection";
import type { JSX } from "react";
import { QualitySection } from "../editor-tools/crafting/QualitySection";

const NONE = 0;

interface ItemPropertySectionsProps {
  readonly game: Game;
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** The influence, quality, catalyst, and cluster jewel sections of the display item. */
function ItemPropertySections({
  game,
  craftState,
  disabled,
  onPatch,
}: ItemPropertySectionsProps): JSX.Element {
  return (
    <>
      {craftState.influence_options.length !== NONE && (
        <InfluenceSection craftState={craftState} disabled={disabled} onPatch={onPatch} />
      )}
      <QualitySection quality={craftState.quality} disabled={disabled} onPatch={onPatch} />
      <FlagsSection game={game} craftState={craftState} disabled={disabled} onPatch={onPatch} />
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
