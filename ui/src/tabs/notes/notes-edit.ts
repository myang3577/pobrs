// Edits of the notes when the text area shows the text without its color codes.

// Indexes, zero, and one read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { coloredParts } from "./color-codes";

/** A change of a text: the text from `start` to `end` became `inserted`. */
interface TextEdit {
  readonly start: number;
  readonly end: number;
  readonly inserted: string;
}

/** The notes and the caret in them, both with the color codes. */
interface NotesText {
  readonly text: string;
  readonly caret: number;
}

/** The text without its color codes: what the notes show when the codes are hidden. */
function visibleText(text: string): string {
  return coloredParts(text)
    .filter((part) => !part.isCode)
    .map((part) => part.text)
    .join("");
}

/**
 * The position in `text` of a position in its visible text. At a place with color codes,
 * `afterCodes` gives the position after them, so that new text gets their color.
 */
function textIndex(text: string, index: number, afterCodes: boolean): number {
  let visible = 0;
  for (const part of coloredParts(text)) {
    if (part.isCode) {
      if (visible === index && !afterCodes) {
        return part.start;
      }
    } else {
      const end = visible + part.text.length;
      if (index < end || (index === end && !afterCodes)) {
        return part.start + index - visible;
      }
      visible = end;
    }
  }
  return text.length;
}

/**
 * The part of `text` that a selection of the visible text covers. A selection keeps the color
 * codes at its two ends, except at the start and the end of the notes.
 */
function textRange(text: string, start: number, end: number): readonly [number, number] {
  if (start === end) {
    const at = textIndex(text, start, true);
    return [at, at];
  }
  let from = 0;
  if (start > 0) {
    from = textIndex(text, start, true);
  }
  let to = text.length;
  if (end < visibleText(text).length) {
    to = textIndex(text, end, false);
  }
  return [from, to];
}

/**
 * The edit that changed `before` into `after`. The caret is at `caret` after the edit, so the
 * text after the caret did not change.
 */
function findEdit(before: string, after: string, caret: number): TextEdit {
  const maxSuffix = Math.min(before.length, after.length - caret);
  let suffix = 0;
  while (suffix < maxSuffix && before.at(-1 - suffix) === after.at(-1 - suffix)) {
    suffix += 1;
  }
  const maxPrefix = Math.min(before.length, after.length) - suffix;
  let prefix = 0;
  while (prefix < maxPrefix && before[prefix] === after[prefix]) {
    prefix += 1;
  }
  return {
    end: before.length - suffix,
    inserted: after.slice(prefix, after.length - suffix),
    start: prefix,
  };
}

/** Replaces a part of the text with its codes, and puts the caret after the new text. */
function replaceRange(
  text: string,
  [from, to]: readonly [number, number],
  inserted: string,
): NotesText {
  return { caret: from + inserted.length, text: text.slice(0, from) + inserted + text.slice(to) };
}

/** Applies an edit of the visible text to the text with its codes. */
function applyVisibleEdit(text: string, { start, end, inserted }: TextEdit): NotesText {
  return replaceRange(text, textRange(text, start, end), inserted);
}

/** The position in the visible text of a position in the text with its codes. */
function visibleIndex(text: string, index: number): number {
  return visibleText(text.slice(0, index)).length;
}

export { applyVisibleEdit, findEdit, replaceRange, textRange, visibleIndex, visibleText };
export type { NotesText };
