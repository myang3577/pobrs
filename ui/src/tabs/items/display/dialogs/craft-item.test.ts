import { baseTypesOf, basesOfType, craftedItemText, needsTextEdit } from "./craft-item";
import { describe, expect, it } from "vitest";
import { ringBase } from "./base-item-fixture";

const RING = ringBase("Steel Ring", {
  lines: ["Implicits: 1", "Adds (1-4) to (5-9) Physical Damage to Attacks"],
});
const SWORD = ringBase("Rusted Sword", { item_type: "One Handed Sword", lines: ["Implicits: 0"] });
const FLASK = ringBase("Divine Life Flask", { item_type: "Flask", lines: [] });
const CHARM = ringBase("Ursine Charm", { item_type: "Jewel", lines: [], sub_type: "Charm" });

describe("craft item", () => {
  it("lists the types with their sub types, and the bases of a type, highest level first", () => {
    const opal = ringBase("Opal Ring", { req_level: 80 });
    const bases = [RING, opal, SWORD, CHARM];
    expect(baseTypesOf(bases)).toStrictEqual(["Jewel: Charm", "One Handed Sword", "Ring"]);
    expect(basesOfType(bases, "Ring").map((base) => base.name)).toStrictEqual([
      "Opal Ring",
      "Steel Ring",
    ]);
  });

  it("writes a named, crafted rare item with its implicits and no quality for a ring", () => {
    expect(craftedItemText(RING, "RARE", "")).toBe(
      "Rarity: RARE\nNew Item\nSteel Ring\nCrafted: true\nImplicits: 1\nAdds (1-4) to (5-9) Physical Damage to Attacks",
    );
    const unique = craftedItemText(RING, "UNIQUE", " Doom Bite ");
    expect(unique).toContain("Rarity: UNIQUE\nDoom Bite\n");
    expect(unique).not.toContain("Crafted: true");
    expect(craftedItemText(RING, "NORMAL", "")).not.toContain("Crafted: true");
  });

  it("gives a weapon quality 20 and a crafted magic item no name", () => {
    expect(craftedItemText(SWORD, "MAGIC", "Ignored")).toBe(
      "Rarity: MAGIC\nRusted Sword\nQuality: 20\nCrafted: true\nImplicits: 0",
    );
  });

  it("makes a rare flask or charm magic", () => {
    expect(craftedItemText(FLASK, "RARE", "")).toMatch(/^Rarity: MAGIC\nDivine Life Flask/u);
    expect(craftedItemText(CHARM, "RARE", "")).toMatch(/^Rarity: MAGIC\nUrsine Charm/u);
  });

  it("names the base id of a base that shares its name", () => {
    expect(craftedItemText({ ...RING, base_type_id: "Rings/Steel2" }, "NORMAL", "")).toContain(
      "Steel Ring\nBase Type Id: Rings/Steel2\n",
    );
  });

  it("opens the text of a new unique or relic for an edit", () => {
    expect([
      needsTextEdit(RING, "NORMAL"),
      needsTextEdit(RING, "RARE"),
      needsTextEdit(RING, "UNIQUE"),
      needsTextEdit(RING, "RELIC"),
    ]).toStrictEqual([false, false, true, true]);
  });
});
