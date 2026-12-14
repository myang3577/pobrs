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
  await within(await screen.findByRole("list", { name: "Unique items" })).findByText("Headhunter");
  return client;
}

describe("item databases (Uniques, Rare Templates, Viscera)", () => {
  it("opens Uniques by default with name-only rows, upstream PoE 1 drop-down, and Search placeholder", async () => {
    await openBrowser();
    const selector = screen.getByLabelText<HTMLSelectElement>("Import from:");
    expect({
      databases: [...selector.options].map((option) => option.text),
      firstSlot: screen.getByLabelText<HTMLSelectElement>("Unique slot").options[0]?.text,
      firstType: screen.getByLabelText<HTMLSelectElement>("Unique item type").options[0]?.text,
      hasHeadhunter: uniqueButtons().includes("Headhunter"),
      rowCount: uniqueButtons().length,
    }).toStrictEqual({
      databases: ["Uniques", "Rare Templates", "Viscera"],
      firstSlot: "Any slot",
      firstType: "Any type",
      hasHeadhunter: true,
      rowCount: mockUniques("poe1").length,
    });
    expect(screen.getByPlaceholderText("Search")).toBe(
      screen.getByLabelText("Search unique items"),
    );
  });

  it("searches by unique name, base name, and mod text", async () => {
    await openBrowser();
    search("kalandra");
    expect(uniqueButtons()).toStrictEqual(["Kalandra's Touch"]);
    search("stellar");
    expect(uniqueButtons()).toStrictEqual(["Astramentis"]);
    search("gain its modifiers");
    expect(uniqueButtons()).toStrictEqual(["Headhunter"]);
    search("zzz");
    expect(screen.getByText("No items found that match those filters.")).toBeDefined();
  });

  it("filters by item type, slot, league, and source", async () => {
    await openBrowser();
    choose("Unique item type", "Belt");
    const beltsCount = uniqueButtons().length;
    search("mage");
    const mageBelt = uniqueButtons();

    search("");
    choose("Unique item type", "");
    choose("Unique slot", "Ring");
    const ringOnly = uniqueButtons();

    choose("Unique slot", "");
    choose("Unique item type", "Jewellery");
    const jewelleryCount = uniqueButtons().length;
    choose("Unique item type", "");
    choose("Unique league", "Legion");
    const legionOnly = uniqueButtons();
    choose("Unique league", "");
    choose("Unique source", "vendor");
    const vendorOnly = uniqueButtons();

    expect({
      beltsCount,
      jewelleryCount,
      legionOnly,
      mageBelt,
      ringOnly,
      vendorOnly,
    }).toStrictEqual({
      beltsCount: 2,
      jewelleryCount: 4,
      legionOnly: ["Brutal Restraint"],
      mageBelt: ["Mageblood"],
      ringOnly: ["Kalandra's Touch"],
      vendorOnly: ["Tabula Rasa"],
    });
  });

  it("loads item on double-click and adds + equips on Ctrl+click (Shift = second slot)", async () => {
    const client = await openBrowser();
    fireEvent.doubleClick(within(uniques()).getByRole("button", { name: "Kalandra's Touch" }));
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLTextAreaElement>("Custom item text").value).toMatch(
        /^Rarity: UNIQUE\nKalandra's Touch\nRing/u,
      );
    });
    expect(screen.getByLabelText<HTMLSelectElement>("Item slot").value).toBe("Ring 1");

    // Ctrl+Shift+click on a Ring equips into Ring 2.
    fireEvent.click(within(uniques()).getByRole("button", { name: "Kalandra's Touch" }), {
      ctrlKey: true,
      shiftKey: true,
    });
    await vi.waitFor(async () => {
      await expect(equippedText(client, "Ring 2")).resolves.toMatch(
        /^Rarity: UNIQUE\nKalandra's Touch/u,
      );
    });

    // Ctrl+click on a Jewel adds it to the build pool.
    fireEvent.click(within(uniques()).getByRole("button", { name: "Brutal Restraint" }), {
      ctrlKey: true,
    });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.all_items.some((entry) => entry.title.includes("Brutal Restraint"))).toBe(true);
    });
  });

  it("keeps the chosen slot for a unique without a default slot on double-click", async () => {
    await openBrowser();
    fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: "Gloves" } });
    fireEvent.doubleClick(within(uniques()).getByRole("button", { name: "Brutal Restraint" }));
    expect(screen.getByLabelText<HTMLSelectElement>("Item slot").value).toBe("Gloves");
  });

  it("equips the unique after double-click and form Equip", async () => {
    const client = await openBrowser();
    search("Headhunter");
    fireEvent.doubleClick(within(uniques()).getByRole("button", { name: "Headhunter" }));
    await waitForPickedSlot("Belt");
    fireEvent.click(screen.getByRole("button", { name: "Equip" }));

    await vi.waitFor(async () => {
      await expect(equippedText(client, "Belt")).resolves.toMatch(
        /^Rarity: UNIQUE\nHeadhunter\nLeather Belt/u,
      );
    });
  });

  it("uses Uniques / Rare Templates buttons and omits Core Drop Pool in PoE 2", async () => {
    await renderApp();
    await loadData("PoE 2");
    await importBuild(POE2_XML);
    openTab("Items");
    await within(await screen.findByRole("list", { name: "Unique items" })).findByText("Ingenuity");
    const sources = [...screen.getByLabelText<HTMLSelectElement>("Unique source").options].map(
      (option) => option.text,
    );
    const slots = [...screen.getByLabelText<HTMLSelectElement>("Unique slot").options].map(
      (option) => option.text,
    );
    expect({
      hasCoreDrop: sources.includes("Core Drop Pool"),
      hasFlaskSlot: slots.includes("Flask"),
      hasSelect: screen.queryByLabelText("Import from:") !== null,
      rowCount: uniqueButtons().length,
    }).toStrictEqual({
      hasCoreDrop: false,
      hasFlaskSlot: false,
      hasSelect: false,
      rowCount: mockUniques("poe2").length,
    });
    expect(screen.getByRole("button", { name: "Uniques" })).toBeDefined();
    expect(screen.getByRole("button", { name: "Rare Templates" })).toBeDefined();
  });

  it("previews the item card of a unique on hover and on focus", async () => {
    await openBrowser();
    expect(within(pickerLayout()).queryByLabelText("Item card")).toBeNull();

    fireEvent.mouseEnter(within(uniques()).getByRole("button", { name: "Headhunter" }));
    const card = within(pickerLayout()).getByLabelText("Item card");
    expect(card.className).toContain("item-card-unique");
    expect(within(card).getByText("Headhunter")).toBeDefined();
    expect(within(card).getByText("Leather Belt")).toBeDefined();

    fireEvent.focus(within(uniques()).getByRole("button", { name: "Astramentis" }));
    const next = within(pickerLayout()).getByLabelText("Item card");
    expect(within(next).getByText("Astramentis")).toBeDefined();
  });

  it("searches names or modifiers only, and for one of several texts", async () => {
    await openBrowser();
    search("ring");
    choose("Unique search mode", "names");
    expect(uniqueButtons()).toStrictEqual(["Kalandra's Touch"]);
    search("white sockets|all attributes");
    expect(uniqueButtons()).toStrictEqual([]);
    choose("Unique search mode", "modifiers");
    expect(uniqueButtons()).toStrictEqual(["Astramentis", "Tabula Rasa"]);
  });

  it.each([
    ["PoE 1", POE1_XML],
    ["PoE 2", POE2_XML],
  ] as const)("finds a modifier on headerless Goldrim in %s", async (game, xml) => {
    await renderApp();
    await loadData(game);
    await importBuild(xml);
    openTab("Items");
    await within(await screen.findByRole("list", { name: "Unique items" })).findByText("Goldrim");

    search("all Elemental Resistances");
    choose("Unique search mode", "names");
    expect(uniqueButtons()).toStrictEqual([]);
    choose("Unique search mode", "modifiers");
    expect(uniqueButtons()).toStrictEqual(["Goldrim"]);
    search("Goldrim");
    expect(uniqueButtons()).toStrictEqual([]);
  });

  it("sorts by a stat without showing inline delta badges and ranks across compatible slots", async () => {
    const client = await openBrowser();
    const rankSpy = vi.spyOn(client, "rankItems");
    choose("Unique slot", "Belt");
    choose("Unique sort stat", "Str");
    await vi.waitFor(() => {
      // oxlint-disable-next-line unicorn/no-null -- rankItems uses null for all compatible slots.
      expect(rankSpy).toHaveBeenCalledWith("Str", expect.any(Array), null);
    });
    expect(uniqueButtons()).toStrictEqual(["Headhunter", "Mageblood"]);
    expect(screen.queryByLabelText("Change of the sort stat")).toBeNull();
  });

  it("toggles Uniques and Rare Templates search with Ctrl+F and equips Rare Templates via Ctrl+click", async () => {
    const client = await openBrowser();
    fireEvent.keyDown(document, { ctrlKey: true, key: "f" });
    expect(document.activeElement).toBe(screen.getByLabelText("Search unique items"));
    fireEvent.keyDown(document, { ctrlKey: true, key: "f" });
    const rareSearch = await screen.findByLabelText("Search rare items");
    expect(document.activeElement).toBe(rareSearch);

    const rares = await screen.findByRole("list", { name: "Rare items" });
    const lifeBelt = await within(rares).findByRole("button", { name: "Life Belt" });
    expect({
      hasLeague: screen.queryByLabelText("Unique league") !== null,
      hasRareSort: screen.queryByLabelText("Rare sort stat") !== null,
    }).toStrictEqual({ hasLeague: false, hasRareSort: false });

    fireEvent.click(lifeBelt, { ctrlKey: true });
    await vi.waitFor(async () => {
      await expect(equippedText(client, "Belt")).resolves.toMatch(/^Rarity: RARE\nLife Belt/u);
    });
  });

  it("switches to Viscera in PoE 1 and filters by Wickerman slot", async () => {
    await openBrowser();
    choose("Import from:", "Viscera");
    const viscera = await screen.findByRole("list", { name: "Viscera items" });
    await within(viscera).findByRole("button", { name: "Lesser Scorched Arm" });
    choose("Viscera slot", "Head");
    expect(within(viscera).queryByRole("button", { name: "Lesser Scorched Arm" })).toBeNull();
    expect(within(viscera).getByRole("button", { name: "Lesser Severed Rhoa Head" })).toBeDefined();
  });
});
