// Props carry readonly craft state.

import type { Game, ItemCraftPatch, ItemCraftState } from "../../../../backend/types";
import { CatalystSection } from "./CatalystSection";
import { InfluenceSection } from "./InfluenceSection";
import type { JSX } from "react";
import { SocketSection } from "./SocketSection";

const JEWELLERY_WORDS = new Set([
  "amulet",
  "belt",
  "hoop",
  "obi",
  "ring",
  "sash",
  "talisman",
  "vise",
]);

function isJewelleryBase(baseName: string): boolean {
  return baseName
    .toLowerCase()
    .split(/[^a-z]+/u)
    .some((word) => JEWELLERY_WORDS.has(word));
}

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
  const jewellery = game === "poe1" && isJewelleryBase(craftState.base_name);
  return (
    <>
      {jewellery && (
        <CatalystSection craftState={craftState} disabled={disabled} onPatch={onPatch} />
      )}
      {game === "poe1" && (
        <InfluenceSection craftState={craftState} disabled={disabled} onPatch={onPatch} />
      )}
      <SocketSection game={game} craftState={craftState} disabled={disabled} onPatch={onPatch} />
    </>
  );
}

export { CatalystInfluenceControls };
