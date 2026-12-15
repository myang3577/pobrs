// Test fixtures mirror Rust Option<T> null payloads, IPC numbers, and DOM elements.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildItemView, EquippedSlot, TreeJewelSocketView } from "../../../../backend/types";
import { expect, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import {
  parseMockItemControls,
  parseMockItemCraftState,
} from "../../../../backend/mock-build/item-controls";
import type { JSX } from "react";
import type { Mock } from "vitest";
import type { SetNames } from "./set-names";
import { itemNameFromRaw } from "../../../../backend/mock-build/items/item-title";
import { poolElement } from "../pool-fixture";

interface PoolItemSpec {
  readonly id: number;
  readonly rarity: string;
  readonly name: string;
  readonly base: string;
  readonly slots?: readonly string[];
  readonly equippedSlot?: string;
  /** Defaults to the equipped slot of the active item set. */
  readonly firstEquipped?: EquippedSlot;
  readonly isJewel?: boolean;
  readonly usedInSets?: readonly number[];
  readonly usedInSpecs?: readonly number[];
}

function poolItem(spec: PoolItemSpec): BuildItemView {
  const raw = `Rarity: ${spec.rarity}\n${spec.name}\n${spec.base}`;
  let usedInSets: readonly number[] = spec.usedInSets ?? [];
  if (spec.usedInSets === undefined && spec.equippedSlot !== undefined) {
    usedInSets = [1];
  }
  let firstEquipped: EquippedSlot | null = spec.firstEquipped ?? null;
  if (firstEquipped === null && spec.equippedSlot !== undefined) {
    firstEquipped = { item_set: null, label: spec.equippedSlot };
  }
  return {
    compatible_slots: spec.slots ?? [],
    controls: parseMockItemControls("poe1", raw),
    craft_state: { ...parseMockItemCraftState("poe1", raw), base_name: spec.base },
    equipped_slot: spec.equippedSlot ?? null,
    first_equipped: firstEquipped,
    id: spec.id,
    is_jewel: spec.isJewel ?? false,
    name: itemNameFromRaw(raw),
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
  firstEquipped: { item_set: null, label: "Socket" },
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
  readonly handleDeleteItem: Mock<(itemId: number) => Promise<boolean>>;
  readonly handleDeleteItems: Mock<(itemIds: readonly number[]) => Promise<boolean>>;
  readonly handleEquipPoolItem: Mock<(itemId: number, slot: string) => Promise<boolean>>;
  readonly handleOpenItem: Mock<(itemId: number) => void>;
  readonly handleUnequipSlot: Mock<(slot: string) => Promise<boolean>>;
  readonly handleSortItems: Mock<() => Promise<boolean>>;
  readonly rerender: (next: PoolOptions) => void;
}

interface PoolOptions {
  readonly items?: readonly BuildItemView[];
  readonly canEdit?: boolean;
  readonly weaponSet?: number;
}

function renderPool(options: PoolOptions = {}): PoolHandlers {
  const handleDeleteItem = vi.fn<(itemId: number) => Promise<boolean>>().mockResolvedValue(true);
  const handleDeleteItems = vi
    .fn<(itemIds: readonly number[]) => Promise<boolean>>()
    .mockResolvedValue(true);
  const handleEquipPoolItem = vi
    .fn<(itemId: number, slot: string) => Promise<boolean>>()
    .mockResolvedValue(true);
  const handleUnequipSlot = vi.fn<(slot: string) => Promise<boolean>>().mockResolvedValue(true);
  const handleSortItems = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  const handleOpenItem = vi.fn<(itemId: number) => void>();
  function element(opts: PoolOptions): JSX.Element {
    return poolElement({
      allItems: opts.items ?? ITEMS,
      canEdit: opts.canEdit ?? true,
      jewelSockets: SOCKETS,
      onDeleteItem: handleDeleteItem,
      onDeleteItems: handleDeleteItems,
      onEquipPoolItem: handleEquipPoolItem,
      onOpenItem: handleOpenItem,
      onSortItems: handleSortItems,
      onUnequipSlot: handleUnequipSlot,
      sets: SETS,
      weaponSet: opts.weaponSet ?? 1,
    });
  }
  const { rerender } = render(element(options));
  return {
    handleDeleteItem,
    handleDeleteItems,
    handleEquipPoolItem,
    handleOpenItem,
    handleSortItems,
    handleUnequipSlot,
    rerender: (next) => {
      rerender(element({ ...options, ...next }));
    },
  };
}

function rowButton(title: string): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", {
    name: new RegExp(`^${title.replaceAll(/[.*+?^${}()|[\]\\]/gu, String.raw`\$&`)}`, "u"),
  });
}

const DRAG_DATA = {
  dataTransfer: {
    dropEffect: "",
    effectAllowed: "",
    setData: vi.fn<(format: string, data: string) => void>(),
  },
};

function closestListItem(element: HTMLElement): HTMLElement {
  const found = element.closest("li");
  if (found === null) {
    throw new Error(`expected list item ancestor for ${element.textContent}`);
  }
  return found;
}

function dragElement(from: HTMLElement, to: HTMLElement): void {
  fireEvent.dragStart(from, DRAG_DATA);
  fireEvent.dragOver(to, DRAG_DATA);
  fireEvent.drop(to, DRAG_DATA);
  fireEvent.dragEnd(from, DRAG_DATA);
}

async function waitForIdlePoolToolbar(): Promise<void> {
  await vi.waitFor(() => {
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Sort" }).disabled).toBe(false);
  });
}

function poolToolbarButtonLabels(): readonly string[] {
  const toolbar = screen.getByLabelText("Filter item pool by loadout").parentElement;
  if (toolbar === null) {
    throw new Error("missing pool toolbar");
  }
  return [...toolbar.querySelectorAll("button")].map((btn) => btn.textContent);
}

export {
  AMULET,
  ANDVARIUS,
  AXE,
  DOOM_LOOP,
  PLAIN_SASH,
  SOCKETED,
  closestListItem,
  dragElement,
  poolItem,
  poolToolbarButtonLabels,
  renderPool,
  rowButton,
  waitForIdlePoolToolbar,
};
