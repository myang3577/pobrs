// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";
import { expect, test } from "@playwright/test";
import {
  expectHeader,
  makeDirtyViaBandit,
  openLoadedBuild,
  openTab,
  submitImportText,
} from "./support";
import { saveBuildAs } from "./helpers/saved-builds";

const OTHER_XML = '<PathOfBuilding><Build level="42" className="Marauder"/></PathOfBuilding>';

async function openBuilds(page: Page): Promise<Locator> {
  await page.getByRole("button", { name: "Builds" }).click();
  return page.getByRole("dialog", { name: "Saved builds" });
}

/** Presses Ctrl and a digit, and waits until the tab of the digit is selected. */
async function pressForTab(page: Page, digit: string, tab: string): Promise<void> {
  await page.keyboard.press(`Control+Digit${digit}`);
  await expect(page.getByRole("tab", { name: tab })).toHaveAttribute("aria-selected", "true");
}

function row(dialog: Locator, name: string): Locator {
  return dialog.getByRole("option", { exact: true, name });
}

test("opens the tabs, the import box, and the help with the keys of upstream", async ({ page }) => {
  await openLoadedBuild(page);
  await pressForTab(page, "1", "Tree");
  await pressForTab(page, "2", "Skills");
  await pressForTab(page, "3", "Items");
  await pressForTab(page, "4", "Calcs");
  await pressForTab(page, "5", "Configuration");
  await pressForTab(page, "6", "Notes");

  await page.keyboard.press("Control+i");
  await expect(page.getByRole("tab", { name: "Import" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByLabel("To import a build, enter URL or code here:")).toBeFocused();

  await page.keyboard.press("F1");
  const help = page.getByRole("dialog", { name: "About" });
  await expect(help).toContainText("Ctrl/Cmd+1 to 7");
  await expect(help).toContainText("Ctrl+W");
  await page.keyboard.press("F1");
  await expect(help).toBeHidden();
});

test("closes the build with Ctrl+W after the question about unsaved changes", async ({ page }) => {
  await openLoadedBuild(page);
  await makeDirtyViaBandit(page, "Oak");
  await page.keyboard.press("Control+w");
  const question = page.getByRole("dialog", { name: "Save changes" });
  await question.getByRole("button", { name: "Don't Save" }).click();
  await expect(page.getByRole("dialog", { name: "Saved builds" })).toBeVisible();
  await expect(page.locator(".build-name")).toHaveText("Unnamed build");
});

test("imports to this build, to a new build, or as comparison", async ({ page }) => {
  await openLoadedBuild(page);
  await saveBuildAs(page, "Main");
  await openTab(page, "Import");
  const mode = page.getByLabel("Import mode");
  await expect(mode).toHaveValue("active");

  await submitImportText(page, OTHER_XML);
  const warning = page.getByRole("dialog", { name: "Build Import" });
  await expect(warning).toContainText("will erase ALL existing data for this build");
  await warning.getByRole("button", { name: "Import" }).click();
  await expect(page.locator(".build-name")).toHaveText("Main");
  await expect(page.getByText("Unsaved changes")).toBeVisible();

  // As upstream, the import opened the Tree tab.
  await expect(page.getByRole("tab", { name: "Tree" })).toHaveAttribute("aria-selected", "true");
  await openTab(page, "Import");
  await mode.selectOption("comparison");
  await submitImportText(page, OTHER_XML);
  await expect(page.getByLabel("Compare with")).toHaveValue("0");
  await expect(page.getByLabel("Compare with").locator("option")).toHaveText([
    "Imported comparison",
  ]);
  await expect(page.locator(".build-name")).toHaveText("Main");

  await openTab(page, "Import");
  await mode.selectOption("new");
  await submitImportText(page, OTHER_XML);
  await page
    .getByRole("dialog", { name: "Save changes" })
    .getByRole("button", { name: "Don't Save" })
    .click();
  await expect(page.locator(".build-name")).toHaveText("Unnamed build");
});

test("imports the build of a pob: link that opened the app", async ({ page }) => {
  await page.goto("/?open=pob://pobbin/abc123");
  const dialog = page.getByRole("dialog", { name: "Import from pobb.in" });
  await expect(dialog).toContainText("https://pobb.in/pob/abc123");
  await dialog.getByRole("button", { name: "Download" }).click();
  await expect(dialog).toBeHidden();
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });
});

test("moves saved builds with cut and paste, and with drag and drop", async ({ page }) => {
  await openLoadedBuild(page);
  await saveBuildAs(page, "Starter");
  const dialog = await openBuilds(page);
  await dialog.getByRole("button", { exact: true, name: "New Folder" }).click();
  await dialog.getByLabel("Enter folder name:").fill("Acts");
  await dialog.getByRole("button", { name: "Create" }).click();

  await row(dialog, "Starter").dragTo(row(dialog, "folder Acts"));
  await row(dialog, "folder Acts").dblclick();
  const moved = row(dialog, "Acts/Starter");
  await expect(moved).toBeVisible();

  await moved.press("Control+x");
  await expect(moved).toHaveAttribute("data-cut", "true");
  await dialog.getByRole("button", { exact: true, name: "Builds" }).click();
  await page.keyboard.press("Control+v");
  await expect(row(dialog, "Starter")).toBeVisible();

  await row(dialog, "Starter").press("F2");
  await expect(dialog.getByRole("form", { name: "Rename Build" })).toBeVisible();
});

test("zooms the notes with Ctrl and +, -, and 0", async ({ page }) => {
  await openLoadedBuild(page);
  await openTab(page, "Notes");
  const notes = page.getByLabel("Build notes");
  const text = notes.locator("..");
  await expect(text).toHaveCSS("font-size", "16px");
  await notes.press("Control+=");
  await notes.press("Control+=");
  await expect(text).toHaveCSS("font-size", "18px");
  await notes.press("Control+-");
  await expect(text).toHaveCSS("font-size", "17px");
  await notes.press("Control+0");
  await expect(text).toHaveCSS("font-size", "16px");
});
