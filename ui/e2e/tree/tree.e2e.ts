// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { exerciseSetCrud, openSetManager, selectTreeSpec } from "../set-support";
import { expect, test } from "@playwright/test";
import {
  expectCenteredNode,
  expectSidebarStat,
  isCanvasPainted,
  openBuildOnTab,
  openLoadedPoe2Build,
  openTab,
  readText,
  saveBuildAs,
  searchAndClickTreeNode,
} from "../support";
import { openLethalPrideSearch } from "./timeless-support";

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
  await expect(page.getByText(/· 1 matches/u)).toBeVisible();

  await search.fill("is:keystone -is:allocated");
  await expect(page.getByText(/· [1-9]\d* matches/u)).toBeVisible();

  // Matches are in node order. Next, Prev, Enter, and Shift+Enter center the selected match.
  await search.fill("/notable|keystone/");
  await expect(page.getByText(/· 2 matches/u)).toBeVisible();
  await page.getByRole("button", { name: "Next" }).click();
  await expectCenteredNode(canvas, "notable 4");
  await page.getByRole("button", { name: "Prev" }).click();
  await expectCenteredNode(canvas, "keystone 6");
  await search.press("Enter");
  await expectCenteredNode(canvas, "notable 4");
  await search.press("Shift+Enter");
  await expectCenteredNode(canvas, "keystone 6");

  await canvas.focus();
  await page.keyboard.press("Escape");
  await expect(search).toHaveValue("");
  await expect(canvas).toBeFocused();
});

test("allocates a Mastery node and selects, clears, and unallocates its mastery effect", async ({
  page,
}) => {
  await openBuildOnTab(page, "Tree");

  await searchAndClickTreeNode(page, "mastery", "mastery 9");
  const panel = page.getByRole("complementary", { name: "Mastery effects for mastery 9" });
  await expect(panel).toBeVisible();

  await panel.getByRole("button", { name: "+50 to maximum Life" }).click();
  await expectSidebarStat(page, "Total Life", "4,270");

  await panel.getByRole("button", { name: "+30 to Strength" }).click();
  await expectSidebarStat(page, "Strength", "250");

  await panel.getByRole("button", { name: "Clear effect" }).click();
  await expectSidebarStat(page, "Strength", "220");

  await panel.getByRole("button", { name: "Unallocate mastery" }).click();
  await expect(panel).toBeHidden();
  await expectSidebarStat(page, "Total Life", "4,210");
});

