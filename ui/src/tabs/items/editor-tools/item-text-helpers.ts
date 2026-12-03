// Transforms of raw item text for the item editor tools. They only change the lines they own.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

const SEPARATOR = "--------";
const QUALITY_LINE = /^Quality:\s*\+?(?<value>\d+)(?<percent>%?)(?:\s*\(augmented\))?\s*$/u;
const HEADER_PROPERTY_LINE = /^(?:Unique ID|Item Level):/u;
const RARITY_LINE = /^Rarity:\s*(?<rarity>\w+)/u;
const CORRUPTED = "Corrupted";
const NOT_FOUND = -1;

interface ItemLines {
  readonly eol: string;
  readonly lines: readonly string[];
}

function splitLines(raw: string): ItemLines {
  let eol = "\n";
  if (raw.includes("\r\n")) {
    eol = "\r\n";
  }
  return { eol, lines: raw.split(/\r?\n/u) };
}

function withLines({ eol }: ItemLines, lines: readonly string[]): string {
  return lines.join(eol);
}

function withoutTrailingBlankLines(lines: readonly string[]): readonly string[] {
  let end = lines.length;
  while (end > 0 && lines[end - 1]?.trim() === "") {
    end -= 1;
  }
  return lines.slice(0, end);
}

function isCorruptedLine(line: string): boolean {
  return line.trim() === CORRUPTED;
}

/** The number of name lines after the rarity line: one for Magic and Normal items, else two. */
function nameLineCount(rarityLine: string): number {
  const rarity = RARITY_LINE.exec(rarityLine)?.groups?.["rarity"]?.toUpperCase();
  if (rarity === "MAGIC" || rarity === "NORMAL") {
    return 1;
  }
  return 2;
}

/** The number of lines of the header: the rarity line, the name lines, and the lines before. */
function headerLength(lines: readonly string[]): number {
  const rarityIndex = lines.findIndex((line) => RARITY_LINE.test(line));
  if (rarityIndex === NOT_FOUND) {
    return Math.min(1, lines.length);
  }
  return Math.min(rarityIndex + 1 + nameLineCount(lines[rarityIndex] ?? ""), lines.length);
}

/** Where a new quality line goes: after the header and its unique ID and item level lines. */
function qualityInsertIndex(lines: readonly string[]): number {
  let index = headerLength(lines);
  while (HEADER_PROPERTY_LINE.test(lines[index] ?? "")) {
    index += 1;
  }
  return index;
}

function qualityLine(value: number, percent: boolean): string {
  if (percent) {
    return `Quality: +${value}%`;
  }
  return `Quality: ${value}`;
}

function insertQuality(parsed: ItemLines, value: number): string {
  const at = qualityInsertIndex(parsed.lines);
  // After a separator line the text is in the game style, which writes `+N%`.
  const gameStyle = parsed.lines[at] === SEPARATOR;
  const line = qualityLine(value, gameStyle);
  if (gameStyle) {
    return withLines(parsed, parsed.lines.toSpliced(at + 1, 0, line));
  }
  return withLines(parsed, parsed.lines.toSpliced(at, 0, line));
}

function replaceQuality(parsed: ItemLines, index: number, value: number): string {
  const percent = QUALITY_LINE.exec(parsed.lines[index] ?? "")?.groups?.["percent"] === "%";
  const replacement = [];
  if (value > 0) {
    replacement.push(qualityLine(value, percent));
  }
  return withLines(parsed, parsed.lines.toSpliced(index, 1, ...replacement));
}

/**
 * Sets the quality of the item. Zero removes the line. An existing line keeps its style, `+N%` or
 * `N`. A new line has the style of the item text: `+N%` after a separator line, otherwise `N`.
 */
function setItemQuality(raw: string, quality: number): string {
  const parsed = splitLines(raw);
  const value = Math.max(0, Math.trunc(quality) || 0);
  const existing = parsed.lines.findIndex((line) => QUALITY_LINE.test(line));
  if (existing !== NOT_FOUND) {
    return replaceQuality(parsed, existing, value);
  }
  if (value === 0) {
    return raw;
  }
  return insertQuality(parsed, value);
}

/** The quality of the item, or 0 when it has no quality line. */
function itemQuality(raw: string): number {
  for (const line of splitLines(raw).lines) {
    const value = QUALITY_LINE.exec(line)?.groups?.["value"];
    if (value !== undefined) {
      return Number(value);
    }
  }
  return 0;
}

function isItemCorrupted(raw: string): boolean {
  return splitLines(raw).lines.some((line) => isCorruptedLine(line));
}

/** Drops the blank lines and separator lines at the end, which a removed section leaves. */
function withoutTrailingSeparators(lines: readonly string[]): readonly string[] {
  let end = lines.length;
  while (end > 0 && (lines[end - 1]?.trim() === "" || lines[end - 1]?.trim() === SEPARATOR)) {
    end -= 1;
  }
  return lines.slice(0, end);
}

/** Adds a closing `Corrupted` line, or removes every `Corrupted` line. */
function toggleItemCorrupted(raw: string): string {
  const parsed = splitLines(raw);
  if (parsed.lines.some((line) => isCorruptedLine(line))) {
    return withLines(
      parsed,
      withoutTrailingSeparators(parsed.lines.filter((line) => !isCorruptedLine(line))),
    );
  }
  return withLines(parsed, [...withoutTrailingBlankLines(parsed.lines), CORRUPTED]);
}

/** Adds a modifier line before the `Corrupted` line, or at the end of the item text. */
function appendItemMod(raw: string, modLine: string): string {
  const mod = modLine.trim();
  if (mod === "") {
    return raw;
  }
  const parsed = splitLines(raw);
  const lines = withoutTrailingBlankLines(parsed.lines);
  const corruptedAt = lines.findLastIndex((line) => isCorruptedLine(line));
  let at = corruptedAt;
  if (corruptedAt === NOT_FOUND) {
    at = lines.length;
  }
  return withLines(parsed, lines.toSpliced(at, 0, mod));
}

export { appendItemMod, isItemCorrupted, itemQuality, setItemQuality, toggleItemCorrupted };
