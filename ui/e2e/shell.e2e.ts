// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { clickCenter, isCanvasPainted, openLoadedBuild, readText, saveBuildAs } from "./support";
import { expect, test } from "@playwright/test";

const WORKSPACE_TABS = ["Import", "Tree", "Skills", "Items", "Calcs", "Config", "Notes"] as const;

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
  await clickCenter(canvas);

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
