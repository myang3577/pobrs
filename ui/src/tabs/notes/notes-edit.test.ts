// Positions in the notes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { applyVisibleEdit, findEdit, textRange, visibleIndex, visibleText } from "./notes-edit";
import { describe, expect, it } from "vitest";

const NOTES = "^xFF0000red^7 rest";

/** The notes after the user changed the visible text to `after`, with the caret at `caret`. */
function edited(text: string, after: string, caret: number): string {
  return applyVisibleEdit(text, findEdit(visibleText(text), after, caret)).text;
}

describe("edits of the notes without their color codes", () => {
  it("find the changed part of the text at the caret", () => {
    expect(findEdit("abcde", "abccde", 4)).toStrictEqual({ end: 3, inserted: "c", start: 3 });
    expect(findEdit("abcde", "abde", 2)).toStrictEqual({ end: 3, inserted: "", start: 2 });
    expect(findEdit("abcde", "aby", 3)).toStrictEqual({ end: 5, inserted: "y", start: 2 });
  });

  it("put the caret after the codes, so that new text gets their color", () => {
    expect(visibleText(NOTES)).toBe("red rest");
    expect(textRange(NOTES, 0, 0)).toStrictEqual([8, 8]);
    expect(textRange(NOTES, 3, 3)).toStrictEqual([13, 13]);
    expect(visibleIndex(NOTES, 13)).toBe(3);
  });

  it("keep the codes at the ends of a selection, except when the whole text is selected", () => {
    expect(textRange(NOTES, 0, 3)).toStrictEqual([8, 11]);
    expect(textRange(NOTES, 0, 8)).toStrictEqual([0, NOTES.length]);
    expect(textRange(NOTES, 1, 8)).toStrictEqual([9, NOTES.length]);
    expect(textRange(NOTES, 1, 2)).toStrictEqual([9, 10]);
  });

  it("keep leading and trailing color codes on partial edits at the start or end", () => {
    const leading = "^xB97123Fire notes^7";
    expect(edited(leading, "fire notes", 1)).toBe("^xB97123fire notes^7");
    expect(edited(leading, "ire notes", 0)).toBe("^xB97123ire notes^7");

    const trailing = "Note: ^xB97123Ruby^7";
    expect(edited(trailing, "Note: Rub", 9)).toBe("Note: ^xB97123Rub^7");
    expect(edited(trailing, "Note: Rubx", 10)).toBe("Note: ^xB97123Rubx^7");
  });

  it("give new text the color of the codes before it and keep the codes", () => {
    expect(edited(NOTES, "redd rest", 4)).toBe("^xFF0000red^7d rest");
    expect(edited(NOTES, "Xred rest", 1)).toBe("^xFF0000Xred^7 rest");
    expect(edited(NOTES, "rd rest", 1)).toBe("^xFF0000rd^7 rest");
    expect(edited(NOTES, "rXd rest", 2)).toBe("^xFF0000rXd^7 rest");
  });

  it("drop all codes when the user deletes all text, and make a typed code a code", () => {
    expect(edited(NOTES, "", 0)).toBe("");
    expect(edited("red", "^1red", 2)).toBe("^1red");
    expect(visibleText("^1red")).toBe("red");
  });
});
