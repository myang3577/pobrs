// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  clickCenteredNode,
  isCanvasPainted,
  openLoadedBuild,
  readText,
  saveBuildAs,
} from "./support";
import { expect, test } from "@playwright/test";

const WORKSPACE_TABS = ["Import", "Tree", "Skills", "Items", "Calcs", "Config", "Notes"] as const;

/** Item sets of the sample build, and the count after one more set. */
const SAMPLE_ITEM_SETS = 2;
const ITEM_SETS_WITH_NEW = 3;

test("boots with mock shell, tabs, and Browse picker fills data dir", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByText("Mock Data")).toBeVisible();
  await expect(page.getByText("Game data: Not Loaded")).toBeVisible();
  await Promise.all(
    WORKSPACE_TABS.map(async (tab) => expect(page.getByRole("tab", { name: tab })).toBeVisible()),
  );

  await page.getByRole("button", { name: "Browse PoE 1 data directory" }).click();
  await expect(page.getByRole("textbox", { name: "PoE 1 data directory" })).toHaveValue(
    "/mock/poe1-data",
  );
});

test("tracks dirty badge across Config edit and clears it on Save", async ({ page }) => {
  await openLoadedBuild(page);
  await expect(page.getByText("Untitled")).toBeVisible();
  await expect(page.getByText("Unsaved changes")).toBeHidden();

  await page.getByRole("tab", { name: "Config" }).click();
  await page.getByLabel("Bandit quest").selectOption("Oak");
  await expect(page.getByText("Unsaved changes")).toBeVisible();

  await saveBuildAs(page, "e2e-build");
  await expect(page.getByText("Unsaved changes")).toBeHidden();
  await expect(page.locator(".build-name")).toHaveText("e2e-build");
});

test("guards New Build when dirty with Cancel and Discard changes", async ({ page }) => {
  await openLoadedBuild(page);
  await page.getByRole("tab", { name: "Config" }).click();
  await page.getByLabel("Bandit quest").selectOption("Oak");
  await expect(page.getByText("Unsaved changes")).toBeVisible();

  await page.getByRole("button", { name: "New Build" }).click();
  const dialog = page.getByRole("dialog", { name: "Discard unsaved changes?" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("Marauder / Juggernaut · Lv 90")).toBeVisible();

  await page.getByRole("button", { name: "New Build" }).click();
  await page.getByRole("button", { name: "Discard changes" }).click();
  await expect(page.getByText("Marauder · Lv 1")).toBeVisible();
  await expect(page.getByText("Unsaved changes")).toBeHidden();
});

test("compares against a saved build and shows stat deltas", async ({ page }) => {
  await openLoadedBuild(page);
  await saveBuildAs(page, "e2e-build");

  await page.getByRole("tab", { name: "Config" }).click();
  await page.getByLabel("Bandit quest").selectOption("Oak");
  await expect(page.getByText("Unsaved changes")).toBeVisible();

  const picker = page.getByLabel("Compare against saved build");
  await picker.selectOption("e2e-build");

  await expect(page.getByText("Comparing vs Saved: e2e-build")).toBeVisible();
  const sidebar = page.getByRole("complementary", { name: "Build stats" });
  await expect(sidebar.getByText("+40 (+1%)")).toBeVisible();
  await expect(page.getByText("Unsaved changes")).toBeVisible();
});

test("renders Canvas 2D passive tree, allocates via search, undoes/redoes, and opens Calcs breakdown", async ({
  page,
}) => {
  await openLoadedBuild(page);
  await page.getByRole("tab", { name: "Tree" }).click();

  const canvas = page.getByLabel("Passive tree");
  await expect(canvas).toBeVisible();
  await expect(isCanvasPainted(canvas)).resolves.toBe(true);

  const pointsBefore = await readText(page.locator(".tree-points"));
  await page.getByPlaceholder("Search nodes by name or stat...").fill("keystone");
  await page.getByRole("button", { name: "Next" }).click();
  await clickCenteredNode(canvas, "keystone 6");

  await expect(page.locator(".tree-points")).not.toHaveText(pointsBefore);
  await expect(page.getByText("Unsaved changes")).toBeVisible();

  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.locator(".tree-points")).toHaveText(pointsBefore);
  await expect(page.getByText("Unsaved changes")).toBeHidden();

  await page.getByRole("button", { name: "Redo" }).click();
  await expect(page.locator(".tree-points")).not.toHaveText(pointsBefore);

  await page.getByRole("tab", { name: "Calcs" }).click();
  const defence = page.getByRole("region", { name: "Defence and Mitigation card" });
  await defence.getByRole("button", { name: "Life" }).click();
  const panel = page.getByRole("region", { name: "Stat Breakdown" });
  await expect(panel).toBeVisible();
  await expect(panel).toContainText("Tree:Heart of the Warrior");
});

