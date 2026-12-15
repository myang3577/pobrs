// Steps of the E2E tests that use the top bar and the Saved builds dialog.

// Playwright page/locator handles are mutable and use Playwright's expect, not Vitest's.
/* oxlint-disable typescript/prefer-readonly-parameter-types */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

import type { Locator, Page } from "@playwright/test";
import { expect } from "@playwright/test";

/** The row of a saved build in the Saved builds dialog, or of a folder for `folder Name`. */
function savedBuildRow(dialog: Locator, name: string): Locator {
  return dialog.getByRole("option", { exact: true, name });
}

/** Clicks a button of the toolbar above the saved build list, for example `Open`. */
async function clickBuildsToolbar(dialog: Locator, label: string): Promise<void> {
  await dialog.locator(".builds-toolbar").getByRole("button", { exact: true, name: label }).click();
}

/** Selects a row of the Saved builds dialog and opens it: it loads a build or opens a folder. */
async function openSavedBuild(dialog: Locator, name: string): Promise<void> {
  await savedBuildRow(dialog, name).click();
  await clickBuildsToolbar(dialog, "Open");
}

/** Saves the active build under `name` through the Saved builds modal and closes it. */
async function saveBuildAs(page: Page, name: string): Promise<void> {
  await page.getByRole("banner").getByRole("button", { exact: true, name: "Builds" }).click();
  const dialog = page.getByRole("dialog", { name: "Saved builds" });
  await dialog.getByLabel("Build name").fill(name);
  await dialog.getByRole("button", { name: /^Save(?: As)?$/u }).click();
  await expect(savedBuildRow(dialog, name)).toHaveAttribute("aria-selected", "true");
  await dialog.getByRole("button", { name: "Close" }).click();
}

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

export {
  clickBuildsToolbar,
  discardToNewBuild,
  expectHeader,
  openSavedBuild,
  saveBuildAs,
  savedBuildRow,
  triggerNewBuild,
};
