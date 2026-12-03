// Quality values and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  appendItemMod,
  isItemCorrupted,
  itemQuality,
  setItemQuality,
  toggleItemCorrupted,
} from "./item-text-helpers";
import { describe, expect, it } from "vitest";

const RARE = [
  "Rarity: RARE",
  "Doom Bite",
  "Steel Ring",
  "Sockets: R-G",
  "Implicits: 1",
  "+10 to Strength",
  "+50 to maximum Life",
].join("\n");

describe(setItemQuality, () => {
  it("inserts a quality line after the header, before sockets", () => {
    expect(setItemQuality(RARE, 20)).toBe(
      "Rarity: RARE\nDoom Bite\nSteel Ring\nQuality: 20\nSockets: R-G\nImplicits: 1\n+10 to Strength\n+50 to maximum Life",
    );
  });

  it("inserts after the one name line of Magic items", () => {
    expect(setItemQuality("Rarity: MAGIC\nSteel Ring of Fire\n+10 to Strength", 5)).toBe(
      "Rarity: MAGIC\nSteel Ring of Fire\nQuality: 5\n+10 to Strength",
    );
  });

  it("inserts after unique ID and item level lines", () => {
    const raw = "Rarity: RARE\nA\nB\nUnique ID: abc\nItem Level: 80\nImplicits: 0";
    expect(setItemQuality(raw, 7)).toBe(
      "Rarity: RARE\nA\nB\nUnique ID: abc\nItem Level: 80\nQuality: 7\nImplicits: 0",
    );
  });

  it("updates an existing line and keeps its style", () => {
    expect(setItemQuality("Rarity: NORMAL\nIron Hat\nQuality: 10\nx", 20)).toBe(
      "Rarity: NORMAL\nIron Hat\nQuality: 20\nx",
    );
    expect(setItemQuality("Rarity: NORMAL\nIron Hat\nQuality: +10% (augmented)\nx", 20)).toBe(
      "Rarity: NORMAL\nIron Hat\nQuality: +20%\nx",
    );
  });

  it("uses the percent style after a separator line", () => {
    expect(setItemQuality("Rarity: NORMAL\nIron Hat\n--------\nx", 20)).toBe(
      "Rarity: NORMAL\nIron Hat\n--------\nQuality: +20%\nx",
    );
  });

  it("removes the line for zero and leaves items without one unchanged", () => {
    expect(setItemQuality("Rarity: NORMAL\nIron Hat\nQuality: 20\nx", 0)).toBe(
      "Rarity: NORMAL\nIron Hat\nx",
    );
    expect(setItemQuality(RARE, 0)).toBe(RARE);
  });

  it("keeps Windows line endings and ignores other quality wordings", () => {
    expect(setItemQuality("Rarity: NORMAL\r\nIron Hat\r\nx", 3)).toBe(
      "Rarity: NORMAL\r\nIron Hat\r\nQuality: 3\r\nx",
    );
    const catalyst = "Rarity: NORMAL\nRing\nCatalystQuality: 20";
    expect(itemQuality(catalyst)).toBe(0);
    expect(setItemQuality(catalyst, 0)).toBe(catalyst);
  });
});

describe(itemQuality, () => {
  it("reads both styles", () => {
    expect(itemQuality("Rarity: NORMAL\nHat\nQuality: 12")).toBe(12);
    expect(itemQuality("Rarity: NORMAL\nHat\nQuality: +14% (augmented)")).toBe(14);
  });
});

describe(toggleItemCorrupted, () => {
  it("adds and removes a trailing Corrupted line", () => {
    const corrupted = toggleItemCorrupted(RARE);
    expect(corrupted).toBe(`${RARE}\nCorrupted`);
    expect(isItemCorrupted(RARE)).toBe(false);
    expect(isItemCorrupted(corrupted)).toBe(true);
    expect(toggleItemCorrupted(corrupted)).toBe(RARE);
  });

  it("removes the separator that precedes a removed Corrupted line", () => {
    const text = `${RARE}\n--------\nCorrupted`;
    expect(toggleItemCorrupted(text)).toBe(RARE);
    expect(toggleItemCorrupted(toggleItemCorrupted(text))).toBe(`${RARE}\nCorrupted`);
  });

  it("keeps a separator that still separates sections", () => {
    const text = `${RARE}\n--------\n+10 to Strength\n--------\nCorrupted`;
    expect(toggleItemCorrupted(text)).toBe(`${RARE}\n--------\n+10 to Strength`);
  });

  it("does not add blank lines before Corrupted", () => {
    expect(toggleItemCorrupted(`${RARE}\n\n`)).toBe(`${RARE}\nCorrupted`);
  });
});

describe(appendItemMod, () => {
  it("appends at the end", () => {
    expect(appendItemMod(RARE, "+40% to Fire Resistance")).toBe(`${RARE}\n+40% to Fire Resistance`);
  });

  it("inserts before Corrupted", () => {
    expect(appendItemMod(`${RARE}\nCorrupted`, "+40% to Fire Resistance")).toBe(
      `${RARE}\n+40% to Fire Resistance\nCorrupted`,
    );
  });

  it("ignores blank mods and trailing blank lines", () => {
    expect(appendItemMod(RARE, "  ")).toBe(RARE);
    expect(appendItemMod(`${RARE}\n\n`, " 15% increased Attack Speed ")).toBe(
      `${RARE}\n15% increased Attack Speed`,
    );
  });
});
