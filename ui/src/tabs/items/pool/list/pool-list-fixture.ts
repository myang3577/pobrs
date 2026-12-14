// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildItemView, TreeJewelSocketView } from "../../../../backend/types";
import {
  parseMockItemControls,
  parseMockItemCraftState,
} from "../../../../backend/mock-build/item-controls";
import { render, screen } from "@testing-library/react";
import type { JSX } from "react";
import type { Mock } from "vitest";
import type { SetNames } from "./set-names";
import { poolElement } from "../pool-fixture";
import { vi } from "vitest";

interface PoolItemSpec {
  readonly id: number;
  readonly rarity: string;
  readonly name: string;
  readonly base: string;
  readonly slots?: readonly string[];
  readonly equippedSlot?: string;
  readonly isJewel?: boolean;
  readonly usedInSpecs?: readonly number[];
}

function poolItem(spec: PoolItemSpec): BuildItemView {
  const raw = `Rarity: ${spec.rarity}\n${spec.name}\n${spec.base}`;
  let usedInSets: readonly number[] = [];
  if (spec.equippedSlot !== undefined) {
    usedInSets = [1];
  }
  return {
    compatible_slots: spec.slots ?? [],
    controls: parseMockItemControls("poe1", raw),
    craft_state: { ...parseMockItemCraftState("poe1", raw), base_name: spec.base },
    equipped_slot: spec.equippedSlot ?? null,
    id: spec.id,
    is_jewel: spec.isJewel ?? false,
    raw,
    title: `${spec.name} — ${spec.base}`,
    used_in_sets: usedInSets,
    used_in_specs: spec.usedInSpecs ?? [],
  };
}

const RINGS = ["Ring 1", "Ring 2"];
const WEAPONS = ["Weapon 1", "Weapon 2", "Weapon 1 Swap", "Weapon 2 Swap"];

const DOOM_LOOP = poolItem({
  base: "Iron Ring",
  id: 1,
  name: "Doom Loop",
  rarity: "RARE",
  slots: RINGS,
});
const ANDVARIUS = poolItem({
  base: "Gold Ring",
  id: 2,
  name: "Andvarius",
  rarity: "UNIQUE",
  slots: RINGS,
});
const PLAIN_SASH = poolItem({
  base: "Heavy Belt",
  id: 3,
  name: "Plain Sash",
  rarity: "NORMAL",
  slots: ["Belt"],
});
const AMULET = poolItem({
  base: "Jade Amulet",
  equippedSlot: "Amulet",
  id: 4,
  name: "Azure Amulet",
  rarity: "MAGIC",
  slots: ["Amulet"],
});
const SOCKETED = poolItem({
  base: "Cobalt Jewel",
  id: 5,
  isJewel: true,
  name: "Grim Eye",
  rarity: "RARE",
});
const AXE = poolItem({
  base: "Siege Axe",
  id: 6,
  name: "Storm Cleaver",
  rarity: "MAGIC",
  slots: WEAPONS,
});

const ITEMS = [DOOM_LOOP, ANDVARIUS, PLAIN_SASH, AMULET, SOCKETED, AXE];
const SOCKETS: readonly TreeJewelSocketView[] = [
  { item_id: 5, item_title: "Grim Eye", node_id: 26_725, node_name: "Jewel Socket" },
];

const SETS: SetNames = {
  active_item_set: 1,
  active_spec: 1,
  item_sets: [
    { id: 1, slots: [], title: "Default" },
    { id: 4, slots: [], title: "Mapping" },
  ],
  loadouts: [],
  tree_specs: [
    { id: 1, older_version: null, title: "Leveling" },
    { id: 2, older_version: null, title: "Bossing" },
  ],
};

interface PoolHandlers {
  readonly handleDeleteItems: Mock<(itemIds: readonly number[]) => Promise<boolean>>;
  readonly handleEquipPoolItem: Mock<(itemId: number, slot: string) => Promise<boolean>>;
  readonly rerender: (next: PoolOptions) => void;
}

interface PoolOptions {
  readonly items?: readonly BuildItemView[];
  readonly canEdit?: boolean;
  readonly weaponSet?: number;
}

function renderPool(options: PoolOptions = {}): PoolHandlers {
  const handleDeleteItems = vi
    .fn<(itemIds: readonly number[]) => Promise<boolean>>()
    .mockResolvedValue(true);
  const handleEquipPoolItem = vi
    .fn<(itemId: number, slot: string) => Promise<boolean>>()
    .mockResolvedValue(true);
  function element(opts: PoolOptions): JSX.Element {
    return poolElement({
      allItems: opts.items ?? ITEMS,
      canEdit: opts.canEdit ?? true,
      jewelSockets: SOCKETS,
      onDeleteItems: handleDeleteItems,
      onEquipPoolItem: handleEquipPoolItem,
      sets: SETS,
      weaponSet: opts.weaponSet ?? 1,
    });
  }
  const { rerender } = render(element(options));
  return {
    handleDeleteItems,
    handleEquipPoolItem,
    rerender: (next) => {
      rerender(element({ ...options, ...next }));
    },
  };
}

function rowInfo(title: string): HTMLElement {
  const info = screen.getByRole("button", { name: title }).closest<HTMLElement>(".item-pool-info");
  if (info === null) {
    throw new Error(`no pool row for ${title}`);
  }
  return info;
}

export { AMULET, ANDVARIUS, AXE, DOOM_LOOP, PLAIN_SASH, SOCKETED, poolItem, renderPool, rowInfo };
