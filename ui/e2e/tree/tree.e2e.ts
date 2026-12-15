// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements */

// Passive point counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  centerTreeNode,
  expectCenteredNode,
  expectPassivePoints,
  expectSidebarStat,
  isCanvasPainted,
  openBuildOnTab,
  openLoadedPoe2Build,
  openTab,
  readText,
  searchAndClickTreeNode,
} from "../support";
import { chooseSocketJewel, expectSocketJewel } from "./socket-support";
import { exerciseSetCrud, openSetManager, selectTreeSpec } from "../helpers/set-support";
import { expect, test } from "@playwright/test";
import { openLethalPrideSearch } from "./timeless-support";
import { saveBuildAs } from "../helpers/saved-builds";

const RADIUS_JEWEL_TEXT = [
  "Rarity: UNIQUE",
  "Lioneye's Fall",
  "Viridian Jewel",
  "Radius: Medium",
  "+15 to Strength",
].join("\n");

test("renders Canvas 2D passive tree, allocates via search, and undoes/redoes", async ({
  page,
}) => {
  await openBuildOnTab(page, "Tree");

  const canvas = page.getByLabel("Passive tree");
  await expect(canvas).toBeVisible();
  await expect(isCanvasPainted(canvas)).resolves.toBe(true);
  await expect(page.getByRole("combobox", { name: "Tree version" })).toHaveValue("3_30");
  await expect(page.getByRole("group", { name: "Older tree version" })).toHaveCount(0);

  const pointsBefore = await readText(page.locator(".tree-points"));
  await searchAndClickTreeNode(page, "keystone", "keystone 6");

  await expect(page.locator(".tree-points")).not.toHaveText(pointsBefore);
  await expect(page.getByText("Unsaved changes")).toBeVisible();

  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.locator(".tree-points")).toHaveText(pointsBefore);
  await expect(page.getByText("Unsaved changes")).toBeHidden();

  await page.getByRole("button", { name: "Redo" }).click();
  await expect(page.locator(".tree-points")).not.toHaveText(pointsBefore);
});

test("filters nodes with PoB search syntax, negation, regex, and keyboard navigation", async ({
  page,
}) => {
  await openBuildOnTab(page, "Tree");
  const canvas = page.getByLabel("Passive tree");
  const search = page.getByLabel("Search nodes");

  await canvas.focus();
  await page.keyboard.press("/");
  await expect(search).toBeFocused();

  await search.fill("is:notable");
  await search.press("Enter");
  await expectCenteredNode(canvas, "notable 4");

  await search.fill("is:keystone -is:allocated");
  await search.press("Enter");
  await expectCenteredNode(canvas, "keystone 6");

  // Matches are in node order. Enter and Shift+Enter center the next and the previous match.
  await search.fill("/notable|keystone/");
  await search.press("Enter");
  await expectCenteredNode(canvas, "notable 4");
  await search.press("Enter");
  await expectCenteredNode(canvas, "keystone 6");
  await search.press("Shift+Enter");
  await expectCenteredNode(canvas, "notable 4");

  await canvas.focus();
  await page.keyboard.press("Escape");
  await expect(search).toHaveValue("");
  await expect(canvas).toBeFocused();
});

test("allocates a Mastery node with an effect, switches the effect, and unallocates it", async ({
  page,
}) => {
  await openBuildOnTab(page, "Tree");
  const canvas = page.getByLabel("Passive tree");
  const mastery = await centerTreeNode(page, "mastery", "mastery 9");
  const popup = page.getByRole("dialog", { name: "mastery 9" });

  await canvas.click({ position: mastery });
  await popup.getByRole("button", { name: "+50 to maximum Life" }).click();
  await expect(popup).toBeHidden();
  await expectSidebarStat(page, "Total Life", "4,270");

  await canvas.click({ button: "right", position: mastery });
  await popup.getByRole("button", { name: "+30 to Strength" }).click();
  await expectSidebarStat(page, "Strength", "250");

  await canvas.click({ position: mastery });
  await expect(popup).toBeHidden();
  await expectSidebarStat(page, "Total Life", "4,210");
});

