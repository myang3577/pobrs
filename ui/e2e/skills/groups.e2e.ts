// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { equipCustomItem, escapeRegExp, openBuildOnTab, openTab, readText } from "../support";
import { expect, test } from "@playwright/test";
import { exerciseSetCrud } from "../helpers/set-support";

test("adds and removes a skill group with custom label and slot", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  await page.getByRole("button", { exact: true, name: "New" }).click();
  const labelInput = page.getByLabel("Label of <No active skills>");
  await labelInput.fill("Auras");
  await labelInput.press("Enter");
  await page.getByLabel("Socketed in of Auras").selectOption("Gloves");

  await expect(page.getByLabel("Enable skill group Auras")).toBeChecked();
  await expect(page.getByLabel("Socketed in of Auras")).toHaveValue("Gloves");
  await expect(page.getByRole("button", { name: "Optimise sockets of Auras" })).toBeHidden();

  await page.getByRole("button", { exact: true, name: "Delete" }).click();
  await expect(page.getByLabel("Enable skill group Auras")).toBeHidden();
});

test("optimises the equipped item's sockets and can undo the edit", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  await equipCustomItem(page, "Helmet", "Rarity: NORMAL\nIron Crown\nSockets: B B A");
  await openTab(page, "Skills");
  await page.getByLabel("Socketed in of Main").selectOption("Helmet");
  const optimise = page.getByRole("button", { name: "Optimise sockets of Main" });
  await optimise.click();
  // Each gem is now in a socket of its color, so the button turns off.
  await expect(optimise).toBeDisabled();

  await openTab(page, "Items");
  await page.getByRole("button", { name: "Helmet: Iron Crown" }).click();
  const text = page.getByLabel("Item text", { exact: true });
  await expect(text).toContainText("Sockets: R-R A");
  await page.getByRole("button", { exact: true, name: "Undo" }).click();
  await expect(text).toContainText("Sockets: B B A");
  await openTab(page, "Skills");
  await expect(optimise).toBeEnabled();
});

test("shows active and inactive gems in the group tooltip", async ({ page }) => {
  await openBuildOnTab(page, "Skills");
  const list = page.getByRole("listbox", { name: "Socket Groups:" });
  await list.getByRole("option", { name: /^Main /u }).hover();
  const tooltip = page.getByRole("tooltip");
  await expect(tooltip).toContainText("Cleave");
  await expect(tooltip).toContainText("Inactive Gems:");
  await expect(tooltip).toContainText("Melee Physical Damage 20/0 (Disabled)");
});

test("browses, filters, and adds a gem to the skill group", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  await page.getByRole("checkbox", { name: "Sort gems by DPS:" }).uncheck();
  await page.getByRole("button", { name: "Browse gems for Main" }).click();
  await page.getByLabel("Gem kind for Main").selectOption("active");
  await page.getByLabel("Gem color for Main").selectOption("dex");
  await page.getByLabel("Search gems for Main").fill("Spectral");

  const list = page.getByRole("list", { name: "Gems for Main" });
  await expect(list.getByRole("button", { name: /Spectral Throw/u })).toBeVisible();
  await list.getByRole("button", { name: /Spectral Throw/u }).click();

  await expect(page.getByLabel("Gem name for Main")).toHaveValue("Spectral Throw");
  await page.getByRole("button", { exact: true, name: "+ Add Gem" }).click();
  await expect(page.getByLabel("Enable gem Spectral Throw", { exact: true })).toBeChecked();
});

test("ranks supports by Combined DPS and EHP and adds the top support", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  // A new build sorts gems by DPS, so the gem browser opens ranked.
  await page.getByRole("button", { name: "Browse gems for Main" }).click();
  const metric = page.getByLabel("Sort stat");
  await expect(page.getByText(/^Baseline Combined DPS: /u)).toBeVisible();

  await metric.selectOption("TotalEHP");
  await expect(page.getByText(/^Baseline Total EHP: /u)).toBeVisible();

  await metric.selectOption("CombinedDPS");
  const list = page.getByRole("list", { name: "Ranked gems for Main" });
  const top = list.getByRole("button").first();
  await expect(top).toContainText(/[+-]\d+\.\d%/u);

  const label = await readText(top);
  const [name = ""] = label.split(" Lv ");
  await top.click();
  await expect(page.getByLabel(`Enable gem ${name}`, { exact: true })).toBeVisible();
  const addedPattern = new RegExp(`^${escapeRegExp(name)} Lv `, "u");
  await expect(list.getByRole("button", { name: addedPattern })).toBeHidden();
});

