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
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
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

function equipViaForm(slot: string, rawText: string): void {
  fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: slot } });
  fireEvent.change(screen.getByLabelText("Custom item text"), { target: { value: rawText } });
  fireEvent.click(screen.getByRole("button", { name: "Equip" }));
}

async function openUniqueList(): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole("button", { name: "Browse Uniques" }));
  return screen.findByRole("list", { name: "Unique items" });
}

function firstMatching(elements: readonly HTMLElement[]): HTMLElement {
  const [first] = elements;
  if (first === undefined) {
    throw new Error("expected matching element");
  }
  return first;
}

afterEach(() => {
  vi.useRealTimers();
});

describe("item diff previews, swap slots, and jewel/item pool", () => {
  it("shows stat-diff preview badges when hovering a unique in UniqueBrowser", async () => {
    await openItemsTab("PoE 1");
    const list = await openUniqueList();
    const headhunter = await within(list).findByRole("button", { name: /^Headhunter/u });

    fireEvent.mouseEnter(headhunter);
    const diffBox = await screen.findByLabelText("Item stat diff preview");
    expect(diffBox.textContent).toContain("Equip in Belt");
    expect(diffBox.textContent).toContain("+48 Strength");
    expect(diffBox.textContent).toContain("+33 Life");
  });

  it("skips weapon-slot diff preview when hovering a unique jewel", async () => {
    const client = await openItemsTab("PoE 1");
    const previewSpy = vi.spyOn(client, "previewEquipItem");
    const list = await openUniqueList();
    const headhunter = await within(list).findByRole("button", { name: /^Headhunter/u });
    const jewel = await within(list).findByRole("button", { name: /^Brutal Restraint/u });

    fireEvent.mouseEnter(headhunter);
    await screen.findByLabelText("Item stat diff preview");
    previewSpy.mockClear();

    vi.useFakeTimers();
    fireEvent.mouseEnter(jewel);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(250);
    });
    expect(screen.queryByLabelText("Item stat diff preview")).toBeNull();
    expect(previewSpy).not.toHaveBeenCalled();
  });

  it("shows live stat-diff preview badges while editing an item in ItemEditor", async () => {
    await openItemsTab("PoE 1");
    fireEvent.click(screen.getByRole("button", { name: "Edit item text" }));
    fireEvent.change(screen.getByLabelText("Quick mod"), {
      target: { value: "+40% to Fire Resistance" },
    });

    const diffBox = await screen.findByLabelText("Item stat diff preview");
    expect(diffBox.textContent).toContain("Equip in Ring 1");
    expect(diffBox.textContent).toContain("+40 Fire Resistance");
  });

  it("shows no flask buff preview when editing an inactive Flask 1 in ItemEditor", async () => {
    const client = await openItemsTab("PoE 1");
    const previewUpdateSpy = vi.spyOn(client, "previewUpdateItemText");
    const previewEquipSpy = vi.spyOn(client, "previewEquipItem");

    equipViaForm("Flask 1", "Rarity: MAGIC\nGranite Flask\n+1500 to Armour");
    const flaskToggle = await screen.findByRole<HTMLInputElement>("checkbox", {
      name: "Active Flask 1",
    });
    fireEvent.click(flaskToggle);
    await vi.waitFor(() => {
      expect(flaskToggle.checked).toBe(false);
    });
    previewUpdateSpy.mockClear();
    previewEquipSpy.mockClear();

    fireEvent.click(screen.getByRole("button", { name: "Edit item text" }));
    fireEvent.change(screen.getByLabelText("Quick mod"), {
      target: { value: "+40% to Fire Resistance" },
    });
    await vi.waitFor(() => {
      expect(previewUpdateSpy).toHaveBeenCalledWith(
        "Flask 1",
        expect.stringContaining("+40% to Fire Resistance"),
      );
    });
    expect(previewEquipSpy).not.toHaveBeenCalled();
    expect(screen.queryByLabelText("Item stat diff preview")).toBeNull();
  });

  it("equips items into Weapon 1 Swap and activates swap stats on Weapon Set II", async () => {
    const client = await openItemsTab("PoE 1");
    expect(slotOptionValues()).toContain("Weapon 1 Swap");
    expect(slotOptionValues()).toContain("Weapon 2 Swap");

    const swapRaw = "Rarity: RARE\nSwap Cleaver\nVaal Axe\n+80 to maximum Life";
    equipViaForm("Weapon 1 Swap", swapRaw);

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

  it("offers the Weapon 1/2 Swap and limb slots in PoE 2, and Ring 3 only if a modifier gives it", async () => {
    await openItemsTab("PoE 2");
    const slots = slotOptionValues();
    expect(slots).toContain("Weapon 1 Swap");
    expect(slots).toContain("Weapon 2 Swap");
    expect(slots).toContain("Leg 2");
    expect(slots).not.toContain("Ring 3");
  });

  it("uses Unequipped filter label, confirms in-use deletes, and clears editing state", async () => {
    await openItemsTab("PoE 1");
    const poolSection = screen.getByRole("region", { name: "Item and jewel pool" });
    expect(within(poolSection).getByRole("button", { name: "Unequipped" })).toBeInstanceOf(
      HTMLButtonElement,
    );

    fireEvent.click(within(poolSection).getByRole("button", { name: "All Items" }));
    expect(within(poolSection).getByText("Sets: 1")).toBeInstanceOf(HTMLElement);

    fireEvent.click(
      within(poolSection).getByRole("button", { name: "Edit Doom Bite — Steel Ring" }),
    );
    expect(within(poolSection).getByLabelText("Edit pool item text")).toBeInstanceOf(
      HTMLTextAreaElement,
    );

    fireEvent.click(
      within(poolSection).getByRole("button", { name: "Delete Doom Bite — Steel Ring" }),
    );
    const confirmButton = within(poolSection).getByRole("button", {
      name: "Confirm delete Doom Bite — Steel Ring",
    });
    fireEvent.click(confirmButton);

    await vi.waitFor(() => {
      expect(within(poolSection).queryByLabelText("Edit pool item text")).toBeNull();
    });
  });

  it("supports Duplicate, Equip to slot, and hover stat-diff preview on pool items", async () => {
    const client = await openItemsTab("PoE 1");
    const poolSection = screen.getByRole("region", { name: "Item and jewel pool" });

    fireEvent.change(within(poolSection).getByLabelText("Pool item text"), {
      target: { value: "Rarity: RARE\nTitan Cord\nLeather Belt\n+60 to maximum Life" },
    });
    fireEvent.click(within(poolSection).getByRole("button", { name: "Add to pool" }));

    const beltPreviewBtn = await within(poolSection).findByRole("button", {
      name: "Titan Cord — Leather Belt",
    });
    fireEvent.mouseEnter(beltPreviewBtn);
    const diffBox = await within(poolSection).findByLabelText("Item stat diff preview");
    expect(diffBox.textContent).toContain("Equip in Belt");
    expect(diffBox.textContent).toContain("+60 Life");

    fireEvent.click(
      within(poolSection).getByRole("button", { name: "Duplicate Titan Cord — Leather Belt" }),
    );
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(
        build.all_items.filter((entry) => entry.title === "Titan Cord — Leather Belt"),
      ).toHaveLength(2);
    });

    const firstEquipSelect = firstMatching(
      within(poolSection).getAllByLabelText("Equip Titan Cord — Leather Belt to slot"),
    );
    expect(firstEquipSelect).toBeInstanceOf(HTMLSelectElement);
    fireEvent.change(firstEquipSelect, { target: { value: "Belt" } });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.items.some((entry) => entry.slot === "Belt")).toBe(true);
    });
  });
});
