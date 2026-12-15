// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import { openLoadedBuild, openLoadedPoe2Build, openTab } from "../support";

test("raises spectres and selects the spectre and its skill", async ({ page }) => {
  await openLoadedPoe2Build(page);
  const choices = page.getByRole("group", { name: "Main skill choices" });
  await choices.getByLabel("Main skill stat set").selectOption("Explosion");
  await choices.getByLabel("Main skill stages").fill("3");
  await choices.getByLabel("Main skill stages").press("Enter");

  await choices.getByRole("button", { name: "Manage Spectres..." }).click();
  const library = page.getByRole("dialog", { name: "Spectre Library" });
  const available = library.getByRole("list", { name: "Available monsters" });
  await available.getByRole("button", { name: "Cinder Wolf" }).click();
  await expect(library.getByRole("region", { name: "Minion Stats" })).toContainText("Cinder Wolf");
  await library.getByRole("button", { name: "Add" }).click();
  await library.getByRole("checkbox", { name: "Show All Spectres:" }).check();
  await library.getByRole("searchbox", { name: "Search monsters" }).fill("stalker");
  await available.getByRole("button", { name: "Bone Stalker" }).click();
  await library.getByRole("button", { name: "Add" }).click();
  await expect(library.getByRole("list", { name: "Monsters in build" })).toContainText(
    "Bone Stalker",
  );
  await library.getByRole("button", { name: "Save" }).click();
  await expect(library).toBeHidden();

  await choices.getByLabel("Main skill minion", { exact: true }).selectOption("Cinder Wolf");
  await choices.getByLabel("Main skill minion skill").selectOption("Fire Breath");
  await expect(choices.getByLabel("Main skill stages")).toHaveValue("3");
  await expect(choices.getByLabel("Main skill stat set")).toHaveValue("2");
});

test("searches gems by abbreviation and by tag", async ({ page }) => {
  await openLoadedBuild(page);
  await openTab(page, "Skills");
  await page.getByRole("checkbox", { name: "Sort gems by DPS:" }).uncheck();
  await page.getByRole("button", { name: "Browse gems for Main" }).click();
  const gems = page.getByRole("list", { name: "Gems for Main" }).getByRole("listitem");
  const search = page.getByRole("searchbox", { name: "Search gems for Main" });
  await search.fill("st");
  await expect(gems.first()).toContainText("Spectral Throw");
  await search.fill(":spell:-chaining");
  await expect(gems).toHaveCount(1);
  await expect(gems).toContainText("Fireball");
});
