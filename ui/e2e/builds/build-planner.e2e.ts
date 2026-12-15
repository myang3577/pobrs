// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import { openLoadedPoe2Build, openTab } from "../support";

test("exports a PoE 2 build to the in-game build planner from the Import/Export tab", async ({
  page,
}) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Import");

  const section = page.getByRole("region", { name: "Export to in-game build planner" });
  await section.getByLabel("Build name").fill("Storm");
  await expect(
    section.getByText("Save location: .../Path of Exile 2/BuildPlanner/Storm [0.5].build"),
  ).toBeVisible();
  await section.getByRole("button", { name: "Export Selected Sets" }).click();
  const success = page.getByRole("dialog", { name: "Success" });
  await expect(success).toContainText("Build file exported successfully to:");
  await success.getByRole("button", { name: "Ok" }).click();
  await expect(success).toBeHidden();

  await section.getByRole("button", { name: "Export Selected Sets" }).click();
  const question = page.getByRole("dialog", { name: "Overwrite?" });
  await expect(question).toContainText("A file already exists at:");
  await question.getByRole("button", { name: "Overwrite" }).click();
  await expect(success).toContainText("Build file exported successfully to:");
});

test("keeps the build planner form across tabs and edits the note of a gem", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Import");
  const section = page.getByRole("region", { name: "Export to in-game build planner" });
  await section.getByLabel("Build name").fill("Storm");

  await openTab(page, "Skills");
  await page
    .getByRole("combobox", { name: "Gem name of Cleave" })
    .click({ button: "right", modifiers: ["Shift"] });
  const dialog = page.getByRole("dialog", { name: "Note: Cleave" });
  await dialog.getByLabel("Note").fill("Use {it}");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();

  await openTab(page, "Import");
  await expect(section.getByLabel("Build name")).toHaveValue("Storm");
});
