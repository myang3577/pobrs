// Counts of parsed lines read clearer as literals.

import { describe, expect, it } from "vitest";
import { parseItemDisplay } from "./item-display";

function display(lines: readonly string[]): {
  readonly base: string | undefined;
  readonly mods: readonly string[];
} {
  const item = parseItemDisplay(["Rarity: UNIQUE", "Title", ...lines].join("\n"));
  return { base: item.baseType, mods: item.explicits.map((mod) => mod.text) };
}

const EMBLEM = [
  "Prismatic Ring",
  "{variant:1}Topaz Ring",
  "{variant:2}Prismatic Ring",
  "Variant: Topaz Ring",
  "Variant: Prismatic Ring",
  "Variant: Endurance",
  "Variant: Frenzy",
  "Has Alt Variant: true",
  "Has Alt Variant Two: true",
  "Selected Alt Variant Two: 4",
  "{variant:1}+20 to Intelligence",
  "{variant:2}+20 to all Attributes",
  "{variant:3}5% increased Armour per Endurance Charge",
  "{variant:4}5% increased Evasion Rating per Frenzy Charge",
];

describe("unique item variants on the item card", () => {
  it("shows the mods of the primary and alternate variants", () => {
    expect(
      display([...EMBLEM, "Selected Variant: 1", "Selected Alt Variant: 3"]).mods,
    ).toStrictEqual([
      "+20 to Intelligence",
      "5% increased Armour per Endurance Charge",
      "5% increased Evasion Rating per Frenzy Charge",
    ]);
  });

  it("selects the last variant of a slot without a selection", () => {
    expect(
      display([...EMBLEM, "Selected Variant: 2", "Selected Alt Variant Two: 3"]).mods,
    ).toContain("5% increased Evasion Rating per Frenzy Charge");
  });

  it("shows the base of the selected variant", () => {
    expect(display([...EMBLEM, "Selected Variant: 1"]).base).toBe("Topaz Ring");
    expect(display([...EMBLEM, "Selected Variant: 2"]).base).toBe("Prismatic Ring");
  });

  it("shows the selected version and the variant of each group", () => {
    const flight = [
      "Onyx Amulet",
      "Version: Pre 3.23.0",
      "Version: Current",
      "Variant: Absolution",
      "Variant: Ambush",
      "{variant:1}{group:1}+3 to Level of all Absolution Gems",
      "{variant:2}{group:1}+3 to Level of all Ambush Gems",
      "{version:1}10% increased Reservation Efficiency of Skills",
      "{version:2}5% increased Reservation Efficiency of Skills",
    ];
    expect(display(flight).mods).toStrictEqual([
      "+3 to Level of all Absolution Gems",
      "5% increased Reservation Efficiency of Skills",
    ]);
    const selected = [...flight, "Selected Version: 1", "Selected Variant Group: 1 = 2"];
    expect(display(selected).mods).toStrictEqual([
      "+3 to Level of all Ambush Gems",
      "10% increased Reservation Efficiency of Skills",
    ]);
  });
});
