// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { centerTreeNode, expectHeader, expectSidebarStat, openBuildOnTab } from "./support";
import { expect, test } from "@playwright/test";

test("puts a tattoo on a keystone, replaces it, and removes all tattoos", async ({ page }) => {
  await openBuildOnTab(page, "Tree");
  const canvas = page.getByLabel("Passive tree");
  const picker = page.getByRole("complementary", { name: /^Tattoos for/u });

  const keystone = await centerTreeNode(page, "keystone 6", "keystone 6");
  await canvas.click({ button: "right", position: keystone });
  await expect(picker).toContainText("Tattoos: 0/50");
  await expect(picker.getByRole("button", { name: /^Old Keystone/u })).toBeHidden();
  await picker.getByLabel("Show legacy tattoos").check();
  await expect(picker.getByRole("button", { name: /^Old Keystone/u })).toBeVisible();
  await picker.getByRole("button", { name: /^Acrobatics/u }).click();
  await expect(picker).toBeHidden();

  await canvas.click({ button: "right", position: keystone });
  await expect(picker).toContainText("Tattoos: 1/50");
  await picker.getByRole("button", { name: /^Blood Magic/u }).click();

  await page.getByRole("button", { name: "Remove All Tattoos" }).click();
  await page.getByRole("button", { name: "Confirm remove all tattoos" }).click();
  await expect(page.getByRole("button", { name: "Remove All Tattoos" })).toBeHidden();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByRole("button", { name: "Remove All Tattoos" })).toBeVisible();
});

test("asks about the path when the class changes", async ({ page }) => {
  await openBuildOnTab(page, "Tree");
  const dialog = page.getByRole("dialog", { name: "Class Change" });

  await page.getByLabel("Character class").selectOption("Witch");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });

  await page.getByLabel("Character class").selectOption("Witch");
  await dialog.getByRole("button", { name: "Connect Path" }).click();
  await expectHeader(page, { className: "Witch", level: 90 });
  await expect(page.getByText(/9 nodes · 4 allocated/u)).toBeVisible();

  // The Juggernaut node selects its class.
  const canvas = page.getByLabel("Passive tree");
  await canvas.click({ position: await centerTreeNode(page, "mastery 9", "mastery 9") });
  await dialog.getByRole("button", { name: "Continue" }).click();
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });
  await expect(page.getByText(/9 nodes · 1 allocated/u)).toBeVisible();
});

test("selects a bloodline and an automatic level", async ({ page }) => {
  await openBuildOnTab(page, "Tree");
  const bloodline = page.getByLabel("Bloodline");
  await bloodline.selectOption({ label: "Oshabi Bloodline" });
  await expect(bloodline).toHaveValue("5");

  await page.getByRole("button", { name: "Automatic level" }).click();
  await expect(page.getByLabel("Character level")).toHaveValue("4");
  const canvas = page.getByLabel("Passive tree");
  await canvas.click({ position: await centerTreeNode(page, "normal 5", "normal 5") });
  await expect(page.getByLabel("Character level")).toHaveValue("5");
  await expectSidebarStat(page, "Total Life", "3,200");
});

test("reorders tree specs and asks before a delete", async ({ page }) => {
  await openBuildOnTab(page, "Tree");
  const specs = page.getByRole("combobox", { name: /^Tree Spec/u });
  await expect(specs.locator("option")).toHaveText(["Default", "Tree 2"]);

  await page.getByRole("button", { name: "Move Tree Spec down" }).click();
  await expect(specs.locator("option")).toHaveText(["Tree 2", "Default"]);
  await expect(specs).toHaveValue("2");

  await page.getByRole("button", { name: "Delete Tree Spec" }).click();
  await page.getByRole("button", { exact: true, name: "Cancel" }).click();
  await expect(specs.locator("option")).toHaveCount(2);
  await page.getByRole("button", { name: "Delete Tree Spec" }).click();
  await page.getByRole("button", { name: "Confirm delete Tree Spec" }).click();
  await expect(specs.locator("option")).toHaveText(["Tree 2"]);
});
