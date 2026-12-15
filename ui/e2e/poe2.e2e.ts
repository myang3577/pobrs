// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Wheel deltas read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { displayItem, editSlot, saveDisplayItem, slotSelect } from "./items/slot-support";
import {
  equipCustomItem,
  expectCenteredNode,
  expectHeader,
  expectSidebarStat,
  isCanvasPainted,
  openLoadedPoe2Build,
  openTab,
  searchAndClickTreeNode,
} from "./support";
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

const POE2_CHARM_TEXT = "Rarity: MAGIC\nStone Charm\n+250 to Armour";
const POE2_SWAP_WEAPON_TEXT = "Rarity: RARE\nSwap Staff\nChiming Staff\n+80 to maximum Life";
const POE2_RUNE_WEAPON_TEXT = [
  "Rarity: RARE",
  "Spirit Conduit",
  "Chiming Staff",
  "Sockets: S S",
  "Implicits: 0",
  "+10 to Intelligence",
].join("\n");

test("switches to PoE 2, loads data, imports build, and edits PoE 2 classes", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await expect(page.getByRole("button", { exact: true, name: "PoE 2" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );

  await page.getByLabel("Character class").selectOption("Monk");
  await page.getByRole("button", { name: "Continue" }).click();
  await expectHeader(page, { className: "Monk", level: 90 });
  await page.getByLabel("Ascendancy").selectOption("Invoker");
  await expectHeader(page, { ascendancy: "Invoker", className: "Monk", level: 90 });
});

test("displays PoE 2 Spirit, Deflect, and toggles Campaign Quests", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await expectSidebarStat(page, "Total Spirit", "100");
  await expectSidebarStat(page, "Deflect Chance", "12%");
  await expect(
    page.getByRole("complementary", { name: "Build stats" }).getByText("Spell Block Chance"),
  ).toBeHidden();

  await openTab(page, "Calcs");
  const spirit = page.getByRole("region", { exact: true, name: "Spirit" });
  await expect(spirit.getByRole("row", { name: /^Total/u })).toContainText("100");

  await openTab(page, "Configuration");
  const quests = page.getByRole("group").filter({ hasText: "Quest Rewards" });
  await expect(quests).toBeVisible();
  const beira = quests.getByRole("checkbox", { name: "Act 1: Clearfell" });
  await expect(beira).toBeChecked();
  await beira.uncheck();
  await expect(beira).not.toBeChecked();
  await expect(page.getByLabel("Is enemy Armour Broken?")).toBeVisible();
});

/** Turns the wheel over the tree with Alt down, which steps the allocation mode. */
async function wheelAllocMode(page: Page, deltaY: number): Promise<void> {
  await page.getByLabel("Passive tree").hover();
  await page.keyboard.down("Alt");
  await page.mouse.wheel(0, deltaY);
  await page.keyboard.up("Alt");
}

/** Waits until the tooltip of the centered node says that it is allocated. */
async function expectAllocatedNode(page: Page): Promise<void> {
  await expect(page.getByRole("tooltip")).toContainText(/Unallocating this node/u);
}

