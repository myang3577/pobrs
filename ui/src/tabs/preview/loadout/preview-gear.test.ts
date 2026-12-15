// Test fixtures mirror BuildView payloads from Rust, including null for Option::None.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it } from "vitest";
import { makeBuild, makeItem, poolTemplate } from "./loadout-test-fixtures";
import { buildPreviewGear } from "./preview-gear";
import { demoBuild } from "../../../backend/mock-demo";

const JEWEL_NODE_A = 101;
const JEWEL_NODE_B = 202;
const JEWEL_ID_A = 10;
const JEWEL_ID_B = 11;
const BOW_ID = 30;
const SECOND_WEAPON_SET_COUNT = 2;
const THIRD_WEAPON_SET_COUNT = 3;

describe(buildPreviewGear, () => {
  it("orders equipped items by slot and appends socketed tree jewels", () => {
    const base = demoBuild("poe1", true);
    const build = makeBuild("poe1", {
      equipment_slots: [...base.equipment_slots, "Belt Abyssal Socket 1"],
      items: [
        makeItem("poe1", { id: 1, rarity: "MAGIC", slot: "Flask 2", title: "Quicksilver Flask" }),
        makeItem("poe1", { id: 2, rarity: "RARE", slot: "Belt", title: "Stygian Vise" }),
        makeItem("poe1", { id: 3, rarity: "UNIQUE", slot: "Ring 2", title: "Ventor's Gamble" }),
        makeItem("poe1", { id: 4, rarity: "NORMAL", slot: "Weapon 2", title: "Tower Shield" }),
        makeItem("poe1", { id: 5, rarity: "UNIQUE", slot: "Body Armour", title: "Brass Dome" }),
        makeItem("poe1", { id: 6, rarity: "RARE", slot: "Weapon 1", title: "Vaal Axe" }),
        makeItem("poe1", { id: 7, rarity: "RARE", slot: "Helmet", title: "Royal Burgonet" }),
        makeItem("poe1", { id: 8, rarity: "RARE", slot: "Boots", title: "Titan Greaves" }),
        makeItem("poe1", { id: 9, rarity: "RARE", slot: "Gloves", title: "Spiked Gloves" }),
        makeItem("poe1", { id: 12, rarity: "RARE", slot: "Amulet", title: "Onyx Amulet" }),
        makeItem("poe1", { id: 13, rarity: "RARE", slot: "Ring 1", title: "Steel Ring" }),
        makeItem("poe1", { id: 14, rarity: "MAGIC", slot: "Flask 1", title: "Divine Life Flask" }),
        makeItem("poe1", { id: 15, rarity: "RARE", slot: "Weapon 1 Swap", title: "Swap Mace" }),
        makeItem("poe1", {
          id: 16,
          rarity: "RARE",
          slot: "Belt Abyssal Socket 1",
          title: "Murderous Eye Jewel",
        }),
      ],
      jewel_sockets: [
        {
          item_id: JEWEL_ID_A,
          item_title: "Brood Eye — Cobalt Jewel",
          node_id: JEWEL_NODE_A,
          node_name: "Jewel Socket",
        },
        {
          item_id: null,
          item_title: null,
          node_id: 150,
          node_name: "Jewel Socket",
        },
        {
          item_id: JEWEL_ID_B,
          item_title: "Doom Glint — Crimson Jewel",
          node_id: JEWEL_NODE_B,
          node_name: "Jewel Socket",
        },
      ],
    });

    const entries = buildPreviewGear(build);
    expect(entries.map((entry) => entry.slot)).toStrictEqual([
      "Weapon 1",
      "Weapon 2",
      "Weapon 1 Swap",
      "Helmet",
      "Body Armour",
      "Gloves",
      "Boots",
      "Amulet",
      "Ring 1",
      "Ring 2",
      "Belt",
      "Belt Abyssal Socket 1",
      "Flask 1",
      "Flask 2",
      "Jewel 1",
      "Jewel 2",
    ]);
    expect(
      entries.map((entry) => entry.name).slice(entries.length - SECOND_WEAPON_SET_COUNT),
    ).toStrictEqual(["Brood Eye, Cobalt Jewel", "Doom Glint, Crimson Jewel"]);
  });

  it("names gear and tree jewels as the item list of the Items tab", () => {
    const pooled = poolTemplate("poe1");
    const bowTitle = "Crude Bow — Unique ID: 4442097fbcad";
    const jewelTitle = "Brood Eye — Cobalt Jewel";
    const build = makeBuild("poe1", {
      all_items: [
        { ...pooled, id: BOW_ID, name: "Crude Bow", title: bowTitle },
        { ...pooled, id: JEWEL_ID_A, name: "Brood Eye, Cobalt Jewel", title: jewelTitle },
      ],
      items: [
        makeItem("poe1", { id: BOW_ID, rarity: "NORMAL", slot: "Weapon 1", title: bowTitle }),
      ],
      jewel_sockets: [
        {
          item_id: JEWEL_ID_A,
          item_title: jewelTitle,
          node_id: JEWEL_NODE_A,
          node_name: "Jewel Socket",
        },
      ],
    });
    expect(buildPreviewGear(build).map((entry) => entry.name)).toStrictEqual([
      "Crude Bow",
      "Brood Eye, Cobalt Jewel",
    ]);
  });

  it("includes PoE 2 third weapon set only when the build uses it", () => {
    const items = [
      makeItem("poe2", { id: 1, rarity: "RARE", slot: "Weapon 1", title: "Quarterstaff" }),
      makeItem("poe2", { id: 2, rarity: "RARE", slot: "Weapon 1 Set 3", title: "Third Staff" }),
      makeItem("poe2", { id: 3, rarity: "MAGIC", slot: "Charm 1", title: "Thawing Charm" }),
      makeItem("poe2", { id: 4, rarity: "MAGIC", slot: "Flask 1", title: "Life Flask" }),
    ];

    const twoSets = buildPreviewGear(
      makeBuild("poe2", { items, weapon_set: 1, weapon_set_count: SECOND_WEAPON_SET_COUNT }),
    );
    expect(twoSets.map((entry) => entry.slot)).toStrictEqual(["Weapon 1", "Flask 1", "Charm 1"]);

    const threeSets = buildPreviewGear(
      makeBuild("poe2", { items, weapon_set: 1, weapon_set_count: THIRD_WEAPON_SET_COUNT }),
    );
    expect(threeSets.map((entry) => entry.slot)).toStrictEqual([
      "Weapon 1",
      "Weapon 1 Set 3",
      "Flask 1",
      "Charm 1",
    ]);
  });

  it("excludes unavailable slots and orphaned gear sockets", () => {
    const base = demoBuild("poe1", true);
    const replacedBelt = makeBuild("poe1", {
      items: [
        makeItem("poe1", { id: 1, rarity: "RARE", slot: "Belt", title: "Leather Belt" }),
        makeItem("poe1", {
          id: 2,
          rarity: "RARE",
          slot: "Belt Abyssal Socket 1",
          title: "Orphaned Eye Jewel",
        }),
        makeItem("poe1", { id: 3, rarity: "UNIQUE", slot: "Ring 3", title: "Locked Ring" }),
      ],
    });
    expect(buildPreviewGear(replacedBelt).map((entry) => entry.slot)).toStrictEqual(["Belt"]);

    const unequippedBelt = makeBuild("poe1", {
      equipment_slots: [...base.equipment_slots, "Belt Abyssal Socket 1"],
      items: [
        makeItem("poe1", {
          id: 2,
          rarity: "RARE",
          slot: "Belt Abyssal Socket 1",
          title: "Orphaned Eye Jewel",
        }),
      ],
    });
    expect(buildPreviewGear(unequippedBelt)).toStrictEqual([]);

    const unlockedRing = makeBuild("poe1", {
      equipment_slots: [...base.equipment_slots, "Ring 3"],
      items: [
        makeItem("poe1", { id: 1, rarity: "RARE", slot: "Ring 2", title: "Second Ring" }),
        makeItem("poe1", { id: 2, rarity: "UNIQUE", slot: "Ring 3", title: "Unlocked Ring" }),
        makeItem("poe1", { id: 3, rarity: "RARE", slot: "Belt", title: "Leather Belt" }),
      ],
    });
    expect(buildPreviewGear(unlockedRing).map((entry) => entry.slot)).toStrictEqual([
      "Ring 2",
      "Ring 3",
      "Belt",
    ]);
  });
});
