import { colorTagOf, insertMarkup } from "./note-markup";
import { describe, expect, it } from "vitest";

describe(insertMarkup, () => {
  it("wraps the selection in the tag and braces, like upstream", () => {
    expect(insertMarkup("take life nodes", { end: 9, start: 5 }, "<b>")).toStrictEqual({
      caret: 14,
      text: "take <b>{life} nodes",
    });
  });

  it("inserts empty braces and puts the caret between them without a selection", () => {
    expect(insertMarkup("note", { end: 4, start: 4 }, "<i>")).toStrictEqual({
      caret: 8,
      text: "note<i>{}",
    });
  });
});

describe(colorTagOf, () => {
  it("writes the rgb tag of upstream colorCodeToMarkupColour", () => {
    expect(colorTagOf("DD0022")).toBe("<rgb(221, 0, 34)>");
  });
});
