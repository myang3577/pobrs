// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import {
  POE1_XML,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../../../../../testing/test-support";
import {
  addCustomItem,
  displayItemPanel,
  equipCustomItem,
  openSlotItem,
} from "../../../../../testing/fixtures/items-ui";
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

/** Opens the "Anoint Item" dialog of the display item. */
function openAnointDialog(panel: HTMLElement): HTMLElement {
  fireEvent.click(within(panel).getByRole("button", { name: "Anoint..." }));
  return screen.getByRole("dialog", { name: "Anoint Item" });
}

describe("anoint ranking scope", () => {
  it("offers no impact ranking for an anointable item outside the amulet slot", async () => {
    await openItemsTab();
    await equipCustomItem("Body Armour", SPOREGUARD_RAW, "Sporeguard");

    const dialog = openAnointDialog(await openSlotItem("Body Armour"));
    expect(within(dialog).getByLabelText("Search anoint notable")).toBeDefined();
    expect(within(dialog).queryByRole("checkbox", { name: "Rank anoints by impact" })).toBeNull();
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
    await within(displayItemPanel()).findByRole("button", { name: "Save" });

    const dialog = openAnointDialog(displayItemPanel());
    expect(within(dialog).getByLabelText("Search anoint notable")).toBeDefined();
    expect(within(dialog).queryByRole("checkbox", { name: "Rank anoints by impact" })).toBeNull();
  });

  it("keeps ranking on with the selected stat after applying a ranked anoint", async () => {
    await openItemsTab();
    await addCustomItem(AMULET_RAW);
    const panel = await openSlotItem("Amulet");

    const dialog = openAnointDialog(panel);
    fireEvent.click(within(dialog).getByRole("checkbox", { name: "Rank anoints by impact" }));
    fireEvent.change(within(dialog).getByLabelText("Anoint rank stat"), {
      target: { value: "life" },
    });
    const list = await within(dialog).findByRole("list", { name: "Ranked anoint options" });
    fireEvent.click(within(list).getByRole("button", { name: /Discipline and Training/u }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Anoint Discipline and Training" }));

    await within(panel).findAllByText(/Allocates Discipline and Training/u);
    const reopened = openAnointDialog(displayItemPanel());
    const toggle = within(reopened).getByRole<HTMLInputElement>("checkbox", {
      name: "Rank anoints by impact",
    });
    expect(toggle.checked).toBe(true);
    expect(within(reopened).getByLabelText<HTMLSelectElement>("Anoint rank stat").value).toBe(
      "life",
    );
    await waitFor(() => {
      expect(within(reopened).getByRole("list", { name: "Ranked anoint options" })).toBeDefined();
    });
  });
});
