// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";

/**
 * Opens the Timeless Jewel finder with Lethal Pride of Kaom in socket 8 and the Double Damage
 * filter, and returns the dialog.
 */
async function openLethalPrideSearch(page: Page): Promise<Locator> {
  await page.getByRole("button", { name: "Find Timeless Jewel" }).click();
  const finder = page.getByRole("dialog", { name: "Timeless Jewel Seed Finder" });
  await finder.getByLabel("Jewel Type").selectOption({ label: "Lethal Pride" });
  await finder.getByLabel("Conqueror").selectOption({ label: "Kaom (Strength of Blood)" });
  await finder.getByLabel("Jewel Socket").selectOption("8");
  await finder.getByLabel("Desired Stats / Notables").fill("chance to deal Double Damage");
  await finder.getByRole("button", { name: /5% chance to deal Double Damage/u }).click();
  return finder;
}

export { openLethalPrideSearch };
