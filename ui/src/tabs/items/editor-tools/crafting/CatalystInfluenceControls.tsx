// Props carry readonly craft state.

import type { Game, ItemCraftPatch, ItemCraftState } from "../../../../backend/types";
import { CatalystSection } from "./CatalystSection";
import { InfluenceSection } from "./InfluenceSection";
import type { JSX } from "react";
import { SocketSection } from "./SocketSection";

interface CatalystInfluenceControlsProps {
  readonly game: Game;
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** Catalyst, `PoE` 1 Influences/Synthesised, and Sockets controls. */
function CatalystInfluenceControls({
  game,
  craftState,
  disabled,
  onPatch,
}: CatalystInfluenceControlsProps): JSX.Element {
  return (
    <>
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
      {craftState.can_socket && (
        <SocketSection game={game} craftState={craftState} disabled={disabled} onPatch={onPatch} />
      )}
    </>
  );
}

export { CatalystInfluenceControls };
