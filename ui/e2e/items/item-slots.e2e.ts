// E2E tests use Playwright's test/expect API.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { discardToNewBuild, openBuildOnTab, openTab } from "../support";
import {
  dragRareTemplateToPool,
  expectEmptySlot,
  expectSlotItem,
  slotSelect,
  unequipSlot,
} from "./slot-support";
import { expect, test } from "@playwright/test";
import { openSetManager } from "../helpers/set-support";

const RING = "Kalandra's Touch — Ring";

test("chooses the item of a slot from the items of the build", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await page
    .getByRole("list", { name: "Unique items" })
    .getByRole("button", { exact: true, name: "Kalandra's Touch, Ring" })
    .dragTo(pool);
  await expect(pool.getByRole("button", { name: /^Kalandra's Touch/u })).toBeVisible();

  const list = slotSelect(page, "Ring 2");
  await expect(page.getByText("Equipped items:")).toBeVisible();
  await expect(list.getByRole("option")).toHaveText([
    "None",
    "Doom Bite — Steel Ring (equipped)",
    RING,
  ]);
  await list.selectOption(RING);
  await expectSlotItem(page, "Ring 2", RING);

  await list.selectOption("None");
  await expectEmptySlot(page, "Ring 2");
});

test("shows the stat changes of a worn item and the slots of the tree", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  await slotSelect(page, "Ring 1").hover();
  const tooltip = page.getByRole("tooltip");
  await expect(tooltip.getByRole("region")).toHaveText([
    /^Equip in Ring 2:/u,
    /^Remove from Ring 1:/u,
  ]);
  await expect(page.getByText("Wickerman:")).toBeVisible();
  await expectEmptySlot(page, "Head");
  await expect(slotSelect(page, "Graft 1")).toBeHidden();
  await expect(page.getByText("Passive tree:")).toBeVisible();
});

test("adds a rare template and deletes all items after a question", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  const pool = await dragRareTemplateToPool(page, "Life Belt, Leather Belt");
  await expect(pool.getByRole("button", { name: /^Life Belt, Leather Belt/u })).toBeVisible();

  await pool.getByRole("button", { exact: true, name: "Del All" }).click();
  const dialog = page.getByRole("dialog", { name: "Delete All" });
  await dialog.getByRole("button", { exact: true, name: "Delete" }).click();
  await expect(pool.getByText(/This is the list of items that have been added/u)).toBeVisible();
  await expectEmptySlot(page, "Ring 1");

  await page.getByRole("button", { name: "Undo" }).click();
  await expectSlotItem(page, "Ring 1", "Doom Bite — Steel Ring");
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

  await unequipSlot(page, "Ring 1");
  await discardToNewBuild(page);
  await openTab(page, "Items");
  await openSetManager(page, "Item Set");

  await sharedSets.getByRole("option", { name: "Default" }).dragTo(buildSets);
  await expect(buildSets.getByRole("option")).toHaveCount(EXPECTED_SET_COUNT);
  await buildSets.getByRole("option").last().dblclick();
  await expect(buildSets.getByRole("option").last()).toContainText("(Current)");
  await manager.getByRole("button", { name: "Done" }).click();
  await expectSlotItem(page, "Ring 1", "Doom Bite — Steel Ring");
});
