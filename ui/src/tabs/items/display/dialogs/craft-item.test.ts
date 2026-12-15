import { baseTypesOf, basesOfType, craftedItemText, needsTextEdit } from "./craft-item";
import { describe, expect, it } from "vitest";
import { ringBase } from "./base-item-fixture";

const RING = ringBase("Steel Ring", {
  lines: ["Implicits: 1", "Adds (1-4) to (5-9) Physical Damage to Attacks"],
});
const SWORD = ringBase("Rusted Sword", {
  item_type: "One Handed Sword",
  lines: ["Quality: 20", "Implicits: 0"],
});
const FLASK = ringBase("Divine Life Flask", { item_type: "Flask", lines: [] });
const CHARM = ringBase("Ursine Charm", { item_type: "Jewel", lines: [], sub_type: "Charm" });
const POE2_CHARM = ringBase("Ruby Charm", { item_type: "Charm", lines: ["Quality: 0"] });
const COIN = ringBase("Prospero's Coin", { item_type: "Prospero's Coin", lines: [] });
const LIMB = ringBase("Arm", { item_type: "Transcendent Limb", lines: [] });
const VISCERA = ringBase("Viscera Arm", { item_type: "Viscera", lines: ["Quality: 0"] });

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
    expect(craftedItemText("poe1", RING, { name: "", rarity: "RARE" })).toBe(
      "Rarity: RARE\nNew Item\nSteel Ring\nCrafted: true\nImplicits: 1\nAdds (1-4) to (5-9) Physical Damage to Attacks",
    );
    const unique = craftedItemText("poe1", RING, { name: " Doom Bite ", rarity: "UNIQUE" });
    expect(unique).toContain("Rarity: UNIQUE\nDoom Bite\n");
    expect(unique).not.toContain("Crafted: true");
    expect(craftedItemText("poe1", RING, { name: "", rarity: "NORMAL" })).not.toContain(
      "Crafted: true",
    );
  });

  it("writes the quality line of the base and gives a crafted magic item no name", () => {
    expect(craftedItemText("poe1", SWORD, { name: "Ignored", rarity: "MAGIC" })).toBe(
      "Rarity: MAGIC\nRusted Sword\nCrafted: true\nQuality: 20\nImplicits: 0",
    );
  });

  it("makes a rare flask or charm magic", () => {
    expect(craftedItemText("poe1", FLASK, { name: "", rarity: "RARE" })).toMatch(
      /^Rarity: MAGIC\nDivine Life Flask/u,
    );
    expect(craftedItemText("poe1", CHARM, { name: "", rarity: "RARE" })).toMatch(
      /^Rarity: MAGIC\nUrsine Charm/u,
    );
    expect(craftedItemText("poe1", VISCERA, { name: "", rarity: "UNIQUE" })).toBe(
      "Rarity: NORMAL\nViscera Arm\nQuality: 0",
    );
  });

  it("follows the PoE 2 rules for charms, coins, and transcendent limbs", () => {
    expect(craftedItemText("poe2", POE2_CHARM, { name: "", rarity: "RARE" })).toBe(
      "Rarity: MAGIC\nRuby Charm\nCrafted: true\nQuality: 0",
    );
    expect(craftedItemText("poe2", COIN, { name: "", rarity: "RARE" })).toMatch(
      /^Rarity: MAGIC\n/u,
    );
    expect(craftedItemText("poe2", LIMB, { name: "Ignored", rarity: "UNIQUE" })).toBe(
      "Rarity: NORMAL\nArm",
    );
    expect(needsTextEdit("poe2", LIMB, "UNIQUE")).toBe(false);
    expect(craftedItemText("poe1", POE2_CHARM, { name: "", rarity: "RARE" })).toMatch(
      /^Rarity: RARE\n/u,
    );
  });

  it("names the base id of a base that shares its name", () => {
    const shared = { ...RING, base_type_id: "Rings/Steel2" };
    expect(craftedItemText("poe1", shared, { name: "", rarity: "NORMAL" })).toContain(
      "Steel Ring\nBase Type Id: Rings/Steel2\n",
    );
  });

  it("opens the text of a new unique or relic for an edit", () => {
    expect([
      needsTextEdit("poe1", RING, "NORMAL"),
      needsTextEdit("poe1", RING, "RARE"),
      needsTextEdit("poe1", RING, "UNIQUE"),
      needsTextEdit("poe1", RING, "RELIC"),
    ]).toStrictEqual([false, false, true, true]);
  });
});
