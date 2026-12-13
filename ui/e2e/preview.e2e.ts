// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { expect, test } from "@playwright/test";
import { isCanvasPainted, openBuildOnTab } from "./support";

test("opens the Preview tab with header, key stats, and share code", async ({ page }) => {
  await openBuildOnTab(page, "Preview");
  const panel = page.getByRole("region", { name: "Preview" });

  await test.step("Shows header and summary stat rows", async () => {
    await expect(panel.getByRole("heading", { level: 1 })).toHaveText("Level 90 Juggernaut Cleave");
    await expect(panel.getByText("PoE 1")).toBeVisible();
    await expect(panel.getByText("3.30")).toBeVisible();
    await expect(panel.getByRole("region", { name: "Core" })).toContainText("4,210");
    await expect(panel.getByRole("region", { name: "Defence" })).toContainText("15,200");
    await expect(panel.getByRole("region", { name: "Offence" })).toContainText("125,430.5");
  });

  await test.step("Shows read-only share code with Copy button", async () => {
    const shareBox = panel.getByRole("textbox", { name: "Share code" });
    await expect(shareBox).toHaveAttribute("readonly", "");
    await expect(shareBox).not.toHaveValue("");
    await expect(panel.getByRole("button", { name: "Copy share code" })).toBeVisible();
  });

  await test.step("Shows equipped gear with hover item card and skill groups", async () => {
    const gear = panel.getByRole("region", { name: "Gear" });
    const ring = gear.getByRole("button", { name: "Doom Bite — Steel Ring" });
    await expect(ring).toBeVisible();
    await ring.hover();
    await expect(gear.getByRole("tooltip")).toContainText("+10 to Strength");

    const gems = panel.getByRole("region", { name: "Gems" });
    const mainGroup = gems.getByRole("article", { name: "Main" });
    await expect(mainGroup).toHaveAttribute("data-main", "true");
    await expect(mainGroup).toContainText("Cleave");
    await expect(mainGroup).toContainText("Melee Physical Damage");
  });

  await test.step("Shows read-only passive tree canvas, allocated notables, and notes", async () => {
    const treeSection = panel.getByRole("region", { name: "Passive Tree" });
    await expect(treeSection.getByRole("list", { name: "Notables" })).toContainText("notable 4");
    const canvas = treeSection.getByLabel("Passive tree");
    await expect(canvas).toBeVisible();
    await expect.poll(async () => isCanvasPainted(canvas)).toBe(true);

    const notes = panel.getByRole("region", { name: "Notes" });
    await expect(notes).toContainText("Demo build notes.");
  });
});
