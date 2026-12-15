// Playwright test bodies read as one sequence of steps, and counts read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";
import { openLoadedBuild, openTab } from "../support";

const RIVAL_XML = '<PathOfBuilding><Build level="42" className="Witch"/></PathOfBuilding>';

/** Imports a build code through the "Import..." popup of the Compare tab. */
async function importCompared(page: Page, code: string, name: string): Promise<void> {
  await page.getByRole("button", { name: "Import..." }).click();
  const dialog = page.getByRole("dialog", { name: "Import Comparison Build" });
  await dialog.getByLabel("Build code or URL").fill(code);
  await dialog.getByLabel("Name").fill(name);
  await dialog.getByRole("button", { exact: true, name: "Import" }).click();
  await expect(dialog).toBeHidden();
}

/** Opens a view of the Compare tab. The sidebar has tabs of the same names. */
async function compareView(page: Page, name: string): Promise<void> {
  const tab = page.getByRole("tablist", { name: "Compare views" }).getByRole("tab", { name });
  await tab.click();
  await expect(tab).toHaveAttribute("aria-selected", "true");
}

function compareWith(page: Page): Locator {
  return page.getByLabel("Compare with");
}

test("compares builds from codes, shows the summary, and runs the power report", async ({
  page,
}) => {
  await openLoadedBuild(page);
  await openTab(page, "Compare");
  await expect(page.getByText("No comparison build loaded.")).toBeVisible();

  await importCompared(page, RIVAL_XML, "Rival");
  await importCompared(page, RIVAL_XML, "Second");
  await expect(compareWith(page).locator("option")).toHaveText(["Rival", "Second"]);
  await expect(compareWith(page)).toHaveValue("1");

  await compareWith(page).selectOption("0");
  const stats = page.getByRole("table", { name: "Compared stats" });
  await expect(stats.getByRole("columnheader")).toHaveText([
    "Stat",
    "Your Build",
    "Rival",
    "Difference",
  ]);

  const powerTable = page.getByRole("table", { name: "Compare power report" });
  await expect(powerTable).toBeVisible();
  await expect(powerTable.getByRole("columnheader")).toHaveText([
    "Category",
    "Name",
    "",
    "Points",
    "Per Point",
  ]);
  await expect(
    powerTable.getByText("Select a metric above to generate the power report."),
  ).toBeVisible();
  await page.getByLabel("Power report metric").selectOption("Life");
  await expect(powerTable.getByRole("columnheader")).toHaveText([
    "Category",
    "Name",
    "Life",
    "Points",
    "Per Point",
  ]);
  await expect(powerTable.getByText("No differences found.")).toBeVisible();

  await page.getByRole("button", { name: "Remove" }).click();
  await expect(compareWith(page).locator("option")).toHaveText(["Second"]);
  await page.getByRole("button", { name: "Remove" }).click();
  await expect(page.getByText("No comparison build loaded.")).toBeVisible();
});

test("selects the sets of the compared build", async ({ page }) => {
  await openLoadedBuild(page);
  await openTab(page, "Compare");
  await importCompared(page, RIVAL_XML, "Rival");
  const sets = page.getByRole("group", { name: "Compared build sets" });
  await expect(sets.getByLabel("Compared tree set")).toBeVisible();
  await expect(sets.getByLabel("Compared config set")).toBeVisible();
  await expect(page.getByRole("group", { name: "Compared build main skill" })).toBeVisible();
  await expect(page.getByRole("tab", { name: "Summary" })).toHaveAttribute("aria-selected", "true");
});

test("draws the compared tree over the active tree or beside it, and copies it", async ({
  page,
}) => {
  await openLoadedBuild(page);
  await openTab(page, "Compare");
  await importCompared(page, RIVAL_XML, "Rival");
  await compareView(page, "Tree");
  const trees = page.getByRole("group", { name: "Compared trees" });
  const overlay = trees.getByRole("checkbox", { name: "Overlay comparison" });
  await expect(overlay).toBeChecked();
  await expect(page.getByLabel("Passive tree")).toHaveCount(1);
  await expect(page.getByPlaceholder("Search")).toHaveCount(1);
  await overlay.uncheck();
  await expect(page.getByLabel("Passive tree")).toHaveCount(2);
  await expect(page.getByPlaceholder("Search")).toHaveCount(2);

  await expect(trees.getByLabel("Tree version of the active build")).toHaveValue("3_30");
  await expect(trees.getByLabel("Tree version of the compared build")).toHaveValue("3_30");

  const activeSets = trees.getByLabel("Tree set of the active build");
  const before = await activeSets.locator("option").count();
  await trees.getByRole("button", { exact: true, name: "Copy and use" }).click();
  await expect(activeSets.locator("option")).toHaveCount(before + 1);
  await expect(activeSets.locator("option").last()).toHaveText(/\(Compared\)$/u);
});

test("copies and equips an item of the compared build", async ({ page }) => {
  await openLoadedBuild(page);
  await openTab(page, "Compare");
  await importCompared(page, RIVAL_XML, "Rival");
  await compareView(page, "Items");
  const items = page.getByRole("region", { name: "Compared items" });
  const equip = items.getByRole("button", { name: /^Equip /u }).first();
  await expect(equip).toBeVisible();
  await equip.click();
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  await compareView(page, "Skills");
  await expect(page.getByRole("tab", { name: "Skills", selected: true })).toHaveCount(1);
});

test("shows the calcs and the config of both builds and copies the config", async ({ page }) => {
  await openLoadedBuild(page);
  await openTab(page, "Compare");
  await importCompared(page, RIVAL_XML, "Rival");
  await compareView(page, "Calcs");
  const own = page.getByRole("region", { name: "Your build" });
  await expect(own.getByLabel("Socket Group")).toBeVisible();
  await expect(own.getByLabel("Calc Mode")).toBeVisible();
  const differences = page.getByRole("checkbox", { name: "Show only differences" });
  await expect(differences).toBeChecked();
  await differences.uncheck();
  await expect(differences).not.toBeChecked();

  await compareView(page, "Config");
  await page.keyboard.press("Control+f");
  await expect(page.getByLabel("Search config options")).toBeFocused();
  await page.getByLabel("Search config options").fill("charges");
  await expect(page.getByRole("button", { name: "Show All Configurations" })).toBeVisible();
  await page.getByRole("button", { name: "Copy Config from Compare Build" }).click();
  await expect(page.getByRole("button", { name: "Copy Config from Compare Build" })).toBeEnabled();
});
