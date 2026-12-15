// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  centerTreeNode,
  expectHeader,
  expectPassivePoints,
  expectSidebarStat,
  openBuildOnTab,
  openLoadedPoe2Build,
  openTab,
} from "../support";
import { expect, test } from "@playwright/test";

test("puts a tattoo on a keystone, replaces it, and removes all tattoos", async ({ page }) => {
  await openBuildOnTab(page, "Tree");
  const canvas = page.getByLabel("Passive tree");
  const picker = page.getByRole("dialog", { name: "Replace Modifier of Node" });
  const modifier = picker.getByLabel("Modifier:");

  const keystone = await centerTreeNode(page, "keystone 6", "keystone 6");
  await canvas.click({ button: "right", position: keystone });
  await expect(picker.getByRole("button", { name: "Tattoo Count: 0/50" })).toBeVisible();
  await expect(modifier.locator("option", { hasText: "Old Keystone" })).toHaveCount(0);
  await picker.getByLabel("Show Legacy Tattoos:").check();
  await expect(modifier.locator("option", { hasText: "Old Keystone" })).toHaveCount(1);
  await modifier.selectOption("Acrobatics");
  await expect(picker).toContainText("+30 to maximum Life");
  await picker.getByRole("button", { name: "Add" }).click();
  await expect(picker).toBeHidden();

  await canvas.click({ button: "right", position: keystone });
  await expect(picker.getByRole("button", { name: "Tattoo Count: 1/50" })).toBeVisible();
  await modifier.selectOption("Blood Magic");
  await picker.getByRole("button", { name: "Add" }).click();

  await page.getByRole("button", { name: "Reset Tree/Tattoos" }).click();
  const reset = page.getByRole("dialog", { name: "Reset Tree/Tattoos" });
  await reset.getByRole("button", { name: "Remove All Tattoos" }).click();
  await expect(reset).toBeHidden();
  await canvas.click({ button: "right", position: keystone });
  await expect(picker.getByRole("button", { name: "Tattoo Count: 0/50" })).toBeVisible();
  await picker.getByRole("button", { name: "Cancel" }).click();
  await page.getByRole("button", { name: "Undo" }).click();
  await canvas.click({ button: "right", position: keystone });
  await expect(picker.getByRole("button", { name: "Tattoo Count: 1/50" })).toBeVisible();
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
  await expectPassivePoints(page, 3);

  // The Juggernaut node selects its class.
  const canvas = page.getByLabel("Passive tree");
  await canvas.click({ position: await centerTreeNode(page, "mastery 9", "mastery 9") });
  await dialog.getByRole("button", { name: "Continue" }).click();
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });
  await expectPassivePoints(page, 0);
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

test("manages passive trees and switches them with the keyboard", async ({ page }) => {
  await openBuildOnTab(page, "Tree");
  const canvas = page.getByLabel("Passive tree");
  const specs = page.getByRole("combobox", { name: /^Tree Spec/u });
  await canvas.focus();
  await page.keyboard.press("ArrowDown");
  await expect(specs).toHaveText("Tree 2");
  await page.keyboard.press("ArrowUp");
  await expect(specs).toHaveText("Default");
  await page.keyboard.press("Control+f");
  await expect(page.getByRole("searchbox", { name: "Search nodes" })).toBeFocused();

  await canvas.focus();
  await page.keyboard.press("Control+m");
  const manager = page.getByRole("dialog", { name: "Manage Passive Trees" });
  const rows = manager.getByRole("option");
  await expect(rows.nth(0)).toHaveText(/Default .*\(Current\)/u);
  await rows.nth(1).hover();
  await expect(manager.getByRole("tooltip")).toHaveCount(0);
  await rows.nth(1).dblclick();
  await expect(rows.nth(1)).toHaveText(/Tree 2 .*\(Current\)/u);

  await manager.getByRole("button", { exact: true, name: "Copy" }).click();
  const copy = page.getByRole("dialog", { name: "Copy Tree" });
  await copy.getByLabel("Enter name for this passive tree:").fill("Leveling");
  await copy.getByRole("button", { name: "Save" }).click();
  await expect(rows.nth(2)).toHaveText(/Leveling/u);
  await expect(rows.nth(2)).toHaveAttribute("aria-selected", "true");

  await rows.nth(2).dragTo(rows.nth(1));
  await expect(rows.nth(1)).toHaveText(/Leveling/u);
  await expect(rows.nth(2)).toHaveText(/Tree 2 .*\(Current\)/u);

  const remove = manager.getByRole("button", { exact: true, name: "Delete" });
  await remove.click();
  const confirm = page.getByRole("dialog", { name: "Delete Tree" });
  await confirm.getByRole("button", { exact: true, name: "Cancel" }).click();
  await expect(rows).toHaveCount(3);
  await remove.click();
  await confirm.getByRole("button", { exact: true, name: "Delete" }).click();
  await expect(rows).toHaveCount(2);

  await manager.getByRole("button", { name: "Done" }).click();
  await expect(manager).toBeHidden();
  await expect(specs).toHaveText("Tree 2");
  await specs.click();
  await page
    .getByRole("listbox", { name: "Tree Spec" })
    .getByRole("option", { exact: true, name: "Default" })
    .hover();
  await expect(page.getByRole("tooltip")).toContainText("Class: Marauder");
  await page.getByRole("option", { name: "Manage trees... (ctrl-m)" }).click();
  await expect(manager).toBeVisible();
});

test("adds and undoes a PoE 2 passive node note", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Tree");
  const canvas = page.getByLabel("Passive tree");
  const position = await centerTreeNode(page, "normal 2", "normal 2");
  async function openNote(): Promise<void> {
    await canvas.click({ button: "right", modifiers: ["Shift"], position });
  }
  const dialog = page.getByRole("dialog", { name: "Note: normal 2" });
  const editor = dialog.getByLabel("Node note");

  await openNote();
  await editor.fill("Take this node while leveling.");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await canvas.hover({ position });
  await expect(page.getByRole("tooltip")).toContainText("Take this node while leveling.");

  await page.getByRole("button", { name: "Undo" }).click();
  await openNote();
  await expect(editor).toHaveValue("");
});
