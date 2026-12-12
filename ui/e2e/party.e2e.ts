// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import { openLoadedBuild, saveBuildAs } from "./support";
import type { Page } from "@playwright/test";

/** What a support exports: Vitality that gives 1000 maximum Life. */
const SUPPORT = `<PathOfBuilding><Party><ExportedBuffs name="Aura">Vitality
100
1000|Skill:Vitality|Life|BASE|-|-|type=GlobalEffect/effectType=Aura
---</ExportedBuffs></Party></PathOfBuilding>`;

const PARTY_LIFE = 1000;

/** The Life of the sidebar as a number. */
async function sidebarLife(page: Page): Promise<number> {
  const sidebar = page.getByRole("complementary", { name: "Build stats" });
  const row = sidebar
    .locator(".stat-row")
    .filter({ has: page.getByRole("term", { name: "Life" }) });
  const text = (await row.getByRole("definition").first().textContent()) ?? "";
  const [number = ""] = /^[\d,.]+/u.exec(text) ?? [];
  return Number(number.replaceAll(",", ""));
}

/** Opens the Party tab, which the shared helper does not list. */
async function openPartyTab(page: Page): Promise<void> {
  const tab = page.getByRole("tab", { name: "Party" });
  await tab.click();
  await expect(tab).toHaveAttribute("aria-selected", "true");
}

test("imports party buffs that raise a stat, and keeps them through a save and a load", async ({
  page,
}) => {
  await openLoadedBuild(page);
  const before = await sidebarLife(page);

  await openPartyTab(page);
  await page.getByLabel("Build code, link, or XML of a party member").fill(SUPPORT);
  await page.getByRole("button", { exact: true, name: "Import" }).click();
  await expect(page.getByText("Vitality: 100%")).toBeVisible();
  await expect.poll(async () => sidebarLife(page)).toBe(before + PARTY_LIFE);

  await saveBuildAs(page, "Party Support");
  await page.getByRole("button", { name: "New Build" }).click();
  await expect.poll(async () => sidebarLife(page)).not.toBe(before + PARTY_LIFE);
  await page.getByRole("button", { name: "Builds" }).click();
  const builds = page.getByRole("dialog", { name: "Saved builds" });
  await builds.getByRole("button", { name: "Load Party Support" }).click();
  await expect(builds).toBeHidden();

  await openPartyTab(page);
  await expect(page.getByText("Vitality: 100%")).toBeVisible();
  await expect.poll(async () => sidebarLife(page)).toBe(before + PARTY_LIFE);
});