test("allocates a Jewel Socket, slots a regular jewel, and slots a radius jewel", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  const uniques = page.getByRole("list", { name: "Unique items" });
  await uniques.getByRole("button", { exact: true, name: "Brutal Restraint" }).dragTo(pool);
  await pool.getByRole("button", { name: /^Brutal Restraint/u }).dblclick();
  const display = page.getByRole("region", { name: "Display item" });
  await display.getByRole("button", { name: "Edit..." }).click();
  const textDialog = page.getByRole("dialog", { name: "Edit Item Text" });
  await textDialog.getByLabel("Item text").fill(RADIUS_JEWEL_TEXT);
  await textDialog.getByRole("button", { exact: true, name: "Save" }).click();
  await display.getByRole("button", { exact: true, name: "Save" }).click();
  await expect(pool).toContainText("Lioneye's Fall");

  await openTab(page, "Tree");
  const jewelMenu = page.getByText(/^Jewels \(\d+\)$/u);
  await jewelMenu.click();
  await expect(page.getByText(/Allocate a jewel socket/u)).toBeVisible();
  await jewelMenu.click();
  await searchAndClickTreeNode(page, "socket", "socket 8");
  await jewelMenu.click();

  const socketSelect = page.getByRole("combobox", { name: /^Jewel in socket \d+ #\d+$/u });
  await expect(socketSelect).toBeVisible();

  // Slot regular jewel (+25 Strength).
  await socketSelect.selectOption({ label: "Brood Eye — Cobalt Jewel" });
  await expectSidebarStat(page, "Strength", "245");

  // Swap to radius jewel (Lioneye's Fall, Medium radius, +15 Strength) and verify canvas paints.
  await socketSelect.selectOption({ label: "Lioneye's Fall — Viridian Jewel" });
  await expectSidebarStat(page, "Strength", "235");
  await expect(isCanvasPainted(page.getByLabel("Passive tree"))).resolves.toBe(true);

  await socketSelect.selectOption("");
  await expectSidebarStat(page, "Strength", "220");
});

test("manages Tree Spec CRUD with independent per-spec allocations", async ({ page }) => {
  await openBuildOnTab(page, "Tree");

  await expect(page.getByText(/9 nodes · 4 allocated/u)).toBeVisible();

  await selectTreeSpec(page, "second");
  await expect(page.getByText(/9 nodes · 1 allocated/u)).toBeVisible();
  await searchAndClickTreeNode(page, "normal 2", "normal 2");
  await expect(page.getByText(/9 nodes · 2 allocated/u)).toBeVisible();

  await selectTreeSpec(page, "first");
  await expect(page.getByText(/9 nodes · 4 allocated/u)).toBeVisible();
  await selectTreeSpec(page, "second");
  await expect(page.getByText(/9 nodes · 2 allocated/u)).toBeVisible();

  await exerciseSetCrud(page, "Tree Spec", {
    expectSet2: async () => {
      await expect(page.getByText(/9 nodes · 2 allocated/u)).toBeVisible();
    },
    renameTo: "Leveling",
  });
});

test("exports and re-imports a passive skill tree URL in TreeTab", async ({ context, page }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await openBuildOnTab(page, "Tree");
  await expect(page.getByText(/9 nodes · 4 allocated/u)).toBeVisible();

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
  await expect(page.getByText(/9 nodes · 4 allocated/u)).toBeHidden();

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
  await expect(page.getByText(/9 nodes · 4 allocated/u)).toBeVisible();
});

test("compares two Tree Specs and displays the +N / -M compare legend", async ({ page }) => {
  await openBuildOnTab(page, "Tree");

  const compareSelect = page.getByLabel("Compare spec");
  await compareSelect.selectOption("2");
  await expect(page.getByLabel("Spec compare summary")).toHaveText("+0 / -3 nodes");
  await expect(isCanvasPainted(page.getByLabel("Passive tree"))).resolves.toBe(true);

  await selectTreeSpec(page, "second");
  await expect(page.getByLabel("Spec compare summary")).toBeHidden();

  await compareSelect.selectOption("1");
  await expect(page.getByLabel("Spec compare summary")).toHaveText("+3 / -0 nodes");
});

test("finds a Timeless Jewel seed, sockets it, and undoes the edit", async ({ page }) => {
  await openBuildOnTab(page, "Tree");
  await searchAndClickTreeNode(page, "socket", "socket 8");
  await saveBuildAs(page, "Timeless finder test");
  await page.getByText(/^Jewels \(\d+\)$/u).click();
  const socket = page.getByRole("combobox", { name: /^Jewel in socket /u });
  await expect(socket).toHaveValue("");
  await expect(page.getByText("Unsaved changes")).toBeHidden();

  const finder = await openLethalPrideSearch(page);
  await finder.getByRole("button", { name: "Search Seeds" }).click();

  await expect(finder.getByRole("status")).toHaveText(
    "Scanned 4 seeds · 2 matches (showing top 2)",
  );
  const results = finder.getByRole("table", { name: "Ranked seeds" });
  await expect(results.getByRole("rowheader")).toHaveText(["10500", "12000"]);
  const topSeed = results.getByRole("row", { name: /^10500/u });
  await topSeed.getByText("1 match").click();
  await expect(topSeed.getByText("notable 4 → Double Damage")).toBeVisible();
  await expect(topSeed.getByText("5% chance to deal Double Damage")).toBeVisible();
  // Upstream sockets a found jewel only with `Socket Jewel`.
  await finder.getByRole("checkbox", { name: "Socket Jewel" }).check();
  await topSeed.getByRole("button", { name: "Apply Seed" }).click();

  await expect(finder).toBeHidden();
  const undo = page.getByRole("button", { name: "Undo" });
  await expect(undo).toBeEnabled();
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  await expect(socket.locator("option:checked")).toHaveText("Lethal Pride — Timeless Jewel");
  await openTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await expect(pool).toContainText("Lethal Pride");
  await undo.click();
  await expect(pool).not.toContainText("Lethal Pride");
  // Undo reverts the jewel, but the finder state that the file saves still differs (`modFlag`).
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  await openTab(page, "Tree");
  await page.getByText(/^Jewels \(\d+\)$/u).click();
  await expect(socket).toHaveValue("");
});

test("hides the Timeless Jewel Seed Finder in PoE 2", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Tree");
  await expect(page.getByLabel("Passive tree")).toBeVisible();
  await expect(page.getByRole("button", { name: "Find Timeless Jewel" })).toBeHidden();
});
