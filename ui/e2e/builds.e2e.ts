// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";
import {
  discardToNewBuild,
  expectHeader,
  makeDirtyViaBandit,
  openLoadedBuild,
  openTab,
  saveBuildAs,
  submitImportText,
} from "./support";
import { expect, test } from "@playwright/test";
import { renameActiveSet, selectTreeSpec, treeSpecSelect } from "./set-support";

async function openBuilds(page: Page): Promise<Locator> {
  await page.getByRole("button", { name: "Builds" }).click();
  return page.getByRole("dialog", { name: "Saved builds" });
}

test("imports a build from a link only after the user confirms the download", async ({ page }) => {
  await page.goto("/");
  await submitImportText(page, "https://pobb.in/abc123");
  const dialog = page.getByRole("dialog", { name: "Import from pobb.in" });
  await expect(dialog).toContainText("https://pobb.in/pob/abc123");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expectHeader(page, { className: "Marauder", level: 1 });

  await page.getByRole("button", { exact: true, name: "Import" }).click();
  await dialog.getByRole("button", { name: "Download" }).click();
  await expect(dialog).toBeHidden();
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });

  await submitImportText(page, "https://example.com/abc");
  await expect(page.getByRole("alert")).toContainText("supported site");
});

test("puts builds in folders, finds them, and deletes a folder after a question", async ({
  page,
}) => {
  await openLoadedBuild(page);
  await saveBuildAs(page, "Starter");
  const dialog = await openBuilds(page);
  await dialog.getByLabel("New folder name").fill("Bosses");
  await dialog.getByRole("button", { name: "Create folder" }).click();

  await dialog.getByRole("button", { name: "Copy Starter" }).click();
  const form = dialog.getByRole("form", { name: "Copy Starter" });
  await form.getByLabel("New name").fill("Uber");
  await form.getByLabel("Folder").selectOption("Bosses");
  await form.getByRole("button", { name: "Copy" }).click();
  await expect(form).toBeHidden();

  await dialog.getByRole("button", { name: "Open folder Bosses" }).click();
  await expect(dialog.getByRole("listitem")).toHaveText(/^UberLevel 90 Juggernaut/u);
  await dialog.getByRole("button", { name: "All builds" }).click();
  await dialog.getByLabel("Search builds").fill("class:jugg uber");
  await expect(dialog.getByRole("listitem")).toHaveText(/^Bosses\/Uber/u);
  await dialog.getByLabel("Search builds").fill("");
  await dialog.getByLabel("Sort builds").selectOption("level");

  await dialog.getByRole("button", { name: "Delete folder Bosses" }).click();
  await expect(dialog).toContainText("and all builds in it");
  await dialog.getByRole("button", { name: "Confirm delete folder Bosses" }).click();
  await expect(dialog.getByRole("listitem")).toHaveText(/^Starter/u);
});

test("saves unsaved changes before a new build", async ({ page }) => {
  await openLoadedBuild(page);
  await makeDirtyViaBandit(page);
  await page.getByRole("button", { name: "New Build" }).click();
  const question = page.getByRole("dialog", { name: "Save changes" });
  await question.getByRole("button", { exact: true, name: "Save" }).click();
  const dialog = page.getByRole("dialog", { name: "Saved builds" });
  await dialog.getByLabel("Build name").fill("Kept");
  await dialog.getByRole("button", { exact: true, name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expectHeader(page, { className: "Marauder", level: 1 });

  const builds = await openBuilds(page);
  await builds.getByRole("button", { name: "Load Kept" }).click();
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

  await page.getByRole("button", { name: "Loadout" }).click();
  const dialog = page.getByRole("dialog", { name: "Loadout" });
  await expect(dialog.getByRole("button", { name: "Switch to loadout Default" })).toBeDisabled();
  await dialog.getByRole("button", { name: "Switch to loadout Set 2" }).click();
  await expect(dialog.getByLabel("Item Set")).toHaveValue("2");
  await dialog.getByRole("button", { name: "Close" }).click();
  await expect(treeSpecSelect(page)).toHaveText("Set 2");
});

test("shares an item with another build", async ({ page }) => {
  await openLoadedBuild(page);
  await openTab(page, "Items");
  await page.getByLabel("Pool item text").fill("Rarity: RARE\nDoom Bite\nSteel Ring");
  await page.getByRole("button", { name: "Add to pool" }).click();
  await page.getByRole("button", { name: "Share Doom Bite — Steel Ring with all builds" }).click();
  await discardToNewBuild(page);

  const shared = page.getByRole("region", { name: "Shared items" });
  await shared.getByRole("button", { name: "Add Doom Bite — Steel Ring to the build" }).click();
  await expect(
    page.getByRole("list", { name: "Pool items" }).getByText("Doom Bite — Steel Ring"),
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

  await page.getByRole("button", { name: "New Build" }).click();
  await expectHeader(page, { className: "Marauder", level: 1 });
  await openTab(page, "Tree");
  await expect(hidden).toBeHidden();

  const dialog = await openBuilds(page);
  await dialog.getByRole("button", { name: "Load Views" }).click();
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
