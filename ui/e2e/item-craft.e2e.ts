// E2E tests use Playwright's test/expect API.
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import type { Locator } from "@playwright/test";
import { openBuildOnTab } from "./support";

test("a click on a modifier line of the edited item turns it off and on", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  await page.getByRole("button", { name: "Ring 1: Doom Bite — Steel Ring" }).click();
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

/** Shows the items of `loadout` in the item pool. */
async function showLoadout(pool: Locator, loadout: string): Promise<void> {
  await pool.getByLabel("Filter item pool by loadout").selectOption(loadout);
}

test("the item pool shows the items of the chosen loadout", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await pool.getByRole("button", { name: "All Items" }).click();
  const jewel = pool.getByRole("button", { exact: true, name: "Brood Eye — Cobalt Jewel" });
  const ring = pool.getByRole("button", { exact: true, name: "Doom Bite — Steel Ring" });
  await showLoadout(pool, "Current Loadout");
  await expect(jewel).toBeHidden();
  await expect(ring).toBeVisible();
  await showLoadout(pool, "Any Loadout");
  await expect(jewel).toBeVisible();
});
