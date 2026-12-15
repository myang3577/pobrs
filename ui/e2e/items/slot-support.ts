// Playwright page/locator handles are mutable and use Playwright's expect, not Vitest's.
/* oxlint-disable typescript/prefer-readonly-parameter-types */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

import type { Locator, Page } from "@playwright/test";
import { expect } from "@playwright/test";

/** The item drop-down of an equipment slot on the Items tab. */
function slotSelect(page: Page, slot: string): Locator {
  return page.getByRole("combobox", { exact: true, name: `Item in ${slot}` });
}

/** Waits until the slot holds the item whose drop-down entry is `title`. */
async function expectSlotItem(page: Page, slot: string, title: RegExp | string): Promise<void> {
  await expect(slotSelect(page, slot).locator("option:checked")).toHaveText(title);
}

/** Waits until the slot holds no item. */
async function expectEmptySlot(page: Page, slot: string): Promise<void> {
  await expect(slotSelect(page, slot)).toHaveValue("");
}

/** The display item section of the Items tab. */
function displayItem(page: Page): Locator {
  return page.getByRole("region", { name: "Display item" });
}

/** Opens the item of the slot as the display item, with the E key over the slot. */
async function editSlot(page: Page, slot: string): Promise<void> {
  await slotSelect(page, slot).hover();
  await page.keyboard.press("e");
  await expect(displayItem(page).getByRole("button", { exact: true, name: "Save" })).toBeVisible();
}

/** Waits until the text of the display item, as its Edit Item Text dialog shows it, matches. */
async function expectDisplayText(page: Page, text: RegExp): Promise<void> {
  await displayItem(page).getByRole("button", { name: "Edit..." }).click();
  const dialog = page.getByRole("dialog", { name: "Edit Item Text" });
  await expect(dialog.getByLabel("Item text")).toHaveValue(text);
  await dialog.getByRole("button", { name: "Cancel" }).click();
}

/** Saves the display item to the build and waits until it closes. */
async function saveDisplayItem(page: Page): Promise<void> {
  const panel = displayItem(page);
  await panel.getByRole("button", { exact: true, name: /^(?:Save|Add to build)$/u }).click();
  await expect(panel.getByRole("button", { name: "Craft item..." })).toBeVisible();
}

/** Empties the slot with its "None" entry. */
async function unequipSlot(page: Page, slot: string): Promise<void> {
  await slotSelect(page, slot).selectOption({ label: "None" });
}

/** Switches the item database to Rare Templates and drags `name` into the build item pool. */
async function dragRareTemplateToPool(page: Page, name: string): Promise<Locator> {
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await page.getByLabel("Import from:").selectOption("Rare");
  const rares = page.getByRole("list", { name: "Rare items" });
  await rares.getByRole("button", { exact: true, name }).dragTo(pool);
  return pool;
}

export {
  displayItem,
  dragRareTemplateToPool,
  editSlot,
  expectDisplayText,
  expectEmptySlot,
  expectSlotItem,
  saveDisplayItem,
  slotSelect,
  unequipSlot,
};
