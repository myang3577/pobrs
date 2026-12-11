// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { POE1_XML, currentBuild, importBuild, loadData, openTab, renderApp } from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";
import { itemTemplate } from "../../tabs/items/base-picker/base-items";
import { mockBaseItems } from "../../backend/mock-build/base-items";
import { ringBase } from "../../tabs/items/base-picker/base-item-fixture";

function bases(): HTMLElement {
  return screen.getByRole("list", { name: "Base items" });
}

function baseButtons(): string[] {
  return within(bases())
    .queryAllByRole("listitem")
    .map((item) => within(item).getAllByRole("button")[0]?.textContent ?? "");
}

async function openCreator(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Items");
  fireEvent.click(screen.getByRole("button", { name: "Create from Base" }));
  await within(await screen.findByRole("list", { name: "Base items" })).findByText(/Steel Ring/u);
  return client;
}

describe("base item creator", () => {
  it("lists all bases of the game", async () => {
    await openCreator();
    expect(baseButtons()).toHaveLength(mockBaseItems("poe1").length);
  });

  it("filters by search text", async () => {
    await openCreator();
    fireEvent.change(screen.getByLabelText("Search base items"), { target: { value: "ring" } });
    expect(baseButtons()).toHaveLength(2);
    expect(baseButtons().every((text) => text.includes("Ring"))).toBe(true);
  });

  it("filters by item type", async () => {
    await openCreator();
    fireEvent.change(screen.getByLabelText("Base item type"), { target: { value: "Boots" } });
    expect(baseButtons()).toHaveLength(1);
  });

  it("fills the item text and slot from a base", async () => {
    await openCreator();
    fireEvent.change(screen.getByLabelText("New item rarity"), { target: { value: "Magic" } });
    fireEvent.click(within(bases()).getByRole("button", { name: /^Steel Ring/u }));

    expect(screen.getByLabelText<HTMLTextAreaElement>("Custom item text").value).toBe(
      "Rarity: MAGIC\nSteel Ring\nQuality: 20\nImplicits: 0",
    );
    expect(screen.getByLabelText<HTMLSelectElement>("Item slot").value).toBe("Ring 1");
  });

  it("keeps the slot and shows a notice for a base without a default slot", async () => {
    await openCreator();
    fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: "Belt" } });
    fireEvent.click(within(bases()).getByRole("button", { name: /^Cobalt Jewel/u }));

    expect(screen.getByLabelText<HTMLSelectElement>("Item slot").value).toBe("Belt");
    expect(screen.getByRole("status").textContent).toContain("no default slot");
    fireEvent.click(within(bases()).getByRole("button", { name: /^Steel Ring/u }));
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("offers the Wickerman slots of the tree and no slots of another tree", async () => {
    await openCreator();
    const options = within(screen.getByLabelText("Item slot")).getAllByRole("option");
    const slots = options.map((option) => option.textContent);
    expect(slots).toStrictEqual(expect.arrayContaining(["Head", "Body", "Arm", "Leg"]));
    expect(slots).not.toContain("Graft 1");
  });

  it("equips the created item into the default slot", async () => {
    const client = await openCreator();
    fireEvent.change(screen.getByLabelText("Search base items"), { target: { value: "Astral" } });
    fireEvent.click(within(bases()).getByRole("button", { name: /^Astral Plate/u }));
    fireEvent.click(screen.getByRole("button", { name: "Equip" }));

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      const item = build.items.find((entry) => entry.slot === "Body Armour");
      expect(item?.raw).toBe("Rarity: RARE\nNew Item\nAstral Plate\nQuality: 20\nImplicits: 0");
    });
  });

  it("shows a hint when a search has no match", async () => {
    await openCreator();
    fireEvent.change(screen.getByLabelText("Search base items"), { target: { value: "zzz" } });
    expect(screen.getByText("No matching bases.")).toBeDefined();
  });

  it("offers a graft for the pool when the build has no graft slot", async () => {
    await openCreator();
    const list = within(bases());
    expect(list.getByRole("button", { name: "Add Aegis Tulgraft to item pool" })).toBeDefined();
    expect(list.queryByRole("button", { name: "Equip Aegis Tulgraft to Graft 1" })).toBeNull();
  });

  it("supports direct Equip and + Pool on base item rows", async () => {
    const client = await openCreator();
    fireEvent.change(screen.getByLabelText("Search base items"), {
      target: { value: "Opal Ring" },
    });
    fireEvent.click(within(bases()).getByRole("button", { name: "Add Opal Ring to item pool" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.all_items.some((entry) => entry.title.includes("Opal Ring"))).toBe(true);
    });

    fireEvent.click(within(bases()).getByRole("button", { name: "Equip Opal Ring to Ring 1" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.items.find((entry) => entry.slot === "Ring 1")?.raw).toContain("Opal Ring");
    });
  });
});

describe("item template", () => {
  const ring = ringBase("Steel Ring", {
    lines: ["Implicits: 1", "Adds (1-4) to (5-9) Physical Damage to Attacks"],
  });
  const implicit = "Implicits: 1\nAdds (1-4) to (5-9) Physical Damage to Attacks";

  it.each([
    ["Rare", `Rarity: RARE\nNew Item\nSteel Ring\nQuality: 20\n${implicit}`],
    ["Magic", `Rarity: MAGIC\nSteel Ring\nQuality: 20\n${implicit}`],
    ["Normal", `Rarity: NORMAL\nSteel Ring\nQuality: 20\n${implicit}`],
  ] as const)("writes a %s item", (rarity, text) => {
    expect(itemTemplate(ring, rarity)).toBe(text);
  });

  it("names the base id of a base that shares its name", () => {
    expect(itemTemplate({ ...ring, base_type_id: "Rings/Steel2" }, "Normal")).toBe(
      `Rarity: NORMAL\nSteel Ring\nBase Type Id: Rings/Steel2\nQuality: 20\n${implicit}`,
    );
  });

  it("leaves out quality for items without a slot", () => {
    expect(itemTemplate({ ...ring, default_slot: null }, "Normal")).toBe(
      `Rarity: NORMAL\nSteel Ring\n${implicit}`,
    );
  });
});
