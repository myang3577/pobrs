// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import {
  POE1_XML,
  POE2_XML,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../test-support";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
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

afterEach(() => {
  vi.useRealTimers();
});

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
    expect(screen.getByText("No matching uniques.")).toBeDefined();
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

    const text = screen.getByLabelText<HTMLTextAreaElement>("Custom item text").value;
    expect(text.startsWith("Rarity: UNIQUE\nKalandra's Touch\nRing")).toBe(true);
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

  it("ranks uniques by impact for a target slot and supports direct Equip", async () => {
    const client = await openBrowser();
    fireEvent.change(screen.getByLabelText("Unique target slot"), { target: { value: "Belt" } });
    fireEvent.click(screen.getByLabelText("Rank uniques by impact"));
    fireEvent.change(screen.getByLabelText("Unique rank stat"), { target: { value: "life" } });
    const deltas = await within(uniques()).findAllByLabelText("Unique impact delta");
    expect(deltas.length).toBeGreaterThan(0);

    const firstEquip = firstElement(
      within(uniques()).getAllByRole("button", { name: /^Equip .+ to Belt$/u }),
    );
    expect(firstEquip).toBeInstanceOf(HTMLButtonElement);
    fireEvent.click(firstEquip);
    await vi.waitFor(async () => {
      await expect(equippedText(client, "Belt")).resolves.toMatch(/^Rarity: UNIQUE/u);
    });
  });
});

describe("unique ranking truncation and query debounce", () => {
  it("shows truncation notice when ranking is capped and debounces query typing", async () => {
    const client = await openBrowser();
    const rankSpy = vi.spyOn(client, "rankUniquesForSlot").mockResolvedValue({
      baseline_value: 1000,
      entries: [
        {
          base_lines: [],
          base_name: "Leather Belt",
          delta: 80,
          item_type: "Belt",
          name: "Headhunter",
          raw: "Rarity: UNIQUE\nHeadhunter\nLeather Belt\n+80 to maximum Life",
          relative_delta: 0.08,
        },
      ],
      slot: "Belt",
      stat: "combined_dps",
      total_candidates: 200,
      truncated: true,
    });

    fireEvent.change(screen.getByLabelText("Unique target slot"), { target: { value: "Belt" } });
    fireEvent.click(screen.getByLabelText("Rank uniques by impact"));
    await screen.findByText("Ranked top 1 of 200 matching uniques. Refine search to rank others.");
    expect(rankSpy.mock.calls.map(([arg]) => arg.query)).toStrictEqual([null]);

    vi.useFakeTimers();
    const searchInput = screen.getByLabelText("Search unique items");
    fireEvent.change(searchInput, { target: { value: "h" } });
    fireEvent.change(searchInput, { target: { value: "he" } });
    fireEvent.change(searchInput, { target: { value: "head" } });
    expect(rankSpy.mock.calls.map(([arg]) => arg.query)).toStrictEqual([null]);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(250);
    });
    expect(rankSpy.mock.calls.map(([arg]) => arg.query)).toStrictEqual([null, "head"]);
    expect(rankSpy).toHaveBeenLastCalledWith({
      itemType: null,
      query: "head",
      slot: "Belt",
      stat: "combined_dps",
    });
  });
});
