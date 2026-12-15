// Marks of the modifier lines of the expanded mode, as upstream `DrawItemExpanded` marks them.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The first match reads clearer as a literal index.
/* oxlint-disable eslint/no-magic-numbers */

type ModMark = "" | "+ " | "< " | "> ";

const NUMBER = /-?\d+\.?\d*/gu;
const RANGE = /(?<low>-?\d+\.?\d*) to (?<high>-?\d+\.?\d*)/u;
const HALF = 2;

/** The line with each number replaced by `#` (`modLineTemplate`). */
function modTemplate(line: string): string {
  return line.replaceAll(NUMBER, "#");
}

/** The middle of a `# to #` range, else the first number (`modLineValue`). */
function modValue(line: string): number {
  const range = RANGE.exec(line)?.groups;
  if (range !== undefined) {
    return (Number(range["low"]) + Number(range["high"])) / HALF;
  }
  return Number(line.match(NUMBER)?.[0] ?? Number.NaN);
}

/** The lines of the other item by template (`buildModMap`). */
function modMap(lines: readonly string[]): ReadonlyMap<string, string> {
  return new Map(lines.map((line) => [modTemplate(line), line]));
}

/** `> ` or `< ` for a higher or lower value of the same modifier. */
function valueMark(line: string, otherLine: string): ModMark {
  const mine = modValue(line);
  const theirs = modValue(otherLine);
  if (mine > theirs) {
    return "> ";
  }
  if (mine < theirs) {
    return "< ";
  }
  return "";
}

/** `+ ` for a line that only this item has, `> ` or `< ` for a higher or lower value. */
function modMark(line: string, other: ReadonlyMap<string, string>): ModMark {
  const otherLine = other.get(modTemplate(line));
  if (otherLine === undefined) {
    return "+ ";
  }
  if (otherLine === line) {
    return "";
  }
  return valueMark(line, otherLine);
}

export { modMap, modMark };
