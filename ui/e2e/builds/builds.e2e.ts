// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";
import {
  clickBuildsToolbar,
  openSavedBuild,
  saveBuildAs,
  savedBuildRow,
} from "../helpers/saved-builds";
import { expect, test } from "@playwright/test";
import {
  expectHeader,
  makeDirtyViaBandit,
  openLoadedBuild,
  openTab,
  submitImportText,
  triggerNewBuild,
} from "../support";
import { renameActiveSet, selectTreeSpec, treeSpecSelect } from "../helpers/set-support";

async function openBuilds(page: Page): Promise<Locator> {
  await page.getByRole("button", { name: "Builds" }).click();
  return page.getByRole("dialog", { name: "Saved builds" });
}

test("imports a build from a link at once, as upstream", async ({ page }) => {
  await page.goto("/");
  await submitImportText(page, "https://pobb.in/abc123");
  await expect(page.getByText("URL is valid (pobb.in)")).toBeVisible();
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });

  await openTab(page, "Import");
  await page
    .getByLabel("To import a build, enter URL or code here:")
    .fill("https://example.com/abc");
  await expect(page.getByText("Invalid input")).toBeVisible();
  await expect(page.getByRole("button", { exact: true, name: "Import" })).toBeDisabled();
});

test("puts builds in folders, finds them, and deletes a folder after a question", async ({
  page,
}) => {
  await openLoadedBuild(page);
  await saveBuildAs(page, "Starter");
  const dialog = await openBuilds(page);
  await clickBuildsToolbar(dialog, "New Folder");
  const folderForm = dialog.getByRole("form", { name: "New Folder" });
  await folderForm.getByLabel("Enter folder name:").fill("Bosses");
  await folderForm.getByRole("button", { name: "Create" }).click();

  await savedBuildRow(dialog, "Starter").click();
  await clickBuildsToolbar(dialog, "Copy");
  const form = dialog.getByRole("form", { name: "Copy Build" });
  await form.getByLabel("Enter the new name for this build:").fill("Uber");
  await form.getByLabel("Folder").selectOption("Bosses");
  await form.getByRole("button", { name: "Save" }).click();
  await expect(form).toBeHidden();

  await savedBuildRow(dialog, "folder Bosses").dblclick();
  const rows = dialog.getByRole("listbox", { name: "Saved builds list" }).getByRole("option");
  await expect(rows).toHaveText(["UberLevel 90 Juggernaut"]);
  await dialog.getByRole("button", { exact: true, name: "Builds" }).click();
  await expect(rows).toHaveText([">> Bosses", "StarterLevel 90 Juggernaut"]);
  await dialog.getByLabel("Search").fill("class:jugg uber");
  await expect(rows).toHaveText([/^Bosses\/Uber/u]);
  await dialog.getByLabel("Search").fill("");
  await dialog.getByLabel("Sort builds").selectOption("level");

  await savedBuildRow(dialog, "folder Bosses").click();
  await clickBuildsToolbar(dialog, "Delete");
  const question = dialog.getByRole("group", { name: "Confirm Folder Delete" });
  await expect(question).toContainText("The folder is not empty.");
  await question.getByRole("button", { name: "Delete" }).click();
  await expect(rows).toHaveText([/^Starter/u]);
});

test("saves unsaved changes before a new build", async ({ page }) => {
  await openLoadedBuild(page);
  await makeDirtyViaBandit(page);
  await triggerNewBuild(page);
  const question = page.getByRole("dialog", { name: "Save changes" });
  await question.getByRole("button", { exact: true, name: "Save" }).click();
  const dialog = page.getByRole("dialog", { name: "Saved builds" });
  await dialog.getByLabel("Build name").fill("Kept");
  await dialog.getByRole("button", { exact: true, name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expectHeader(page, { className: "Marauder", level: 1 });

  const builds = await openBuilds(page);
  await openSavedBuild(builds, "Kept");
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });
  await openTab(page, "Configuration");
  await expect(page.getByRole("combobox", { name: "Bandit quest:" })).toHaveText("Help Oak");
});

test("switches to a loadout of sets with the same title", async ({ page }) => {
  await openLoadedBuild(page);
  await openTab(page, "Tree");
  await selectTreeSpec(page, "second");
  await renameActiveSet(page, "Tree Spec", "Set 2");
  await selectTreeSpec(page, "first");

  const loadouts = page.getByRole("combobox", { name: "Loadouts" });
  await expect(loadouts.locator("option:checked")).toHaveText("Default");
  await loadouts.selectOption({ label: "Set 2" });
  await expect(loadouts.locator("option:checked")).toHaveText("Set 2");
  await expect(treeSpecSelect(page)).toHaveText("Set 2");
});

/** Wide enough for the 3 fixed columns of the Items tab, so a drag between them needs no scroll. */
const DESKTOP_WIDTH = 1700;
const DESKTOP_HEIGHT = 900;

test("shares an item with another build", async ({ page }) => {
  await page.setViewportSize({ height: DESKTOP_HEIGHT, width: DESKTOP_WIDTH });
  await openLoadedBuild(page);
  await openTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  const shared = page.getByRole("region", { name: "Shared items" });
  await pool.getByRole("button", { exact: true, name: "Doom Bite, Steel Ring" }).dragTo(shared);
  await expect(shared.getByRole("button", { name: "Doom Bite, Steel Ring" })).toBeVisible();
  await triggerNewBuild(page);
  await expectHeader(page, { className: "Marauder", level: 1 });

  await shared.getByRole("button", { name: "Doom Bite, Steel Ring" }).dragTo(pool);
  await expect(
    page.getByRole("list", { name: "Pool items" }).getByText("Doom Bite, Steel Ring"),
  ).toBeVisible();
});

test("saves and loads the stat diff toggles and the Calcs mode of the build", async ({ page }) => {
  const hidden = page.getByText("Diffs hidden (Ctrl+D)");
  await openLoadedBuild(page);
  await openTab(page, "Tree");
  await page.keyboard.press("Control+d");
  await expect(hidden).toBeVisible();
  // The Items tab has its own toggle.
  await openTab(page, "Items");
  await expect(hidden).toBeHidden();
  await openTab(page, "Calcs");
  await page.getByLabel("Calculation Mode").selectOption("combat");
  await saveBuildAs(page, "Views");

  await triggerNewBuild(page);
  await expectHeader(page, { className: "Marauder", level: 1 });
  await openTab(page, "Tree");
  await expect(hidden).toBeHidden();

  const dialog = await openBuilds(page);
  await openSavedBuild(dialog, "Views");
  await openTab(page, "Tree");
  await expect(hidden).toBeVisible();
  await openTab(page, "Items");
  await expect(hidden).toBeHidden();
  await openTab(page, "Calcs");
  await expect(page.getByLabel("Calculation Mode")).toHaveValue("combat");

  // Like upstream's `modFlag`, a change of the Calcs mode makes the build unsaved.
  const buildName = page.locator(".build-name");
  await expect(buildName).toHaveAttribute("data-dirty", "false");
  await page.getByLabel("Calculation Mode").selectOption("buffed");
  await expect(buildName).toHaveAttribute("data-dirty", "true");
});
