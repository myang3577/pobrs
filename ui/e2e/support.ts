// Playwright page/locator handles are mutable and use Playwright's expect, not Vitest's.
/* oxlint-disable eslint/no-magic-numbers, typescript/prefer-readonly-parameter-types */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

import type { Locator, Page } from "@playwright/test";
import { expect } from "@playwright/test";
import { expectHeader } from "./helpers/saved-builds";

const SAMPLE_POE1_XML =
  '<PathOfBuilding><Build level="90" className="Marauder" ascendClassName="Juggernaut"/></PathOfBuilding>';

const SAMPLE_POE2_XML =
  '<PathOfBuilding2><Build level="90" className="Sorceress" ascendClassName="Stormweaver"/></PathOfBuilding2>';

const WORKSPACE_TABS = [
  "Import",
  "Tree",
  "Skills",
  "Items",
  "Calcs",
  "Configuration",
  "Notes",
  "Preview",
] as const;

type WorkspaceTab = (typeof WORKSPACE_TABS)[number] | "Compare" | "Party";

/** Opens a workspace tab and confirms it is selected. */
async function openTab(page: Page, tab: WorkspaceTab): Promise<void> {
  const tabButton = page.getByRole("tab", { name: tab });
  await tabButton.click();
  await expect(tabButton).toHaveAttribute("aria-selected", "true");
}

/** Switches the active game toggle in the header. */
async function switchGame(page: Page, game: "PoE 1" | "PoE 2"): Promise<void> {
  const button = page.getByRole("button", { exact: true, name: game });
  await button.click();
  await expect(button).toHaveAttribute("aria-pressed", "true");
}

/** Loads mock game data for `game` from the Import tab. */
async function loadGameData(page: Page, game: "PoE 1" | "PoE 2"): Promise<void> {
  let slug = "poe1";
  if (game === "PoE 2") {
    slug = "poe2";
  }
  await page.getByRole("textbox", { name: `${game} data directory` }).fill(`/mock/${slug}-data`);
  await page.getByRole("button", { name: `Load ${game} data` }).click();
  await expect(page.getByText("Game data: Not Loaded")).toBeHidden();
}

/** Imports build XML or a share code on the Import tab. */
async function submitImportText(page: Page, input: string): Promise<void> {
  await page.getByLabel("To import a build, enter URL or code here:").fill(input);
  await page.getByRole("button", { exact: true, name: "Import" }).click();
}

/** Loads PoE 1 mock game data and imports a sample PoE 1 build. */
async function openLoadedBuild(page: Page): Promise<void> {
  await page.goto("/");
  await loadGameData(page, "PoE 1");
  await submitImportText(page, SAMPLE_POE1_XML);
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });
}

/** Switches to PoE 2, loads PoE 2 mock game data, and imports a sample PoE 2 build. */
async function openLoadedPoe2Build(page: Page): Promise<void> {
  await page.goto("/");
  await switchGame(page, "PoE 2");
  await loadGameData(page, "PoE 2");
  await submitImportText(page, SAMPLE_POE2_XML);
  await expectHeader(page, { ascendancy: "Stormweaver", className: "Sorceress", level: 90 });
}

/** Boots a loaded PoE 1 build and navigates directly to `tab`. */
async function openBuildOnTab(page: Page, tab: WorkspaceTab): Promise<void> {
  await openLoadedBuild(page);
  await openTab(page, tab);
}

/** Selects the entry named `entry` in the drop-down list of the config option `label`. */
async function chooseConfigEntry(page: Page, label: string, entry: string): Promise<void> {
  await page.getByRole("combobox", { name: label }).click();
  await page
    .getByRole("listbox", { name: label })
    .getByRole("option", { exact: true, name: entry })
    .click();
}

/** Makes the active PoE 1 build dirty by changing the Bandit quest in Configuration. */
async function makeDirtyViaBandit(page: Page, bandit = "Oak"): Promise<void> {
  await openTab(page, "Configuration");
  await chooseConfigEntry(page, "Bandit quest:", `Help ${bandit}`);
  await expect(page.getByText("Unsaved changes")).toBeVisible();
}

