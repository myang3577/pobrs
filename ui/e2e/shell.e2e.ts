// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  SAMPLE_POE2_XML,
  WORKSPACE_TABS,
  discardToNewBuild,
  expectHeader,
  loadGameData,
  makeDirtyViaBandit,
  openLoadedBuild,
  openTab,
  saveBuildAs,
  submitImportText,
  switchGame,
} from "./support";
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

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

  await makeDirtyViaBandit(page, "Oak");

  await saveBuildAs(page, "e2e-build");
  await expect(page.getByText("Unsaved changes")).toBeHidden();
  await expect(page.locator(".build-name")).toHaveText("e2e-build");
});

test("guards New Build when dirty with Cancel and Don't Save", async ({ page }) => {
  await openLoadedBuild(page);
  await makeDirtyViaBandit(page, "Oak");

  await page.getByRole("button", { name: "New Build" }).click();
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
  await buildsDialog.getByRole("button", { name: "Load saved-clean" }).click();
  await expect(discardDialog).toBeVisible();
  await discardDialog.getByRole("button", { name: "Don't Save" }).click();

  await expect(discardDialog).toBeHidden();
  await expect(page.getByText("Unsaved changes")).toBeHidden();
  await openTab(page, "Config");
  await expect(page.getByLabel("Bandit quest:")).toHaveValue("None");
});

test("supports Saved Builds CRUD and rejects cross-game comparison", async ({ page }) => {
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

  const picker = page.getByLabel("Compare against saved build");
  await picker.selectOption("jugg-base");
  await expect(page.getByRole("alert")).toContainText(
    "jugg-base is a PoE 1 build. Switch game to compare.",
  );

  await page.getByRole("button", { name: "Builds" }).click();
  const dialog = page.getByRole("dialog", { name: "Saved builds" });
  await dialog.getByRole("button", { name: "Load jugg-base" }).click();
  await expect(page.getByRole("button", { exact: true, name: "PoE 1" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await openTab(page, "Notes");
  await expect(page.getByLabel("Build notes")).toHaveValue("Saved PoE 1 notes");

  await page.getByRole("button", { name: "Builds" }).click();
  await dialog.getByRole("button", { exact: true, name: "Delete sorc-base" }).click();
  await dialog.getByRole("button", { name: "Cancel delete sorc-base" }).click();
  await expect(dialog.getByText("sorc-base")).toBeVisible();
  await dialog.getByRole("button", { exact: true, name: "Delete sorc-base" }).click();
  await dialog.getByRole("button", { name: "Confirm delete sorc-base" }).click();
  await expect(dialog.getByText("sorc-base")).toBeHidden();
  await dialog.getByRole("button", { name: "Close" }).click();
});

test("compares against a saved build and shows stat deltas", async ({ page }) => {
  await openLoadedBuild(page);
  await saveBuildAs(page, "e2e-build");
  await makeDirtyViaBandit(page, "Oak");

  const picker = page.getByLabel("Compare against saved build");
  await picker.selectOption("e2e-build");

  await expect(page.getByText("Comparing vs Saved: e2e-build")).toBeVisible();
  const sidebar = page.getByRole("complementary", { name: "Build stats" });
  await expect(sidebar.getByText("+40 (+1%)")).toBeVisible();
  await expect(page.getByText("Unsaved changes")).toBeVisible();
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

test("shows the structural diff of a saved build in each section", async ({ page }) => {
  await openLoadedBuild(page);
  await saveBuildAs(page, "diff-base");
  await createAndApplySecondLoadout(page);

  await page.getByLabel("Compare against saved build").selectOption("diff-base");
  await page.getByRole("button", { name: "View diff" }).click();
  const dialog = page.getByRole("dialog", { name: "Compare with diff-base" });
  const panel = dialog.getByRole("tabpanel");
  await expect(dialog.getByRole("table", { name: "Stat differences" })).toBeVisible();

  await dialog.getByRole("tab", { name: /^Tree/u }).click();
  await expect(panel).toContainText("+3 added: 2, 3, 4");
  await dialog.getByRole("tab", { name: /^Items/u }).click();
  await expect(panel.getByRole("row", { name: /Ring 1 Added/u })).toBeVisible();
  await dialog.getByRole("tab", { name: /^Skills/u }).click();
  await expect(panel.getByRole("list", { name: "Skill differences" })).toContainText("Added");
  await dialog.getByRole("tab", { name: /^Config/u }).click();
  await expect(panel.getByRole("table", { name: "Config differences" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
});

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

  // Inside a textarea, Ctrl+Z must not trigger build undo.
  await notes.focus();
  await page.keyboard.press("Control+z");
  await expect(page.getByRole("button", { name: "Undo" })).toBeEnabled();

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

  // `?` toggles the keyboard shortcuts dialog and Escape closes it.
  await page.keyboard.press("?");
  const modal = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(modal).toBeVisible();
  await expect(modal).toContainText("Ctrl/Cmd+Z");
  await expect(modal).toContainText("Ctrl/Cmd+S");
  await page.keyboard.press("Escape");
  await expect(modal).toBeHidden();

  await openTab(page, "Import");
  await expect(page.getByLabel("Build share code, link, or XML")).toBeVisible();
});
