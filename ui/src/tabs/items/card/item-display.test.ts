// Counts of parsed lines read clearer as literals.

import { describe, expect, it } from "vitest";
import { parseItemDisplay } from "./item-display";

function texts(mods: readonly { readonly text: string }[]): string[] {
  return mods.map((mod) => mod.text);
}

const RARE = [
  "Rarity: RARE",
  "Doom Bite",
  "Steel Ring",
  "Unique ID: abc123",
  "Item Level: 84",
  "Quality: 20",
  "LevelReq: 60",
  "Implicits: 1",
  "+10 to Strength",
  "+50 to maximum Life",
  "{crafted}+12% to Fire Resistance",
  "{fractured}+20 to Dexterity",
  "Corrupted",
].join("\n");

describe(parseItemDisplay, () => {
  it("reads rarity, name, and base type of a Rare item", () => {
    const item = parseItemDisplay(RARE);
    expect([item.rarity, item.name, item.baseType]).toStrictEqual([
      "RARE",
      "Doom Bite",
      "Steel Ring",
    ]);
  });

  it("splits implicit and explicit mods and tags crafted and fractured ones", () => {
    const item = parseItemDisplay(RARE);
    expect(texts(item.implicits)).toStrictEqual(["+10 to Strength"]);
    expect(item.explicits.map((mod) => [mod.kind, mod.text])).toStrictEqual([
      ["explicit", "+50 to maximum Life"],
      ["crafted", "+12% to Fire Resistance"],
      ["fractured", "+20 to Dexterity"],
    ]);
  });

  it("keeps properties and requirements and hides internal lines", () => {
    const item = parseItemDisplay(RARE);
    expect(item.properties.map(({ label, value }) => ({ label, value }))).toStrictEqual([
      { label: "Item Level", value: "84" },
      { label: "Quality", value: "+20%" },
    ]);
    expect(item.requirements).toStrictEqual(["Level 60"]);
    expect(item.flags).toStrictEqual(["Corrupted"]);
    expect(JSON.stringify(item)).not.toContain("abc123");
  });

  it("reads one name line for Magic and Normal items", () => {
    const magic = parseItemDisplay("Rarity: MAGIC\nSteel Ring of Fire\n+10 to Strength");
    expect([magic.rarity, magic.name, magic.baseType]).toStrictEqual([
      "MAGIC",
      "Steel Ring of Fire",
      undefined,
    ]);
    expect(texts(magic.explicits)).toStrictEqual(["+10 to Strength"]);
    const normal = parseItemDisplay("Rarity: NORMAL\nSteel Ring");
    expect([normal.rarity, normal.name]).toStrictEqual(["NORMAL", "Steel Ring"]);
  });

  it("puts enchant lines in their own group and counts them as implicits", () => {
    const item = parseItemDisplay(
      "Rarity: UNIQUE\nHeadhunter\nLeather Belt\nImplicits: 2\n{enchant}Enchanted\n+25 to Strength\n+60 to maximum Life",
    );
    expect(texts(item.enchants)).toStrictEqual(["Enchanted"]);
    expect(texts(item.implicits)).toStrictEqual(["+25 to Strength"]);
    expect(texts(item.explicits)).toStrictEqual(["+60 to maximum Life"]);
  });

  it("shows only the mods of the selected variant, the last one by default", () => {
    const lines = [
      "Rarity: UNIQUE",
      "Test Belt",
      "Leather Belt",
      "Variant: Old",
      "Variant: New",
      "{variant:1}+1 Old",
      "{variant:2}+2 New",
      "{variant:1,2}+3 Both",
    ];
    const last = parseItemDisplay(lines.join("\n"));
    expect(texts(last.explicits)).toStrictEqual(["+2 New", "+3 Both"]);
    const first = parseItemDisplay([...lines, "Selected Variant: 1"].join("\n"));
    expect(texts(first.explicits)).toStrictEqual(["+1 Old", "+3 Both"]);
  });

  it("reads the game copy style with separators and marker suffixes", () => {
    const item = parseItemDisplay(
      [
        "Item Class: Rings",
        "Rarity: Rare",
        "Doom Bite",
        "Steel Ring",
        "--------",
        "Requires Level 60, 50 Int",
        "--------",
        "+10 to Strength (implicit)",
        "--------",
        "+50 to maximum Life",
        "+12% to Fire Resistance (crafted)",
      ].join("\n"),
    );
    expect(item.requirements).toStrictEqual(["Level 60", "50 Int"]);
    expect(texts(item.implicits)).toStrictEqual(["+10 to Strength"]);
    expect(item.explicits.map((mod) => mod.kind)).toStrictEqual(["explicit", "crafted"]);
  });

  it("falls back to a Normal item without a rarity line", () => {
    const item = parseItemDisplay("Mystery\n+1 to all");
    expect([item.rarity, item.name]).toStrictEqual(["NORMAL", "Mystery"]);
  });

  it("surfaces influences, catalyst, and runes while hiding internal PoB metadata", () => {
    const item = parseItemDisplay(
      [
        "Rarity: RARE",
        "Doom Plate",
        "Astral Plate",
        "Shaper Item",
        "Elder Item",
        "Searing Exarch Item",
        "Synthesised Item",
        "Catalyst: Fertile",
        "CatalystQuality: 20",
        "ArmourBasePercentile: 0.85",
        "EvasionBasePercentile: 0",
        "EnergyShieldBasePercentile: 0",
        "WardBasePercentile: 0",
        "Cluster Jewel Skill: affliction_fire_damage",
        "Cluster Jewel Node Count: 5",
        "Memory Strands: 10",
        "Intangibility: 1",
        "Version: 3.30",
        "Rune: Iron Rune",
        "Rune: None",
        "Rune: Desert Rune",
        "Selected Version: 1",
        "Base Variant: 1",
        "Selected Base Variant: 1",
        "Selected Variant Group: 1",
        "Selected Alt Variant Two: 2",
        "Selected Alt Variant Three: 3",
        "Selected Alt Variant Four: 4",
        "Selected Alt Variant Five: 5",
        "Spirit: 100",
        "Charm Slots: 2",
        "Limited to: 1",
        "Implicits: 0",
        "+50 to maximum Life",
        "Twice Corrupted",
      ].join("\n"),
    );
    expect(item.influences).toStrictEqual(["Shaper", "Elder", "Searing Exarch", "Synthesised"]);
    expect(item.catalyst).toBe("Fertile (+20%)");
    expect(item.runes).toStrictEqual(["Iron Rune", "Desert Rune"]);
    expect(item.properties.map(({ label, value }) => ({ label, value }))).toStrictEqual([
      { label: "Spirit", value: "100" },
      { label: "Charm Slots", value: "2" },
      { label: "Limited to", value: "1" },
    ]);
    expect({ explicits: texts(item.explicits), flags: item.flags }).toStrictEqual({
      explicits: ["+50 to maximum Life"],
      flags: ["Twice Corrupted"],
    });
  });

  it("has no base type for a Magic item", () => {
    const item = parseItemDisplay("Rarity: MAGIC\nVivid Cobalt Jewel of the Lynx\n+1 to all");
    expect(item.baseType).toBeUndefined();
  });
});