test("switches the power heatmap and navigates the tree with the keyboard", async ({ page }) => {
  await openLoadedBuild(page);
  await page.getByRole("tab", { name: "Tree" }).click();
  const canvas = page.getByLabel("Passive tree");
  await expect(canvas).toBeVisible();

  // A select inside its label also takes the option texts in its accessible name.
  const power = page.getByRole("combobox", { name: /^Power/u });
  const legend = page.getByRole("list", { name: "Power legend" });
  await power.selectOption("DPS");
  await expect(legend).toBeVisible();
  await expect(page.getByText("Calculating power…")).toBeHidden();
  await expect(page.getByText(/Power failed/u)).toBeHidden();
  await power.selectOption("Life");
  await page.getByLabel("Per point").check();
  await page.getByRole("button", { name: "Power Report" }).click();
  const report = page.getByRole("complementary", { name: "Power report" });
  await report.getByRole("row").getByRole("button").first().click();
  await expect(report.locator("tr[aria-current='true']")).toBeVisible();
  await report.getByRole("button", { name: "Close power report" }).click();
  await expect(report).toBeHidden();
  await power.selectOption("Off");
  await expect(legend).toBeHidden();

  const search = page.getByLabel("Search nodes");
  await canvas.focus();
  await page.keyboard.press("/");
  await expect(search).toBeFocused();
  await page.keyboard.type("is:keystone -is:allocated");
  await expect(page.getByText(/· [1-9]\d* matches/u)).toBeVisible();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Shift+Enter");
  await expect(search).toHaveValue("is:keystone -is:allocated");
  await canvas.focus();
  await page.keyboard.press("Escape");
  await expect(search).toHaveValue("");
  await expect(canvas).toBeFocused();
});

test("creates, renames, and deletes an item set", async ({ page }) => {
  await openLoadedBuild(page);
  await page.getByRole("tab", { name: "Items" }).click();
  const sets = page.getByRole("combobox", { name: /^Item Set/u });
  const options = sets.locator("option");
  await expect(options).toHaveCount(SAMPLE_ITEM_SETS);

  await page.getByRole("button", { name: "New Item Set" }).click();
  await expect(options).toHaveCount(ITEM_SETS_WITH_NEW);
  await expect(sets).toHaveValue(String(ITEM_SETS_WITH_NEW));

  await page.getByRole("button", { name: "Rename Item Set" }).click();
  await page.getByLabel("New title for Item Set").fill("Endgame");
  await page.getByRole("button", { exact: true, name: "Save" }).click();
  await expect(options.last()).toHaveText("Endgame");
  await expect(page.getByText("Unsaved changes")).toBeVisible();

  await page.getByRole("button", { name: "Delete Item Set" }).click();
  await expect(options).toHaveCount(SAMPLE_ITEM_SETS);
  await expect(sets).not.toContainText("Endgame");
});

/** `text` with its regex metacharacters escaped, so a gem name matches literally. */
function escapeRegExp(text: string): string {
  return text.replaceAll(/[$()*+.?[\\\]^{|}]/gu, String.raw`\$&`);
}

test("ranks supports by impact and adds the top support to the group", async ({ page }) => {
  await openLoadedBuild(page);
  await page.getByRole("tab", { name: "Skills" }).click();
  await page.getByRole("button", { name: "Browse gems for Main" }).click();
  await page.getByRole("checkbox", { name: "Rank supports for Main" }).check();
  await page.getByLabel("Rank metric for Main").selectOption("Hit DPS");
  await expect(page.getByText(/^Baseline Hit DPS: /u)).toBeVisible();

  const list = page.getByRole("list", { name: "Ranked supports for Main" });
  const top = list.getByRole("button").first();
  await expect(top).toContainText(/[+-]\d+\.\d%/u);
  const text = await readText(top);
  const [name = ""] = text.split(" Lv ");
  await top.click();
  await expect(page.getByLabel(`Enable gem ${name}`, { exact: true })).toBeVisible();
  const added = new RegExp(`^${escapeRegExp(name)} Lv `, "u");
  await expect(list.getByRole("button", { name: added })).toBeHidden();
});
