// Playwright page/locator handles are mutable and use Playwright's expect, not Vitest's.
/* oxlint-disable eslint/no-magic-numbers, typescript/prefer-readonly-parameter-types */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

import type { Locator, Page } from "@playwright/test";
import { expect } from "@playwright/test";

const SAMPLE_POE1_XML =
  '<PathOfBuilding><Build level="90" className="Marauder" ascendClassName="Juggernaut"/></PathOfBuilding>';

/** Loads PoE 1 mock game data and imports a sample PoE 1 build. */
async function openLoadedBuild(page: Page): Promise<void> {
  await page.goto("/");
  await page.getByRole("textbox", { name: "PoE 1 data directory" }).fill("/mock/poe1-data");
  await page.getByRole("button", { name: "Load PoE 1 data" }).click();
  await expect(page.getByText("Game data: Loaded")).toBeVisible();

  await page.getByLabel("Build share code or XML").fill(SAMPLE_POE1_XML);
  await page.getByRole("button", { exact: true, name: "Import" }).click();
  await expect(page.getByText("Marauder / Juggernaut · Lv 90")).toBeVisible();
}

/** Saves the active build under `name` through the Saved builds modal and closes it. */
async function saveBuildAs(page: Page, name: string): Promise<void> {
  await page.getByRole("button", { name: "Builds" }).click();
  const dialog = page.getByRole("dialog", { name: "Saved builds" });
  await dialog.getByLabel("Build name").fill(name);
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog.getByText("(active)")).toBeVisible();
  await dialog.getByRole("button", { name: "Close" }).click();
}

/** Checks that a Canvas 2D element has non-zero size and at least one painted pixel. */
async function isCanvasPainted(canvas: Locator): Promise<boolean> {
  return canvas.evaluate((element) => {
    if (!(element instanceof HTMLCanvasElement)) {
      return false;
    }
    const ctx = element.getContext("2d");
    if (ctx === null || element.width === 0 || element.height === 0) {
      return false;
    }
    const { data } = ctx.getImageData(0, 0, element.width, element.height);
    return data.some((channel) => channel !== 0);
  });
}

/**
 * Clicks the node at the center of the tree canvas. It first waits until hovering there shows
 * the tooltip of `name`, so the click does not depend on when the view finishes centering.
 */
async function clickCenteredNode(canvas: Locator, name: string): Promise<void> {
  const box = await canvas.boundingBox();
  if (box === null) {
    throw new Error("expected the canvas to have a visible bounding box");
  }
  const position = { x: box.width / 2, y: box.height / 2 };
  const page = canvas.page();
  await expect(async () => {
    // Move away first, so each attempt sends a new mouse move to the center.
    await page.mouse.move(box.x, box.y);
    await canvas.hover({ position });
    await expect(page.getByRole("tooltip")).toContainText(name, { timeout: 1000 });
  }).toPass();
  await canvas.click({ position });
}

/** Reads non-null text content of a locator. */
async function readText(locator: Locator): Promise<string> {
  return (await locator.textContent()) ?? "";
}

export { clickCenteredNode, isCanvasPainted, openLoadedBuild, readText, saveBuildAs };
