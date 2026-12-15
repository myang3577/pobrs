// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import { openLoadedBuild } from "../support";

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
