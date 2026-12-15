// Socket counts and item IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import {
  gearSocketCountOf,
  mockGearSocketSlots,
} from "../../../backend/mock-build/items/gear-sockets";
import type { ItemView } from "../../../backend/types";
import { parseGearSocketSlot } from "./gear-sockets";
import { parseMockItemCraftState } from "../../../backend/mock-build/item-controls";

const STYGIAN_RAW = "Rarity: RARE\nGlyph Cord\nStygian Vise\nHas 1 Abyssal Socket\n+40 to Strength";
const HELMET_RAW = "Rarity: RARE\nDusk Cowl\nHubris Circlet\nSockets: B-B A";
const EYE_RAW = "Rarity: RARE\nGrim Eye\nMurderous Eye Jewel\n+20 to maximum Life";

function equipped(slot: string, raw: string, id: number): ItemView {
  const craft = parseMockItemCraftState("poe1", raw);
  return {
    active: true,
    craft_state: craft,
    id,
    raw,
    slot,
    title: `${craft.name} — ${craft.base_name}`,
  };
}

const ITEMS: readonly ItemView[] = [
  equipped("Belt", STYGIAN_RAW, 1),
  equipped("Belt Abyssal Socket 1", EYE_RAW, 2),
  equipped("Helmet", HELMET_RAW, 3),
  equipped("Gloves Abyssal Socket 2", EYE_RAW, 4),
];

function lightpoacherVariant(selected: number): string {
  return [
    "Rarity: UNIQUE",
    "Lightpoacher",
    "Great Crown",
    "Variant: Pre 3.10.0 (1 Abyssal Socket)",
    "Variant: Pre 3.10.0 (2 Abyssal Sockets)",
    "Variant: Current (1 Abyssal Socket)",
    "Variant: Current (2 Abyssal Sockets)",
    `Selected Variant: ${selected}`,
    "{variant:1,3}Has 1 Abyssal Socket",
    "{variant:2,4}Has 2 Abyssal Sockets",
  ].join("\n");
}

function wraithlordVariant(selected: number): string {
  return [
    "Rarity: UNIQUE",
    "Wraithlord",
    "Bone Circlet",
    "Variant: Pre 3.24.0",
    "Variant: Pre 3.25.0",
    "Variant: Current",
    `Selected Variant: ${selected}`,
    "{variant:3}Has 4 Abyssal Sockets",
  ].join("\n");
}

describe("gear socket sub-slots", () => {
  it("parses the parent slot and index of a socket slot", () => {
    expect(
      ["Belt Abyssal Socket 2", "Weapon 1 Swap Jewel Socket 1", "Belt"].map((slot) =>
        parseGearSocketSlot(slot),
      ),
    ).toStrictEqual([
      { index: 2, parent: "Belt" },
      { index: 1, parent: "Weapon 1 Swap" },
      undefined,
    ]);
  });

  it("counts abyssal sockets from modifiers and A sockets", () => {
    expect(
      [
        STYGIAN_RAW,
        "Rarity: UNIQUE\nDarkness Enthroned\nFine Belt\n{crafted}Has 2 Abyssal Sockets",
        HELMET_RAW,
        "Rarity: RARE\nPlain Cord\nLeather Belt",
        "Rarity: RARE\nOdd\nVaal Regalia\nHas 9 Abyssal Sockets",
        "Rarity: RARE\nLowercase\nHubris Circlet\nSockets: B-a",
      ].map((raw) => gearSocketCountOf("poe1", raw)),
    ).toStrictEqual([1, 2, 1, 0, 6, 0]);
  });

  it("respects Selected Variant on multi-variant uniques and sums additive modifiers", () => {
    const additive = [
      "Rarity: RARE",
      "Hollow Cord",
      "Stygian Vise",
      "Implicits: 1",
      "Has 1 Abyssal Socket",
      "Has 1 Abyssal Socket",
    ].join("\n");

    expect([
      gearSocketCountOf("poe1", lightpoacherVariant(1)),
      gearSocketCountOf("poe1", lightpoacherVariant(2)),
      gearSocketCountOf("poe1", wraithlordVariant(1)),
      gearSocketCountOf("poe1", wraithlordVariant(3)),
      gearSocketCountOf("poe1", additive),
    ]).toStrictEqual([1, 2, 0, 4, 2]);
  });

  it("lists PoE 1 socket slots from the available parent item", () => {
    expect(mockGearSocketSlots("poe1", ITEMS)).toStrictEqual([
      "Belt Abyssal Socket 1",
      "Helmet Abyssal Socket 1",
    ]);
  });

  it("lists PoE 2 jewel socket slots from the sockets line, also on rings", () => {
    const ring = equipped(
      "Ring 1",
      "Rarity: UNIQUE\nGrip of Kulemak\nAbyssal Signet\nSockets: J",
      1,
    );
    const body = equipped("Body Armour", "Rarity: RARE\nDusk\nSacred Vestments\nSockets: S J J", 2);
    expect(mockGearSocketSlots("poe2", [ring, body])).toStrictEqual([
      "Ring 1 Jewel Socket 1",
      "Body Armour Jewel Socket 1",
      "Body Armour Jewel Socket 2",
    ]);
  });
});
