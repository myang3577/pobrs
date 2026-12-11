// Positions in a text read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { colorSelection, coloredParts } from "./color-codes";
import { describe, expect, it } from "vitest";

describe(coloredParts, () => {
  it("splits a text at its color codes", () => {
    const parts = coloredParts("plain^1red^xAf6025unique^7").map(
      ({ color, isCode, start, text }) => [start, color, isCode, text],
    );
    expect(parts).toStrictEqual([
      [0, "#ffffff", false, "plain"],
      [5, "#ff0000", true, "^1"],
      [7, "#ff0000", false, "red"],
      [10, "#Af6025", true, "^xAf6025"],
      [18, "#Af6025", false, "unique"],
      [24, "#ffffff", true, "^7"],
    ]);
  });

  it.each(["", "^", "^x12345", "^xGGGGGG", "a ^ b", "^^"])("finds no code in '%s'", (text) => {
    expect(coloredParts(text).some((part) => part.isCode)).toBe(false);
  });

  it("keeps all text", () => {
    const text = "^^1a\n^x123456^7\tb^";
    expect(
      coloredParts(text)
        .map((part) => part.text)
        .join(""),
    ).toBe(text);
  });
});

describe(colorSelection, () => {
  it.each([
    ["", "^x8888FF"],
    ["text", "^x8888FFtext^7"],
    ["a^xFFFF77b", "^x8888FFab^xFFFF77"],
    ["a^1b", "^x8888FFa^1b^7"],
  ])("colors '%s' like upstream", (selected, expected) => {
    expect(colorSelection(selected, "^x8888FF")).toBe(expected);
  });
});
