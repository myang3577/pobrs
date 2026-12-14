// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  chooseConfigEntry,
  expectSidebarStat,
  makeDirtyViaBandit,
  openBuildOnTab,
  openLoadedBuild,
  openTab,
  saveBuildAs,
} from "./support";
import { expect, test } from "@playwright/test";
import { exerciseSetCrud } from "./set-support";

test("filters, sorts, and toggles Changed only in StatInspector", async ({ page }) => {
  await openLoadedBuild(page);
  await saveBuildAs(page, "calcs-base");
  await makeDirtyViaBandit(page, "Oak");
  await page.getByLabel("Compare against saved build").selectOption("calcs-base");

  await openTab(page, "Calcs");
  const inspector = page.getByRole("region", { name: "All Calculated Stats" });

  await inspector.getByLabel("Search stats").fill("overcap");
  await expect(inspector.getByText("FireResistOverCap")).toBeVisible();
  await expect(inspector.getByText("1 rows")).toBeVisible();

  await inspector.getByLabel("Search stats").fill("");
  await inspector.getByRole("button", { name: /^Name/u }).click();
  await inspector.getByRole("button", { name: /^Value/u }).click();

  const changedOnly = inspector.getByLabel("Changed only");
  await changedOnly.check();
  await expect(changedOnly).toBeChecked();
  await expect(inspector.getByRole("button", { name: "Life" })).toBeVisible();
  await expect(inspector.getByText("FireResistOverCap")).toBeHidden();
});

test("lists the buffs, combat buffs, and curses of the calculation mode", async ({ page }) => {
  await openBuildOnTab(page, "Calcs");
  const effects = page.getByLabel("Effects", { exact: true });
  await expect(effects).toContainText("Aura and Buff Skills:Blood Rage, Herald of Ash");
  await expect(effects).toContainText("Combat Buffs:3 Frenzy Charges, Onslaught");
  await expect(effects).toContainText("Curses and Debuffs:Vulnerability");

  // Upstream shows the curses in Effective DPS only, and no list without buffs.
  const mode = page.getByLabel("Calculation mode");
  await mode.selectOption("combat");
  await expect(effects).toContainText("Combat Buffs:");
  await expect(effects).not.toContainText("Curses and Debuffs:");
  await mode.selectOption("unbuffed");
  await expect(effects).not.toContainText("Aura and Buff Skills:");
});

test("opens expanded breakdowns and supports Sidebar click-to-breakdown navigation", async ({
  page,
}) => {
  await openBuildOnTab(page, "Skills");
  await page.getByLabel("Include Main in Full DPS").check();

  // Click a Sidebar stat to jump straight to Calcs and open its breakdown.
  const sidebar = page.getByRole("complementary", { name: "Build stats" });
  await sidebar.getByRole("button", { name: "Effective Hit Pool" }).click();

  await expect(page.getByRole("tab", { name: "Calcs" })).toHaveAttribute("aria-selected", "true");
  const breakdown = page.getByRole("region", { name: "Stat Breakdown" });
  await expect(breakdown).toBeVisible();
  await expect(breakdown).toContainText("Total EHP");

  const damageTaken = page.getByRole("region", { name: "Damage Taken" });
  await damageTaken.getByRole("button", { name: /^Physical Max Hit/u }).click();
  await expect(breakdown).toContainText("Physical Max Hit");

  const inspector = page.getByRole("region", { name: "All Calculated Stats" });
  await inspector.getByRole("button", { name: "FullDPS" }).click();
  await expect(breakdown).toContainText("FullDPS");
});

test("shows the table of gear slots in the breakdown of Armour", async ({ page }) => {
  await openBuildOnTab(page, "Calcs");
  const defences = page.getByRole("region", { name: "Other Defences" });
  await defences.getByRole("button", { name: /^Armour/u }).click();

  const breakdown = page.getByRole("region", { name: "Stat Breakdown" });
  await expect(breakdown.getByText("Breakdown of Armour from gear:")).toBeVisible();
  const table = breakdown.getByRole("table").filter({ hasText: "Demo Plate" });
  await expect(table.getByRole("columnheader", { name: "Source" })).toBeVisible();
  await expect(table.getByRole("cell", { name: "Body Armour" })).toBeVisible();
  await expect(table.getByRole("cell", { name: "Demo Plate" })).toBeVisible();
});

