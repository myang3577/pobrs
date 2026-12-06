// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { equipCustomItem, exerciseSetCrud, expectSidebarStat, openBuildOnTab } from "./support";
import { expect, test } from "@playwright/test";

const CUSTOM_BELT_TEXT = "Rarity: RARE\nTitan Sash\nHeavy Belt\n+90 to maximum Life";
const DUPLICATED_POOL_COUNT = 2;
const POOL_BELT_TEXT = "Rarity: RARE\nTitan Cord\nLeather Belt\n+60 to maximum Life";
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

test("selects a PaperDoll slot, equips custom item, and unequips it", async ({ page }) => {
  await openBuildOnTab(page, "Items");

  await equipCustomItem(page, "Belt", CUSTOM_BELT_TEXT);
  const beltSlot = page.getByRole("button", { name: "Belt: Titan Sash — Heavy Belt" });
  const ringSlot = page.getByRole("button", { name: "Ring 1: Doom Bite — Steel Ring" });
  await expect(beltSlot).toBeVisible();
  await expectSidebarStat(page, "Life", "4,300");

  await ringSlot.click();
  await expect(ringSlot).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByLabel("Item text", { exact: true })).toContainText("Doom Bite");

  await beltSlot.click();
  await expect(beltSlot).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByLabel("Item text", { exact: true })).toContainText("Titan Sash");

  await page.getByRole("button", { name: "Unequip Belt" }).click();
  await expect(page.getByRole("button", { name: "Belt: empty" })).toBeVisible();
  await expectSidebarStat(page, "Life", "4,210");
});

test("filters BaseItemPicker, adds to pool, and equips a created base item", async ({ page }) => {
  await openBuildOnTab(page, "Items");

  await page.getByRole("button", { name: "Create from Base" }).click();
  await page.getByLabel("Base item type").selectOption("Ring");
  await page.getByLabel("Search base items").fill("Opal");

  const list = page.getByRole("list", { name: "Base items" });
  await expect(list.getByRole("button", { name: /^Opal Ring\b/u })).toBeVisible();
  await list.getByRole("button", { name: "Add Opal Ring to item pool" }).click();
  await list.getByRole("button", { name: "Equip Opal Ring to Ring 1" }).click();

  await expect(page.getByRole("button", { name: /Ring 1: .*Opal Ring/u })).toBeVisible();
  const pool = page.getByRole("region", { name: "Item and jewel pool" });
  await expect(pool).toContainText("Opal Ring");
});

