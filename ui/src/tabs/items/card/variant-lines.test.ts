// Counts of parsed lines read clearer as literals.

import { describe, expect, it } from "vitest";
import type { ResolvedBase } from "./item-display";
import { parseItemDisplay } from "./item-display";

function display(
  lines: readonly string[],
  base?: ResolvedBase,
): {
  readonly base: string | undefined;
  readonly mods: readonly string[];
} {
  const item = parseItemDisplay(["Rarity: UNIQUE", "Title", ...lines].join("\n"), base);
  return { base: item.baseType, mods: item.explicits.map((mod) => mod.text) };
}

const EMBLEM_BASE: ResolvedBase = {
  base_lines: ["{variant:1}Topaz Ring", "{variant:2}Prismatic Ring"],
  base_name: "Topaz Ring",
};

const EMBLEM = [
  "Prismatic Ring",
  ...EMBLEM_BASE.base_lines,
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

const BLOODGRIP_BASES = ["{variant:1}Coral Amulet", "{variant:2}Marble Amulet"];

const BLOODGRIP_VARIANTS = ["Variant: Pre 3.0.0", "Variant: Current", "Selected Variant: 1"];

describe("unique item variants on the item card", () => {
  it("shows the mods of the primary and alternate variants", () => {
    expect(
      display([...EMBLEM, "Selected Variant: 1", "Selected Alt Variant: 3"], EMBLEM_BASE).mods,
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

  it.each([
    ["the unique browser", ["Marble Amulet", ...BLOODGRIP_BASES, ...BLOODGRIP_VARIANTS]],
    ["a saved upstream build", ["Marble Amulet", ...BLOODGRIP_VARIANTS, ...BLOODGRIP_BASES]],
    ["a property edit", ["Marble Amulet", "Corrupted", ...BLOODGRIP_BASES, ...BLOODGRIP_VARIANTS]],
  ])(
    "shows the resolved base and no base line for the text of %s",
    (_source, lines: readonly string[]) => {
      const base = { base_lines: BLOODGRIP_BASES, base_name: "Coral Amulet" };
      expect(display([...lines, "+50 to maximum Life"], base)).toStrictEqual({
        base: "Coral Amulet",
        mods: ["+50 to maximum Life"],
      });
    },
  );

  it("keeps the base of a draft that is the text of another item", () => {
    expect(display(["Iron Ring", "+5 to Strength"], EMBLEM_BASE)).toStrictEqual({
      base: "Iron Ring",
      mods: ["+5 to Strength"],
    });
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
