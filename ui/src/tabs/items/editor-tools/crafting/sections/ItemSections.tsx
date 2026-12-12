// Props carry readonly craft state.

import type { Game, ItemCraftPatch, ItemCraftState } from "../../../../../backend/types";
import { CatalystSection } from "./CatalystSection";
import { ClusterSection } from "./ClusterSection";
import { CruciblePicker } from "../crucible/CruciblePicker";
import { FoulbornSection } from "./FoulbornSection";
import { InfluenceSection } from "./InfluenceSection";
import type { JSX } from "react";
import { SocketSection } from "./SocketSection";

interface ItemSectionsProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly itemId: number;
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** The crafting sections that only some items have. */
function ItemSections({
  game,
  loaded,
  itemId,
  craftState,
  disabled,
  onPatch,
}: ItemSectionsProps): JSX.Element {
  return (
    <>
      <FoulbornSection mods={craftState.foulborn} disabled={disabled} onPatch={onPatch} />
      {craftState.cluster !== null && (
        <ClusterSection cluster={craftState.cluster} disabled={disabled} onPatch={onPatch} />
      )}
      {craftState.can_catalyst && (
        <CatalystSection
          game={game}
          craftState={craftState}
          disabled={disabled}
          onPatch={onPatch}
        />
      )}
      {game === "poe1" && craftState.can_influence && (
        <InfluenceSection craftState={craftState} disabled={disabled} onPatch={onPatch} />
      )}
      {loaded && game === "poe1" && (
        <CruciblePicker key={itemId} itemId={itemId} disabled={disabled} onPatch={onPatch} />
      )}
      {craftState.can_socket && (
        <SocketSection game={game} craftState={craftState} disabled={disabled} onPatch={onPatch} />
      )}
    </>
  );
}

export { ItemSections };
