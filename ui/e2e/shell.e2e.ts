// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";
import {
  SAMPLE_POE2_XML,
  WORKSPACE_TABS,
  discardToNewBuild,
  expectHeader,
  isCanvasPainted,
  loadGameData,
  makeDirtyViaBandit,
  openLoadedBuild,
  openTab,
  submitImportText,
  switchGame,
  triggerNewBuild,
} from "./support";
import {
  clickBuildsToolbar,
  openSavedBuild,
  saveBuildAs,
  savedBuildRow,
} from "./helpers/saved-builds";
import { expect, test } from "@playwright/test";

/** `clientHeight` is a whole number of pixels. */
const ROUNDING_PX = 1;

async function expectPreviewLoadout(panel: Locator): Promise<void> {
  const gear = panel.getByRole("region", { name: "Gear" });
  const ring = gear.getByRole("button", { name: "Doom Bite, Steel Ring" });
  await expect(ring).toBeVisible();
  await ring.hover();
  await expect(gear.getByRole("tooltip")).toContainText("+10 to Strength");

  const gems = panel.getByRole("region", { name: "Gems" });
  const mainGroup = gems.getByRole("article", { name: "Main" });
  await expect(mainGroup).toHaveAttribute("data-main", "true");
  await expect(mainGroup).toContainText("Cleave");
  await expect(mainGroup).toContainText("Melee Physical Damage");

  const treeSection = panel.getByRole("region", { name: "Passive Tree" });
  await expect(treeSection.getByRole("list", { name: "Notables" })).toContainText("notable 4");
  const canvas = treeSection.getByLabel("Passive tree");
  await expect(canvas).toBeVisible();
  await expect.poll(async () => isCanvasPainted(canvas)).toBe(true);
  await expect(panel.getByRole("region", { name: "Notes" })).toContainText("Demo build notes.");
}

async function expectBuildPreview(page: Page): Promise<void> {
  await openLoadedBuild(page);
  await openTab(page, "Preview");
  const panel = page.getByRole("region", { name: "Preview" });
  await expect(panel.getByRole("heading", { level: 1 })).toHaveText("Level 90 Juggernaut Cleave");
  await expect(panel.getByText("PoE 1")).toBeVisible();
  await expect(panel.getByText("3.30")).toBeVisible();
  await expect(panel.getByRole("region", { name: "Core" })).toContainText("4,210");
  await expect(panel.getByRole("region", { name: "Defence" })).toContainText("15,200");
  await expect(panel.getByRole("region", { name: "Offence" })).toContainText("125,430.5");
  const shareBox = panel.getByRole("textbox", { name: "Share code" });
  await expect(shareBox).toHaveAttribute("readonly", "");
  await expect(shareBox).not.toHaveValue("");
  const box = await shareBox.evaluate((node: HTMLTextAreaElement) => ({
    height: node.clientHeight,
    lines: node.rows * Number(getComputedStyle(node).lineHeight.replace("px", "")),
  }));
  // Whole lines only: no part of a next line shows below the last one.
  expect(Math.abs(box.height - box.lines)).toBeLessThan(ROUNDING_PX);
  await expect(panel.getByRole("button", { name: "Copy share code" })).toBeVisible();
  await expectPreviewLoadout(panel);
}

test("boots with mock shell, tabs, Browse picker, and build Preview", async ({ page }) => {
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
  await expectBuildPreview(page);
});

test("tracks dirty badge across Config edit and clears it on Save", async ({ page }) => {
  await openLoadedBuild(page);
  await expect(page.getByText("Unnamed build")).toBeVisible();
  await expect(page.getByText("Unsaved changes")).toBeHidden();

  await makeDirtyViaBandit(page, "Oak");

  await saveBuildAs(page, "e2e-build");
  await expect(page.getByText("Unsaved changes")).toBeHidden();
  await expect(page.locator(".build-name")).toHaveText("e2e-build");
});

