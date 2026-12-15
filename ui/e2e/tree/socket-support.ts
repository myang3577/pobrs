// E2E helpers use Playwright's expect API.
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";
import { centerTreeNode } from "../support";
import { expect } from "@playwright/test";

/**
 * Centers the allocated jewel socket of the demo build and opens its jewel popover. The tooltip of
 * a socket with a jewel shows the jewel, so its socket tip names the socket.
 */
async function openSocketPopover(page: Page): Promise<Locator> {
  const position = await centerTreeNode(page, "socket", "socket");
  await page.getByLabel("Passive tree").click({ button: "right", position });
  const popover = page.getByRole("complementary", { name: /^Jewel socket/u });
  await expect(popover).toBeVisible();
  return popover;
}

/** Puts the jewel `entry` (or "Empty socket") into the socket of the demo build. */
async function chooseSocketJewel(page: Page, entry: string): Promise<void> {
  const popover = await openSocketPopover(page);
  await popover.getByRole("button", { exact: true, name: entry }).click();
  await expect(popover).toBeHidden();
}

/** Checks that the socket of the demo build holds the jewel `entry` (or "Empty socket"). */
async function expectSocketJewel(page: Page, entry: string): Promise<void> {
  const popover = await openSocketPopover(page);
  await expect(popover.getByRole("button", { exact: true, name: entry })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await popover.getByRole("button", { name: "Close" }).click();
  await expect(popover).toBeHidden();
}

export { chooseSocketJewel, expectSocketJewel };
