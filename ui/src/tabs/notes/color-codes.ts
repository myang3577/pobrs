// The color codes of upstream texts: `^` and a digit, or `^x` and six hexadecimal digits.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

/** A part of a text with one color. */
interface ColoredText {
  /** Position in the whole text. */
  readonly start: number;
  readonly text: string;
  /** CSS color. */
  readonly color: string;
  /** Whether the text is a color code. */
  readonly isCode: boolean;
}

const COLOR_CODE = /\^(?:(?<digit>\d)|x(?<hex>[\dA-Fa-f]{6}))/gu;
const HEX_CODE = /\^x[\dA-Fa-f]{6}/gu;

/** The color of `^` and a digit. */
const DIGIT_COLORS: readonly string[] = [
  "#000000",
  "#ff0000",
  "#00ff00",
  "#0000ff",
  "#ffff00",
  "#ff00ff",
  "#00ffff",
  "#ffffff",
  "#b3b3b3",
  "#666666",
];

const DEFAULT_CODE = "^7";
const DEFAULT_COLOR = "#ffffff";

interface ColorButton {
  readonly label: string;
  readonly code: string;
  /** CSS color. */
  readonly color: string;
}

/** The colors of the buttons on the upstream Notes tab, from `colorCodes` in `Global.lua`. */
const COLOR_BUTTONS: readonly ColorButton[] = [
  { code: "^xC8C8C8", color: "#C8C8C8", label: "NORMAL" },
  { code: "^x8888FF", color: "#8888FF", label: "MAGIC" },
  { code: "^xFFFF77", color: "#FFFF77", label: "RARE" },
  { code: "^xAF6025", color: "#AF6025", label: "UNIQUE" },
  { code: "^xB97123", color: "#B97123", label: "FIRE" },
  { code: "^x3F6DB3", color: "#3F6DB3", label: "COLD" },
  { code: "^xADAA47", color: "#ADAA47", label: "LIGHTNING" },
  { code: "^xD02090", color: "#D02090", label: "CHAOS" },
  { code: "^xE05030", color: "#E05030", label: "STRENGTH" },
  { code: "^x70FF70", color: "#70FF70", label: "DEXTERITY" },
  { code: "^x7070FF", color: "#7070FF", label: "INTELLIGENCE" },
  { code: DEFAULT_CODE, color: DEFAULT_COLOR, label: "DEFAULT" },
];

/** Splits a text at its color codes. Joined, the parts are the text. */
function coloredParts(text: string): readonly ColoredText[] {
  const parts: ColoredText[] = [];
  let color = DEFAULT_COLOR;
  let end = 0;
  for (const { 0: code, groups, index } of text.matchAll(COLOR_CODE)) {
    parts.push({ color, isCode: false, start: end, text: text.slice(end, index) });
    color = DIGIT_COLORS[Number(groups?.["digit"])] ?? `#${groups?.["hex"] ?? ""}`;
    parts.push({ color, isCode: true, start: index, text: code });
    end = index + code.length;
  }
  parts.push({ color, isCode: false, start: end, text: text.slice(end) });
  return parts.filter((part) => part.text !== "");
}

/**
 * The text for a color button, like upstream `SetColor`: the code at the caret, or the selected
 * text in the color and then the last color of the selected text.
 */
function colorSelection(selected: string, code: string): string {
  if (selected === "") {
    return code;
  }
  const last = selected.match(HEX_CODE)?.at(-1) ?? DEFAULT_CODE;
  return `${code}${selected.replaceAll(HEX_CODE, "")}${last}`;
}

export { COLOR_BUTTONS, colorSelection, coloredParts };
export type { ColoredText };