test("shows upstream's breakdown lines and modifiers of a Calcs cell", async ({ page }) => {
  await openBuildOnTab(page, "Calcs");
  const life = page.getByRole("region", { name: "Life" });
  await life.getByRole("button", { name: /^Total/u }).click();

  const breakdown = page.getByRole("region", { name: "Stat Breakdown" });
  await expect(breakdown.getByRole("heading", { name: "Total" })).toBeVisible();
  await expect(breakdown.getByText("(base)")).toBeVisible();
  await expect(breakdown.getByText("(increased/reduced)")).toBeVisible();
  await expect(breakdown.getByRole("heading", { name: "Modifiers" })).toBeVisible();

  await breakdown.getByRole("button", { name: "Close stat breakdown" }).click();
  await expect(breakdown).toBeHidden();
});

test("collapses sections and selects the calculation mode", async ({ page }) => {
  await openBuildOnTab(page, "Calcs");
  const section = page.getByRole("region", { name: "Skill Hit Damage" });
  await expect(section.getByRole("row", { name: /^Skill DPS/u })).toBeVisible();
  await section.getByText("Skill Hit Damage").click();
  await expect(section.getByRole("row", { name: /^Skill DPS/u })).toBeHidden();

  const mode = page.getByLabel("Calculation mode");
  await mode.selectOption("In Combat");
  await expect(mode).toHaveValue("combat");
  await expect(section).toBeVisible();
});

test("shows Full DPS per-skill table, and a Calcs skill change makes the build unsaved", async ({
  page,
}) => {
  await openBuildOnTab(page, "Skills");
  await page.getByLabel("Include Main in Full DPS").check();
  await page.getByLabel("New group label").fill("Secondary");
  await page.getByRole("button", { name: "+ Add Skill Group" }).click();
  await page.getByLabel("Gem name for Secondary").fill("Arc");
  await page.getByRole("button", { name: "+ Add Gem" }).last().click();
  await page.getByLabel("Gem name for Secondary").fill("Fireball");
  await page.getByRole("button", { name: "+ Add Gem" }).last().click();
  await page.getByLabel("Include Secondary in Full DPS").check();

  await saveBuildAs(page, "full-dps-clean");
  await expect(page.getByText("Unsaved changes")).toBeHidden();

  await openTab(page, "Calcs");
  const fullDpsTable = page.getByRole("table", { name: "Full DPS Skills" });
  await expect(fullDpsTable).toBeVisible();
  await expect(fullDpsTable).toContainText("1: Main");
  await expect(fullDpsTable).toContainText("2: Secondary");
  await expect(fullDpsTable).toContainText("Cleave");
  await expect(fullDpsTable).toContainText("Arc");

  // Like upstream's `modFlag`, the build is unsaved while the Calcs skill differs from the file.
  const skillPicker = page.getByLabel("Calcs skill group");
  await expect(skillPicker).toHaveValue("main");
  await skillPicker.selectOption("1");
  await expect(page.getByLabel("Calcs active skill")).toBeVisible();
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  await skillPicker.selectOption("main");
  await expect(page.getByText("Unsaved changes")).toBeHidden();
});

