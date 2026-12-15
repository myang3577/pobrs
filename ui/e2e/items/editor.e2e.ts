// E2E tests use Playwright's test/expect API and cover the full Items tab.
/* oxlint-disable eslint/max-lines, eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  displayItem,
  dragRareTemplateToPool,
  editSlot,
  expectDisplayText,
  expectEmptySlot,
  expectSlotItem,
  saveDisplayItem,
  slotSelect,
  unequipSlot,
} from "./slot-support";
import {
  equipCustomItem,
  expectSidebarStat,
  openBuildOnTab,
  openLoadedPoe2Build,
  openTab,
} from "../support";
import { exerciseSetCrud, selectTreeSpec } from "../helpers/set-support";
import { expect, test } from "@playwright/test";

const CUSTOM_BELT_TEXT = "Rarity: RARE\nTitan Sash\nHeavy Belt\n+90 to maximum Life";
const GRANITE_FLASK_TEXT = "Rarity: MAGIC\nGranite Flask\n+1500 to Armour";
const MULTI_VARIANT_TEXT = [
  "Rarity: UNIQUE",
  "Ember Mantle",
  "Simple Robe",
  "Variant: Fire",
  "Variant: Cold",
  "Has Alt Variant: true",
  "Selected Variant: 1",
  "Selected Alt Variant: 2",
  "Base Variant: Vaal Regalia",
  "Base Variant: Astral Plate",
  "Selected Base Variant: 1",
  "Implicits: 0",
  "{variant:1}{range:0.5}+(40-80) to maximum Life",
  "{variant:2}{range:0.5}+(20-40) to Strength",
].join("\n");

test("selects a slot, equips custom item, and unequips it", async ({ page }) => {
  await openBuildOnTab(page, "Items");

  await equipCustomItem(page, "Belt", CUSTOM_BELT_TEXT);
  await expectSlotItem(page, "Belt", "Titan Sash — Heavy Belt");
  await expectSidebarStat(page, "Total Life", "4,300");

  const panel = displayItem(page);
  await editSlot(page, "Ring 1");
  const ringCard = panel.getByLabel("Item card");
  await expect(ringCard).toContainText("Doom Bite");
  const modToggle = ringCard.locator("button.item-mod-toggle").first();
  const modColor = await modToggle.evaluate((el) => getComputedStyle(el).color);
  await modToggle.hover();
  await expect(modToggle).toHaveCSS("color", modColor);
  await panel.getByRole("button", { name: "Cancel" }).click();

  await editSlot(page, "Belt");
  await expect(panel.getByLabel("Item card")).toContainText("Titan Sash");
  await panel.getByRole("button", { name: "Cancel" }).click();

  await unequipSlot(page, "Belt");
  await expectEmptySlot(page, "Belt");
  await expectSidebarStat(page, "Total Life", "4,210");
});

test("crafts a new item from a base and adds it to the build into a free slot", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");

  await displayItem(page).getByRole("button", { name: "Craft item..." }).click();
  const dialog = page.getByRole("dialog", { name: "Craft Item" });
  await dialog.getByLabel("Type:").selectOption("Ring");
  await dialog.getByLabel("Base:").selectOption("Opal Ring");
  await dialog.getByRole("button", { exact: true, name: "Create" }).click();
  await expect(displayItem(page).getByLabel("Item card")).toContainText("Opal Ring");

  await saveDisplayItem(page);
  await expectSlotItem(page, "Ring 2", /Opal Ring/u);
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await expect(pool).toContainText("Opal Ring");
});

test("filters item database, previews hover diff, sorts, and Ctrl+clicks to equip", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");

  const list = page.getByRole("list", { name: "Unique items" });
  await expect(
    list.getByRole("button", { exact: true, name: "Headhunter, Leather Belt" }),
  ).toBeVisible();

  await page.getByLabel("Unique item type").selectOption("Belt");
  const headhunter = list.getByRole("button", { exact: true, name: "Headhunter, Leather Belt" });
  await headhunter.hover();
  await expect(headhunter).toHaveCSS("color", "rgb(175, 96, 37)");
  const diff = page.getByLabel("Item stat diff preview");
  await expect(diff).toBeVisible();
  await expect(diff).toContainText("Equip in Belt");
  await expect(diff).toContainText("+48 Strength");

  await page.getByLabel("Unique item type").selectOption("");
  await page.getByLabel("Unique slot").selectOption("Ring");
  await expect(
    list.getByRole("button", { exact: true, name: "Kalandra's Touch, Ring" }),
  ).toBeVisible();
  await list
    .getByRole("button", { exact: true, name: "Kalandra's Touch, Ring" })
    .click({ modifiers: ["ControlOrMeta", "Shift"] });
  await expectSlotItem(page, "Ring 2", /Kalandra's Touch/u);

  await page.getByLabel("Unique slot").selectOption("Belt");
  await page.getByLabel("Unique sort stat").selectOption("Life");
  await list
    .getByRole("button")
    .first()
    .click({ modifiers: ["ControlOrMeta"] });

  await expect(slotSelect(page, "Belt")).not.toHaveValue("");
});

test("crafts an item in the display item across quality, influences, anoint, catalyst, and mods", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");

  await editSlot(page, "Ring 1");
  const panel = displayItem(page);
  const quality = panel.getByLabel("Item quality");
  await quality.fill("20");
  await quality.press("Enter");
  await expectDisplayText(page, /Quality: \+20%/u);

  await panel.getByLabel("Influence 1").selectOption("Shaper");
  await expect(panel.getByLabel("Influence 1")).toHaveValue("Shaper");

  await panel.getByLabel("Item catalyst").selectOption("Fertile");
  await expect(panel.getByLabel("Item catalyst")).toHaveValue("Fertile");
  await expect(panel.getByRole("button", { name: "Anoint..." })).toBeHidden();

  await panel.getByRole("button", { name: "Add modifier..." }).click();
  const addDialog = page.getByRole("dialog", { name: "Add Modifier to Item" });
  await addDialog.getByLabel("Source:").selectOption("Custom");
  await addDialog.getByLabel("Modifier:").fill("+35 to maximum Life");
  await addDialog.getByRole("button", { exact: true, name: "Add" }).click();
  await expect(addDialog).toBeHidden();
  await expect(panel.getByRole("list", { name: "Custom modifiers" })).toContainText(
    "Custom:+35 to maximum Life",
  );
  // The build gets the edits only with Save.
  await expectSlotItem(page, "Ring 1", "Doom Bite — Steel Ring");
  await expectSidebarStat(page, "Total Life", "4,210");
  await saveDisplayItem(page);
  await expectSlotItem(page, "Ring 1", "Doom Bite — Steel Ring");
  await expectSidebarStat(page, "Total Life", "4,245");

  await equipCustomItem(
    page,
    "Amulet",
    "Rarity: RARE\nAmber Charm\nCitrine Amulet\n+20 to Strength",
  );
  await editSlot(page, "Amulet");
  await panel.getByRole("button", { name: "Anoint..." }).click();
  const dialog = page.getByRole("dialog", { name: "Anoint Item" });
  await dialog.getByLabel("Search anoint notable").fill("notable 4");
  await dialog
    .getByRole("list", { name: "Anoint notable options" })
    .getByRole("button")
    .first()
    .click();
  await dialog.getByRole("button", { name: /^Anoint .*notable 4/iu }).click();
  await expect(dialog).toBeHidden();
  await expectDisplayText(page, /Allocates .*notable 4/iu);
});

test("ranks anoints by impact in the Anoint Item dialog and applies the top notable", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");

  await equipCustomItem(
    page,
    "Amulet",
    "Rarity: RARE\nAmber Charm\nCitrine Amulet\n+20 to Strength",
  );
  await editSlot(page, "Amulet");
  await displayItem(page).getByRole("button", { name: "Anoint..." }).click();
  const dialog = page.getByRole("dialog", { name: "Anoint Item" });

  await dialog.getByRole("checkbox", { name: "Rank anoints by impact" }).check();
  const rankedList = dialog.getByRole("list", { name: "Ranked anoint options" });
  await expect(rankedList).toBeVisible();
  await expect(rankedList.getByLabel("Anoint recipe").first()).toContainText(
    "Crimson • Black • Violet",
  );
  await expect(rankedList.getByLabel("Anoint impact delta").first()).toBeVisible();

  await dialog.getByLabel("Anoint rank stat").selectOption("life");
  await expect(rankedList.getByRole("button").first()).toContainText("Discipline and Training");
  await rankedList.getByRole("button").first().click();
  await dialog.getByRole("button", { name: "Anoint Discipline and Training" }).click();

  await expect(dialog).toBeHidden();
  await expectDisplayText(page, /Allocates Discipline and Training/u);
});

test("adjusts ModRange slider and switches Variant, Alt Variant, and Base Variant", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");
  await equipCustomItem(page, "Body Armour", MULTI_VARIANT_TEXT);
  await editSlot(page, "Body Armour");

  await displayItem(page)
    .getByLabel("Modifier line")
    .selectOption({ label: "+(40-80) to maximum Life" });
  const slider = displayItem(page).getByLabel("Modifier roll");
  await expect(slider).toBeVisible();
  await slider.fill("100");
  await slider.blur();
  await expectDisplayText(page, /\{range:1\}/u);

  const primary = page.getByLabel("Primary item variant");
  await primary.selectOption("2");
  await expect(primary).toHaveValue("2");

  const alt = page.getByLabel("Alt Variant");
  await alt.selectOption("1");
  await expect(alt).toHaveValue("1");

  const baseVariant = page.getByLabel("Base item variant");
  await baseVariant.selectOption("2");
  await expect(baseVariant).toHaveValue("2");
});

test("manages Item Pool sort, Ctrl+click equip, and toolbar Delete with confirmation", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");
  const pool = await dragRareTemplateToPool(page, "Life Belt, Leather Belt");
  const beltRow = pool.getByRole("button", { name: /^Life Belt, Leather Belt/u });
  await expect(beltRow).toBeVisible();

  await pool.getByRole("button", { name: "Sort" }).click();
  await beltRow.click({ modifiers: ["ControlOrMeta"] });
  await expectSlotItem(page, "Belt", "Life Belt — Leather Belt");

  await pool.getByRole("button", { exact: true, name: "Doom Bite, Steel Ring" }).click();
  await pool.getByRole("button", { exact: true, name: "Delete" }).click();
  const dialog = page.getByRole("dialog", { name: "Delete Item" });
  await dialog.getByRole("button", { exact: true, name: "Delete" }).click();
  await expectEmptySlot(page, "Ring 1");
});

test("toggles Flasks and runs Item Set CRUD with independent per-set equipment", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");

  await equipCustomItem(page, "Flask 1", GRANITE_FLASK_TEXT);
  await expectSidebarStat(page, "Armour", "16,700");

  await page.getByRole("checkbox", { name: "Activate Flask 1" }).uncheck();
  await expectSidebarStat(page, "Armour", "15,200");

  await page.getByRole("checkbox", { name: "Activate Flask 1" }).check();
  await expectSidebarStat(page, "Armour", "16,700");

  // Verify independent equipment per Item Set.
  await selectTreeSpec(page, "second", "Item set:");
  await expectEmptySlot(page, "Ring 1");
  await equipCustomItem(page, "Belt", CUSTOM_BELT_TEXT);
  await expectSlotItem(page, "Belt", "Titan Sash — Heavy Belt");

  await selectTreeSpec(page, "first", "Item set:");
  await expectSlotItem(page, "Ring 1", "Doom Bite — Steel Ring");
  await expectEmptySlot(page, "Belt");

  await exerciseSetCrud(page, "Item Set", {
    expectSet2: async () => {
      await expectSlotItem(page, "Belt", "Titan Sash — Heavy Belt");
      await expectEmptySlot(page, "Ring 1");
    },
    renameTo: "Endgame",
  });
});

test("crafts a rare item with its affix drop-downs and Roll: sliders", async ({ page }) => {
  await openBuildOnTab(page, "Items");

  const panel = displayItem(page);
  await panel.getByRole("button", { name: "Craft item..." }).click();
  const dialog = page.getByRole("dialog", { name: "Craft Item" });
  await dialog.getByLabel("Rarity:").selectOption("RARE");
  await dialog.getByLabel("Type:").selectOption("Ring");
  await dialog.getByLabel("Base:").selectOption("Opal Ring");
  await dialog.getByRole("button", { exact: true, name: "Create" }).click();

  await expect(panel.getByText("Modifier sorting:")).toBeVisible();
  // A rare item has 3 prefix and 3 suffix slots.
  const slotsPerType = 3;
  await expect(panel.getByLabel(/^Prefix \d$/u)).toHaveCount(slotsPerType);
  await expect(panel.getByLabel(/^Suffix \d$/u)).toHaveCount(slotsPerType);
  await panel.getByLabel("Prefix 1", { exact: true }).selectOption({ label: "+# to maximum Life" });
  await expectDisplayText(page, /Prefix: \{range:0\.5\}IncreasedLife8/u);

  const roll = panel.getByLabel("Prefix 1 roll");
  await roll.fill("1000");
  await roll.blur();
  await expectDisplayText(page, /Prefix: \{range:1\}IncreasedLife9/u);
  // A group in one slot leaves the drop-downs of the other slots.
  await expect(panel.getByLabel("Prefix 2", { exact: true }).locator("option")).not.toContainText([
    "+# to maximum Life",
  ]);

  await panel.getByLabel("Prefix 1", { exact: true }).selectOption({ label: "None" });
  await expectDisplayText(page, /Prefix: None\nPrefix: None\nPrefix: None/u);
});

test("browses PoE 1 Viscera database and uses PoE 2 database buttons", async ({ page }) => {
  await openBuildOnTab(page, "Items");

  await page.getByLabel("Import from:").selectOption("Viscera");
  const viscera = page.getByRole("list", { name: "Viscera items" });
  await expect(
    viscera.getByRole("button", { exact: true, name: "Lesser Scorched Arm" }),
  ).toBeVisible();
  await page.getByLabel("Viscera slot").selectOption("Head");
  await expect(
    viscera.getByRole("button", { exact: true, name: "Lesser Severed Rhoa Head" }),
  ).toBeVisible();

  await openLoadedPoe2Build(page);
  await openTab(page, "Items");
  await expect(page.getByRole("button", { exact: true, name: "Uniques" })).toBeVisible();
  await expect(page.getByRole("button", { exact: true, name: "Rare Templates" })).toBeVisible();
  await expect(page.getByLabel("Import from:")).toBeHidden();
});

test("uses Enchant Item, Corrupt Item, and Add Implicit dialogs in PoE 1 and PoE 2", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");

  // PoE 1 Helmet: Enchant Item, Add Implicit, and Corrupt Item dialogs.
  await equipCustomItem(
    page,
    "Helmet",
    "Rarity: RARE\nEmber Crown\nHubris Circlet\nImplicits: 0\n+50 to maximum Life",
  );
  await editSlot(page, "Helmet");
  const panel = displayItem(page);
  await expect(panel.getByRole("checkbox", { name: "Corrupted" })).toBeHidden();

  await panel.getByRole("button", { name: "Change Enchantment..." }).click();
  const enchantDialog = page.getByRole("dialog", { name: "Enchant Item" });
  await enchantDialog.getByLabel("Skill:").selectOption("Fireball");
  await enchantDialog.getByRole("button", { exact: true, name: "Enchant" }).click();
  await expect(enchantDialog).toBeHidden();
  await expectDisplayText(page, /\{crafted\}40% increased Fireball Damage/u);

  await panel.getByLabel("Influence 1").selectOption("Searing Exarch");
  await panel.getByRole("button", { name: "Add Implicit..." }).click();
  const implicitDialog = page.getByRole("dialog", { name: "Add Implicit to Item" });
  await implicitDialog.getByLabel("Source:").selectOption("custom");
  await implicitDialog.getByLabel("Modifier:").fill("+12% to Lightning Resistance");
  await implicitDialog.getByRole("button", { exact: true, name: "Add" }).click();
  await expect(implicitDialog).toBeHidden();
  await expectDisplayText(page, /\{custom\}\+12% to Lightning Resistance/u);

  await panel.getByRole("button", { name: "Corrupt..." }).click();
  const corruptDialog = page.getByRole("dialog", { name: "Corrupt Item" });
  await corruptDialog.getByLabel("Implicit #1:").selectOption("MockCorruptLife");
  await corruptDialog.getByRole("button", { exact: true, name: "Corrupt" }).click();
  await expect(corruptDialog).toBeHidden();
  await expectDisplayText(page, /\+\(20-30\) to maximum Life/u);
  await expectDisplayText(page, /^Corrupted$/mu);
  await panel.getByRole("button", { name: "Cancel" }).click();

  // PoE 2 Helmet: Corrupted Item dialog replaces enchants and uses "Corrupted" button.
  await openLoadedPoe2Build(page);
  await openTab(page, "Items");
  await equipCustomItem(
    page,
    "Helmet",
    "Rarity: RARE\nBone Helm\nTwig Circlet\nImplicits: 0\n+40 to maximum Life",
  );
  await editSlot(page, "Helmet");
  await panel.getByRole("button", { name: "Corrupt..." }).click();
  const poe2Dialog = page.getByRole("dialog", { name: "Corrupted Item" });
  await poe2Dialog.getByLabel("Enchant #1:").selectOption("MockPoe2CorruptSpirit");
  await poe2Dialog.getByRole("button", { exact: true, name: "Corrupted" }).click();
  await expect(poe2Dialog).toBeHidden();
  await expectDisplayText(page, /\{enchant\}\+10 to Spirit/u);
});
