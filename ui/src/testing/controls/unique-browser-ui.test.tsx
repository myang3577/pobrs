// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

import {
  POE1_XML,
  POE2_XML,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderApp,
  waitForPickedSlot,
} from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";
import { mockUniques } from "../../backend/mock-build/base-items";

function uniques(): HTMLElement {
  return screen.getByRole("list", { name: "Unique items" });
}

function uniqueButtons(): string[] {
  return within(uniques())
    .queryAllByRole("listitem")
    .map((item) => within(item).getAllByRole("button")[0]?.textContent ?? "");
}

/** The picker list with the item card beside it. */
function pickerLayout(): HTMLElement {
  return uniques().closest<HTMLElement>(".card-layout") ?? uniques();
}

async function equippedText(client: IpcClient, slot: string): Promise<string | undefined> {
  const build = await currentBuild(client);
  return build.items.find((entry) => entry.slot === slot)?.raw;
}

function choose(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function search(text: string): void {
  fireEvent.change(screen.getByLabelText("Search unique items"), { target: { value: text } });
}

async function openBrowser(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Items");
  fireEvent.click(screen.getByRole("button", { name: "Browse Uniques" }));
  await within(await screen.findByRole("list", { name: "Unique items" })).findByText(/Headhunter/u);
  return client;
}

function firstElement(elements: readonly HTMLElement[]): HTMLElement {
  const [first] = elements;
  if (first === undefined) {
    throw new Error("expected at least one matching element");
  }
  return first;
}

describe("unique item browser", () => {
  it("lists all uniques of the game with base and type", async () => {
    await openBrowser();
    expect(uniqueButtons()).toHaveLength(mockUniques("poe1").length);
    expect(uniqueButtons()).toContain("Headhunter (Leather Belt, Belt)");
  });

  it("searches by unique name, base name, and mod text", async () => {
    await openBrowser();
    search("kalandra");
    expect(uniqueButtons()).toStrictEqual(["Kalandra's Touch (Ring, Ring)"]);
    search("stellar");
    expect(uniqueButtons()).toStrictEqual(["Astramentis (Stellar Amulet, Amulet)"]);
    search("gain its modifiers");
    expect(uniqueButtons()).toStrictEqual(["Headhunter (Leather Belt, Belt)"]);
    search("zzz");
    expect(screen.getByText("No unique items match the filters.")).toBeDefined();
  });

  it("filters by item type", async () => {
    await openBrowser();
    fireEvent.change(screen.getByLabelText("Unique item type"), { target: { value: "Belt" } });
    expect(uniqueButtons()).toHaveLength(2);
    search("mage");
    expect(uniqueButtons()).toStrictEqual(["Mageblood (Heavy Belt, Belt)"]);
  });

  it("fills the item text and default slot from a unique", async () => {
    await openBrowser();
    fireEvent.click(within(uniques()).getByRole("button", { name: /^Kalandra's Touch/u }));

    // The picked item takes what it can from the worn item first.
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLTextAreaElement>("Custom item text").value).toMatch(
        /^Rarity: UNIQUE\nKalandra's Touch\nRing/u,
      );
    });
    expect(screen.getByLabelText<HTMLSelectElement>("Item slot").value).toBe("Ring 1");
  });

  it("keeps the chosen slot for a unique without a default slot", async () => {
    await openBrowser();
    fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: "Gloves" } });
    fireEvent.click(within(uniques()).getByRole("button", { name: /^Brutal Restraint/u }));

    expect(screen.getByLabelText<HTMLSelectElement>("Item slot").value).toBe("Gloves");
  });

  it("equips the unique into its default slot", async () => {
    const client = await openBrowser();
    search("Headhunter");
    fireEvent.click(within(uniques()).getByRole("button", { name: /^Headhunter/u }));
    await waitForPickedSlot("Belt");
    fireEvent.click(screen.getByRole("button", { name: "Equip" }));

    await vi.waitFor(async () => {
      await expect(equippedText(client, "Belt")).resolves.toMatch(
        /^Rarity: UNIQUE\nHeadhunter\nLeather Belt/u,
      );
    });
  });

  it("lists the uniques of the active game", async () => {
    await renderApp();
    await loadData("PoE 2");
    await importBuild(POE2_XML);
    openTab("Items");
    fireEvent.click(screen.getByRole("button", { name: "Browse Uniques" }));
    await within(await screen.findByRole("list", { name: "Unique items" })).findByText(
      /Ingenuity/u,
    );
    expect(uniqueButtons()).toHaveLength(mockUniques("poe2").length);
  });

  it("previews the item card of a unique on hover and on focus", async () => {
    await openBrowser();
    expect(within(pickerLayout()).queryByLabelText("Item card")).toBeNull();

    fireEvent.mouseEnter(within(uniques()).getByRole("button", { name: /^Headhunter/u }));
    const card = within(pickerLayout()).getByLabelText("Item card");
    expect(card.className).toContain("item-card-unique");
    expect(within(card).getByText("Headhunter")).toBeDefined();
    expect(within(card).getByText("Leather Belt")).toBeDefined();

    fireEvent.focus(within(uniques()).getByRole("button", { name: /^Astramentis/u }));
    const next = within(pickerLayout()).getByLabelText("Item card");
    expect(within(next).getByText("Astramentis")).toBeDefined();
  });

  it("overrides target slot and adds a unique directly to the pool", async () => {
    const client = await openBrowser();
    fireEvent.change(screen.getByLabelText("Unique target slot"), { target: { value: "Ring 2" } });
    expect(uniqueButtons()).toStrictEqual(["Kalandra's Touch (Ring, Ring)"]);

    fireEvent.click(
      within(uniques()).getByRole("button", { name: "Add Kalandra's Touch to item pool" }),
    );
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.all_items.some((entry) => entry.title.includes("Kalandra's Touch"))).toBe(true);
    });
  });

  it("filters by type group, league, and source", async () => {
    await openBrowser();
    choose("Unique item type", "Jewellery");
    expect(uniqueButtons()).toHaveLength(4);
    choose("Unique item type", "");
    choose("Unique league", "Legion");
    expect(uniqueButtons()).toStrictEqual(["Brutal Restraint (Timeless Jewel, Jewel)"]);
    choose("Unique league", "");
    choose("Unique source", "vendor");
    expect(uniqueButtons()).toStrictEqual(["Tabula Rasa (Simple Robe, Body Armour)"]);
  });

  it("searches names or modifiers only, and for one of several texts", async () => {
    await openBrowser();
    search("ring");
    choose("Unique search mode", "names");
    expect(uniqueButtons()).toStrictEqual(["Kalandra's Touch (Ring, Ring)"]);
    search("white sockets|all attributes");
    expect(uniqueButtons()).toStrictEqual([]);
    choose("Unique search mode", "modifiers");
    expect(uniqueButtons()).toStrictEqual([
      "Astramentis (Stellar Amulet, Amulet)",
      "Tabula Rasa (Simple Robe, Body Armour)",
    ]);
  });

  it.each([
    ["PoE 1", POE1_XML, "Goldrim (Leather Cap, Helmet)"],
    ["PoE 2", POE2_XML, "Goldrim (Felt Cap, Helmet)"],
  ] as const)("finds a modifier on headerless Goldrim in %s", async (game, xml, label) => {
    await renderApp();
    await loadData(game);
    await importBuild(xml);
    openTab("Items");
    fireEvent.click(screen.getByRole("button", { name: "Browse Uniques" }));
    await within(await screen.findByRole("list", { name: "Unique items" })).findByText(label);

    search("all Elemental Resistances");
    choose("Unique search mode", "names");
    expect(uniqueButtons()).toStrictEqual([]);
    choose("Unique search mode", "modifiers");
    expect(uniqueButtons()).toStrictEqual([label]);
    search("Goldrim");
    expect(uniqueButtons()).toStrictEqual([]);
  });

  it("sorts by a stat, shows its changes, and supports direct Equip", async () => {
    const client = await openBrowser();
    const rankSpy = vi.spyOn(client, "rankItems");
    fireEvent.change(screen.getByLabelText("Unique target slot"), { target: { value: "Belt" } });
    fireEvent.change(screen.getByLabelText("Unique sort stat"), { target: { value: "Str" } });
    await within(uniques()).findAllByLabelText("Change of the sort stat");
    expect(uniqueButtons()).toStrictEqual([
      "Headhunter (Leather Belt, Belt)",
      "Mageblood (Heavy Belt, Belt)",
    ]);
    expect(rankSpy.mock.lastCall?.[0]).toBe("Str");
    expect(rankSpy.mock.lastCall?.[2]).toBe("Belt");

    const firstEquip = firstElement(
      within(uniques()).getAllByRole("button", { name: /^Equip .+ to Belt$/u }),
    );
    fireEvent.click(firstEquip);
    await vi.waitFor(async () => {
      await expect(equippedText(client, "Belt")).resolves.toMatch(/^Rarity: UNIQUE\nHeadhunter/u);
    });
  });

  it("ranks in steps and stops when the filter changes", async () => {
    const client = await openBrowser();
    const rankSpy = vi.spyOn(client, "rankItems").mockRejectedValueOnce(new Error("no data"));
    fireEvent.change(screen.getByLabelText("Unique sort stat"), { target: { value: "Life" } });
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("no data");
    fireEvent.change(screen.getByLabelText("Unique sort stat"), { target: { value: "Dex" } });
    await within(uniques()).findAllByLabelText("Change of the sort stat");
    expect(screen.queryByText("Sorting...")).toBeNull();
    const ranked = rankSpy.mock.calls.map(([stat]) => stat);
    expect(ranked).toStrictEqual(["Life", "Dex"]);
  });

  it("lists the templates of rare items without the filters of uniques", async () => {
    const client = await openBrowser();
    fireEvent.click(screen.getByRole("button", { name: "Browse Rare Templates" }));
    const rares = await screen.findByRole("list", { name: "Rare items" });
    await within(rares).findByRole("button", { name: /^Life Belt/u });
    expect(screen.queryByLabelText("Unique league")).toBeNull();
    fireEvent.click(within(rares).getByRole("button", { name: "Equip Life Belt to Belt" }));
    await vi.waitFor(async () => {
      await expect(equippedText(client, "Belt")).resolves.toMatch(/^Rarity: RARE\nLife Belt/u);
    });
  });
});
