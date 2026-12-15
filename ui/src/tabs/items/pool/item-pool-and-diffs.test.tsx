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
import {
  addCustomItem,
  displayItemPanel,
  openSlotItem,
  saveDisplayItem,
} from "../../../testing/fixtures/items-ui";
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

/** The slots of the slot list. */
function slotNames(): readonly string[] {
  return screen
    .getAllByRole("combobox", { name: /^Item in /u })
    .map((select) => select.getAttribute("aria-label")?.replace("Item in ", "") ?? "");
}

async function uniqueList(): Promise<HTMLElement> {
  return screen.findByRole("list", { name: "Unique items" });
}

afterEach(() => {
  vi.useRealTimers();
});

describe("item diff previews, swap slots, and item list", () => {
  it("shows stat-diff preview badges when hovering a unique in UniqueBrowser", async () => {
    await openItemsTab("PoE 1");
    const list = await uniqueList();
    const headhunter = await within(list).findByRole("button", {
      name: "Headhunter, Leather Belt",
    });

    fireEvent.mouseEnter(headhunter);
    const diffBox = await screen.findByLabelText("Item stat diff preview");
    expect(diffBox.textContent).toContain("Equip in Belt");
    expect(diffBox.textContent).toContain("+48 Strength");
    expect(diffBox.textContent).toContain("+33 Total Life");
  });

  it("shows no equipment slots when hovering a unique jewel", async () => {
    await openItemsTab("PoE 1");
    const list = await uniqueList();
    const headhunter = await within(list).findByRole("button", {
      name: "Headhunter, Leather Belt",
    });
    const jewel = await within(list).findByRole("button", {
      name: "Brutal Restraint, Timeless Jewel",
    });

    fireEvent.mouseEnter(headhunter);
    await screen.findByLabelText("Item stat diff preview");

    vi.useFakeTimers();
    fireEvent.mouseEnter(jewel);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(250);
    });
    expect(screen.queryByLabelText("Item stat diff preview")).toBeNull();
  });

  it("shows the stat changes of the display item on its card", async () => {
    await openItemsTab("PoE 1");
    const panel = await openSlotItem("Ring 1");
    fireEvent.click(within(panel).getByRole("button", { name: "Edit..." }));
    const dialog = screen.getByRole("dialog", { name: "Edit Item Text" });
    fireEvent.change(within(dialog).getByLabelText("Item text"), {
      target: { value: "Doom Bite\nSteel Ring\n+40% to Fire Resistance" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));

    const diffBox = await within(panel).findByLabelText("Item stat diff preview");
    expect(diffBox.textContent).toContain("Ring 1");
    expect(diffBox.textContent).toContain("+40 Fire Resistance");
  });

  it("equips items into Weapon 1 Swap and activates swap stats on Weapon Set II", async () => {
    const client = await openItemsTab("PoE 1");
    fireEvent.click(screen.getByRole("button", { name: "Weapon Set II" }));
    await vi.waitFor(() => {
      expect(slotNames()).toContain("Weapon 1 Swap");
    });
    expect(slotNames()).toContain("Weapon 2 Swap");

    const swapRaw = "Rarity: RARE\nSwap Cleaver\nVaal Axe\n+80 to maximum Life";
    const beforeLife = await currentLife(client);
    await addCustomItem(swapRaw);

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      const swapItem = build.items.find((entry) => entry.slot === "Weapon 1 Swap");
      expect(swapItem?.title).toBe("Swap Cleaver — Vaal Axe");
    });
    await vi.waitFor(async () => {
      await expect(currentLife(client)).resolves.toBe(beforeLife + 80);
    });
  });

  it("edits, deletes, and undoes pool items via upstream double-click and toolbar Delete", async () => {
    const client = await openItemsTab("PoE 1");
    const poolSection = screen.getByRole("region", { name: "Item and jewel pool" });
    const poolList = within(poolSection).getByRole("list", { name: "Pool items" });
    expect(within(poolList).getAllByRole("listitem")).toHaveLength(3);

    const jewelRow = within(poolSection).getByRole("button", {
      name: /^Brood Eye, Cobalt Jewel/u,
    });
    fireEvent.doubleClick(jewelRow);
    const panel = displayItemPanel();
    fireEvent.click(await within(panel).findByRole("button", { name: "Edit..." }));
    const dialog = screen.getByRole("dialog", { name: "Edit Item Text" });
    fireEvent.change(within(dialog).getByLabelText("Item text"), {
      target: { value: "Refined Jewel\nCobalt Jewel\n+30 to Strength" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await within(panel).findByText("Refined Jewel");
    await saveDisplayItem();

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.jewel_items.map((entry) => entry.title)).toContain(
        "Refined Jewel — Cobalt Jewel",
      );
    });

    fireEvent.click(
      within(poolSection).getByRole("button", { name: /^Refined Jewel, Cobalt Jewel/u }),
    );
    fireEvent.click(within(poolSection).getByRole("button", { name: "Delete" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.jewel_items).toHaveLength(1);
    });

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.jewel_items).toHaveLength(2);
    });
  });

  it("offers the limb slots in PoE 2, and Ring 3 only if a modifier gives it", async () => {
    await openItemsTab("PoE 2");
    const slots = slotNames();
    expect(slots).toContain("Leg 2");
    expect(slots).not.toContain("Ring 3");
  });

  it("confirms in-use deletes via modal and keeps the display item", async () => {
    await openItemsTab("PoE 1");
    const poolSection = screen.getByRole("region", { name: "Item and jewel pool" });
    const ringRow = within(poolSection).getByRole("button", { name: "Doom Bite, Steel Ring" });

    fireEvent.click(ringRow);
    fireEvent.doubleClick(ringRow);
    const panel = displayItemPanel();
    await within(panel).findByRole("button", { name: "Save" });

    fireEvent.click(within(poolSection).getByRole("button", { name: "Delete" }));
    const dialog = screen.getByRole("dialog", { name: "Delete Item" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));

    // Upstream keeps the copy; Save then adds it to the build again.
    const add = await within(panel).findByRole("button", { name: "Add to build" });
    expect(add.textContent).toBe("Add to build");
  });
});
