import { describe, expect, it } from "vitest";
import { equipmentSlots } from "./equipment-slots";

const OPTIONAL = new Set(["Arm", "Arm 1", "Body", "Graft 1", "Head", "Leg", "Leg 2", "Ring 3"]);

function optionalSlots(
  game: "poe1" | "poe2",
  treeVersion: string,
  flags: Readonly<Record<string, boolean>> = {},
): readonly string[] {
  return equipmentSlots(game, { flags, tree_version: treeVersion }).filter((slot) =>
    OPTIONAL.has(slot),
  );
}

describe(equipmentSlots, () => {
  it("shows the slots that the tree version gives", () => {
    expect([
      optionalSlots("poe1", "3_29"),
      optionalSlots("poe1", "3_27"),
      optionalSlots("poe1", "3_30_alternate"),
      optionalSlots("poe2", "0_5"),
    ]).toStrictEqual([[], ["Graft 1"], ["Head", "Body", "Arm", "Leg"], ["Arm 1", "Leg 2"]]);
  });

  it("shows the third ring only when a modifier gives it", () => {
    const flags = { AdditionalRingSlot: true };
    expect([
      optionalSlots("poe1", "3_29", flags),
      optionalSlots("poe2", "0_5", flags),
      optionalSlots("poe1", "3_29", { AdditionalRingSlot: false }),
    ]).toStrictEqual([["Ring 3"], ["Ring 3", "Arm 1", "Leg 2"], []]);
  });
});
