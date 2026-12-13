// Test fixtures mirror BuildView payloads from Rust, including null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { BuildView, Game, ItemView } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { PreviewGear } from "./PreviewGear";
import type { PreviewGearEntry } from "./preview-gear";
import { buildPreviewGear } from "./preview-gear";
import { demoBuild } from "../../../backend/mock-demo";
import { parseMockItemCraftState } from "../../../backend/mock-build/item-controls";

const EMPTY_ITEMS: readonly PreviewGearEntry[] = [];
const JEWEL_NODE_A = 101;
const JEWEL_NODE_B = 202;
const JEWEL_ID_A = 10;
const JEWEL_ID_B = 11;
const SECOND_WEAPON_SET_COUNT = 2;
const THIRD_WEAPON_SET_COUNT = 3;

function makeItem(
  game: Game,
  spec: {
    readonly active?: boolean;
    readonly id: number;
    readonly mod?: string;
    readonly rarity: "MAGIC" | "NORMAL" | "RARE" | "UNIQUE";
    readonly slot: string;
    readonly title: string;
  },
): ItemView {
  const modLine = spec.mod ?? "+20 to maximum Life";
  const raw = `Rarity: ${spec.rarity}\n${spec.title}\n${modLine}`;
  return {
    active: spec.active ?? true,
    craft_state: parseMockItemCraftState(game, raw),
    id: spec.id,
    raw,
    slot: spec.slot,
    title: spec.title,
  };
}

function makeBuild(game: Game, overrides: Partial<BuildView> = {}): BuildView {
  return {
    ...demoBuild(game, true),
    ...overrides,
  };
}

function makeRarityBuild(): BuildView {
  return makeBuild("poe1", {
    items: [
      makeItem("poe1", { id: 1, rarity: "NORMAL", slot: "Weapon 1", title: "Rusted Sword" }),
      makeItem("poe1", { id: 2, rarity: "MAGIC", slot: "Helmet", title: "Sturdy Helm" }),
      makeItem("poe1", {
        id: 3,
        mod: "+88 to maximum Life",
        rarity: "RARE",
        slot: "Body Armour",
        title: "Eagle Coat",
      }),
      makeItem("poe1", { id: 4, rarity: "UNIQUE", slot: "Belt", title: "Mageblood" }),
    ],
  });
}

describe(buildPreviewGear, () => {
  it("orders equipped items by slot and appends socketed tree jewels", () => {
    const build = makeBuild("poe1", {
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
      entries.map((entry) => entry.title).slice(entries.length - SECOND_WEAPON_SET_COUNT),
    ).toStrictEqual(["Brood Eye — Cobalt Jewel", "Doom Glint — Crimson Jewel"]);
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
});

describe(PreviewGear, () => {
  it("applies rarity color classes from the Items tab", () => {
    render(<PreviewGear items={buildPreviewGear(makeRarityBuild())} />);
    const gearRegion = screen.getByRole("region", { name: "Gear" });

    expect(within(gearRegion).getByRole("button", { name: "Rusted Sword" }).className).toContain(
      "item-card-normal",
    );
    expect(within(gearRegion).getByRole("button", { name: "Sturdy Helm" }).className).toContain(
      "item-card-magic",
    );
    expect(within(gearRegion).getByRole("button", { name: "Eagle Coat" }).className).toContain(
      "item-card-rare",
    );
    expect(within(gearRegion).getByRole("button", { name: "Mageblood" }).className).toContain(
      "item-card-unique",
    );
  });

  it("shows the item card on hover and hides it on mouse leave", () => {
    render(<PreviewGear items={buildPreviewGear(makeRarityBuild())} />);
    const rareButton = screen.getByRole("button", { name: "Eagle Coat" });
    expect(screen.queryByRole("tooltip")).toBeNull();

    fireEvent.mouseEnter(rareButton);
    const tooltip = screen.getByRole("tooltip");
    expect(within(tooltip).getByRole("article", { name: "Eagle Coat" }).textContent).toContain(
      "+88 to maximum Life",
    );

    fireEvent.mouseLeave(rareButton);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("shows the item card on keyboard focus and closes it on Escape", () => {
    render(<PreviewGear items={buildPreviewGear(makeRarityBuild())} />);
    const rareButton = screen.getByRole("button", { name: "Eagle Coat" });

    fireEvent.focus(rareButton);
    expect(screen.getByRole("tooltip").textContent).toContain("Eagle Coat");

    fireEvent.keyDown(rareButton, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("shows an empty state when no items are equipped", () => {
    render(<PreviewGear items={EMPTY_ITEMS} />);
    expect(screen.getByText("No equipped items.")).toBeInstanceOf(HTMLElement);
  });
});
