// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import {
  expectHeader,
  expectSidebarStat,
  openLoadedBuild,
  openTab,
  triggerNewBuild,
} from "../support";
import { openSavedBuild, saveBuildAs } from "../helpers/saved-builds";

/** What a support exports: Vitality that gives 1000 maximum Life. */
const SUPPORT = `<PathOfBuilding><Party><ExportedBuffs name="Aura">Vitality
100
1000|Skill:Vitality|Life|BASE|-|-|type=GlobalEffect/effectType=Aura
---</ExportedBuffs></Party></PathOfBuilding>`;

test("imports party buffs that raise a stat, and keeps them through a save and a load", async ({
  page,
}) => {
  await openLoadedBuild(page);
  await expectSidebarStat(page, "Total Life", "4,210");
  await test.step("Import Vitality", async () => {
    await openTab(page, "Party");
    await page.getByLabel("Enter a build code/URL below:").fill(SUPPORT);
    await expect(page.getByText("XML is valid")).toBeVisible();
    await page.getByRole("button", { exact: true, name: "Import" }).click();
    await page.getByLabel("Show Advanced Info").check();
    await expect(page.getByRole("textbox", { name: "Auras" })).toHaveValue(/^Vitality\n100\n/u);
    await expectSidebarStat(page, "Total Life", "5,210");
  });
  await test.step("Save and reopen the build", async () => {
    await saveBuildAs(page, "Party Support");
    await triggerNewBuild(page);
    await expectHeader(page, { className: "Marauder", level: 1 });
    await page.getByRole("button", { name: "Builds" }).click();
    const builds = page.getByRole("dialog", { name: "Saved builds" });
    await openSavedBuild(builds, "Party Support");
    await expect(builds).toBeHidden();
  });
  await openTab(page, "Party");
  await expect(page.getByRole("textbox", { name: "Auras" })).toHaveValue(/^Vitality\n100\n/u);
  await expectSidebarStat(page, "Total Life", "5,210");
});
