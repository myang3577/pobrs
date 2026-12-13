// The rows of the compare power report: their names, values, and order
// (`ComparePowerReportListControl`).

// A change of 0 is no change, and a short ternary picks the direction of a better change.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

import type { ComparePowerCategory, ComparePowerRow } from "../../../backend/types";
import { formatStatDelta } from "../../../stats/stat-delta";

/** The category names of upstream. */
const CATEGORY_LABELS: Readonly<Record<ComparePowerCategory, string>> = {
  config: "Config",
  item: "Item",
  skill_gem: "Skill gem",
  support_gem: "Support gem",
  tree: "Tree",
};

type PowerColumn = "category" | "impact" | "per_point" | "points";

/** How the report shows the stat: its scale and whether less is better. */
interface PowerStatFormat {
  /** The stat of the active build. */
  readonly before: number;
  readonly scale: number;
  readonly lowerIsBetter: boolean;
}

/** `+1,234 (+4.3%)`, or empty when the change rounds to 0. */
function impactText(row: ComparePowerRow, format: PowerStatFormat): string {
  const { before, scale } = format;
  return formatStatDelta((before + row.impact) * scale, before * scale).text;
}

function perPointText(row: ComparePowerRow, format: PowerStatFormat): string {
  if (row.per_point === null) {
    return "";
  }
  return formatStatDelta(row.per_point * format.scale, 0).text.replace(/ \(.*\)$/u, "");
}

/** Whether the change of the row is an improvement. */
function isBetter(row: ComparePowerRow, format: PowerStatFormat): boolean {
  return format.lowerIsBetter ? row.impact < 0 : row.impact > 0;
}

const NO_POINTS = 99_999;

function compareRows(
  column: PowerColumn,
): (left: ComparePowerRow, right: ComparePowerRow) => number {
  if (column === "category") {
    return (left, right) =>
      CATEGORY_LABELS[left.category].localeCompare(CATEGORY_LABELS[right.category]) ||
      Math.abs(right.impact) - Math.abs(left.impact);
  }
  if (column === "points") {
    return (left, right) =>
      (left.points ?? NO_POINTS) - (right.points ?? NO_POINTS) ||
      Math.abs(right.impact) - Math.abs(left.impact);
  }
  if (column === "per_point") {
    return (left, right) => (right.per_point ?? -NO_POINTS) - (left.per_point ?? -NO_POINTS);
  }
  return (left, right) => right.impact - left.impact;
}

/** The rows sorted by a column, as a click on its header sorts them. */
function sortedRows(
  rows: readonly ComparePowerRow[],
  column: PowerColumn,
): readonly ComparePowerRow[] {
  return rows.toSorted(compareRows(column));
}

export { CATEGORY_LABELS, impactText, isBetter, perPointText, sortedRows };
export type { PowerColumn, PowerStatFormat };
