// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Locator, Page } from "@playwright/test";
import {
  SAMPLE_POE2_XML,
  discardToNewBuild,
  expectHeader,
  isCanvasPainted,
  loadGameData,
  makeDirtyViaBandit,
  openLoadedBuild,
  openTab,
  saveBuildAs,
  submitImportText,
  switchGame,
} from "./support";
import { expect, test } from "@playwright/test";
import type { Tab } from "../src/workspace/props";

const WORKSPACE_TABS: readonly Tab[] = [
  "Import",
  "Tree",
  "Skills",
  "Items",
  "Calcs",
  "Config",
  "Notes",
  "Preview",
];

async function expectPreviewLoadout(panel: Locator): Promise<void> {
  const gear = panel.getByRole("region", { name: "Gear" });
  const ring = gear.getByRole("button", { name: "Doom Bite — Steel Ring" });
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

/** Opens the Loadout modal, selects the second set of each kind, and applies it. */
async function applySecondLoadout(page: Page): Promise<void> {
  await page.getByRole("button", { exact: true, name: "Loadout" }).click();
  const dialog = page.getByRole("dialog", { name: "Loadout" });
  await dialog.getByRole("combobox", { name: "Tree Spec" }).selectOption("2");
  await dialog.getByRole("combobox", { name: "Item Set" }).selectOption("2");
  await dialog.getByRole("combobox", { name: "Skill Set" }).selectOption("2");
  await dialog.getByRole("combobox", { name: "Config Set" }).selectOption("2");
  await dialog.getByRole("button", { name: "Apply Loadout" }).click();
  await expect(dialog.getByRole("button", { name: "Apply Loadout" })).toBeDisabled();
  await dialog.getByRole("button", { name: "Close" }).click();
}

test("shows the structural diff of a saved build in each section", async ({ page }) => {
  await openLoadedBuild(page);
  await saveBuildAs(page, "diff-base");
  await applySecondLoadout(page);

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

test("switches all sets in one undo step and applies a saved loadout preset", async ({ page }) => {
  await openLoadedBuild(page);
  await applySecondLoadout(page);

  await page.locator("header .build-name").click();
  await page.keyboard.press("Control+z");
  await expect(page.getByRole("button", { name: "Undo" })).toBeDisabled();
  await page.getByRole("button", { exact: true, name: "Loadout" }).click();
  const dialog = page.getByRole("dialog", { name: "Loadout" });
  await Promise.all(
    ["Tree Spec", "Item Set", "Skill Set", "Config Set"].map(async (label) =>
      expect(dialog.getByRole("combobox", { name: label })).toHaveValue("1"),
    ),
  );

  await dialog.getByRole("combobox", { name: "Item Set" }).selectOption("2");
  await dialog.getByRole("combobox", { name: "Skill Set" }).selectOption("2");
  await dialog.getByRole("textbox", { name: "Preset name" }).fill("Bossing");
  await dialog.getByRole("button", { name: "Save Preset" }).click();
  const applyPreset = dialog.getByRole("button", { name: "Apply preset Bossing" });
  await applyPreset.click();
  await expect(applyPreset).toBeDisabled();
  await expect(dialog.getByRole("combobox", { name: "Item Set" })).toHaveValue("2");
  await dialog.getByRole("button", { name: "Close" }).click();
  await expect(page.getByRole("button", { name: "Undo" })).toBeEnabled();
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
