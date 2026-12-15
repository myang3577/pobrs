// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { chooseConfigEntry, expectSidebarStat, openBuildOnTab, openTab } from "../support";
import { expect, test } from "@playwright/test";
import { exerciseSetCrud } from "../helpers/set-support";
import { saveBuildAs } from "../helpers/saved-builds";

const NONE = 0;

test("highlights labels with Calcs Search and pops out a section overlay across tabs", async ({
  page,
}) => {
  await openBuildOnTab(page, "Calcs");

  const search = page.getByLabel("Search");
  await search.fill("skill.*dps");
  await expect(page.locator('[data-search-match="true"]')).toContainText(["Skill DPS:"]);

  await page.locator(".calcs-search").hover();
  await page.getByRole("button", { name: "Clear search" }).click();
  await expect(search).toHaveValue("");
  await expect(page.locator('[data-search-match="true"]')).toHaveCount(NONE);

  // Pop out the Life section and confirm the floating overlay stays open on another tab.
  await page.getByRole("button", { name: "Pop out Life" }).click();
  const overlay = page.getByRole("dialog", { name: "Life overlay" });
  await expect(overlay).toBeVisible();
  await openTab(page, "Items");
  await expect(overlay).toBeVisible();
  await overlay.getByRole("button", { name: "Close Life overlay" }).click();
  await expect(overlay).toBeHidden();
});

test("lists the buffs, combat buffs, and curses of the calculation mode", async ({ page }) => {
  await openBuildOnTab(page, "Calcs");
  const details = page.getByRole("region", { name: "View Skill Details" });
  await expect(details).toContainText("Aura and Buff Skills:Blood Rage, Herald of Ash");
  await expect(details).toContainText("Combat Buffs:3 Frenzy Charges, Onslaught");
  await expect(details).toContainText("Curses and Debuffs:Vulnerability");

  // Upstream shows the curses in Effective DPS only, and no list without buffs.
  const mode = page.getByLabel("Calculation Mode");
  await mode.selectOption("combat");
  await expect(details).toContainText("Combat Buffs:");
  await expect(details).not.toContainText("Curses and Debuffs:");
  await mode.selectOption("unbuffed");
  await expect(details).not.toContainText("Aura and Buff Skills:");
});

test("pins a sidebar breakdown in place and opens expanded breakdowns in Calcs", async ({
  page,
}) => {
  await openBuildOnTab(page, "Skills");
  await page.getByLabel("Include Main in Full DPS").check();

  // A click on a sidebar stat pins its breakdown beside the sidebar, on the same tab.
  const sidebar = page.getByRole("complementary", { name: "Build stats" });
  await sidebar.locator('.stat-row[data-stat="TotalEHP"]').getByRole("button").click();
  const pinned = page.getByRole("region", { name: "Effective Hit Pool breakdown" });
  await expect(pinned).toHaveAttribute("data-pinned", "true");
  await expect(page.getByRole("tab", { name: "Skills" })).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Escape");
  await expect(pinned).toBeHidden();

  await openTab(page, "Calcs");
  const breakdown = page.getByRole("region", { name: "Stat Breakdown" });

  const damageTaken = page.getByRole("region", { name: "Damage Taken" });
  await damageTaken.getByRole("button", { name: /^Physical Max Hit/u }).click();
  await expect(breakdown).toBeVisible();
  await expect(breakdown).toHaveAttribute("data-pinned", "true");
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
  await expect(breakdown).toBeVisible();
  await expect(breakdown.getByText("(base)")).toBeVisible();
  await expect(breakdown.getByText("(increased/reduced)")).toBeVisible();
  await expect(breakdown.getByRole("columnheader", { name: "Value" })).toBeVisible();

  // Clicking outside dismisses the pinned breakdown popup.
  await page.getByLabel("Search").click();
  await expect(breakdown).toBeHidden();
});

test("collapses sections and selects the calculation mode", async ({ page }) => {
  await openBuildOnTab(page, "Calcs");
  const section = page.getByRole("region", { name: "Skill Hit Damage" });
  await expect(section.getByRole("row", { name: /^Skill DPS/u })).toBeVisible();
  await section.getByRole("button", { name: "Collapse Skill Hit Damage" }).click();
  await expect(section.getByRole("row", { name: /^Skill DPS/u })).toBeHidden();

  const mode = page.getByLabel("Calculation Mode");
  await mode.selectOption("In Combat");
  await expect(mode).toHaveValue("combat");
  await expect(section).toBeVisible();
});

test("tracks Calcs skill selection in unsaved build state", async ({ page }) => {
  await openBuildOnTab(page, "Skills");
  await page.getByLabel("Include Main in Full DPS").check();
  await page.getByRole("button", { exact: true, name: "New" }).click();
  const labelInput = page.getByLabel("Label of <No active skills>");
  await labelInput.fill("Secondary");
  await labelInput.press("Enter");
  const newGem = page.getByRole("combobox", { name: "Gem name for Secondary" });
  await newGem.fill("Arc");
  await newGem.press("Enter");
  await expect(page.getByRole("combobox", { name: "Gem name of Arc" })).toBeVisible();
  await newGem.fill("Fireball");
  await newGem.press("Enter");
  await expect(page.getByRole("combobox", { name: "Gem name of Fireball" })).toBeVisible();
  await page.getByLabel("Include Secondary in Full DPS").check();

  await saveBuildAs(page, "calcs-skill-clean");
  await expect(page.getByText("Unsaved changes")).toBeHidden();

  await openTab(page, "Calcs");
  await expect(page.getByRole("table", { name: "Full DPS Skills" })).toHaveCount(NONE);

  // Like upstream's `modFlag`, the build is unsaved while the Calcs skill differs from the file.
  const skillPicker = page.getByLabel("Socket Group");
  await expect(skillPicker).toHaveValue("0");
  await skillPicker.selectOption("1");
  await expect(page.getByLabel("Active Skill", { exact: true })).toBeVisible();
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  await skillPicker.selectOption("0");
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
