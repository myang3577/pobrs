// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { displayItem, editSlot, expectDisplayText, unequipSlot } from "../items/slot-support";
import { equipCustomItem, openBuildOnTab, openTab, readText } from "../support";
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
  await editSlot(page, "Helmet");
  await expectDisplayText(page, /Sockets: R-R A/u);
  await displayItem(page).getByRole("button", { name: "Cancel" }).click();
  await page.getByRole("button", { exact: true, name: "Undo" }).click();
  await editSlot(page, "Helmet");
  await expectDisplayText(page, /Sockets: B B A/u);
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

test("shows the gem tooltip lines in the upstream order", async ({ page }) => {
  await openBuildOnTab(page, "Skills");
  await page.getByRole("combobox", { name: "Gem name of Cleave" }).hover();
  const tooltip = page.getByRole("tooltip");
  await expect(tooltip).toContainText("Attack Damage: 150% of base");
  const text = await readText(tooltip);
  const order = ["Cleave", "Level: ", "Cost: ", "Attack Damage: ", "Requires Level "];
  const found = order.filter((part) => text.includes(part));
  const positions = found.map((part) => text.indexOf(part));
  expect(found).toStrictEqual(order);
  expect(positions).toStrictEqual(positions.toSorted((left, right) => left - right));
});

test("shows only the active gems after A and adds a searched gem", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  const newGem = page.getByRole("combobox", { name: "Gem name for Main" });
  await newGem.hover();
  await page.getByRole("button", { name: "Only show Active gems" }).click();
  const list = page.getByRole("listbox", { name: "Gem name for Main gems" });
  await expect(list.getByRole("option", { name: "Spectral Throw" })).toBeVisible();
  await expect(list.getByRole("option", { name: /Support/u })).toBeHidden();

  await newGem.fill("Spectral");
  await list.getByRole("option", { name: "Spectral Throw" }).click();
  await expect(page.getByLabel("Enable gem Spectral Throw", { exact: true })).toBeChecked();
});

test("lists the supports of the group first with every other gem below", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  // A new build sorts gems by DPS. The active gems stay in the list.
  const newGem = page.getByRole("combobox", { name: "Gem name for Main" });
  await newGem.click();
  const list = page.getByRole("listbox", { name: "Gem name for Main gems" });
  await expect(page.getByText("Sorting", { exact: true })).toBeHidden();
  const top = list.getByRole("option").first();
  await expect(top).toContainText("✓");
  await expect(list.getByRole("option", { name: "Fireball" })).toBeVisible();

  await top.hover();
  await expect(page.getByRole("tooltip")).toContainText("Selecting this gem will give you:");
  const text = await readText(top);
  const name = text.replace(/✓$/u, "");
  await top.click();
  await expect(page.getByLabel(`Enable gem ${name}`, { exact: true })).toBeVisible();

  const sortStat = page.getByLabel("Sort stat");
  await sortStat.focus();
  await sortStat.selectOption("TotalEHP");
  await newGem.click();
  await expect(page.getByText("Sorting", { exact: true })).toBeHidden();
  await expect(list.getByRole("option").first()).toContainText("✓");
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
  await unequipSlot(page, "Helmet");
  await expect(envy).not.toBeAttached();
  await openTab(page, "Skills");
  await expect(list.getByRole("option", { name: /^Envy/u })).toBeHidden();
  await expect(note).toBeHidden();
});
