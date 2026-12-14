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

  it("keep the codes at the ends of a selection, except at the ends of the notes", () => {
    expect(textRange(NOTES, 0, 3)).toStrictEqual([0, 11]);
    expect(textRange(NOTES, 1, 8)).toStrictEqual([9, NOTES.length]);
    expect(textRange(NOTES, 1, 2)).toStrictEqual([9, 10]);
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
