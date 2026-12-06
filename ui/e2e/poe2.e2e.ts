// E2E tests use Playwright's test/expect API with mutable page handles.
/* oxlint-disable eslint/max-statements, vitest/prefer-importing-vitest-globals */

// Playwright page fixtures are mutable browser handles.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  equipCustomItem,
  isCanvasPainted,
  openLoadedPoe2Build,
  openTab,
  searchAndClickTreeNode,
  sidebarStatRow,
} from "./support";
import { expect, test } from "@playwright/test";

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

test("switches to PoE 2, loads data, imports build, and edits PoE 2 classes without Bandit", async ({
  page,
}) => {
  await openLoadedPoe2Build(page);
  await expect(page.getByRole("button", { exact: true, name: "PoE 2" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(page.getByLabel("Bandit")).toBeHidden();

  await page.getByLabel("Character class").selectOption("Monk");
  await expect(page.getByText("Monk · Lv 90")).toBeVisible();
  await page.getByLabel("Ascendancy").selectOption("Invoker");
  await expect(page.getByText("Monk / Invoker · Lv 90")).toBeVisible();
});

test("displays PoE 2 Spirit, Deflect, and toggles Campaign Quests", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await expect(sidebarStatRow(page, "Spirit")).toContainText("100 (40 unreserved)");
  await expect(sidebarStatRow(page, "Deflect Chance")).toContainText("12%");
  await expect(
    page.getByRole("complementary", { name: "Build stats" }).getByText("Spell Block Chance"),
  ).toBeHidden();

  await openTab(page, "Calcs");
  const defenceCard = page.getByRole("region", { name: "Defence and Mitigation card" });
  await expect(defenceCard).toContainText("Spirit");
  await expect(defenceCard).toContainText("Deflect Chance");

  await openTab(page, "Config");
  const quests = page.getByRole("group", { name: "Campaign quests" });
  await expect(quests).toBeVisible();
  const beira = quests.getByRole("checkbox", { name: /Beira/u });
  await expect(beira).toBeChecked();
  await beira.uncheck();
  await expect(beira).not.toBeChecked();
  await expect(page.getByLabel("Enemy Armour is Broken")).toBeVisible();
});

test("allocates Main, Weapon Set 1, and Weapon Set 2 passives on Canvas 2D", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Tree");

  const canvas = page.getByLabel("Passive tree");
  await expect(canvas).toBeVisible();
  await expect(isCanvasPainted(canvas)).resolves.toBe(true);

  const allocGroup = page.getByRole("group", { name: "Passive allocation mode" });
  await expect(allocGroup.getByRole("button", { name: "Main" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );

  // Allocate normal 5 on Set 1, keystone 6 on Main, and normal 7 on Set 2.
  await allocGroup.getByRole("button", { name: "Set 1" }).click();
  await searchAndClickTreeNode(page, "normal 5", "normal 5");
  await expect(page.getByText("Weapon Set 1: 1")).toBeVisible();

  await allocGroup.getByRole("button", { name: "Main" }).click();
  await searchAndClickTreeNode(page, "keystone 6", "keystone 6");
  await expect(page.getByText(/9 nodes · 6 allocated/u)).toBeVisible();

  await allocGroup.getByRole("button", { name: "Set 2" }).click();
  await searchAndClickTreeNode(page, "normal 7", "normal 7");
  await expect(page.getByText("Weapon Set 2: 1")).toBeVisible();
});

test("equips a PoE 2 Charm and toggles Weapon Set I/II swap slots", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Items");

  await equipCustomItem(page, "Charm 1", POE2_CHARM_TEXT);
  const consumables = page.getByRole("region", { name: "Active Flasks & Charms" });
  await expect(consumables).toBeVisible();
  await expect(sidebarStatRow(page, "Armour")).toContainText("15,450");

  await consumables.getByRole("checkbox", { name: "Toggle Charm 1" }).uncheck();
  await expect(sidebarStatRow(page, "Armour")).toContainText("15,200");

  await equipCustomItem(page, "Weapon 1 Swap", POE2_SWAP_WEAPON_TEXT);
  await expect(sidebarStatRow(page, "Life")).toContainText("4,210");

  await page.getByRole("button", { name: "Weapon Set I" }).click();
  await expect(page.getByRole("button", { name: "Weapon Set II" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(sidebarStatRow(page, "Life")).toContainText("4,290");
});

test("sockets a PoE 2 Rune and updates Spirit and Item Card", async ({ page }) => {
  await openLoadedPoe2Build(page);
  await openTab(page, "Items");

  await equipCustomItem(page, "Weapon 1", POE2_RUNE_WEAPON_TEXT);
  await expect(page.getByLabel("Rune sockets")).toBeVisible();
  await expect(sidebarStatRow(page, "Spirit")).toContainText("100 (40 unreserved)");

  await page.getByLabel("Rune socket 1").selectOption("Soul Core of Azcapa");
  await expect(page.getByLabel("Socketed runes")).toContainText("Rune: Soul Core of Azcapa");
  await expect(sidebarStatRow(page, "Spirit")).toContainText("115 (55 unreserved)");
});