test("allocates a Jewel Socket, slots a regular jewel, and slots a radius jewel", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  const uniques = page.getByRole("list", { name: "Unique items" });
  await uniques
    .getByRole("button", { exact: true, name: "Brutal Restraint, Timeless Jewel" })
    .dragTo(pool);
  await pool.getByRole("button", { name: /^Brutal Restraint/u }).dblclick();
  const display = page.getByRole("region", { name: "Display item" });
  await display.getByRole("button", { name: "Edit..." }).click();
  const textDialog = page.getByRole("dialog", { name: "Edit Item Text" });
  await textDialog.getByLabel("Item text").fill(RADIUS_JEWEL_TEXT);
  await textDialog.getByRole("button", { exact: true, name: "Save" }).click();
  await display.getByRole("button", { exact: true, name: "Save" }).click();
  await expect(pool).toContainText("Lioneye's Fall");

  await openTab(page, "Tree");
  await searchAndClickTreeNode(page, "socket", "socket 8");

  // Slot regular jewel (+25 Strength).
  await chooseSocketJewel(page, "Brood Eye — Cobalt Jewel");
  await expectSidebarStat(page, "Strength", "245");

  // Swap to radius jewel (Lioneye's Fall, Medium radius, +15 Strength) and verify canvas paints.
  await chooseSocketJewel(page, "Lioneye's Fall — Viridian Jewel");
  await expectSidebarStat(page, "Strength", "235");
  await expect(isCanvasPainted(page.getByLabel("Passive tree"))).resolves.toBe(true);

  await chooseSocketJewel(page, "Empty socket");
  await expectSidebarStat(page, "Strength", "220");
});

test("manages Tree Spec CRUD with independent per-spec allocations", async ({ page }) => {
  await openBuildOnTab(page, "Tree");

  await expectPassivePoints(page, 3);

  await selectTreeSpec(page, "second");
  await expectPassivePoints(page, 0);
  await searchAndClickTreeNode(page, "normal 2", "normal 2");
  await expectPassivePoints(page, 1);

  await selectTreeSpec(page, "first");
  await expectPassivePoints(page, 3);
  await selectTreeSpec(page, "second");
  await expectPassivePoints(page, 1);

  await exerciseSetCrud(page, "Tree Spec", {
    expectSet2: async () => {
      await expectPassivePoints(page, 1);
    },
    renameTo: "Leveling",
  });
});

