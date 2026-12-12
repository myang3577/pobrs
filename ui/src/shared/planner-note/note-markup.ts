// Upstream `colorCodes` values are hexadecimal colors.
/* oxlint-disable eslint/no-magic-numbers */

/** A BuildPlanner font tag of upstream `noteFontTags` (`Modules/Main.lua`). */
interface FontTag {
  readonly tag: string;
  readonly label: string;
}

const FONT_TAGS: readonly FontTag[] = [
  { label: "Regular", tag: "r" },
  { label: "Bold", tag: "b" },
  { label: "Italic", tag: "i" },
  { label: "Underline", tag: "u" },
  { label: "Small", tag: "s" },
  { label: "Medium", tag: "m" },
  { label: "Large", tag: "l" },
];

/** A color of upstream `noteColorCodes`, with its `colorCodes` value. */
interface ColorTag {
  readonly label: string;
  readonly hex: string;
}

const COLOR_TAGS: readonly ColorTag[] = [
  { hex: "C8C8C8", label: "NORMAL" },
  { hex: "8888FF", label: "MAGIC" },
  { hex: "FFFF77", label: "RARE" },
  { hex: "AF6025", label: "UNIQUE" },
  { hex: "60C060", label: "RELIC" },
  { hex: "74CABF", label: "GEM" },
  { hex: "B97123", label: "FIRE" },
  { hex: "3F6DB3", label: "COLD" },
  { hex: "ADAA47", label: "LIGHTNING" },
  { hex: "D02090", label: "CHAOS" },
  { hex: "E05030", label: "STRENGTH" },
  { hex: "70FF70", label: "DEXTERITY" },
  { hex: "7070FF", label: "INTELLIGENCE" },
  { hex: "33FF77", label: "POSITIVE" },
  { hex: "DD0022", label: "NEGATIVE" },
  { hex: "FF9922", label: "WARNING" },
  { hex: "80A080", label: "TIP" },
  { hex: "AA9E82", label: "CURRENCY" },
];

/** The open tag of a color, like upstream `colorCodeToMarkupColour`: `<rgb(r, g, b)>`. */
function colorTagOf(hex: string): string {
  const channels = [0, 2, 4].map((start) => Number.parseInt(hex.slice(start, start + 2), 16));
  return `<rgb(${channels.join(", ")})>`;
}

interface MarkupEdit {
  readonly text: string;
  /** The caret after the edit: inside the braces, or after the wrapped selection. */
  readonly caret: number;
}

/**
 * Wraps the selection in `openTag{...}`, or inserts `openTag{}` with the caret between the
 * braces, like upstream `OpenNoteEditPopup`.
 */
function insertMarkup(
  text: string,
  selection: { readonly start: number; readonly end: number },
  openTag: string,
): MarkupEdit {
  const before = text.slice(0, selection.start);
  const selected = text.slice(selection.start, selection.end);
  const after = text.slice(selection.end);
  const wrapped = `${openTag}{${selected}}`;
  if (selected === "") {
    return { caret: before.length + wrapped.length - 1, text: `${before}${wrapped}${after}` };
  }
  return { caret: before.length + wrapped.length, text: `${before}${wrapped}${after}` };
}

export { COLOR_TAGS, FONT_TAGS, colorTagOf, insertMarkup };
