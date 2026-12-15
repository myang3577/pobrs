// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

import type { Locator, Page } from "@playwright/test";
import { expect } from "@playwright/test";

/**
 * Opens the Timeless Jewel finder with Lethal Pride of Kaom in socket 8 and the Double Damage
 * row in the desired list, and returns the dialog.
 */
async function openLethalPrideSearch(page: Page): Promise<Locator> {
  await page.getByRole("button", { name: "Find Timeless Jewel" }).click();
  const finder = page.getByRole("dialog", { name: "Find a Timeless Jewel" });
  await finder.getByLabel("Jewel Type:").selectOption({ label: "Lethal Pride" });
  await finder.getByLabel("Conqueror:").selectOption({ label: "Kaom (Strength of Blood)" });
  await finder.getByLabel("Jewel Socket:").selectOption("8");
  await finder.getByLabel("Search for Node:").selectOption({ label: "Double Damage" });
  await expect(finder.getByLabel("Desired Nodes")).toHaveValue(
    "karui_notable_double_damage, 1, 0, 0",
  );
  return finder;
}

export { openLethalPrideSearch };
