// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import {
  makeDirtyViaBandit,
  openBuildOnTab,
  openLoadedBuild,
  searchAndClickTreeNode,
} from "./support";
import { openSetManager, renameActiveSet, selectTreeSpec } from "./helpers/set-support";
import type { Page } from "@playwright/test";
import { saveBuildAs } from "./helpers/saved-builds";

/** The default desktop window width. */
const DEFAULT_WIDTH = 1280;
const NARROW_WIDTH = 1024;
/** The top bar height with one row of controls, with room for font differences. */
const ONE_ROW_MAX_HEIGHT = 45;

test("keeps the top bar on one row for a named build with unsaved changes", async ({ page }) => {
  await page.setViewportSize({ height: 900, width: DEFAULT_WIDTH });
  await openLoadedBuild(page);
  const name = "Season starter - Juggernaut Molten Strike";
  await saveBuildAs(page, name);
  await makeDirtyViaBandit(page);

  const header = page.getByRole("banner");
  await expect(header.getByTitle(name)).toBeVisible();
  const box = await header.boundingBox();
  expect(box?.height).toBeLessThan(ONE_ROW_MAX_HEIGHT);

  await page.keyboard.press("ControlOrMeta+s");
  await expect(header.getByRole("button", { name: "Save build" })).toBeDisabled();
  await expect(page.getByText("Unsaved changes")).toBeHidden();
  const savedBox = await header.boundingBox();
  expect(savedBox?.height).toBe(box?.height);
});

/** Opens each popover of a tree bar that wraps, and checks that nothing clips it. */
async function expectPopoversFit(page: Page, width: number): Promise<void> {
  await page.setViewportSize({ height: 900, width });
  await openBuildOnTab(page, "Tree");
  await selectTreeSpec(page, "second");
  await renameActiveSet(page, "Tree Spec", "Endgame Mapping Tree");
  await searchAndClickTreeNode(page, "socket", "socket 8");

  const jewelMenu = page.getByText("Jewels (1)");
  await jewelMenu.click();
  const socket = page.getByRole("combobox", { name: /^Jewel in socket /u });
  await expect(page.locator(".tree-jewels-panel")).toBeInViewport({ ratio: 1 });
  await socket.click({ trial: true });
  await jewelMenu.click();

  const manager = await openSetManager(page, "Tree Spec");
  await manager.getByRole("button", { name: "Import Tree" }).click();
  const dialog = page.getByRole("dialog", { name: "Import Tree" });
  await expect(dialog).toBeInViewport({ ratio: 1 });
  await dialog.getByLabel("Enter passive tree link:").click({ trial: true });
}

test("keeps the tree bar popovers inside the tree at the default width", async ({ page }) => {
  await expectPopoversFit(page, DEFAULT_WIDTH);
});

test("keeps the tree bar popovers inside the tree in a narrow window", async ({ page }) => {
  await expectPopoversFit(page, NARROW_WIDTH);
});