test("filters UniqueBrowser, previews target-slot hover diff, ranks, and equips or pools", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");

  await page.getByRole("button", { name: "Browse Uniques" }).click();
  const list = page.getByRole("list", { name: "Unique items" });
  await expect(list.getByRole("button", { name: /^Headhunter \(/u })).toBeVisible();

  await page.getByLabel("Unique item type").selectOption("Belt");
  await list.getByRole("button", { name: /^Headhunter \(/u }).hover();
  const diff = page.getByLabel("Item stat diff preview");
  await expect(diff).toBeVisible();
  await expect(diff).toContainText("Equip in Belt");
  await expect(diff).toContainText("+48 Strength");

  await page.getByLabel("Unique item type").selectOption("");
  await page.getByLabel("Unique target slot").selectOption("Ring 2");
  await expect(list.getByRole("button", { name: /^Kalandra's Touch \(/u })).toBeVisible();
  await list.getByRole("button", { name: "Add Kalandra's Touch to item pool" }).click();
  await expect(page.getByRole("region", { name: "Item and jewel pool" })).toContainText(
    "Kalandra's Touch",
  );

  await page.getByLabel("Unique target slot").selectOption("Belt");
  await page.getByLabel("Rank uniques by impact").check();
  await page.getByLabel("Unique rank stat").selectOption("life");
  await expect(list.getByLabel("Unique impact delta").first()).toBeVisible();
  await list
    .getByRole("button", { name: /^Equip .* to Belt$/u })
    .first()
    .click();

  await expect(page.getByRole("button", { name: /^Belt: (?!empty)/u })).toBeVisible();
});

test("crafts an item in ItemCraftWorkbench across rarity, quality, flags, anoint, catalyst, base, and mods", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");

  await page.getByRole("button", { name: "Craft item" }).click();
  const workbench = page.getByLabel("Item crafting workbench");
  await expect(workbench).toBeVisible();

  await workbench.getByLabel("Item rarity").selectOption("MAGIC");
  await expect(workbench.getByLabel("Item rarity")).toHaveValue("MAGIC");
  await workbench.getByLabel("Item rarity").selectOption("RARE");

  await workbench.getByRole("button", { name: "Set quality to 20" }).click();
  await expect(workbench.getByLabel("Item quality")).toHaveValue("20");

  await workbench.getByRole("checkbox", { name: "Corrupted" }).check();
  await expect(workbench.getByRole("checkbox", { name: "Corrupted" })).toBeChecked();

  await workbench.getByLabel("Item catalyst").selectOption("Fertile");
  await expect(workbench.getByLabel("Item catalyst")).toHaveValue("Fertile");
  await expect(workbench.getByLabel("Search anoint notable")).toBeHidden();

  await workbench.getByRole("button", { name: "Swap base" }).click();
  await workbench.getByRole("button", { name: /Opal Ring/u }).click();
  await expect(page.getByRole("button", { name: /Ring 1: .*Opal Ring/u })).toBeVisible();

  await workbench.getByLabel("New modifier text").fill("+35 to maximum Life");
  await workbench.getByRole("button", { name: "Add mod" }).click();
  await expect(workbench.getByRole("list", { name: "Item modifiers" })).toContainText(
    "+35 to maximum Life",
  );
  await expectSidebarStat(page, "Life", "4,245");

  await workbench.getByRole("button", { name: "Remove modifier +35 to maximum Life" }).click();
  await expectSidebarStat(page, "Life", "4,210");

  await equipCustomItem(
    page,
    "Amulet",
    "Rarity: RARE\nAmber Charm\nCitrine Amulet\n+20 to Strength",
  );
  await expect(
    page.getByRole("button", { name: "Amulet: Amber Charm — Citrine Amulet" }),
  ).toBeVisible();
  await workbench.getByLabel("Search anoint notable").fill("notable 4");
  await workbench.getByRole("button", { name: /notable 4/u }).click();
  await expect(workbench.getByRole("button", { name: "Clear anoint" })).toBeVisible();
});

test("ranks anoints by impact in AnointPicker and applies the top notable", async ({ page }) => {
  await openBuildOnTab(page, "Items");

  await equipCustomItem(
    page,
    "Amulet",
    "Rarity: RARE\nAmber Charm\nCitrine Amulet\n+20 to Strength",
  );
  await page.getByRole("button", { name: "Craft item" }).click();
  const workbench = page.getByLabel("Item crafting workbench");

  await workbench.getByRole("checkbox", { name: "Rank anoints by impact" }).check();
  const rankedList = workbench.getByRole("list", { name: "Ranked anoint options" });
  await expect(rankedList).toBeVisible();
  await expect(rankedList.getByLabel("Anoint recipe").first()).toContainText(
    "Crimson • Black • Violet",
  );
  await expect(rankedList.getByLabel("Anoint impact delta").first()).toBeVisible();

  await workbench.getByLabel("Anoint rank stat").selectOption("life");
  await expect(rankedList.getByRole("button").first()).toContainText("Discipline and Training");
  await rankedList.getByRole("button").first().click();

  await expect(workbench.getByRole("button", { name: "Clear anoint" })).toBeVisible();
  await expect(page.getByLabel("Item text", { exact: true })).toContainText(
    "Allocates Discipline and Training",
  );
});

test("adjusts ModRange slider and switches Variant, Alt Variant, and Base Variant", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");
  await equipCustomItem(page, "Body Armour", MULTI_VARIANT_TEXT);

  const slider = page.getByLabel(/Roll for \+\(40-80\) to maximum Life/u);
  await expect(slider).toBeVisible();
  await slider.fill("100");
  await slider.blur();
  await expect(page.getByLabel("Item text", { exact: true })).toContainText("{range:1}");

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

test("manages Item Pool add, duplicate, equip to slot, and confirmed delete", async ({ page }) => {
  await openBuildOnTab(page, "Items");
  const pool = page.getByRole("region", { name: "Item and jewel pool" });

  await pool.getByLabel("Pool item text").fill(POOL_BELT_TEXT);
  await pool.getByRole("button", { name: "Add to pool" }).click();
  await expect(
    pool.getByRole("button", { exact: true, name: "Titan Cord — Leather Belt" }),
  ).toBeVisible();

  await pool.getByRole("button", { name: "Duplicate Titan Cord — Leather Belt" }).click();
  const equipSelects = pool.getByLabel("Equip Titan Cord — Leather Belt to slot");
  await expect(equipSelects).toHaveCount(DUPLICATED_POOL_COUNT);

  await equipSelects.first().selectOption("Belt");
  await expect(page.getByRole("button", { name: "Belt: Titan Cord — Leather Belt" })).toBeVisible();

  await pool.getByRole("button", { name: "All Items" }).click();
  await pool.getByRole("button", { name: "Delete Doom Bite — Steel Ring" }).click();
  await pool.getByRole("button", { name: "Confirm delete Doom Bite — Steel Ring" }).click();
  await expect(page.getByRole("button", { name: "Ring 1: empty" })).toBeVisible();
});

test("toggles Flasks and runs Item Set CRUD with independent per-set equipment", async ({
  page,
}) => {
  await openBuildOnTab(page, "Items");

  await equipCustomItem(page, "Flask 1", GRANITE_FLASK_TEXT);
  await expectSidebarStat(page, "Armour", "16,700");

  await page.getByRole("checkbox", { name: "Active Flask 1" }).uncheck();
  await expectSidebarStat(page, "Armour", "15,200");

  await page.getByRole("checkbox", { name: "Toggle Flask 1" }).check();
  await expectSidebarStat(page, "Armour", "16,700");

  // Verify independent equipment per Item Set.
  const sets = page.getByRole("combobox", { name: /^Item Set/u });
  await sets.selectOption("2");
  await expect(page.getByRole("button", { name: "Ring 1: empty" })).toBeVisible();
  await equipCustomItem(page, "Belt", CUSTOM_BELT_TEXT);
  await expect(page.getByRole("button", { name: "Belt: Titan Sash — Heavy Belt" })).toBeVisible();

  await sets.selectOption("1");
  await expect(page.getByRole("button", { name: "Ring 1: Doom Bite — Steel Ring" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Belt: empty" })).toBeVisible();

  await exerciseSetCrud(page, "Item Set", {
    expectSet2: async () => {
      await expect(
        page.getByRole("button", { name: "Belt: Titan Sash — Heavy Belt" }),
      ).toBeVisible();
      await expect(page.getByRole("button", { name: "Ring 1: empty" })).toBeVisible();
    },
    renameTo: "Endgame",
  });
});