test("edits gem level, quality, and count under the upstream gem columns", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  const gems = page.getByRole("table");
  await expect(gems.getByRole("columnheader")).toHaveText([
    "Gem name:",
    "Level:",
    "Quality:",
    "Enabled:",
    "Count:",
  ]);
  await expect(gems.getByRole("button", { name: "Remove gem Cleave" })).toHaveText("x");

  const level = page.getByLabel("Level of Cleave");
  await level.fill("21");
  await level.press("Enter");
  await expect(level).toHaveValue("21");

  const quality = page.getByLabel("Quality of Cleave");
  await quality.fill("23");
  await quality.press("Enter");
  await expect(quality).toHaveValue("23");

  const count = page.getByLabel("Count of Cleave");
  await count.fill("2");
  await count.press("Enter");
  await expect(count).toHaveValue("2");
  // A support gem has no count, and no gem row has the skill part, mine, or stage fields.
  await expect(page.getByLabel("Count of Melee Physical Damage")).toBeHidden();
  await expect(page.getByLabel("Part of Cleave")).toBeHidden();
});

test("toggles group, gem, Full DPS, and PoE 1 Imbued Support", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  const groupToggle = page.getByLabel("Enable skill group Main");
  await expect(groupToggle).toBeChecked();
  await groupToggle.uncheck();
  await expect(groupToggle).not.toBeChecked();
  await groupToggle.check();
  await expect(groupToggle).toBeChecked();

  const supportToggle = page.getByLabel("Enable gem Melee Physical Damage");
  await expect(supportToggle).not.toBeChecked();
  await supportToggle.hover();
  await expect(page.getByRole("tooltip")).toContainText("Enabling this gem will give you:");
  await supportToggle.check();
  await expect(supportToggle).toBeChecked();

  const fullDps = page.getByLabel("Include Main in Full DPS");
  await expect(fullDps).not.toBeChecked();
  await fullDps.check();
  await expect(fullDps).toBeChecked();

  const imbued = page.getByRole("combobox", { name: "Imbued support of Main" });
  await imbued.fill("Added Fire Damage Support");
  await page.getByRole("button", { exact: true, name: "Undo" }).click();
  await expect(imbued).toHaveValue("");
  await page.getByRole("button", { exact: true, name: "Redo" }).click();
  await expect(imbued).toHaveValue("Added Fire Damage Support");

  await page.getByRole("button", { name: "Remove imbued support of Main" }).click();
  await expect(imbued).toHaveValue("");
});

test("manages Skill Set CRUD with independent per-set groups", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  const sets = page.getByRole("combobox", { name: /^Skill set:/u });
  await sets.selectOption("2");
  await expect(page.getByLabel("Enable skill group Main")).toBeHidden();

  await page.getByRole("button", { exact: true, name: "New" }).click();
  const labelInput = page.getByLabel("Label of <No active skills>");
  await labelInput.fill("Bossing");
  await labelInput.press("Enter");
  await expect(page.getByLabel("Enable skill group Bossing")).toBeVisible();

  await sets.selectOption("1");
  await expect(page.getByLabel("Enable skill group Main")).toBeVisible();
  await expect(page.getByLabel("Enable skill group Bossing")).toBeHidden();

  await sets.selectOption("2");
  await expect(page.getByLabel("Enable skill group Bossing")).toBeVisible();

  await exerciseSetCrud(page, "Skill Set", {
    expectSet2: async () => {
      await expect(page.getByLabel("Enable skill group Bossing")).toBeVisible();
      await expect(page.getByLabel("Enable skill group Main")).toBeHidden();
    },
    renameTo: "Mapping",
  });
});

test("selects the skill of an item as the main skill, and loses its group with the item", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");
  await equipCustomItem(
    page,
    "Helmet",
    "Rarity: RARE\nCold Crown\nIron Crown\nGrants Level 20 Envy",
  );

  const mainSkill = page.getByLabel("Main skill", { exact: true });
  const envy = mainSkill.getByRole("option", { exact: true, name: "Envy" });
  await expect(envy).toBeAttached();
  await mainSkill.selectOption({ label: "Envy" });
  await expect(envy).toHaveJSProperty("selected", true);

  await openTab(page, "Skills");
  const list = page.getByRole("listbox", { name: "Socket Groups:" });
  await list.getByRole("option", { name: /^Envy/u }).click();
  const note = page.getByRole("article").getByText(/which is being provided by 'Cold Crown/u);
  await expect(note).toBeVisible();
  await expect(page.getByRole("article").getByRole("table")).toBeHidden();
  await expect(page.getByRole("button", { exact: true, name: "Delete" })).toBeDisabled();

  await openTab(page, "Items");
  await page.getByRole("button", { name: "Unequip Helmet" }).click();
  await expect(envy).not.toBeAttached();
  await openTab(page, "Skills");
  await expect(list.getByRole("option", { name: /^Envy/u })).toBeHidden();
  await expect(note).toBeHidden();
});