test("edits Config Enemy Preset, Pantheon, and Combat Toggles", async ({ page }) => {
  await openBuildOnTab(page, "Configuration");

  const bossTier = page.getByRole("combobox", { name: "Is the enemy a Boss?" });
  await expect(bossTier).toHaveText("Guardian/Pinnacle Boss");
  await chooseConfigEntry(page, "Is the enemy a Boss?", "Uber Pinnacle Boss");
  await expect(bossTier).toHaveText("Uber Pinnacle Boss");

  const enemyLevel = page.getByLabel("Enemy Level:");
  await enemyLevel.fill("85");
  await enemyLevel.press("Enter");
  await expect(enemyLevel).toHaveValue("85");

  await chooseConfigEntry(page, "Bandit quest:", "Help Alira");
  await chooseConfigEntry(page, "Major God:", "Soul of the Brine King");
  await chooseConfigEntry(page, "Minor God:", "Soul of Abberath");
  await expectSidebarStat(page, "Fire Resistance", "90%");

  const powerCharges = page.getByLabel("Do you use Power Charges?");
  await expect(powerCharges).toBeChecked();
  await powerCharges.uncheck();
  await expect(powerCharges).not.toBeChecked();

  const frenzyCharges = page.getByLabel("Do you use Frenzy Charges?");
  await frenzyCharges.check();
  await expect(frenzyCharges).toBeChecked();

  await page.getByLabel("Do you have Onslaught?").check();
  const rage = page.getByLabel("Rage:");
  await rage.fill("25");
  await rage.press("Enter");
  await expect(rage).toHaveValue("25");
});

test("searches the Configuration tab and shows all configurations", async ({ page }) => {
  await openBuildOnTab(page, "Configuration");
  const brine = page.getByLabel("Do you use Brine Charges?");
  await expect(brine).toBeHidden();
  await page.getByRole("button", { name: "Show All Configurations" }).click();
  await expect(brine).toBeVisible();

  await page.keyboard.press("Control+f");
  await expect(page.getByLabel("Search", { exact: true })).toBeFocused();
  await page.keyboard.type("brine");
  const power = page.getByLabel("Do you use Power Charges?");
  await expect(power).toBeHidden();
  await page.getByRole("button", { name: "Clear search" }).click();
  await expect(power).toBeVisible();
});

test("manages multi-block Custom Modifiers with Mod Browser, rename, toggle, and delete", async ({
  page,
}) => {
  await openBuildOnTab(page, "Configuration");

  await page.getByLabel("Group 1 title").fill("Core Buffs");
  await page.getByRole("button", { exact: true, name: "Add Mod" }).click();
  const browser = page.getByRole("dialog", { name: "Mod Browser" });
  await browser.getByLabel("Search:").fill("maximum life");
  await browser.getByRole("option", { name: "+50 to maximum Life" }).click();
  await browser.getByRole("button", { name: "Add" }).click();
  await expect(browser).toBeHidden();
  await expectSidebarStat(page, "Total Life", "4,260");

  await page.getByRole("button", { name: "Add Mod Group" }).click();
  const secondBlock = page.getByTestId("custom-mod-block-1");
  await secondBlock.getByLabel("Group 2 title").fill("Optional Buffs");
  await secondBlock.getByLabel("Optional Buffs modifiers").fill("+100 to maximum Life");
  await expectSidebarStat(page, "Total Life", "4,360");

  // Disable the second block to confirm only the first block contributes.
  await secondBlock.getByRole("checkbox", { name: "Enable Optional Buffs" }).uncheck();
  await expectSidebarStat(page, "Total Life", "4,260");

  // Re-enable, then delete the second block.
  await secondBlock.getByRole("checkbox", { name: "Enable Optional Buffs" }).check();
  await expectSidebarStat(page, "Total Life", "4,360");
  await secondBlock.getByRole("button", { name: "Delete Optional Buffs" }).click();
  await expectSidebarStat(page, "Total Life", "4,260");
});

test("manages Config Set CRUD with independent per-set config values", async ({ page }) => {
  await openBuildOnTab(page, "Configuration");

  const sets = page.getByRole("combobox", { name: "Config set:" });
  await sets.selectOption("2");
  const enemyLevel = page.getByLabel("Enemy Level:");
  await expect(enemyLevel).toHaveValue("");

  await enemyLevel.fill("92");
  await enemyLevel.press("Enter");
  await expect(enemyLevel).toHaveValue("92");

  await sets.selectOption("1");
  await expect(enemyLevel).toHaveValue("84");
  await sets.selectOption("2");
  await expect(enemyLevel).toHaveValue("92");

  await exerciseSetCrud(page, "Config Set", {
    expectSet2: async () => {
      await expect(enemyLevel).toHaveValue("92");
    },
    renameTo: "Uber Boss",
  });
});