describe("upstream item badge and header markers", () => {
  it("detects PoE 2 runic base names, Desecrated, and Mutated markers", () => {
    const poe2Runic = parseItemDisplay(
      [
        "Rarity: RARE",
        "Grim Knuckle",
        "Runeforged Titan Mitts",
        "Implicits: 0",
        "{desecrated}+40 to maximum Life",
        "{mutated}+20% to Fire Resistance",
        "Desecrated Suffix",
      ].join("\n"),
    );
    expect(poe2Runic.isRunic).toBe(true);
    expect(poe2Runic.badgeMarkers).toStrictEqual(["Desecrated", "Mutated"]);
    expect(texts(poe2Runic.explicits)).toStrictEqual([
      "+40 to maximum Life",
      "+20% to Fire Resistance",
    ]);
  });

  it("detects PoE 1 Foil variants, Foulborn, Replica, Vestigial, and Veiled lines", () => {
    const poe1Foil = parseItemDisplay(
      [
        "Rarity: UNIQUE",
        "Foulborn Replica Eternity Shroud",
        "Vestigial Blood Raiment",
        "Foil Unique (Celestial Topaz)",
        "Shaper Item",
        "Implicits: 0",
        "{vestigial}+10 to Intelligence",
        "Veiled Prefix",
      ].join("\n"),
    );
    expect([poe1Foil.artRarity, poe1Foil.isRunic]).toStrictEqual(["FOIL", false]);
    expect(poe1Foil.badgeMarkers).toStrictEqual([
      "Shaper",
      "Experimented",
      "Foulborn",
      "Vestigial",
      "Veiled",
    ]);
    expect(texts(poe1Foil.explicits)).toStrictEqual(["+10 to Intelligence"]);
  });
});

describe("catalyst descriptor mapping", () => {
  it("maps Quality (X Modifiers) descriptor lines to actual Catalyst names", () => {
    const cases: readonly (readonly [string, string])[] = [
      ["Quality (Attack Modifiers): +20% (augmented)", "Abrasive (+20%)"],
      ["Quality (Life and Mana Modifiers): +15% (augmented)", "Fertile (+15%)"],
      ["Quality (Resistance Modifiers): +20% (augmented)", "Prismatic (+20%)"],
      ["Quality (Elemental Modifiers): +10%", "Turbulent (+10%)"],
    ];
    for (const [line, expected] of cases) {
      const item = parseItemDisplay(`Rarity: RARE\nDoom Bite\nSteel Ring\n${line}`);
      expect(item.catalyst).toBe(expected);
    }
  });
});

describe("item display line sources", () => {
  it("gives each mod the index of its line in the item text", () => {
    const item = parseItemDisplay(RARE);
    const mods = [...item.implicits, ...item.explicits];
    const lines = RARE.split("\n");
    expect(mods.map((mod) => mod.source)).toStrictEqual(
      mods.map((mod) => lines.findIndex((line) => line.endsWith(mod.text))),
    );
  });
});
