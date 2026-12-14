// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import { openBuildOnTab } from "../support";
import { openLethalPrideSearch } from "./timeless-support";

test("shows node power, ranks nodes in the power report, and filters it as upstream", async ({
  page,
}) => {
  await openBuildOnTab(page, "Tree");
  await expect(page.getByLabel("Passive tree")).toBeVisible();
  const report = page.getByRole("complementary", { name: "Power report" });

  await expect(page.getByRole("button", { name: "Show Power Report" })).toBeHidden();
  await page.getByLabel("Show Node Power:").check();
  await page.getByRole("button", { name: "Show Power Report" }).click();
  await expect(report).toContainText('"Offence/Defence" not supported.');

  await page.getByLabel("Node power stat").selectOption({ label: "Life" });
  await expect(report.getByRole("columnheader")).toHaveText([
    "Type",
    "Node Name",
    "Life",
    "Points",
    "Per Point",
  ]);
  const names = report.locator("tbody tr td:nth-child(2)");
  await expect(names).toHaveText(["normal 5", "keystone 6", "normal 7"]);
  await expect(report.locator("tbody tr td:nth-child(4)")).toHaveText(["1", "2", "3"]);

  // Only the nodes one point away get a power.
  await page.getByLabel("Node power depth").selectOption("Custom");
  await page.getByLabel("Custom node power depth").fill("1");
  await expect(names).toHaveText(["normal 5"]);

  // Each depth measures the cluster notables, which have no path.
  const filter = report.getByLabel("Power report filter");
  await filter.selectOption({ label: "Show Unallocated & Clusters" });
  await expect(names).toHaveText(["normal 5", "Fettle", "Disciple of the Slaughter"]);
  await expect(report.locator("tbody tr td:nth-child(4)")).toHaveText(["1", "Cluster", "Cluster"]);
  await expect(report.locator("tbody tr td:nth-child(5)")).toHaveText(["10.0", "--", "--"]);

  // The allocated nodes show the loss of removing them.
  await filter.selectOption({ label: "Show Allocated" });
  await expect(names).toHaveText(["normal 2", "normal 3", "notable 4"]);
  await report.getByRole("button", { name: "notable 4" }).click();
  await expect(report.locator("tr[aria-current='true']")).toBeVisible();

  // Hiding node power hides the report too.
  await page.getByLabel("Show Node Power:").uncheck();
  await expect(report).toBeHidden();
  await expect(page.getByRole("button", { name: "Show Power Report" })).toBeHidden();
});

test("limits the timeless finder to nodes within the node distance and protects notables", async ({
  page,
}) => {
  await openBuildOnTab(page, "Tree");
  const finder = await openLethalPrideSearch(page);

  await finder.getByRole("checkbox", { name: "Filter Nodes:" }).check();
  await finder.getByLabel("Node Distance:").fill("2");
  await finder.getByRole("button", { exact: true, name: "Search" }).click();
  await expect(finder.getByRole("status")).toContainText("Scanned 4 seeds");

  await finder.getByLabel("Jewel Type:").selectOption({ label: "Militant Faith" });
  const protect = finder.getByRole("group", { name: /Protect allocated nodes/u });
  await protect.getByRole("checkbox", { name: "notable 4" }).check();
  await expect(protect.getByRole("checkbox", { name: "notable 4" })).toBeChecked();
});

test("generates timeless fallback weights and searches with them", async ({ page }) => {
  await openBuildOnTab(page, "Tree");
  const finder = await openLethalPrideSearch(page);

  await finder.getByLabel("Fallback Weight Mode:").selectOption({ label: "Sort by Strength" });
  await finder.getByRole("button", { name: "Generate" }).click();
  await finder.getByRole("button", { name: "Fallback Nodes" }).click();
  const fallback = finder.getByLabel("Fallback Nodes");
  await expect(fallback).toHaveValue("karui_notable_strength, 10, 0, 0");

  await finder.getByRole("button", { exact: true, name: "Search" }).click();
  await expect(finder.getByRole("status")).toContainText("Scanned");
  await finder.getByRole("button", { name: "Reset" }).click();
  await expect(fallback).toHaveValue("");
});
