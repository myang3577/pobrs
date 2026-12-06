// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";
import {
  exerciseSetCrud,
  isCanvasPainted,
  openBuildOnTab,
  openTab,
  readText,
  searchAndClickTreeNode,
  sidebarStatRow,
} from "./support";
import { expect, test } from "@playwright/test";

async function verifyPowerOption(
  page: Page,
  controls: { readonly legend: Locator; readonly power: Locator },
  option: string,
): Promise<void> {
  await controls.power.selectOption(option);
  await expect(controls.legend).toBeVisible();
  await expect(page.getByText("Calculating power…")).toBeHidden();
  await expect(page.getByText(/Power failed/u)).toBeHidden();
}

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

test("switches power heatmap across Combined DPS, Full DPS, Life, EHP, Per-point, and Top-N report", async ({
  page,
}) => {
  await openBuildOnTab(page, "Tree");
  await expect(page.getByLabel("Passive tree")).toBeVisible();

  const power = page.getByRole("combobox", { name: /^Power/u });
  const legend = page.getByRole("list", { name: "Power legend" });

  const controls = { legend, power };
  await verifyPowerOption(page, controls, "combined_dps");
  await verifyPowerOption(page, controls, "full_dps");
  await verifyPowerOption(page, controls, "life");
  await verifyPowerOption(page, controls, "ehp");

  await power.selectOption("life");
  await page.getByLabel("Per point").check();
  await page.getByRole("button", { name: "Power Report" }).click();

  const report = page.getByRole("complementary", { name: "Power report" });
  await expect(report).toBeVisible();
  await report.getByRole("row").getByRole("button").first().click();
  await expect(report.locator("tr[aria-current='true']")).toBeVisible();

  await report.getByRole("button", { name: "Close power report" }).click();
  await expect(report).toBeHidden();
  await power.selectOption("off");
  await expect(legend).toBeHidden();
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

  await search.fill("/notable|keystone/");
  await expect(page.getByText(/· 2 matches/u)).toBeVisible();
  await page.getByRole("button", { name: "Next" }).click();
  await page.getByRole("button", { name: "Prev" }).click();
  await search.press("Enter");
  await search.press("Shift+Enter");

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
  await expect(sidebarStatRow(page, "Life")).toContainText("4,270");

  await panel.getByRole("button", { name: "+30 to Strength" }).click();
  await expect(sidebarStatRow(page, "Strength")).toContainText("250");

  await panel.getByRole("button", { name: "Clear effect" }).click();
  await expect(sidebarStatRow(page, "Strength")).toContainText("220");

  await panel.getByRole("button", { name: "Unallocate mastery" }).click();
  await expect(panel).toBeHidden();
  await expect(sidebarStatRow(page, "Life")).toContainText("4,210");
});

test("allocates a Jewel Socket, slots a regular jewel, and slots a radius jewel", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await pool.getByLabel("Pool item text").fill(RADIUS_JEWEL_TEXT);
  await pool.getByRole("button", { name: "Add to pool" }).click();
  await expect(pool).toContainText("Lioneye's Fall");

  await openTab(page, "Tree");
  await expect(page.getByText(/Allocate a jewel socket/u)).toBeVisible();
  await searchAndClickTreeNode(page, "socket", "socket 8");

  const socketSelect = page.getByRole("combobox", { name: /^Jewel in socket \d+ #\d+$/u });
  await expect(socketSelect).toBeVisible();

  // Slot regular jewel (+25 Strength).
  await socketSelect.selectOption({ label: "Brood Eye — Cobalt Jewel" });
  await expect(sidebarStatRow(page, "Strength")).toContainText("245");

  // Swap to radius jewel (Lioneye's Fall, Medium radius, +15 Strength) and verify canvas paints.
  await socketSelect.selectOption({ label: "Lioneye's Fall — Viridian Jewel" });
  await expect(sidebarStatRow(page, "Strength")).toContainText("235");
  await expect(isCanvasPainted(page.getByLabel("Passive tree"))).resolves.toBe(true);

  await socketSelect.selectOption("");
  await expect(sidebarStatRow(page, "Strength")).toContainText("220");
});

test("manages Tree Spec CRUD with independent per-spec allocations", async ({ page }) => {
  await openBuildOnTab(page, "Tree");

  const specs = page.getByRole("combobox", { name: /^Tree Spec/u });
  await expect(page.getByText(/9 nodes · 4 allocated/u)).toBeVisible();

  await specs.selectOption("2");
  await expect(page.getByText(/9 nodes · 1 allocated/u)).toBeVisible();
  await searchAndClickTreeNode(page, "normal 2", "normal 2");
  await expect(page.getByText(/9 nodes · 2 allocated/u)).toBeVisible();

  await specs.selectOption("1");
  await expect(page.getByText(/9 nodes · 4 allocated/u)).toBeVisible();
  await specs.selectOption("2");
  await expect(page.getByText(/9 nodes · 2 allocated/u)).toBeVisible();

  await exerciseSetCrud(page, "Tree Spec", "Leveling");
});
