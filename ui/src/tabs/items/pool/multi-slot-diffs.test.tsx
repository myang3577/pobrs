// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, typescript/prefer-readonly-parameter-types */

import type {
  BaseItemOption,
  BuildItemView,
  IpcClient,
  TreeJewelSocketView,
} from "../../../backend/types";
import { POE1_XML, importBuild, loadData, openTab, renderApp } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import {
  parseMockItemControls,
  parseMockItemCraftState,
} from "../../../backend/mock-build/item-controls";
import { ItemPool } from "./ItemPool";
import { baseCompareSlots } from "../base-picker/base-items";
import { equipDiffSections } from "../card/slot-diff";
import { poolPreviewSlots } from "./pool-slot";
import { uniqueCompareSlots } from "../uniques/unique-items";

function base(name: string, itemType: string, defaultSlot: string | null): BaseItemOption {
  return {
    base_type_id: null,
    default_slot: defaultSlot,
    item_type: itemType,
    label: name,
    lines: [],
    name,
    req_level: 1,
    sub_type: null,
  };
}

function poolItem(raw: string, equippedSlot: string | null, id: number): BuildItemView {
  const craft_state = parseMockItemCraftState("poe1", raw);
  return {
    compatible_slots: [],
    controls: parseMockItemControls("poe1", raw),
    craft_state,
    equipped_slot: equippedSlot,
    id,
    is_jewel: craft_state.base_name.endsWith("Jewel"),
    raw,
    title: `${craft_state.name} — ${craft_state.base_name}`,
    used_in_sets: [],
  };
}

const EYE_JEWEL = poolItem("Rarity: RARE\nGrim Eye\nMurderous Eye Jewel\n+20 to Life", null, 3);
const STYGIAN = poolItem(
  "Rarity: RARE\nGlyph Cord\nStygian Vise\nHas 2 Abyssal Sockets",
  "Belt",
  1,
);
const SOCKETED_EYE = poolItem(
  "Rarity: RARE\nOld Eye\nHypnotic Eye Jewel\n+5 to Life",
  "Belt Abyssal Socket 1",
  2,
);

async function openItemsTab(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Items");
  return client;
}

function sectionHeadings(diff: HTMLElement): readonly (string | null)[] {
  return within(diff)
    .getAllByRole("region")
    .map((section) => section.getAttribute("aria-label"));
}

const POOL_ITEMS: readonly BuildItemView[] = [STYGIAN, SOCKETED_EYE, EYE_JEWEL];
const POE1_SLOTS = [
  "Weapon 1",
  "Weapon 2",
  "Weapon 1 Swap",
  "Weapon 2 Swap",
  "Ring 1",
  "Ring 2",
  "Flask 1",
  "Flask 2",
  "Flask 3",
  "Flask 4",
  "Flask 5",
];
const NO_SOCKETS: readonly TreeJewelSocketView[] = [];

