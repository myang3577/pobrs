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
    expect(item.properties).toStrictEqual([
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
});
