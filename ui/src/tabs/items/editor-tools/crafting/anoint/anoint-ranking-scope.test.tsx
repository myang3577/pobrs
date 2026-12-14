// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import {
  POE1_XML,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../../../../../testing/test-support";
import { closestListItem, dragElement } from "../../../pool/list/pool-list-fixture";
import { describe, expect, it } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";

const AMULET_RAW = "Rarity: RARE\nAmber Charm\nCitrine Amulet\n+20 to Strength";
const SPOREGUARD_RAW =
  "Rarity: UNIQUE\nSporeguard\nSaint's Hauberk\nThis item can be anointed by Cassia";

async function openItemsTab(): Promise<void> {
  await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Items");
}

async function equipViaForm(slot: string, rawText: string, title: string): Promise<void> {
  fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: slot } });
  fireEvent.change(screen.getByLabelText("Custom item text"), { target: { value: rawText } });
  fireEvent.click(screen.getByRole("button", { name: "Equip" }));
  await waitFor(() => {
    const select = screen.getByRole<HTMLSelectElement>("combobox", { name: `Item in ${slot}` });
    expect(within(select).getByRole("option", { selected: true }).textContent).toMatch(
      new RegExp(`^${title}`, "u"),
    );
  });
}

function openWorkbench(scope: HTMLElement): HTMLElement {
  fireEvent.click(within(scope).getByRole("button", { name: "Craft item" }));
  return within(scope).getByLabelText("Item crafting workbench");
}

function equippedEditor(): HTMLElement {
  const [editor] = screen.getAllByLabelText("Item text");
  const scope = editor?.closest(".item-editor");
  if (!(scope instanceof HTMLElement)) {
    throw new TypeError("expected the equipped item editor");
  }
  return scope;
}

describe("anoint ranking scope", () => {
  it("offers no impact ranking for an anointable item outside the amulet slot", async () => {
    await openItemsTab();
    await equipViaForm("Body Armour", SPOREGUARD_RAW, "Sporeguard");

    const workbench = openWorkbench(equippedEditor());
    expect(within(workbench).getByLabelText("Search anoint notable")).toBeDefined();
    expect(
      within(workbench).queryByRole("checkbox", { name: "Rank anoints by impact" }),
    ).toBeNull();
  });

  it("offers no impact ranking for an unequipped pool amulet", async () => {
    await openItemsTab();
    const pool = screen.getByRole("region", { name: "Item and jewel pool" });
    const uniques = await screen.findByRole("list", { name: "Unique items" });
    const astramentisBtn = await within(uniques).findByRole("button", {
      name: "Astramentis, Stellar Amulet",
    });
    dragElement(closestListItem(astramentisBtn), pool);

    fireEvent.doubleClick(
      await within(pool).findByRole("button", { name: /^Astramentis, Stellar Amulet/u }),
    );

    const workbench = openWorkbench(pool);
    expect(within(workbench).getByLabelText("Search anoint notable")).toBeDefined();
    expect(
      within(workbench).queryByRole("checkbox", { name: "Rank anoints by impact" }),
    ).toBeNull();
  });

  it("keeps ranking on with the selected stat after applying a ranked anoint", async () => {
    await openItemsTab();
    await equipViaForm("Amulet", AMULET_RAW, "Amber Charm");

    const workbench = openWorkbench(equippedEditor());
    fireEvent.click(within(workbench).getByRole("checkbox", { name: "Rank anoints by impact" }));
    fireEvent.change(within(workbench).getByLabelText("Anoint rank stat"), {
      target: { value: "life" },
    });
    const list = await within(workbench).findByRole("list", { name: "Ranked anoint options" });
    fireEvent.click(within(list).getByRole("button", { name: /Discipline and Training/u }));

    await screen.findByRole("button", { name: "Clear anoint" });
    const remounted = screen.getByLabelText("Item crafting workbench");
    const toggle = within(remounted).getByRole<HTMLInputElement>("checkbox", {
      name: "Rank anoints by impact",
    });
    expect(toggle.checked).toBe(true);
    expect(within(remounted).getByLabelText<HTMLSelectElement>("Anoint rank stat").value).toBe(
      "life",
    );
    await waitFor(() => {
      expect(within(remounted).getByRole("list", { name: "Ranked anoint options" })).toBeDefined();
    });
  });
});
