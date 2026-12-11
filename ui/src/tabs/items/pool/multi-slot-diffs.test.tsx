// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, typescript/prefer-readonly-parameter-types */

import type { BuildItemView, IpcClient, TreeJewelSocketView } from "../../../backend/types";
import { POE1_XML, importBuild, loadData, openTab, renderApp } from "../../../testing/test-support";
import { comparisonSections, equipDiffSections } from "../card/slot-diff";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import {
  parseMockItemControls,
  parseMockItemCraftState,
} from "../../../backend/mock-build/item-controls";
import { EquipmentSlots } from "../doll/slots/equipment-slots";
import { poolElement } from "./pool-fixture";
import { poolPreviewSlots } from "./pool-slot";

const SOCKET_SLOTS = ["Belt Abyssal Socket 1", "Belt Abyssal Socket 2"];

function poolItem(raw: string, equippedSlot: string | null, id: number): BuildItemView {
  const craft_state = parseMockItemCraftState("poe1", raw);
  let compatible_slots: readonly string[] = [];
  if (raw.includes("Eye Jewel")) {
    compatible_slots = SOCKET_SLOTS;
  }
  return {
    compatible_slots,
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
const NO_SOCKETS: readonly TreeJewelSocketView[] = [];

describe("multi-slot hover stat diffs", () => {
  it("names each change of an item", () => {
    const deltas = [
      { after: 110, before: 100, delta: 10, improved: true, line: "+10 Life", stat: "Life" },
    ];
    const sections = comparisonSections([
      { change: "remove", deltas, replaced: null, slot: "Ring 1" },
      { change: "equip", deltas, replaced: "Doom Bite", slot: "Ring 2" },
      { change: "equip", deltas, replaced: null, slot: "Jewel Socket #2" },
      { change: "deactivate", deltas, replaced: null, slot: "Flask 1" },
      { change: "activate", deltas, replaced: null, slot: "" },
    ]);
    expect(sections.map((section) => section.heading)).toStrictEqual([
      "Remove from Ring 1",
      "Equip in Ring 2 (replacing Doom Bite)",
      "Equip in Jewel Socket #2",
      "Deactivate Flask 1",
      "Activate",
    ]);
  });

  it("names the replaced item in each diff heading", () => {
    const deltas = [
      { after: 110, before: 100, delta: 10, improved: true, line: "+10 Life", stat: "Life" },
    ];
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
      occupiedSlots: new Set(["Belt", "Belt Abyssal Socket 1"]),
      slots: ["Belt", ...SOCKET_SLOTS],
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
      <EquipmentSlots.Provider value={SOCKET_SLOTS}>
        {poolElement({
          allItems: POOL_ITEMS,
          canEdit: true,
          jewelSockets: NO_SOCKETS,
          onEquipPoolItem: vi.fn<() => Promise<boolean>>().mockResolvedValue(true),
        })}
      </EquipmentSlots.Provider>,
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

  it("shows the removal of a worn ring and its other slot on hover", async () => {
    await openItemsTab();
    const doll = screen.getByRole("group", { name: "Equipment" });
    fireEvent.mouseEnter(within(doll).getByRole("button", { name: /^Ring 1: Doom Bite/u }));
    const diff = await within(doll).findByLabelText("Item stat diff preview");
    expect(sectionHeadings(diff)).toStrictEqual(["Equip in Ring 2", "Remove from Ring 1"]);
  });

  it("previews hovered unique and base rings in both slots with replaced item names", async () => {
    const client = await openItemsTab();
    const compareSpy = vi.spyOn(client, "compareItem");
    fireEvent.click(screen.getByRole("button", { name: "Browse Uniques" }));
    const uniques = await screen.findByRole("list", { name: "Unique items" });
    fireEvent.mouseEnter(
      await within(uniques).findByRole("button", { name: /^Kalandra's Touch/u }),
    );
    const uniqueDiff = await screen.findByLabelText("Item stat diff preview");
    expect(JSON.stringify(compareSpy.mock.lastCall)).toMatch(/Kalandra's Touch.*,null\]$/u);
    expect(sectionHeadings(uniqueDiff)).toStrictEqual(["Equip in Ring 1 (replacing Doom Bite)"]);

    fireEvent.change(screen.getByLabelText("Unique target slot"), { target: { value: "Ring 2" } });
    fireEvent.mouseEnter(
      await within(uniques).findByRole("button", { name: /^Kalandra's Touch/u }),
    );
    await vi.waitFor(() => {
      expect(compareSpy.mock.lastCall?.[1]).toBe("Ring 2");
    });

    fireEvent.click(screen.getByRole("button", { name: "Browse Uniques" }));
    fireEvent.click(screen.getByRole("button", { name: "Create from Base" }));
    fireEvent.change(screen.getByLabelText("Search base items"), { target: { value: "Opal" } });
    const bases = await screen.findByRole("list", { name: "Base items" });
    fireEvent.mouseEnter(await within(bases).findByRole("button", { name: /^Opal Ring\b/u }));
    await vi.waitFor(() => {
      expect(JSON.stringify(compareSpy.mock.lastCall)).toContain("Opal Ring");
    });
    const baseDiff = await screen.findByLabelText("Item stat diff preview");
    expect(sectionHeadings(baseDiff)).toStrictEqual(["Equip in Ring 1 (replacing Doom Bite)"]);
  });
});
