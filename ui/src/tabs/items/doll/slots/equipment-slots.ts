// Slots that the active build can use, like the slots that PoB's item tab shows.

import type { BuildView, Game } from "../../../../backend/types";
import { createContext, useContext } from "react";
import { slotsForGame } from "../../../../header/game-metadata";

type EquipmentBuild = Pick<BuildView, "flags" | "tree_version">;

/** The league of the passive tree that gives a slot. Other slots are in every tree. */
const TREE_VERSION_OF_SLOT: Readonly<Record<string, string>> = {
  Arm: "3_30",
  Body: "3_30",
  "Graft 1": "3_27",
  "Graft 2": "3_27",
  Head: "3_30",
  Leg: "3_30",
};

/** Equipment slots that `build` can use. */
function equipmentSlots(game: Game, build: EquipmentBuild | undefined): readonly string[] {
  return slotsForGame(game).filter((slot) => {
    if (slot === "Ring 3") {
      return build?.flags["AdditionalRingSlot"] === true;
    }
    const version = TREE_VERSION_OF_SLOT[slot];
    return version === undefined || build?.tree_version?.includes(version) === true;
  });
}

const EquipmentSlots = createContext<readonly string[] | undefined>(undefined);

/** Equipment slots of the build that the items tab shows. */
function useEquipmentSlots(game: Game): readonly string[] {
  return useContext(EquipmentSlots) ?? slotsForGame(game);
}

export { EquipmentSlots, equipmentSlots, useEquipmentSlots };
