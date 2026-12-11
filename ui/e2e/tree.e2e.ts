// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-lines, eslint/max-statements */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";
import {
  exerciseSetCrud,
  expectCenteredNode,
  expectSidebarStat,
  isCanvasPainted,
  openBuildOnTab,
  openLoadedPoe2Build,
  openTab,
  readText,
  saveBuildAs,
  searchAndClickTreeNode,
} from "./support";
import { expect, test } from "@playwright/test";

const NO_ROWS = 0;

/**
 * Selects a power stat with the power report open and checks the report's delta column. The
 * report ranks the same node power result that colors the heatmap.
 */
async function expectPowerDeltas(
  page: Page,
  controls: { readonly legend: Locator; readonly power: Locator; readonly report: Locator },
  option: { readonly value: string; readonly label: string; readonly deltas: readonly string[] },
): Promise<void> {
  await controls.power.selectOption(option.value);
  await expect(controls.legend).toBeVisible();
  await expect(page.getByText(/Power failed/u)).toBeHidden();
  await expect(controls.report.locator("header")).toContainText(option.label);
  // Without positive candidates, the notice shows that this stat's result loaded.
  await expect(controls.report.getByText("No reachable candidate raises this stat.")).toBeVisible({
    visible: option.deltas.length === NO_ROWS,
  });
  await expect(controls.report.locator("tbody tr td:nth-child(3)")).toHaveText([...option.deltas]);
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

  const report = page.getByRole("complementary", { name: "Power report" });
  await page.getByRole("button", { name: "Power Report" }).click();
  await expect(report).toBeVisible();

  // Each stat ranks the candidates by its own deltas. Only Life gains from a demo node.
  const controls = { legend, power, report };
  await expectPowerDeltas(page, controls, {
    deltas: [],
    label: "Combined DPS",
    value: "combined_dps",
  });
  await expectPowerDeltas(page, controls, { deltas: [], label: "Full DPS", value: "full_dps" });
  await expectPowerDeltas(page, controls, { deltas: ["+20"], label: "Life", value: "life" });
  await expectPowerDeltas(page, controls, { deltas: [], label: "EHP", value: "ehp" });

  await power.selectOption("life");
  await page.getByLabel("Per point").check();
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
  await pool.getByLabel("Pool item text").fill(RADIUS_JEWEL_TEXT);
  await pool.getByRole("button", { name: "Add to pool" }).click();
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

  await page.getByRole("button", { name: "Tree URL" }).click();
  const popover = page.getByRole("region", { name: "Tree URL tools" });
  const exportedInput = popover.getByLabel("Exported tree URL");
  await expect(exportedInput).toHaveValue(/pathofexile\.com\/passive-skill-tree\//u);
  const exportedUrl = await exportedInput.inputValue();

  await popover.getByRole("button", { name: "Copy Tree URL" }).click();
  await expect(popover.getByRole("button", { name: "Copied" })).toBeVisible();
  expect(await page.evaluate(async () => navigator.clipboard.readText())).toBe(exportedUrl);

  await searchAndClickTreeNode(page, "keystone", "keystone 6");
  await expect(page.getByText(/9 nodes · 4 allocated/u)).toBeHidden();

  await popover.getByLabel("New tree name").fill("Imported tree");
  await popover.getByLabel("Import tree URL").fill("https://example.com/not-a-tree");
  await popover.getByRole("button", { name: "Import" }).click();
  await expect(popover.getByRole("alert")).toContainText("invalid passive skill tree URL");

  await popover.getByLabel("Import tree URL").fill(exportedUrl);
  await popover.getByRole("button", { name: "Import" }).click();
  await expect(popover.getByRole("status")).toContainText(
    "Imported passive tree URL as a new tree spec.",
  );
  await expect(page.getByText(/9 nodes · 4 allocated/u)).toBeVisible();
});

test("compares two Tree Specs and displays the +N / -M compare legend", async ({ page }) => {
  await openBuildOnTab(page, "Tree");

  const compareSelect = page.getByLabel("Compare spec");
  await compareSelect.selectOption("2");
  await expect(page.getByLabel("Spec compare summary")).toHaveText("+0 / -3 nodes");
  await expect(isCanvasPainted(page.getByLabel("Passive tree"))).resolves.toBe(true);

  await page.getByRole("combobox", { name: /^Tree Spec/u }).selectOption("2");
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

  await page.getByRole("button", { name: "Find Timeless Jewel" }).click();
  const finder = page.getByRole("dialog", { name: "Timeless Jewel Seed Finder" });
  await finder.getByLabel("Jewel Type").selectOption({ label: "Lethal Pride" });
  await finder.getByLabel("Conqueror").selectOption({ label: "Kaom (Strength of Blood)" });
  await finder.getByLabel("Jewel Socket").selectOption("8");
  await finder.getByLabel("Desired Stats / Notables").fill("chance to deal Double Damage");
  await finder.getByRole("button", { name: /5% chance to deal Double Damage/u }).click();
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
  await topSeed.getByRole("button", { name: "Apply Seed" }).click();

  await expect(finder).toBeHidden();
  const undo = page.getByRole("button", { name: "Undo" });
  await expect(undo).toBeEnabled();
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  await expect(socket.locator("option:checked")).toHaveText("Lethal Pride — Timeless Jewel");
  await openTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await pool.getByRole("button", { name: "Jewels" }).click();
  await expect(pool).toContainText("Lethal Pride");
  await undo.click();
  await expect(pool).not.toContainText("Lethal Pride");
  await expect(page.getByText("Unsaved changes")).toBeHidden();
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
