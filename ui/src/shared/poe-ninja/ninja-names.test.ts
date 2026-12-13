import { describe, expect, it } from "vitest";
import { poeNinjaSupportName, uniqueItemName } from "./ninja-names";

describe(poeNinjaSupportName, () => {
  it("adds the in-game suffix to a PoE 1 support gem", () => {
    expect(poeNinjaSupportName("poe1", "Brutality")).toBe("Brutality Support");
  });

  it("does not add the suffix twice", () => {
    expect(poeNinjaSupportName("poe1", "Awakened Brutality Support")).toBe(
      "Awakened Brutality Support",
    );
  });

  it("keeps the name of a PoE 2 support gem", () => {
    expect(poeNinjaSupportName("poe2", "Brutality")).toBe("Brutality");
  });
});

describe(uniqueItemName, () => {
  it("reads the name line after the rarity line of a unique", () => {
    expect(uniqueItemName("Rarity: UNIQUE\nThe Covenant\nSpidersilk Robe\n+1 to Level")).toBe(
      "The Covenant",
    );
  });

  it("reads a relic and lines before the rarity line", () => {
    expect(
      uniqueItemName("Item Class: Rings\r\nRarity: Relic\r\n\r\nKaom's Sign\r\nCoral Ring"),
    ).toBe("Kaom's Sign");
  });

  it("ignores other rarities", () => {
    expect(uniqueItemName("Rarity: RARE\nDoom Bite\nSteel Ring")).toBeUndefined();
    expect(uniqueItemName("Steel Ring")).toBeUndefined();
  });
});
