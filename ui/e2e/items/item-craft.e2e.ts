// E2E tests use Playwright's test/expect API.
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";
import { equipCustomItem, openBuildOnTab } from "../support";
import { expect, test } from "@playwright/test";
import { editSlot } from "./slot-support";

test("a click on a modifier line of the edited item turns it off and on", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  await editSlot(page, "Ring 1");
  const line = page.getByRole("button", { name: "+10 to Strength" });
  await expect(line).toHaveAttribute("aria-pressed", "false");

  await line.click();
  await expect(line).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByLabel("Item text", { exact: true })).toContainText(
    "{disabled}+10 to Strength",
  );

  await line.click();
  await expect(line).toHaveAttribute("aria-pressed", "false");
  await expect(page.getByLabel("Item text", { exact: true })).not.toContainText("{disabled}");
});

async function expectVisibility(locator: Locator, visible: boolean): Promise<void> {
  if (visible) {
    await expect(locator).toBeVisible();
    return;
  }
  await expect(locator).toBeHidden();
}

/** Shows the items of `loadout` in the item pool and checks whether the jewel and ring show. */
async function expectLoadoutRows(
  pool: Locator,
  loadout: string,
  shown: { readonly jewel: boolean; readonly ring: boolean },
): Promise<void> {
  await pool.getByLabel("Filter item pool by loadout").selectOption(loadout);
  const jewel = pool.getByRole("button", { name: /^Brood Eye — Cobalt Jewel/u });
  const ring = pool.getByRole("button", { exact: true, name: "Doom Bite — Steel Ring" });
  await expectVisibility(jewel, shown.jewel);
  await expectVisibility(ring, shown.ring);
}

test("the item pool shows the items of the chosen loadout", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await expectLoadoutRows(pool, "Current Loadout", { jewel: false, ring: true });
  await expectLoadoutRows(pool, "Unused Items", { jewel: true, ring: false });
  await expectLoadoutRows(pool, "Any Loadout", { jewel: true, ring: true });
});

const CRUCIBLE_LABEL = "Add Crucible Modifier to Item";
const CRUCIBLE_ID = "WeaponTreeAddedPhysical1";

async function openCrucible(page: Page): Promise<Locator> {
  await page.getByRole("button", { name: "Add Crucible mod…" }).click();
  return page.getByRole("dialog", { name: CRUCIBLE_LABEL });
}

async function addCrucible(popup: Locator): Promise<void> {
  await popup.getByLabel("Node 1").selectOption(CRUCIBLE_ID);
  await expect(popup.getByLabel("Crucible preview")).toContainText("Adds 2 to 6 Physical Damage");
  await popup.getByRole("button", { exact: true, name: "Add" }).click();
  await expect(popup).toBeHidden();
}

async function clearCrucible(popup: Locator): Promise<void> {
  const node = popup.getByLabel("Node 1");
  await expect(node).toHaveValue(CRUCIBLE_ID);
  await node.selectOption("");
  await popup.getByRole("button", { exact: true, name: "Add" }).click();
}

test("the Crucible popup applies, restores, and clears a node", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  await equipCustomItem(page, "Weapon 1", "Rarity: NORMAL\nShort Bow\nImplicits: 0");
  await editSlot(page, "Weapon 1");
  await page.getByRole("button", { name: "Craft item" }).click();
  const item = page.getByLabel("Item text", { exact: true });
  await addCrucible(await openCrucible(page));
  await expect(item).toContainText("{crucible}Adds 2 to 6 Physical Damage");
  await clearCrucible(await openCrucible(page));
  await expect(item).not.toContainText("{crucible}");
});
