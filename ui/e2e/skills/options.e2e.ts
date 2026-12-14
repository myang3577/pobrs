// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import { openBuildOnTab, readText } from "../support";
import { openSetManager } from "../helpers/set-support";

test("adds a gem at the default quality of the Gem Options", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  const quality = page.getByLabel("Default gem quality:");
  await quality.fill("20");
  await quality.press("Enter");
  await expect(quality).toHaveValue("20");

  await page.getByLabel("Gem name for Main").fill("Fireball");
  await page.getByRole("button", { exact: true, name: "+ Add Gem" }).click();
  await expect(page.getByLabel("Quality of Fireball")).toHaveValue("20");

  await page.getByLabel("Default gem level:").selectOption("levelOne");
  await page.getByLabel("Gem name for Main").fill("Arc");
  await page.getByRole("button", { exact: true, name: "+ Add Gem" }).click();
  await expect(page.getByLabel("Level of Arc")).toHaveValue("1");
});

test("deletes all skill groups after a confirm", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  await page.getByRole("button", { exact: true, name: "Delete All" }).click();
  const dialog = page.getByRole("dialog", { name: "Delete All" });
  await expect(dialog).toContainText(
    "Are you sure you want to delete all socket groups in this build?",
  );
  await expect(page.getByLabel("Enable skill group Main")).toBeVisible();
  await dialog.getByRole("button", { exact: true, name: "Delete" }).click();
  await expect(page.getByLabel("Enable skill group Main")).toBeHidden();
  await expect(page.getByRole("button", { exact: true, name: "Delete All" })).toBeDisabled();
});

test("toggles a group with Ctrl+Click and Full DPS with Ctrl+Right click", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  const list = page.getByRole("listbox", { name: "Socket Groups:" });
  const row = list.getByRole("option", { name: /^Main /u });
  const enabled = page.getByLabel("Enable skill group Main");
  await expect(enabled).toBeChecked();
  await row.click({ modifiers: ["ControlOrMeta"] });
  await expect(enabled).not.toBeChecked();
  await expect(row).toContainText("(Disabled) (Forced Active)");

  const fullDps = page.getByLabel("Include Main in Full DPS");
  await expect(fullDps).not.toBeChecked();
  await row.click({ button: "right", modifiers: ["ControlOrMeta"] });
  await expect(row).toContainText("(FullDPS)");
  // As upstream, the box shows Full DPS only while the group is enabled.
  await expect(fullDps).not.toBeChecked();
  await row.click({ modifiers: ["ControlOrMeta"] });
  await expect(fullDps).toBeChecked();
});

test("moves the active skill set down and keeps it active", async ({ page }) => {
  await openBuildOnTab(page, "Skills");

  const sets = page.getByRole("combobox", { name: /^Skill set:/u });
  const titles = sets.locator("option");
  const first = await readText(titles.first());
  const manager = await openSetManager(page, "Skill Set");
  const rows = manager.getByRole("option");
  await rows.first().dragTo(rows.last());
  await expect(rows.last()).toHaveText(`${first} (Current)`);
  await manager.getByRole("button", { name: "Done" }).click();
  await expect(titles.last()).toHaveText(first);
  await expect(sets).toHaveValue("1");
});