test("allocates Main and weapon set passives and keeps keystones on the main tree", async ({
  page,
}) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Tree");

  const canvas = page.getByLabel("Passive tree");
  await expect(canvas).toBeVisible();
  await expect(isCanvasPainted(canvas)).resolves.toBe(true);
  const band = page.getByRole("status").filter({ hasText: /^Allocating Weapon set/u });
  await expect(band).toBeHidden();

  const pointDisplay = page.getByRole("banner").getByRole("button", { name: /Passive points/u });
  const setOne = pointDisplay.locator('[data-point-kind="weapon-set-1"]');
  const setTwo = pointDisplay.locator('[data-point-kind="weapon-set-2"]');

  await wheelAllocMode(page, -100);
  await expect(band).toHaveText("Allocating Weapon set 1 Mode");
  await searchAndClickTreeNode(page, "normal 5", "normal 5");
  await expectAllocatedNode(page);
  await expect(setOne).toHaveText("1 / 24");

  // The global keystone cannot be allocated while connected to a weapon set node.
  await searchAndClickTreeNode(page, "normal 5", "normal 5");
  await expect(setOne).toHaveText("0 / 24");
  await wheelAllocMode(page, 100);
  await expect(band).toBeHidden();
  await searchAndClickTreeNode(page, "keystone 6", "keystone 6");
  await expectAllocatedNode(page);

  await wheelAllocMode(page, -100);
  await wheelAllocMode(page, -100);
  await expect(band).toHaveText("Allocating Weapon set 2 Mode");
  await searchAndClickTreeNode(page, "Attribute", "Attribute");
  const attributePopup = page.getByRole("dialog", { name: "Choose Attribute" });
  await attributePopup.getByLabel("Attribute").selectOption({ label: "Strength" });
  await attributePopup.getByRole("button", { name: "Allocate" }).click();
  await expect(setTwo).toHaveText("1 / 24");

  await searchAndClickTreeNode(page, "keystone 6", "keystone 6");
  await expect(page.getByRole("tooltip")).toContainText(
    "Cannot deallocate global keystones from weapon set 2",
  );
  await expectAllocatedNode(page);
});

test("chooses and switches the attribute of a PoE 2 attribute node", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Tree");
  const picker = page.getByRole("dialog", { name: "Choose Attribute" });

  // A click asks for the attribute.
  await searchAndClickTreeNode(page, "Attribute", "Attribute");
  await picker.getByLabel("Attribute").selectOption({ label: "Strength" });
  await picker.getByRole("button", { name: "Allocate" }).click();
  await expect(picker).toBeHidden();
  await expectSidebarStat(page, "Strength", "225");

  // A held key switches the allocated node without a question.
  await page.keyboard.down("d");
  const canvas = page.getByLabel("Passive tree");
  await canvas.click({ position: await expectCenteredNode(canvas, "Strength") });
  await page.keyboard.up("d");
  await expectSidebarStat(page, "Strength", "220");

  await page.getByRole("button", { name: "Undo" }).click();
  await expectSidebarStat(page, "Strength", "225");
});

test("equips a PoE 2 Charm and toggles Weapon Set I/II swap slots", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Items");

  await equipCustomItem(page, "Charm 1", POE2_CHARM_TEXT);
  await expectSidebarStat(page, "Armour", "15,450");

  await page.getByRole("checkbox", { name: "Activate Charm 1" }).uncheck();
  await expectSidebarStat(page, "Armour", "15,200");
  await expect(page.getByRole("checkbox", { name: "Activate Charm 1" })).not.toBeChecked();

  // As upstream, the slot list shows only the slots of the active weapon set.
  await expect(slotSelect(page, "Weapon 1 Swap")).toBeHidden();
  await page.getByRole("button", { name: "Weapon Set II" }).click();
  await expect(page.getByRole("button", { name: "Weapon Set II" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await equipCustomItem(page, "Weapon 1 Swap", POE2_SWAP_WEAPON_TEXT);
  await expectSidebarStat(page, "Total Life", "4,290");

  await page.getByRole("button", { exact: true, name: "Weapon Set I" }).click();
  await expect(slotSelect(page, "Weapon 1 Swap")).toBeHidden();
  await expectSidebarStat(page, "Total Life", "4,210");
});

test("sockets a PoE 2 Rune and updates Spirit and Item Card", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Items");

  await equipCustomItem(page, "Weapon 1", POE2_RUNE_WEAPON_TEXT);
  await expectSidebarStat(page, "Total Spirit", "100");
  await editSlot(page, "Weapon 1");
  const panel = displayItem(page);
  await expect(panel.getByLabel("Rune sockets")).toBeVisible();

  await panel.getByLabel("Rune #1").selectOption("Soul Core of Azcapa");
  await expect(panel.getByLabel("Socketed runes")).toContainText("Rune: Soul Core of Azcapa");
  await saveDisplayItem(page);
  await expectSidebarStat(page, "Total Spirit", "115");
});
