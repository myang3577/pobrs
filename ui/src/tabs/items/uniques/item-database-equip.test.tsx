import { describe, expect, it, vi } from "vitest";
import { displayItemPanel, saveDisplayItem } from "../../../testing/fixtures/items-ui";
import { equippedText, openBrowser, search, uniqueRow } from "./item-database-fixture";
import { fireEvent, within } from "@testing-library/react";
import { currentBuild } from "../../../testing/test-support";
import { displayedItemText } from "../../../testing/fixtures/display-item";

describe("item database equip and add actions", () => {
  it("loads item on double-click and adds + equips on Ctrl+click (Shift = second slot)", async () => {
    const client = await openBrowser();
    fireEvent.doubleClick(uniqueRow("Kalandra's Touch, Ring"));
    await vi.waitFor(async () => {
      await expect(displayedItemText(client)).resolves.toMatch(
        /^Rarity: UNIQUE\nKalandra's Touch\nRing/u,
      );
    });

    // Ctrl+Shift+click on a Ring equips into Ring 2.
    fireEvent.click(uniqueRow("Kalandra's Touch, Ring"), {
      ctrlKey: true,
      shiftKey: true,
    });
    await vi.waitFor(async () => {
      await expect(equippedText(client, "Ring 2")).resolves.toMatch(
        /^Rarity: UNIQUE\nKalandra's Touch/u,
      );
    });

    // Ctrl+click on a Jewel adds it to the build pool.
    fireEvent.click(uniqueRow("Brutal Restraint, Timeless Jewel"), {
      ctrlKey: true,
    });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.all_items.some((entry) => entry.title.includes("Brutal Restraint"))).toBe(true);
    });
  });

  it("adds the unique to the build after double-click and Add to build", async () => {
    const client = await openBrowser();
    search("Headhunter");
    fireEvent.doubleClick(uniqueRow("Headhunter, Leather Belt"));
    await within(displayItemPanel()).findByRole("button", { name: "Add to build" });
    await saveDisplayItem();

    await vi.waitFor(async () => {
      await expect(equippedText(client, "Belt")).resolves.toMatch(
        /^Rarity: UNIQUE\nHeadhunter\nLeather Belt/u,
      );
    });
  });
});
