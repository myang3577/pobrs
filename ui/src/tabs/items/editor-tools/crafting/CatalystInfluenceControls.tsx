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

/** `PoE` 1 Catalysts, Influences/Synthesised, and `PoE` 1/`PoE` 2 Sockets controls. */
function CatalystInfluenceControls({
  game,
  craftState,
  disabled,
  onPatch,
}: CatalystInfluenceControlsProps): JSX.Element {
  return (
    <>
      {game === "poe1" && craftState.can_catalyst && (
        <CatalystSection craftState={craftState} disabled={disabled} onPatch={onPatch} />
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
