// Playwright page/locator fixtures are mutable handles using Playwright's test/expect API.
/* oxlint-disable typescript/prefer-readonly-parameter-types */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

import type { Locator, Page } from "@playwright/test";
import { equipCustomItem, openBuildOnTab, openTab } from "../support";
import { expect, test } from "@playwright/test";

const LIFE_FLASK_TEXT = "Rarity: MAGIC\nDivine Life Flask\nRecovers 2400 Life over 3.50 seconds";

async function openPreviewWithInactiveFlask(page: Page): Promise<void> {
  await openBuildOnTab(page, "Items");
  await equipCustomItem(page, "Flask 1", LIFE_FLASK_TEXT);
  await page.getByRole("checkbox", { name: "Activate Flask 1" }).uncheck();
  await openTab(page, "Preview");
}

async function expectDescribedByTooltip(trigger: Locator, tooltip: Locator): Promise<void> {
  const tooltipId = await tooltip.getAttribute("id");
  if (tooltipId === null || tooltipId === "") {
    throw new Error("expected tooltip to have a non-empty id");
  }
  await expect(trigger).toHaveAttribute("aria-describedby", tooltipId);
}

async function expectInactiveOpacity(
  row: Locator,
  flaskButton: Locator,
  tooltip: Locator,
): Promise<void> {
  await expect(row).toHaveAttribute("data-inactive", "true");
  await expect(row).toHaveCSS("opacity", "1");
  await expect(row.locator(".preview-gear-slot")).toHaveCSS("opacity", "0.55");
  await expect(flaskButton).toHaveCSS("opacity", "0.55");
  await expect(tooltip).toHaveCSS("opacity", "1");
}

test("keeps inactive flask hover tooltip opaque, described, and Escape-dismissable", async ({
  page,
}) => {
  await openPreviewWithInactiveFlask(page);
  const row = page.getByRole("region", { name: "Gear" }).locator('li[data-slot="Flask 1"]');
  const flaskButton = row.getByRole("button", { name: "Divine Life Flask" });

  await flaskButton.hover();
  const tooltip = row.getByRole("tooltip");
  await expect(tooltip).toBeVisible();
  await expectDescribedByTooltip(flaskButton, tooltip);
  await expectInactiveOpacity(row, flaskButton, tooltip);

  await page.keyboard.press("Escape");
  await expect(tooltip).toBeHidden();
});
