// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, counts, and timeouts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE1_XML,
  POE2_XML,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";

function xmlFor(game: "PoE 1" | "PoE 2"): string {
  if (game === "PoE 2") {
    return POE2_XML;
  }
  return POE1_XML;
}

async function openItemsTab(game: "PoE 1" | "PoE 2" = "PoE 1"): Promise<IpcClient> {
  const client = await renderApp();
  await loadData(game);
  await importBuild(xmlFor(game));
  openTab("Items");
  return client;
}

async function currentLife(client: IpcClient): Promise<number> {
  const build = await currentBuild(client);
  return build.stats["Life"] ?? 0;
}

function slotOptionValues(): readonly string[] {
  const select = screen.getByLabelText<HTMLSelectElement>("Item slot");
  return [...select.options].map((option) => option.value);
}

describe("item diff previews, swap slots, and jewel/item pool", () => {
  it("shows stat-diff preview badges when hovering a unique in UniqueBrowser", async () => {
    await openItemsTab("PoE 1");
    fireEvent.click(screen.getByRole("button", { name: "Browse Uniques" }));
    const list = await screen.findByRole("list", { name: "Unique items" });
    const headhunter = await within(list).findByRole("button", { name: /Headhunter/u });

    fireEvent.mouseEnter(headhunter);
    const diffBox = await screen.findByLabelText("Item stat diff preview");
    expect(diffBox.textContent).toContain("Equip in Belt");
    expect(diffBox.textContent).toContain("+48 Str");
    expect(diffBox.textContent).toContain("+33 Life");
  });

  it("shows live stat-diff preview badges while editing an item in ItemEditor", async () => {
    await openItemsTab("PoE 1");
    fireEvent.click(screen.getByRole("button", { name: "Edit item text" }));
    fireEvent.change(screen.getByLabelText("Quick mod"), {
      target: { value: "+40% to Fire Resistance" },
    });

    const diffBox = await screen.findByLabelText("Item stat diff preview");
    expect(diffBox.textContent).toContain("Equip in Ring 1");
    expect(diffBox.textContent).toContain("+40 FireResist");
  });

  it("equips items into Weapon 1 Swap and activates swap stats on Weapon Set II", async () => {
    const client = await openItemsTab("PoE 1");
    expect(slotOptionValues()).toContain("Weapon 1 Swap");
    expect(slotOptionValues()).toContain("Weapon 2 Swap");

    const swapRaw = "Rarity: RARE\nSwap Cleaver\nVaal Axe\n+80 to maximum Life";
    fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: "Weapon 1 Swap" } });
    fireEvent.change(screen.getByLabelText("Custom item text"), { target: { value: swapRaw } });
    fireEvent.click(screen.getByRole("button", { name: "Equip" }));

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      const swapItem = build.items.find((entry) => entry.slot === "Weapon 1 Swap");
      expect(swapItem?.title).toBe("Swap Cleaver — Vaal Axe");
    });

    const beforeLife = await currentLife(client);
    fireEvent.click(screen.getByRole("button", { name: "Weapon Set I" }));
    await vi.waitFor(async () => {
      await expect(currentLife(client)).resolves.toBe(beforeLife + 80);
    });
  });

  it("creates, edits, deletes, and undoes unequipped tree jewels in ItemPool", async () => {
    const client = await openItemsTab("PoE 1");
    const poolSection = screen.getByRole("region", { name: "Item and jewel pool" });
    const poolList = within(poolSection).getByRole("list", { name: "Pool items" });
    expect(within(poolList).getAllByRole("listitem")).toHaveLength(2);

    fireEvent.click(within(poolSection).getByRole("button", { name: "New Jewel Template" }));
    fireEvent.click(within(poolSection).getByRole("button", { name: "Add to pool" }));

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.jewel_items).toHaveLength(3);
    });

    fireEvent.click(
      within(poolSection).getByRole("button", { name: "Edit New Jewel — Cobalt Jewel" }),
    );
    const editor = within(poolSection).getByLabelText<HTMLTextAreaElement>("Edit pool item text");
    fireEvent.change(editor, {
      target: { value: "Rarity: RARE\nRefined Jewel\nCobalt Jewel\n+30 to Strength" },
    });
    fireEvent.click(within(poolSection).getByRole("button", { name: "Save pool item" }));

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.jewel_items.map((entry) => entry.title)).toContain(
        "Refined Jewel — Cobalt Jewel",
      );
    });

    fireEvent.click(
      within(poolSection).getByRole("button", { name: "Delete Refined Jewel — Cobalt Jewel" }),
    );
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.jewel_items).toHaveLength(2);
    });

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.jewel_items).toHaveLength(3);
    });
  });

  it("offers Weapon 1/2 Swap and Ring 3 slots in PoE 2", async () => {
    await openItemsTab("PoE 2");
    const slots = slotOptionValues();
    expect(slots).toContain("Weapon 1 Swap");
    expect(slots).toContain("Weapon 2 Swap");
    expect(slots).toContain("Ring 3");
  });
});
