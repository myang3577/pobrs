// Slots that the active build can use, like the slots that PoB's item tab shows.

import type { BuildView, Game } from "../../../../backend/types";
import { createContext, useContext } from "react";
import { slotsForGame } from "../../../../header/game-metadata";

/** Equipment slots reported by the backend for the active build. */
function equipmentSlots(
  game: Game,
  build: Pick<BuildView, "equipment_slots"> | undefined,
): readonly string[] {
  return build?.equipment_slots ?? slotsForGame(game);
}

const EquipmentSlots = createContext<readonly string[] | undefined>(undefined);

/** Equipment slots of the build that the items tab shows. */
function useEquipmentSlots(game: Game): readonly string[] {
  return useContext(EquipmentSlots) ?? slotsForGame(game);
}

export { EquipmentSlots, equipmentSlots, useEquipmentSlots };
