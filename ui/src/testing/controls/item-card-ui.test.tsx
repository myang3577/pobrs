// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { POE1_XML, importBuild, loadData, openTab, renderApp } from "../test-support";
import { createCustomItem, displayItemPanel, saveDisplayItem } from "../fixtures/items-ui";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

async function openHeadhunter(): Promise<HTMLElement> {
  await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Items");
  const list = await screen.findByRole("list", { name: "Unique items" });
  fireEvent.doubleClick(
    await within(list).findByRole("button", { name: "Headhunter, Leather Belt" }),
  );
  const panel = displayItemPanel();
  await within(panel).findByRole("button", { name: "Add to build" });
  return panel;
}

async function equipHeadhunter(): Promise<void> {
  await openHeadhunter();
  await saveDisplayItem();
  await vi.waitFor(() => {
    expect(
      screen.getByRole<HTMLSelectElement>("combobox", { name: "Item in Belt" }).value,
    ).not.toBe("");
  });
}

describe("item card", () => {
  it("shows the display item below its controls and follows its edited text", async () => {
    const panel = await openHeadhunter();
    const card = within(panel).getByLabelText("Item card");
    expect(card.className).toContain("item-card-unique");
    expect(within(card).getByText("Headhunter")).toBeDefined();
    const controls = within(panel).getByRole("region", { name: "Item controls" });
    expect(controls.compareDocumentPosition(card) & Node.DOCUMENT_POSITION_FOLLOWING).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );

    fireEvent.click(within(panel).getByRole("button", { name: "Edit..." }));
    const dialog = screen.getByRole("dialog", { name: "Edit Item Text" });
    fireEvent.change(within(dialog).getByLabelText("Rarity"), { target: { value: "MAGIC" } });
    fireEvent.change(within(dialog).getByLabelText("Item text"), {
      target: { value: "Sapphire Ring of the Whale\n{crafted}+10 to Strength" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
      expect(within(panel).getByLabelText("Item card").className).toContain("item-card-magic");
    });
    const live = within(panel).getByLabelText("Item card");
    expect(within(live).getByText("+10 to Strength").closest("li")?.className).toContain(
      "item-mod-crafted",
    );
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

  it("renders influence badges, catalyst header, and socketed runes on the display item card", async () => {
    await renderApp();
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    openTab("Items");

    const panel = await createCustomItem(
      [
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
    );
    const card = within(panel).getByLabelText("Item card");
    expect(within(card).getByLabelText("Item influences").textContent).toContain("Shaper");
    expect(within(card).getByLabelText("Item stats").textContent).toContain(
      "Catalyst: Prismatic (+20%)",
    );
    expect(within(card).getByLabelText("Socketed runes").textContent).toContain(
      "Rune: Desert Rune",
    );
  });
});
