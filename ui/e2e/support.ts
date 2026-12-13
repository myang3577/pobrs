// Playwright page/locator handles are mutable and use Playwright's expect, not Vitest's.
/* oxlint-disable eslint/no-magic-numbers, typescript/prefer-readonly-parameter-types */
/* oxlint-disable vitest/prefer-importing-vitest-globals */

import type { Locator, Page } from "@playwright/test";
import { expect } from "@playwright/test";

const SAMPLE_POE1_XML =
  '<PathOfBuilding><Build level="90" className="Marauder" ascendClassName="Juggernaut"/></PathOfBuilding>';

const SAMPLE_POE2_XML =
  '<PathOfBuilding2><Build level="90" className="Sorceress" ascendClassName="Stormweaver"/></PathOfBuilding2>';

const WORKSPACE_TABS = ["Import", "Tree", "Skills", "Items", "Calcs", "Config", "Notes"] as const;

type WorkspaceTab = (typeof WORKSPACE_TABS)[number] | "Compare" | "Party" | "Preview";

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
  await page.getByLabel("Build share code, link, or XML").fill(input);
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

/** Saves the active build under `name` through the Saved builds modal and closes it. */
async function saveBuildAs(page: Page, name: string): Promise<void> {
  await page.getByRole("button", { name: "Builds" }).click();
  const dialog = page.getByRole("dialog", { name: "Saved builds" });
  await dialog.getByLabel("Build name").fill(name);
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog.getByText("(active)")).toBeVisible();
  await dialog.getByRole("button", { name: "Close" }).click();
}

/** Makes the active PoE 1 build dirty by changing the Bandit quest in Config. */
async function makeDirtyViaBandit(page: Page, bandit = "Oak"): Promise<void> {
  await openTab(page, "Config");
  await page.getByLabel("Bandit quest:").selectOption(bandit);
  await expect(page.getByText("Unsaved changes")).toBeVisible();
}

/** Equips custom item text into `slot` via the Items tab form. */
async function equipCustomItem(page: Page, slot: string, rawText: string): Promise<void> {
  await page.getByLabel("Item slot").selectOption(slot);
  await page.getByLabel("Custom item text").fill(rawText);
  await page.getByRole("button", { exact: true, name: "Equip" }).click();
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
  await page.getByPlaceholder("Search nodes...").fill(query);
  await page.getByRole("button", { name: "Next" }).click();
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

/** Confirms discarding unsaved changes via New Build and asserts the blank Lv 1 build loads. */
async function discardToNewBuild(page: Page): Promise<void> {
  await page.getByRole("button", { name: "New Build" }).click();
  await page.getByRole("button", { name: "Don't Save" }).click();
  await expectHeader(page, { className: "Marauder", level: 1 });
  await expect(page.getByText("Unsaved changes")).toBeHidden();
}

async function renameActiveSet(page: Page, label: string, renameTo: string): Promise<void> {
  await page.getByRole("button", { name: `Rename ${label}` }).click();
  await page.getByLabel(`New title for ${label}`).fill(renameTo);
  await page.getByRole("button", { exact: true, name: "Save" }).click();
}

/** The sets in a selector that can also contain a command. */
const SET_OPTIONS = "option:not([value='manage'])";

/** Deletes the active set and checks that the set count returns to 2. */
async function deleteActiveSet(page: Page, label: string, sets: Locator): Promise<void> {
  await page.getByRole("button", { name: `Delete ${label}` }).click();
  if (label === "Tree Spec") {
    await page.getByRole("button", { name: "Confirm delete Tree Spec" }).click();
  }
  await expect(sets.locator(SET_OPTIONS)).toHaveCount(2);
  await expect(sets).toHaveValue("2");
}

interface SetCrudOptions {
  readonly renameTo: string;
  readonly expectSet2: () => Promise<void>;
}

/** Creates set 3, renames it, deletes it, and checks that set 2 comes back. */
async function createRenameDelete(
  page: Page,
  label: string,
  { sets, options }: { readonly sets: Locator; readonly options: SetCrudOptions },
): Promise<void> {
  await page.getByRole("button", { name: `New ${label}` }).click();
  await expect(sets.locator(SET_OPTIONS)).toHaveCount(3);
  await expect(sets).toHaveValue("3");
  await renameActiveSet(page, label, options.renameTo);
  await expect(sets.locator(SET_OPTIONS).last()).toHaveText(options.renameTo);
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  await deleteActiveSet(page, label, sets);
  await expect(sets).not.toContainText(options.renameTo);
  await options.expectSet2();
}

/** Copies set 2 into set 3, checks the copy, deletes it, and checks that set 2 comes back. */
async function copyDelete(
  page: Page,
  label: string,
  { sets, options }: { readonly sets: Locator; readonly options: SetCrudOptions },
): Promise<void> {
  await page.getByRole("button", { name: `Copy ${label}` }).click();
  await expect(sets.locator(SET_OPTIONS)).toHaveCount(3);
  await expect(sets).toHaveValue("3");
  await expect(sets.locator(SET_OPTIONS).last()).toHaveText(/\(Copy\)$/u);
  await options.expectSet2();
  await deleteActiveSet(page, label, sets);
  await options.expectSet2();
}

/**
 * Exercises New -> Rename -> Delete and Copy -> Delete for a set selector (`label`). The build
 * must have two sets. `expectSet2` checks the content of set 2, which each delete of the active
 * set 3 restores and which Copy duplicates.
 */
async function exerciseSetCrud(page: Page, label: string, options: SetCrudOptions): Promise<void> {
  const sets = page.getByRole("combobox", { name: new RegExp(`^${escapeRegExp(label)}`, "u") });
  await expect(sets.locator(SET_OPTIONS)).toHaveCount(2);
  await createRenameDelete(page, label, { options, sets });
  await copyDelete(page, label, { options, sets });
}

/** Checks that the sidebar stat `label` (an exact label) shows exactly `value`. */
async function expectSidebarStat(page: Page, label: string, value: string): Promise<void> {
  const sidebar = page.getByRole("complementary", { name: "Build stats" });
  const term = page.getByRole("term").filter({
    hasText: new RegExp(`^${escapeRegExp(label)}$`, "u"),
  });
  const row = sidebar.locator(".stat-row").filter({ has: term });
  // A delta badge may follow the value, but no further digit may extend it.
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
  discardToNewBuild,
  equipCustomItem,
  expectHeader,
  escapeRegExp,
  exerciseSetCrud,
  expectCenteredNode,
  expectSidebarStat,
  isCanvasPainted,
  loadGameData,
  makeDirtyViaBandit,
  openBuildOnTab,
  openLoadedBuild,
  openLoadedPoe2Build,
  openTab,
  renameActiveSet,
  readText,
  saveBuildAs,
  searchAndClickTreeNode,
  submitImportText,
  switchGame,
};
