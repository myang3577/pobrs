import { luaNumber, luaText, rowTokens, searchLines } from "./search-list";

/** The weights of the sliders: `Primary`, `Secondary`, and `Minimum Node Weight`. */
interface NodeWeights {
  /** 0 to 10. */
  readonly primary: number;
  /** 0 to 10. */
  readonly secondary: number;
  /** 0 to 500. The end of the slider is `Required`. */
  readonly minimum: number;
}

const MAX_WEIGHT = 10;
const MAX_MINIMUM = 500;
const WEIGHT_DIGITS = 3;
const REQUIRED = "required";
const ID = 0;
const PRIMARY = 1;
const SECONDARY = 2;
const MINIMUM = 3;
const NO_WEIGHT = 0;
/** The prefix of the Reclaimed Malevolence passives of the ascendancy. */
const ASCENDANCY_OUTCOME = /^abyss_special_ascendancy_notable_\d+$/u;

/** A weight of a slider label (`%.3f`), as `getNodeWeights` reads it. */
function weightText(value: number): string {
  return luaText(Number(value.toFixed(WEIGHT_DIGITS)));
}

/** The minimum weight column: `required` at the end of the slider. */
function minimumText(minimum: number): string {
  if (minimum >= MAX_MINIMUM) {
    return REQUIRED;
  }
  return luaText(Math.round(minimum));
}

/** The columns of the weights as upstream's `getNodeWeights` reads the slider labels. */
function weightColumns({ minimum, primary, secondary }: NodeWeights): readonly string[] {
  return [weightText(primary), weightText(secondary), minimumText(minimum)];
}

function clamp(value: number, max: number): number {
  return Math.min(Math.max(value, NO_WEIGHT), max);
}

/** A weight column of a row, as `updateSliders` reads it. */
function columnWeight(token: string | undefined, max: number): number {
  if (token === REQUIRED) {
    return max;
  }
  return clamp(luaNumber(token) ?? NO_WEIGHT, max);
}

/**
 * The weights of a row, as upstream's `updateSliders` reads them. A passive without a second stat
 * keeps the `secondary` weight that it has.
 */
function rowWeights(row: readonly string[], secondary?: number): NodeWeights {
  return {
    minimum: Math.round(columnWeight(row[MINIMUM], MAX_MINIMUM)),
    primary: columnWeight(row[PRIMARY], MAX_WEIGHT),
    secondary: secondary ?? columnWeight(row[SECONDARY], MAX_WEIGHT),
  };
}

/** The rows of a list, each as its tokens. */
function listRows(text: string): readonly (readonly string[])[] {
  return searchLines(text).map((line) => rowTokens(line));
}

function listText(rows: readonly (readonly string[])[]): string {
  return rows.map((row) => row.join(", ")).join("\n");
}

/** The row of the passive `id`, if the list has one. */
function rowOf(text: string, id: string): readonly string[] | undefined {
  return listRows(text).find((row) => row[ID] === id);
}

/**
 * The list with the weights of the rows of `id`. Like upstream's `parseSearchList`, it writes each
 * row again with `, ` between the columns.
 */
function withNodeWeights(text: string, id: string, weights: NodeWeights): string {
  const columns = weightColumns(weights);
  return listText(
    listRows(text).map((row) => {
      if (row[ID] !== id) {
        return row;
      }
      return row.toSpliced(PRIMARY, columns.length, ...columns);
    }),
  );
}

/** The list with a new row of `id` at its end (`nodeSelect`). */
function withAddedRow(text: string, id: string, weights: NodeWeights): string {
  const row = [id, ...weightColumns(weights)].join(", ");
  if (text === "") {
    return row;
  }
  return `${text}\n${row}`;
}

/** The Reclaimed Malevolence outcome of the desired list: the last row of one. */
function ascendancyOutcome(text: string): string | undefined {
  return listRows(text)
    .map((row) => row[ID] ?? "")
    .findLast((id) => ASCENDANCY_OUTCOME.test(id));
}

/**
 * The desired list with the row of the required outcome (`abyssAscendancySelect`): weight 1 and
 * minimum 1. `undefined` is `Any`, which leaves no row.
 */
function withAscendancyOutcome(text: string, id?: string): string {
  const rows = listRows(text).filter((row) => !ASCENDANCY_OUTCOME.test(row[ID] ?? ""));
  if (id === undefined) {
    return listText(rows);
  }
  return listText([...rows, [id, "1", "0", "1"]]);
}

/** Whether a passive is an outcome of `Required ascendancy outcome:`. */
function isAscendancyOutcome(id: string): boolean {
  return ASCENDANCY_OUTCOME.test(id);
}

export {
  MAX_MINIMUM,
  MAX_WEIGHT,
  ascendancyOutcome,
  isAscendancyOutcome,
  rowOf,
  rowWeights,
  withAddedRow,
  withAscendancyOutcome,
  withNodeWeights,
};
export type { NodeWeights };
