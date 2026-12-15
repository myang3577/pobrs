import { currentBuild, waitForPickedSlot } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { equippedText, openBrowser, search, uniqueRow } from "./item-database-fixture";
import { fireEvent, screen } from "@testing-library/react";

describe("item database equip and add actions", () => {
  it("loads item on double-click and adds + equips on Ctrl+click (Shift = second slot)", async () => {
    const client = await openBrowser();
    fireEvent.doubleClick(uniqueRow("Kalandra's Touch, Ring"));
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLTextAreaElement>("Custom item text").value).toMatch(
        /^Rarity: UNIQUE\nKalandra's Touch\nRing/u,
      );
    });
    expect(screen.getByLabelText<HTMLSelectElement>("Item slot").value).toBe("Ring 1");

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

  it("keeps the chosen slot for a unique without a default slot on double-click", async () => {
    await openBrowser();
    fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: "Gloves" } });
    fireEvent.doubleClick(uniqueRow("Brutal Restraint, Timeless Jewel"));
    expect(screen.getByLabelText<HTMLSelectElement>("Item slot").value).toBe("Gloves");
  });

  it("equips the unique after double-click and form Equip", async () => {
    const client = await openBrowser();
    search("Headhunter");
    fireEvent.doubleClick(uniqueRow("Headhunter, Leather Belt"));
    await waitForPickedSlot("Belt");
    fireEvent.click(screen.getByRole("button", { name: "Equip" }));

    await vi.waitFor(async () => {
      await expect(equippedText(client, "Belt")).resolves.toMatch(
        /^Rarity: UNIQUE\nHeadhunter\nLeather Belt/u,
      );
    });
  });
});
