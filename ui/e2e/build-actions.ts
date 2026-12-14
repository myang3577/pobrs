// Playwright page/locator handles are mutable and use Playwright's expect, not Vitest's.
/* oxlint-disable typescript/prefer-readonly-parameter-types */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

import type { Page } from "@playwright/test";
import { expect } from "@playwright/test";

/** The character that the top bar shows. */
interface HeaderCharacter {
  readonly className: string;
  /** Absent for no ascendancy. */
  readonly ascendancy?: string;
  readonly level: number;
}

/** Waits until the top bar shows the class, ascendancy, and level of `expected`. */
async function expectHeader(page: Page, expected: HeaderCharacter): Promise<void> {
  const header = page.getByRole("banner");
  await expect(header.getByLabel("Character class")).toHaveValue(expected.className);
  await expect(header.getByLabel("Ascendancy", { exact: true })).toHaveValue(
    expected.ascendancy ?? "",
  );
  await expect(header.getByLabel("Character level")).toHaveValue(String(expected.level));
}

/** Saves the active build under `name` through the Saved builds modal and closes it. */
async function saveBuildAs(page: Page, name: string): Promise<void> {
  await page.getByRole("banner").getByRole("button", { exact: true, name: "Builds" }).click();
  const dialog = page.getByRole("dialog", { name: "Saved builds" });
  await dialog.getByLabel("Build name").fill(name);
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog.getByText("(active)")).toBeVisible();
  await dialog.getByRole("button", { name: "Close" }).click();
}

/** Triggers a new build via Saved builds (`Ctrl+N`), the upstream Build List shortcut. */
async function triggerNewBuild(page: Page): Promise<void> {
  await page.getByRole("banner").getByRole("button", { exact: true, name: "Builds" }).click();
  await expect(page.getByRole("dialog", { name: "Saved builds" })).toBeVisible();
  await page.keyboard.press("Control+n");
}

/** Confirms discarding unsaved changes via New Build and asserts the blank Lv 1 build loads. */
async function discardToNewBuild(page: Page): Promise<void> {
  await triggerNewBuild(page);
  await page.getByRole("button", { name: "Don't Save" }).click();
  await expectHeader(page, { className: "Marauder", level: 1 });
  await expect(page.getByText("Unsaved changes")).toBeHidden();
}

export { discardToNewBuild, expectHeader, saveBuildAs, triggerNewBuild };