describe("multi-slot hover stat diffs", () => {
  it("compares catalog items against every shown slot of the same family", () => {
    const target = { game: "poe1", slots: POE1_SLOTS, useSecondWeaponSet: false } as const;
    expect([
      baseCompareSlots(target, base("Opal Ring", "Ring", "Ring 1")),
      baseCompareSlots(target, base("Jewelled Foil", "One Hand Sword", "Weapon 1")),
      baseCompareSlots(target, base("Vaal Axe", "Two Hand Axe", "Weapon 1")),
      baseCompareSlots(target, base("Divine Life Flask", "Flask", "Flask 1")),
      baseCompareSlots(target, base("Cobalt Jewel", "Jewel", null)),
      baseCompareSlots(
        { ...target, slots: [...POE1_SLOTS, "Ring 3"] },
        base("Opal Ring", "Ring", "Ring 1"),
      ),
    ]).toStrictEqual([
      ["Ring 1", "Ring 2"],
      ["Weapon 1", "Weapon 2"],
      ["Weapon 1"],
      ["Flask 1", "Flask 2", "Flask 3", "Flask 4", "Flask 5"],
      [],
      ["Ring 1", "Ring 2", "Ring 3"],
    ]);
  });

  it("uses the unique target slot override as the only comparison slot", () => {
    const ring = { base_name: "Gold Ring", default_slot: "Ring 1", item_type: "Ring" };
    const target = { slots: POE1_SLOTS, useSecondWeaponSet: false };
    expect(
      ["", "Ring 1", "Ring 2", "Jewel"].map((targetSlot) =>
        uniqueCompareSlots("poe1", { ...target, targetSlot }, ring),
      ),
    ).toStrictEqual([["Ring 1", "Ring 2"], ["Ring 1"], ["Ring 2"], []]);
  });

  it("compares active swap weapon slots when Weapon Set II is selected", () => {
    const swordBase = base("Jewelled Foil", "One Hand Sword", "Weapon 1");
    const swordUnique = {
      base_name: "Jewelled Foil",
      default_slot: "Weapon 1",
      item_type: "One Hand Sword",
    };
    const target = { slots: POE1_SLOTS, useSecondWeaponSet: true };
    const poolSword = poolItem("Rarity: RARE\nDoom Edge\nJewelled Foil\n+20 to Strength", null, 9);
    const poolSlots = poolPreviewSlots(poolSword, {
      game: "poe1",
      occupiedSlots: new Set(["Weapon 1", "Weapon 1 Swap"]),
      slots: ["Weapon 1", "Weapon 2", "Weapon 1 Swap", "Weapon 2 Swap"],
      useSecondWeaponSet: true,
    });
    expect([
      baseCompareSlots({ ...target, game: "poe1" }, swordBase),
      uniqueCompareSlots("poe1", { ...target, targetSlot: "" }, swordUnique),
      poolSlots,
    ]).toStrictEqual([
      ["Weapon 1 Swap", "Weapon 2 Swap"],
      ["Weapon 1 Swap", "Weapon 2 Swap"],
      ["Weapon 2 Swap", "Weapon 1 Swap"],
    ]);
  });

  it("names the replaced item in each diff heading", () => {
    const deltas = [{ after: 110, before: 100, delta: 10, stat: "Life" }];
    const sections = equipDiffSections(
      [
        { deltas, slot: "Ring 1" },
        { deltas, slot: "Ring 2" },
      ],
      new Map([["Ring 1", "Doom Bite — Steel Ring"]]),
    );
    expect(sections.map((section) => section.heading)).toStrictEqual([
      "Equip in Ring 1 (replacing Doom Bite)",
      "Equip in Ring 2",
    ]);
  });

  it("compares abyss jewels against gear abyssal sockets with empty sockets first", () => {
    const ctx = {
      game: "poe1" as const,
      occupiedSlots: new Set(["Belt", "Belt Abyssal Socket 1"]),
      slots: ["Belt"],
      socketSlots: ["Belt Abyssal Socket 1", "Belt Abyssal Socket 2"],
    };
    expect([
      poolPreviewSlots(EYE_JEWEL, ctx),
      poolPreviewSlots(SOCKETED_EYE, ctx),
      poolPreviewSlots(STYGIAN, ctx),
    ]).toStrictEqual([
      ["Belt Abyssal Socket 2", "Belt Abyssal Socket 1"],
      ["Belt Abyssal Socket 2"],
      [],
    ]);
  });

  it("offers the abyssal sockets of equipped gear in the abyss jewel equip selector", () => {
    render(
      <ItemPool
        game="poe1"
        allItems={POOL_ITEMS}
        jewelSockets={NO_SOCKETS}
        canEdit
        onAddItem={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
        onUpdateItemById={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
        onDeleteItem={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
        onEquipPoolItem={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
      />,
    );
    const select = screen.getByLabelText<HTMLSelectElement>(
      "Equip Grim Eye — Murderous Eye Jewel to slot",
    );
    expect([...select.options].map((option) => option.value)).toStrictEqual([
      "",
      "Belt Abyssal Socket 1",
      "Belt Abyssal Socket 2",
    ]);
  });

  it("shows one diff section per ring when hovering a pool ring", async () => {
    await openItemsTab();
    const pool = screen.getByRole("region", { name: "Item and jewel pool" });
    fireEvent.change(within(pool).getByLabelText("Pool item text"), {
      target: { value: "Rarity: RARE\nStorm Loop\nIron Ring\n+30 to maximum Life" },
    });
    fireEvent.click(within(pool).getByRole("button", { name: "Add to pool" }));

    fireEvent.mouseEnter(
      await within(pool).findByRole("button", { name: "Storm Loop — Iron Ring" }),
    );
    const diff = await within(pool).findByLabelText("Item stat diff preview");
    expect(sectionHeadings(diff)).toStrictEqual([
      "Equip in Ring 2",
      "Equip in Ring 1 (replacing Doom Bite)",
    ]);
  });

  it("previews hovered unique and base rings in both slots with replaced item names", async () => {
    const client = await openItemsTab();
    const previewSpy = vi.spyOn(client, "previewEquipItem");
    fireEvent.click(screen.getByRole("button", { name: "Browse Uniques" }));
    const uniques = await screen.findByRole("list", { name: "Unique items" });
    fireEvent.mouseEnter(
      await within(uniques).findByRole("button", { name: /^Kalandra's Touch/u }),
    );
    const uniqueDiff = await screen.findByLabelText("Item stat diff preview");
    expect(previewSpy.mock.calls.map(([slot]) => slot)).toStrictEqual(["Ring 1", "Ring 2"]);
    expect(sectionHeadings(uniqueDiff)).toStrictEqual(["Equip in Ring 1 (replacing Doom Bite)"]);

    fireEvent.click(screen.getByRole("button", { name: "Browse Uniques" }));
    fireEvent.click(screen.getByRole("button", { name: "Create from Base" }));
    fireEvent.change(screen.getByLabelText("Search base items"), { target: { value: "Opal" } });
    const bases = await screen.findByRole("list", { name: "Base items" });
    fireEvent.mouseEnter(await within(bases).findByRole("button", { name: /^Opal Ring\b/u }));
    await vi.waitFor(() => {
      expect(previewSpy).toHaveBeenCalledWith("Ring 2", expect.stringContaining("Opal Ring"));
    });
    const baseDiff = await screen.findByLabelText("Item stat diff preview");
    expect(sectionHeadings(baseDiff)).toStrictEqual(["Equip in Ring 1 (replacing Doom Bite)"]);
  });
});
