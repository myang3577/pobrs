// E2E tests use Playwright's test/expect API.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { discardToNewBuild, openBuildOnTab, openTab } from "../support";
import { expect, test } from "@playwright/test";
import { openSetManager } from "../helpers/set-support";

const POOL_RING_TEXT = "Rarity: RARE\nStorm Loop\nIron Ring\n+30 to maximum Life";

test("chooses the item of a slot from the items of the build", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await pool.getByLabel("Pool item text").fill(POOL_RING_TEXT);
  await pool.getByRole("button", { name: "Add to pool" }).click();

  await page.getByRole("button", { name: "Ring 2: empty" }).click();
  const list = page.getByRole("combobox", { name: "Item in Ring 2" });
  await expect(list.getByRole("option")).toHaveText([
    "None",
    "Doom Bite — Steel Ring (in Ring 1)",
    "Storm Loop — Iron Ring",
  ]);
  await list.selectOption("Storm Loop — Iron Ring");
  await expect(page.getByRole("button", { name: "Ring 2: Storm Loop — Iron Ring" })).toBeVisible();

  await list.selectOption("None");
  await expect(page.getByRole("button", { name: "Ring 2: empty" })).toBeVisible();
});

test("shows the stat changes of a worn item and the slots of the tree", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  await page.getByRole("button", { name: "Ring 1: Doom Bite — Steel Ring" }).hover();
  const tooltip = page.getByRole("tooltip");
  await expect(tooltip.getByRole("region")).toHaveText([
    /^Equip in Ring 2:/u,
    /^Remove from Ring 1:/u,
  ]);
  await expect(page.getByRole("button", { name: "Head: empty" })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Graft 1/u })).toBeHidden();
});

test("adds a rare template and deletes all items after a question", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await page.getByRole("button", { name: "Browse Rare Templates" }).click();
  const rares = page.getByRole("list", { name: "Rare items" });
  await rares
    .getByRole("button", { name: /^Add .* to item pool$/u })
    .first()
    .click();
  await expect(pool.getByRole("button", { name: "Delete All (4)" })).toBeVisible();

  await pool.getByRole("button", { name: "All Items" }).click();
  await expect(pool.getByText("Sets: Default")).toBeVisible();
  await pool.getByRole("button", { name: "Delete All (4)" }).click();
  await pool.getByRole("button", { name: "Delete all items in this build?" }).click();
  await expect(pool.getByText("No matching items in pool.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Ring 1: empty" })).toBeVisible();

  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByRole("button", { name: "Ring 1: Doom Bite — Steel Ring" })).toBeVisible();
});

const EXPECTED_SET_COUNT = 2;

test("shares a whole item set with another build", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  const manager = await openSetManager(page, "Item Set");
  const buildSets = manager.getByRole("listbox", { exact: true, name: "Item Sets" });
  const sharedSets = manager.getByRole("listbox", { name: "Shared item sets" });
  await expect(sharedSets.getByText(/shared between all of your builds/u)).toBeVisible();
  await buildSets.getByRole("option", { name: "Default (Current)" }).dragTo(sharedSets);
  await expect(sharedSets.getByRole("option", { name: "Default" })).toHaveAttribute(
    "title",
    /Ring 1: Doom Bite/u,
  );
  await manager.getByRole("button", { name: "Done" }).click();

  await page.getByRole("button", { name: "Ring 1: Doom Bite — Steel Ring" }).click();
  await page.getByRole("button", { name: "Unequip Ring 1" }).click();
  await discardToNewBuild(page);
  await openTab(page, "Items");
  await openSetManager(page, "Item Set");

  await sharedSets.getByRole("option", { name: "Default" }).dragTo(buildSets);
  await expect(buildSets.getByRole("option")).toHaveCount(EXPECTED_SET_COUNT);
  await buildSets.getByRole("option").last().dblclick();
  await expect(buildSets.getByRole("option").last()).toContainText("(Current)");
  await manager.getByRole("button", { name: "Done" }).click();
  await expect(page.getByRole("button", { name: "Ring 1: Doom Bite — Steel Ring" })).toBeVisible();
});