test("exports and re-imports a passive skill tree URL in TreeTab", async ({ context, page }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await openBuildOnTab(page, "Tree");
  await expectPassivePoints(page, 3);

  const manager = await openSetManager(page, "Tree Spec");
  await manager.getByRole("button", { name: "Export Tree" }).click();
  const exportDialog = page.getByRole("dialog", { name: "Export Tree" });
  const exportedInput = exportDialog.getByLabel("Passive tree link:");
  await expect(exportedInput).toHaveValue(/pathofexile\.com\/passive-skill-tree\//u);
  const exportedUrl = await exportedInput.inputValue();

  await exportDialog.getByRole("button", { name: "Copy" }).click();
  await expect
    .poll(async () => page.evaluate(async () => navigator.clipboard.readText()))
    .toBe(exportedUrl);
  await exportDialog.getByRole("button", { name: "Done" }).click();
  await manager.getByRole("button", { name: "Done" }).click();

  await searchAndClickTreeNode(page, "keystone", "keystone 6");
  await expectPassivePoints(page, 5);

  await openSetManager(page, "Tree Spec");
  await manager.getByRole("button", { name: "Import Tree" }).click();
  const importDialog = page.getByRole("dialog", { name: "Import Tree" });
  await importDialog.getByLabel("Enter name for this passive tree:").fill("Imported tree");
  const link = importDialog.getByLabel("Enter passive tree link:");
  await link.fill("https://example.com/not-a-tree");
  await importDialog.getByRole("button", { name: "Import" }).click();
  await expect(importDialog.getByRole("alert")).toContainText("invalid passive skill tree URL");

  await link.fill(exportedUrl);
  await importDialog.getByRole("button", { name: "Import" }).click();
  await expect(importDialog).toBeHidden();
  await expect(
    manager.getByRole("option", { name: /^Imported tree .*\(Current\)/u }),
  ).toBeVisible();
  await manager.getByRole("button", { name: "Done" }).click();
  await expectPassivePoints(page, 3);
});

test("compares Tree Specs with the Compare check box and drop-down", async ({ page }) => {
  await openBuildOnTab(page, "Tree");

  const compareSelect = page.getByLabel("Compared tree");
  await expect(compareSelect).toBeHidden();
  await page.getByLabel("Compare:").check();
  await expect(compareSelect).toHaveValue("1");
  await expect(compareSelect.locator("option")).toHaveText([
    "Default",
    "Tree 2",
    "Manage trees... (ctrl-m)",
  ]);
  await compareSelect.selectOption("2");
  await expect(isCanvasPainted(page.getByLabel("Passive tree"))).resolves.toBe(true);

  await compareSelect.selectOption({ label: "Manage trees... (ctrl-m)" });
  const manager = page.getByRole("dialog", { name: "Manage Passive Trees" });
  await expect(manager).toBeVisible();
  await manager.getByRole("button", { name: "Done" }).click();
  await expect(compareSelect).toHaveValue("2");

  await page.getByLabel("Compare:").uncheck();
  await expect(compareSelect).toBeHidden();
});

test("finds a Timeless Jewel seed, sockets it, and undoes the edit", async ({ page }) => {
  await openBuildOnTab(page, "Tree");
  await searchAndClickTreeNode(page, "socket", "socket 8");
  await saveBuildAs(page, "Timeless finder test");
  await expect(page.getByText("Unsaved changes")).toBeHidden();
  await expectSocketJewel(page, "Empty socket");

  const finder = await openLethalPrideSearch(page);
  await finder.getByRole("button", { exact: true, name: "Search" }).click();

  await expect(finder.getByRole("status")).toHaveText(
    "Scanned 4 seeds · 2 matches (showing top 2)",
  );
  const results = finder.getByRole("listbox", { name: "Search results" });
  await expect(results.getByRole("option")).toHaveText(["10500:  1", "12000:  1"]);
  const topSeed = results.getByRole("option", { name: /^10500:/u });
  await expect(topSeed).toHaveAttribute("title", /notable 4/u);
  await expect(topSeed).toHaveAttribute("title", /5% chance to deal Double Damage/u);
  // Upstream sockets a found jewel only with `Socket Jewel`.
  await finder.getByRole("checkbox", { name: "Socket Jewel:" }).check();
  await topSeed.dblclick();

  // Like upstream, the finder stays open and greys the row of the added jewel.
  await expect(topSeed).toHaveClass("muted");
  await finder.getByRole("button", { name: "Cancel" }).click();
  await expect(finder).toBeHidden();
  const undo = page.getByRole("button", { name: "Undo" });
  await expect(undo).toBeEnabled();
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  await expectSocketJewel(page, "Lethal Pride — Timeless Jewel");
  await openTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await expect(pool).toContainText("Lethal Pride");
  await undo.click();
  await expect(pool).not.toContainText("Lethal Pride");
  // Undo reverts the jewel, but the finder state that the file saves still differs (`modFlag`).
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  await openTab(page, "Tree");
  await expectSocketJewel(page, "Empty socket");
});

test("hides Find a Timeless Jewel in PoE 2", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Tree");
  await expect(page.getByLabel("Passive tree")).toBeVisible();
  await expect(page.getByRole("button", { name: "Find Timeless Jewel" })).toBeHidden();
});
