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

/** Opens the item of the slot in the item editor. */
async function editSlot(page: Page, slot: string): Promise<void> {
  await slotSelect(page, slot).focus();
}

/** Empties the slot with its "None" entry. */
async function unequipSlot(page: Page, slot: string): Promise<void> {
  await slotSelect(page, slot).selectOption({ label: "None" });
}

export { editSlot, expectEmptySlot, expectSlotItem, slotSelect, unequipSlot };
