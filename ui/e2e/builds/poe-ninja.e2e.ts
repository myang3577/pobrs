// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import type { Locator } from "@playwright/test";
import { openLoadedBuild } from "../support";

interface DialogLayout {
  readonly actionsVisible: boolean;
  readonly dialogOverflows: boolean;
  readonly filtersScrolls: boolean;
  readonly linkVisible: boolean;
}

async function readDialogLayout(filters: Locator): Promise<DialogLayout> {
  return filters.evaluate((node) => {
    const dialogNode = node.closest('[role="dialog"]');
    const linkNode = dialogNode?.querySelector('[aria-label="poe.ninja link"]');
    const actionsNode = dialogNode?.querySelector(".modal-actions");
    if (
      dialogNode === null ||
      linkNode === null ||
      linkNode === undefined ||
      actionsNode === null ||
      actionsNode === undefined
    ) {
      throw new Error("dialog layout elements not found");
    }
    const dialogRect = dialogNode.getBoundingClientRect();
    return {
      actionsVisible: actionsNode.getBoundingClientRect().bottom <= dialogRect.bottom,
      dialogOverflows: dialogNode.scrollHeight > dialogNode.clientHeight,
      filtersScrolls: node.scrollHeight > node.clientHeight,
      linkVisible: linkNode.getBoundingClientRect().bottom <= dialogRect.bottom,
    };
  });
}

test("makes a poe.ninja link of similar builds from the active build", async ({ page }) => {
  await openLoadedBuild(page);

  await page.getByRole("button", { name: "poe.ninja" }).click();
  const dialog = page.getByRole("dialog", { name: "Similar builds on poe.ninja" });
  await expect(dialog.getByRole("checkbox", { name: "Juggernaut" })).toBeChecked();
  await expect(dialog.getByRole("button", { name: "Open in browser" })).toBeDisabled();

  await dialog.getByRole("textbox", { name: "League" }).fill("settlers");
  await expect(dialog.getByRole("textbox", { name: "poe.ninja link" })).toHaveValue(
    /^https:\/\/poe\.ninja\/builds\/settlers\?class=Juggernaut/u,
  );
  await expect(dialog.getByRole("button", { name: "Open in browser" })).toBeEnabled();
});

test("keeps checkbox labels inline and scrolls only the filter area when tall", async ({
  page,
}) => {
  await page.setViewportSize({ height: 420, width: 460 });
  await openLoadedBuild(page);

  await page.getByRole("button", { name: "poe.ninja" }).click();
  const dialog = page.getByRole("dialog", { name: "Similar builds on poe.ninja" });
  await expect(dialog.locator(".poe-ninja-filters label").first()).toHaveCSS(
    "flex-direction",
    "row",
  );

  const layout = await readDialogLayout(dialog.locator(".poe-ninja-filters"));
  expect(layout).toStrictEqual({
    actionsVisible: true,
    dialogOverflows: false,
    filtersScrolls: true,
    linkVisible: true,
  });
});
