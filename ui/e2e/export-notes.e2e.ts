// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  discardToNewBuild,
  equipCustomItem,
  expectHeader,
  expectSidebarStat,
  openLoadedBuild,
  openLoadedPoe2Build,
  openTab,
  submitImportText,
} from "./support";
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

const MIN_SHARE_CODE_LENGTH = 20;

async function readClipboard(page: Page): Promise<string> {
  return page.evaluate(async () => navigator.clipboard.readText());
}

/** Generates a share code on the Import tab and returns it. */
async function generateShareCode(page: Page): Promise<string> {
  await openTab(page, "Import");
  await page.getByRole("button", { exact: true, name: "Generate" }).click();
  const code = page.getByRole("textbox", { exact: true, name: "Code" });
  await expect(code).not.toHaveValue("");
  return code.inputValue();
}

test("opens Export modal with share code, collapsible XML, and copy buttons", async ({
  context,
  page,
}) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await openLoadedBuild(page);

  await page.getByRole("button", { name: "Export" }).click();
  const dialog = page.getByRole("dialog", { name: "Export build" });
  await expect(dialog).toBeVisible();

  const shareCode = await dialog.getByLabel("Share code", { exact: true }).inputValue();
  expect(shareCode.length).toBeGreaterThan(MIN_SHARE_CODE_LENGTH);

  await dialog.getByRole("button", { name: "Copy share code" }).click();
  await expect.poll(async () => readClipboard(page)).toBe(shareCode);

  await dialog.getByText("Build XML").click();
  const xml = await dialog.getByRole("textbox", { name: "Build XML" }).inputValue();
  expect(xml).toContain("<PathOfBuilding>");
  await dialog.getByRole("button", { name: "Copy build XML" }).click();
  await expect.poll(async () => readClipboard(page)).toBe(xml);

  await dialog.getByRole("button", { name: "Close" }).click();
  await expect(dialog).toBeHidden();
});

// The mock export embeds the build view as JSON, so these round trips cover the UI flow only. The
// Rust share code tests in `pob-app` cover the real XML and share code codec.
test("round-trips edited build state through share code export and re-import", async ({ page }) => {
  await openLoadedBuild(page);

  // Edit header, config, items, skills, and notes before exporting.
  const level = page.getByLabel("Character level");
  await level.fill("96");
  await level.press("Enter");
  await openTab(page, "Config");
  await page.getByLabel("Bandit quest:").selectOption("Oak");

  await openTab(page, "Items");
  await equipCustomItem(
    page,
    "Amulet",
    "Rarity: RARE\nRoundtrip Charm\nJade Amulet\n+50 to maximum Life",
  );

  await openTab(page, "Skills");
  await page.getByLabel("New group label").fill("Roundtrip Aura");
  await page.getByRole("button", { name: "+ Add Skill Group" }).click();

  await openTab(page, "Notes");
  await page.getByLabel("Build notes").fill("Persisted round-trip notes");

  const shareCode = await generateShareCode(page);

  // Replace with a blank build, then re-import the exported share code.
  await discardToNewBuild(page);

  await submitImportText(page, shareCode);
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 96 });
  await expectSidebarStat(page, "Total Life", "4,372");

  await openTab(page, "Config");
  await expect(page.getByLabel("Bandit quest:")).toHaveValue("Oak");

  await openTab(page, "Skills");
  await expect(page.getByLabel("Enable skill group Roundtrip Aura")).toBeVisible();

  await openTab(page, "Items");
  await expect(
    page.getByRole("button", { name: "Amulet: Roundtrip Charm — Jade Amulet" }),
  ).toBeVisible();

  await openTab(page, "Notes");
  await expect(page.getByLabel("Build notes")).toHaveValue("Persisted round-trip notes");
});

test("round-trips an edited PoE 2 build through share code export and re-import", async ({
  page,
}) => {
  await openLoadedPoe2Build(page);
  await page.getByLabel("Character class").selectOption("Monk");
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByLabel("Ascendancy").selectOption("Invoker");
  await expectHeader(page, { ascendancy: "Invoker", className: "Monk", level: 90 });

  await openTab(page, "Notes");
  await page.getByLabel("Build notes").fill("PoE 2 round-trip notes");

  const shareCode = await generateShareCode(page);
  await page.getByRole("button", { name: "New Build" }).click();
  await page.getByRole("button", { name: "Don't Save" }).click();
  await expectHeader(page, { className: "Warrior", level: 1 });

  await submitImportText(page, shareCode);
  await expectHeader(page, { ascendancy: "Invoker", className: "Monk", level: 90 });
  await expect(page.getByRole("button", { exact: true, name: "PoE 2" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expectSidebarStat(page, "Total Spirit", "100");
  await openTab(page, "Notes");
  await expect(page.getByLabel("Build notes")).toHaveValue("PoE 2 round-trip notes");
});

test("shows invalid input and clear error banners on invalid share code and malformed XML", async ({
  page,
}) => {
  await openLoadedBuild(page);
  await openTab(page, "Import");

  // As upstream, the box tells that the text is not valid, and Import stays off.
  await page.getByLabel("To import a build, enter URL or code here:").fill("short");
  await expect(page.getByText("Invalid input")).toBeVisible();
  await expect(page.getByRole("button", { exact: true, name: "Import" })).toBeDisabled();

  await submitImportText(page, "YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXo=");
  await expect(page.getByRole("alert")).toContainText("invalid share code");

  await submitImportText(page, "<UnknownRoot/>");
  await expect(page.getByRole("alert")).toContainText("invalid build XML");

  // Active build remains intact after failed imports.
  await expectHeader(page, { ascendancy: "Juggernaut", className: "Marauder", level: 90 });
});

test("makes notes part of the build while typing, colors them, and supports Undo/Redo", async ({
  page,
}) => {
  await openLoadedBuild(page);
  await openTab(page, "Notes");

  const notes = page.getByLabel("Build notes");
  const originalNotes = await notes.inputValue();
  await notes.fill("Bossing checklist:\n- Swap to Ruby Flask");
  await expect(page.getByText("Unsaved changes")).toBeVisible();

  await openTab(page, "Config");
  await openTab(page, "Notes");
  await expect(notes).toHaveValue("Bossing checklist:\n- Swap to Ruby Flask");

  await page.getByRole("button", { name: "Undo" }).click();
  await expect(notes).toHaveValue(originalNotes);
  await page.getByRole("button", { name: "Redo" }).click();
  await expect(notes).toHaveValue("Bossing checklist:\n- Swap to Ruby Flask");

  // As upstream, the codes are hidden at first and the colored text stays editable.
  await notes.fill("Ruby");
  await notes.selectText();
  await page.getByRole("button", { exact: true, name: "FIRE" }).click();
  await expect(notes).toHaveValue("Ruby");
  await expect(page.locator(".notes-text pre").getByText("Ruby", { exact: true })).toHaveCSS(
    "color",
    "rgb(185, 113, 35)",
  );
  await page.getByRole("button", { name: "Show Color Codes" }).click();
  await expect(notes).toHaveValue("^xB97123Ruby^7");
  await notes.press("ControlOrMeta+z");
  await expect(notes).toHaveValue("Ruby");
});
