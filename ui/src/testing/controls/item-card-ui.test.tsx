// Test bodies read as one sequence of user steps.

import {
  POE1_XML,
  importBuild,
  loadData,
  openTab,
  renderApp,
  waitForPickedSlot,
} from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

async function equipHeadhunter(): Promise<void> {
  await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Items");
  fireEvent.click(screen.getByRole("button", { name: "Browse Uniques" }));
  const list = await screen.findByRole("list", { name: "Unique items" });
  fireEvent.click(await within(list).findByRole("button", { name: /^Headhunter/u }));
  await waitForPickedSlot("Belt");
  fireEvent.click(screen.getByRole("button", { name: "Equip" }));
  await vi.waitFor(() => {
    expect(
      screen.getByRole<HTMLSelectElement>("combobox", { name: "Item in Belt" }).value,
    ).not.toBe("");
  });
}

describe("item card", () => {
  it("shows the selected item and follows the edited text before it is saved", async () => {
    await equipHeadhunter();
    const card = await screen.findByLabelText("Item card");
    expect(card.className).toContain("item-card-unique");
    expect(within(card).getByText("Headhunter")).toBeDefined();

    fireEvent.click(screen.getByRole("button", { name: "Edit item text" }));
    fireEvent.change(screen.getByLabelText("Edit item text"), {
      target: { value: "Rarity: MAGIC\nSapphire Ring of the Whale\n{crafted}+10 to Strength" },
    });
    const live = screen.getByLabelText("Item card");
    expect(live.className).toContain("item-card-magic");
    expect(within(live).getByText("+10 to Strength").className).toContain("item-mod-crafted");
  });

  it("shows the equipped item in its slot drop-down with a hover card", async () => {
    await equipHeadhunter();
    const slot = screen.getByRole<HTMLSelectElement>("combobox", { name: "Item in Belt" });
    expect(within(slot).getByRole("option", { selected: true }).textContent).toMatch(
      /^Headhunter/u,
    );
    fireEvent.mouseEnter(slot);
    const tooltip = screen.getByRole("tooltip");
    expect(within(tooltip).getByLabelText("Item tooltip").className).toContain("item-card-unique");
    fireEvent.mouseLeave(slot);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("renders influence badges, catalyst header, and socketed runes on the live item card", async () => {
    await renderApp();
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    openTab("Items");

    fireEvent.click(screen.getByRole("button", { name: "Edit item text" }));
    fireEvent.change(screen.getByLabelText("Edit item text"), {
      target: {
        value: [
          "Rarity: RARE",
          "Doom Bite",
          "Steel Ring",
          "Shaper Item",
          "Catalyst: Prismatic",
          "CatalystQuality: 20",
          "Rune: Desert Rune",
          "Implicits: 0",
          "+40 to maximum Life",
        ].join("\n"),
      },
    });
    const card = screen.getByLabelText("Item card");
    expect(within(card).getByLabelText("Item influences").textContent).toContain("Shaper");
    expect(within(card).getByLabelText("Item stats").textContent).toContain(
      "Catalyst: Prismatic (+20%)",
    );
    expect(within(card).getByLabelText("Socketed runes").textContent).toContain(
      "Rune: Desert Rune",
    );
  });
});
