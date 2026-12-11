import { describe, expect, it } from "vitest";
import { equipmentSlots } from "./equipment-slots";

describe(equipmentSlots, () => {
  it("uses the equipment slots reported by the backend", () => {
    const slots = ["Weapon 1", "Ring 3", "Head", "Body", "Arm", "Leg"];
    expect(equipmentSlots("poe1", { equipment_slots: slots })).toBe(slots);
  });
});