/** Shows custom item text as the display item with "Create custom..." on the Items tab. */
async function createCustomItem(page: Page, rawText: string): Promise<Locator> {
  const panel = page.getByRole("region", { name: "Display item" });
  await panel.getByRole("button", { name: "Create custom..." }).click();
  const dialog = page.getByRole("dialog", { name: "Create Custom Item from Text" });
  await dialog.getByLabel("Item text").fill(rawText);
  await dialog.getByRole("button", { exact: true, name: "Create" }).click();
  await expect(panel.getByRole("button", { name: "Add to build" })).toBeVisible();
  return panel;
}

/** The name line of item text: the line after its "Rarity:" line. */
function itemName(rawText: string): string {
  const lines = rawText.split("\n");
  const rarity = lines.findIndex((line) => line.startsWith("Rarity:"));
  return lines[rarity + 1] ?? "";
}

/** Adds custom item text to the build on the Items tab and puts it into `slot`. */
async function equipCustomItem(page: Page, slot: string, rawText: string): Promise<void> {
  const panel = await createCustomItem(page, rawText);
  await panel.getByRole("button", { name: "Add to build" }).click();
  await expect(panel.getByRole("button", { name: "Craft item..." })).toBeVisible();
  const select = page.getByRole("combobox", { exact: true, name: `Item in ${slot}` });
  const option = select.locator("option", { hasText: itemName(rawText) }).last();
  await select.selectOption({ label: (await option.textContent()) ?? "" });
  await expect(select.locator("option:checked")).toContainText(itemName(rawText));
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
 * Waits until hovering the center of the tree canvas shows the tooltip of `name`, so callers do
 * not depend on when the view finishes centering. Returns the center position.
 */
async function expectCenteredNode(
  canvas: Locator,
  name: string,
): Promise<{ readonly x: number; readonly y: number }> {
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
  return position;
}

/** Searches for a tree node and centers the first match. Returns its position on the canvas. */
async function centerTreeNode(
  page: Page,
  query: string,
  tooltipName: string,
): Promise<{ readonly x: number; readonly y: number }> {
  const canvas = page.getByLabel("Passive tree");
  await expect(canvas).toBeVisible();
  const search = page.getByRole("searchbox", { name: "Search nodes" });
  await search.fill(query);
  await search.press("Enter");
  return expectCenteredNode(canvas, tooltipName);
}

/** Searches for a tree node, focuses the first match, and clicks it on the canvas. */
async function searchAndClickTreeNode(
  page: Page,
  query: string,
  tooltipName: string,
): Promise<void> {
  const position = await centerTreeNode(page, query, tooltipName);
  await page.getByLabel("Passive tree").click({ position });
}

/** `text` with its regex metacharacters escaped, so names match literally. */
function escapeRegExp(text: string): string {
  return text.replaceAll(/[$()*+.?[\\\]^{|}]/gu, String.raw`\$&`);
}

/** Checks the passive points of the top bar. */
async function expectPassivePoints(page: Page, points: number): Promise<void> {
  const pointsDisplay = page.getByRole("banner").locator('[data-point-kind="passive"]');
  await expect(pointsDisplay).toHaveText(new RegExp(`^${points} /`, "u"));
}

/** Checks that the sidebar stat `label` (an exact label, without its colon) shows `value`. */
async function expectSidebarStat(page: Page, label: string, value: string): Promise<void> {
  const sidebar = page.getByRole("complementary", { name: "Build stats" });
  const term = page.getByRole("term").filter({
    hasText: new RegExp(`^${escapeRegExp(label)}:$`, "u"),
  });
  const row = sidebar.locator(".stat-row").filter({ has: term });
  // A note may follow the value, but no further digit may extend it.
  await expect(row.getByRole("definition")).toHaveText(
    new RegExp(`^${escapeRegExp(value)}(?![\\d,.%])`, "u"),
  );
}

/** Reads non-null text content of a locator. */
async function readText(locator: Locator): Promise<string> {
  return (await locator.textContent()) ?? "";
}

export {
  SAMPLE_POE2_XML,
  WORKSPACE_TABS,
  centerTreeNode,
  chooseConfigEntry,
  equipCustomItem,
  expectCenteredNode,
  expectPassivePoints,
  expectSidebarStat,
  isCanvasPainted,
  loadGameData,
  makeDirtyViaBandit,
  openBuildOnTab,
  openLoadedBuild,
  openLoadedPoe2Build,
  openTab,
  readText,
  searchAndClickTreeNode,
  submitImportText,
  switchGame,
};
export { discardToNewBuild, expectHeader, triggerNewBuild } from "./helpers/saved-builds";
