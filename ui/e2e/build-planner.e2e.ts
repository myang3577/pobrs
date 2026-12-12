// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import { openLoadedPoe2Build, openTab } from "./support";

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
  await expect(section.getByRole("status")).toContainText("Build file exported successfully to:");

  await section.getByRole("button", { name: "Export Selected Sets" }).click();
  await expect(section.getByRole("status")).toContainText("A file already exists at:");
  await section.getByRole("button", { name: "Overwrite" }).click();
  await expect(section.getByRole("status")).toContainText("Build file exported successfully to:");
});