test("guards New Build when dirty with Cancel and Don't Save", async ({ page }) => {
  await openLoadedBuild(page);
  await makeDirtyViaBandit(page, "Oak");

  await triggerNewBuild(page);
  const dialog = page.getByRole("dialog", { name: "Save changes" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toBeHidden();
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });

  await discardToNewBuild(page);
});

test("guards Import and Saved Build Load when dirty with Cancel and Discard", async ({ page }) => {
  await openLoadedBuild(page);
  await saveBuildAs(page, "saved-clean");
  await makeDirtyViaBandit(page, "Alira");

  await openTab(page, "Import");
  await page.getByLabel("Import mode").selectOption("new");
  await submitImportText(page, SAMPLE_POE2_XML);
  const discardDialog = page.getByRole("dialog", { name: "Save changes" });
  await expect(discardDialog).toBeVisible();
  await discardDialog.getByRole("button", { name: "Cancel" }).click();
  await expect(discardDialog).toBeHidden();
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });

  await page.getByRole("button", { name: "Builds" }).click();
  const buildsDialog = page.getByRole("dialog", { name: "Saved builds" });
  await openSavedBuild(buildsDialog, "saved-clean");
  await expect(discardDialog).toBeVisible();
  await discardDialog.getByRole("button", { name: "Don't Save" }).click();

  await expect(discardDialog).toBeHidden();
  await expect(page.getByText("Unsaved changes")).toBeHidden();
  await openTab(page, "Configuration");
  await expect(page.getByRole("combobox", { name: "Bandit quest:" })).toHaveText("Kill all");
});

