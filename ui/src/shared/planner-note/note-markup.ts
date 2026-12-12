// Markup of the notes of the in-game build planner (upstream `main:OpenNoteEditPopup`).

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

/** Font tags, as the buttons of upstream list them (`noteFontTags`). */
const FONT_TAGS: readonly { readonly tag: string; readonly label: string }[] = [
  { label: "Regular", tag: "r" },
  { label: "Bold", tag: "b" },
  { label: "Italic", tag: "i" },
  { label: "Underline", tag: "u" },
  { label: "Small", tag: "s" },
  { label: "Medium", tag: "m" },
  { label: "Large", tag: "l" },
];

/** Colours of upstream `colorCodes`, as the buttons of upstream list them (`noteColorCodes`). */
const COLOUR_CODES: readonly { readonly name: string; readonly hex: string }[] = [
  { hex: "C8C8C8", name: "NORMAL" },
  { hex: "8888FF", name: "MAGIC" },
  { hex: "FFFF77", name: "RARE" },
  { hex: "AF6025", name: "UNIQUE" },
  { hex: "60C060", name: "RELIC" },
  { hex: "74CABF", name: "GEM" },
  { hex: "B97123", name: "FIRE" },
  { hex: "3F6DB3", name: "COLD" },
  { hex: "ADAA47", name: "LIGHTNING" },
  { hex: "D02090", name: "CHAOS" },
  { hex: "E05030", name: "STRENGTH" },
  { hex: "70FF70", name: "DEXTERITY" },
  { hex: "7070FF", name: "INTELLIGENCE" },
  { hex: "33FF77", name: "POSITIVE" },
  { hex: "DD0022", name: "NEGATIVE" },
  { hex: "FF9922", name: "WARNING" },
  { hex: "80A080", name: "TIP" },
  { hex: "AA9E82", name: "CURRENCY" },
];

const HEX_RADIX = 16;
/** The starts of the red, green, and blue channels of `RRGGBB`. */
const CHANNEL_STARTS = [0, 2, 4] as const;
/** The length of the opening brace after a tag. */
const BRACE_LENGTH = "{".length;

/** The tag of a colour (`colorCodeToMarkupColour`). */
function colourTag(hex: string): string {
  const [red, green, blue] = CHANNEL_STARTS.map((start) =>
    Number.parseInt(hex.slice(start, start + 2), HEX_RADIX),
  );
  return `<rgb(${red}, ${green}, ${blue})>`;
}

/** A text with a selection. */
interface Selected {
  readonly text: string;
  readonly start: number;
  readonly end: number;
}

interface MarkupEdit {
  readonly text: string;
  /** Position of the caret after the edit. */
  readonly caret: number;
}

/** Puts `inserted` in place of the selection, with the caret `caret` characters into it. */
function replaceSelection(selected: Selected, inserted: string, caret: number): MarkupEdit {
  const { text, start, end } = selected;
  return { caret: start + caret, text: `${text.slice(0, start)}${inserted}${text.slice(end)}` };
}

/**
 * Wraps the selected text in `tag`. Without a selection, inserts `tag{}` and puts the caret inside
 * the braces.
 */
function wrapInTag(selected: Selected, tag: string): MarkupEdit {
  const wrapped = `${tag}{${selected.text.slice(selected.start, selected.end)}}`;
  if (selected.start === selected.end) {
    return replaceSelection(selected, wrapped, tag.length + BRACE_LENGTH);
  }
  return replaceSelection(selected, wrapped, wrapped.length);
}

/** Inserts `inserted` at the caret, in place of the selection. */
function insertText(selected: Selected, inserted: string): MarkupEdit {
  return replaceSelection(selected, inserted, inserted.length);
}

export { COLOUR_CODES, FONT_TAGS, colourTag, insertText, wrapInTag };
export type { MarkupEdit, Selected };
