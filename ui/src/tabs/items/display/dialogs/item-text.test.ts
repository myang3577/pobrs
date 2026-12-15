import { describe, expect, it } from "vitest";
import { dialogItemText, editedText, rarityOf } from "./item-text";

describe("item text dialog text", () => {
  it("shows the text without its rarity line and keeps the rarity for the drop-down", () => {
    const raw = "Rarity: UNIQUE\nHeadhunter\nLeather Belt";
    expect([editedText(raw), rarityOf(raw)]).toStrictEqual(["Headhunter\nLeather Belt", "UNIQUE"]);
    expect(rarityOf("Steel Ring")).toBe("RARE");
  });

  it("adds the chosen rarity only to text without one", () => {
    expect(dialogItemText("Doom Bite\nSteel Ring", "MAGIC")).toBe(
      "Rarity: MAGIC\nDoom Bite\nSteel Ring",
    );
    expect(dialogItemText("Rarity: RARE\nDoom Bite\nSteel Ring", "MAGIC")).toBe(
      "Rarity: RARE\nDoom Bite\nSteel Ring",
    );
    expect(dialogItemText("Item Class: Rings\nRarity: RARE\nDoom Bite", "NORMAL")).toBe(
      "Item Class: Rings\nRarity: RARE\nDoom Bite",
    );
  });

  it("drops the item class header of in-game text, so a save does not move it below the rarity", () => {
    const raw = "Item Class: Rings\nRarity: Rare\nDoom Bite\nSteel Ring";
    const text = editedText(raw);
    expect(text).toBe("Doom Bite\nSteel Ring");
    expect(dialogItemText(text, rarityOf(raw))).toBe("Rarity: RARE\nDoom Bite\nSteel Ring");
  });
});