test("supports Saved Builds CRUD across games", async ({ page }) => {
  await openLoadedBuild(page);
  await openTab(page, "Notes");
  await page.getByLabel("Build notes").fill("Saved PoE 1 notes");
  await saveBuildAs(page, "jugg-base");

  await switchGame(page, "PoE 2");
  await openTab(page, "Import");
  await loadGameData(page, "PoE 2");
  await submitImportText(page, SAMPLE_POE2_XML);
  await expectHeader(page, { ascendancy: "Stormweaver", className: "Sorceress", level: 90 });
  await saveBuildAs(page, "sorc-base");

  await page.getByRole("button", { name: "Builds" }).click();
  const dialog = page.getByRole("dialog", { name: "Saved builds" });
  await openSavedBuild(dialog, "jugg-base");
  await expect(page.getByRole("button", { exact: true, name: "PoE 1" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await openTab(page, "Notes");
  await expect(page.getByLabel("Build notes")).toHaveValue("Saved PoE 1 notes");

  await page.getByRole("button", { name: "Builds" }).click();
  await savedBuildRow(dialog, "sorc-base").click();
  await clickBuildsToolbar(dialog, "Delete");
  const question = dialog.getByRole("group", { name: "Confirm Delete" });
  await question.getByRole("button", { name: "Cancel" }).click();
  await expect(savedBuildRow(dialog, "sorc-base")).toBeVisible();
  await clickBuildsToolbar(dialog, "Delete");
  await question.getByRole("button", { name: "Delete" }).click();
  await expect(savedBuildRow(dialog, "sorc-base")).toBeHidden();
  await dialog.getByRole("button", { name: "Close" }).click();
});

/** Opens Manage Loadouts and creates a custom loadout copying the second set of each kind. */
async function createAndApplySecondLoadout(page: Page, name = "Second"): Promise<void> {
  await page.getByRole("combobox", { name: "Loadouts" }).selectOption({ label: "Manage" });
  const manage = page.getByRole("dialog", { name: "Manage Loadouts" });
  await manage.getByRole("button", { name: "New/Copy Custom" }).click();
  const custom = page.getByRole("dialog", { name: "Create Custom Loadout" });
  await custom.getByRole("textbox", { name: "Enter name for this loadout" }).fill(name);
  await custom.getByRole("combobox", { name: "Copy from Tree:" }).selectOption("2");
  await custom.getByRole("combobox", { name: "Copy from Skill Set:" }).selectOption("2");
  await custom.getByRole("combobox", { name: "Copy from Item Set:" }).selectOption("2");
  await custom.getByRole("combobox", { name: "Copy from Config Set:" }).selectOption("2");
  await custom.getByRole("button", { name: "Save" }).click();
  await manage.getByRole("button", { name: "Done" }).click();
}

test("switches loadouts in one undo step and manages loadouts", async ({ page }) => {
  await openLoadedBuild(page);
  await createAndApplySecondLoadout(page, "Bossing");

  const loadouts = page.getByRole("combobox", { name: "Loadouts" });
  await expect(loadouts.locator("option:checked")).toHaveText("Bossing");
  await loadouts.selectOption({ label: "Default" });
  await expect(loadouts.locator("option:checked")).toHaveText("Default");

  await page.locator("header .build-name").click();
  await page.keyboard.press("Control+z");
  await expect(loadouts.locator("option:checked")).toHaveText("Bossing");

  await loadouts.selectOption({ label: "Manage" });
  const manage = page.getByRole("dialog", { name: "Manage Loadouts" });
  await manage.getByRole("button", { name: /^Bossing /u }).click();
  await manage.getByRole("button", { name: "Rename" }).click();
  const rename = page.getByRole("dialog", { name: "Rename Loadout" });
  await rename.getByRole("textbox", { name: "Enter name for this loadout" }).fill("Ubers");
  await rename.getByRole("button", { name: "Save" }).click();
  await expect(manage.getByRole("button", { name: /^Ubers /u })).toBeVisible();
  await manage.getByRole("button", { name: "Done" }).click();
  await expect(loadouts.locator("option:checked")).toHaveText("Ubers");
});

test("handles Ctrl/Cmd+Z undo/redo, suppresses inside inputs, and toggles ? shortcuts modal", async ({
  page,
}) => {
  await openLoadedBuild(page);
  await openTab(page, "Notes");
  const notes = page.getByLabel("Build notes");
  const initialNotes = await notes.inputValue();

  await notes.fill("Edited for shortcut test");
  await expect(page.getByRole("button", { name: "Undo" })).toBeEnabled();

  // Inside the notes, Ctrl+Z and Ctrl+Y are the undo of the notes, as upstream, not of the build.
  await notes.press("Control+z");
  await expect(notes).toHaveValue(initialNotes);
  await notes.press("Control+y");
  await expect(notes).toHaveValue("Edited for shortcut test");

  // Outside inputs, Ctrl+Z undoes and Ctrl+Shift+Z redoes.
  await page.locator("header .build-name").click();
  await page.keyboard.press("Control+z");
  await expect(notes).toHaveValue(initialNotes);
  await expect(page.getByRole("button", { name: "Redo" })).toBeEnabled();

  await page.keyboard.press("Control+Shift+Z");
  await expect(notes).toHaveValue("Edited for shortcut test");
  await expect(page.getByRole("button", { name: "Redo" })).toBeDisabled();

  // Ctrl+Y also redoes.
  await page.keyboard.press("Control+z");
  await expect(notes).toHaveValue(initialNotes);
  await page.keyboard.press("Control+y");
  await expect(notes).toHaveValue("Edited for shortcut test");
  await expect(page.getByRole("button", { name: "Redo" })).toBeDisabled();

  // `?` toggles the About dialog and Escape closes it.
  await page.keyboard.press("?");
  const modal = page.getByRole("dialog", { name: "About" });
  await expect(modal).toBeVisible();
  await expect(modal).toContainText("Ctrl/Cmd+Z");
  await expect(modal).toContainText("Ctrl/Cmd+S");
  await page.keyboard.press("Escape");
  await expect(modal).toBeHidden();

  await openTab(page, "Import");
  await expect(page.getByLabel("To import a build, enter URL or code here:")).toBeVisible();
});
