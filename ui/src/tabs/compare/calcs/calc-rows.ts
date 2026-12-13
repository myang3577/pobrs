// The rows of the Calcs comparison of upstream `CompareTab:DrawCalcs`. The sections are those of
// The active build, with the first column of each row for both builds.

// The rule takes ReadonlySet and ReadonlyMap for mutable types.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Rows keep the null color of the IPC row views.
/* oxlint-disable unicorn/no-null */

import type { CalcRowView, CalcSectionView, TextSpan } from "../../../backend/types";
import type { CalcSubSectionView } from "../../../backend/types/calcs";

/** A row with the value of each build. `undefined` where the build does not show the row. */
interface CompareCalcRow {
  readonly label: string;
  /** ID of the first cell, the same for both builds. `undefined` without a breakdown. */
  readonly cellId: string | undefined;
  readonly color: string | null;
  readonly primary: readonly TextSpan[] | undefined;
  readonly compared: readonly TextSpan[] | undefined;
}

interface CompareCalcSubSection {
  readonly label: string;
  readonly primaryExtra: readonly TextSpan[];
  readonly comparedExtra: readonly TextSpan[];
  readonly rows: readonly CompareCalcRow[];
}

interface CompareCalcSection {
  readonly id: string;
  readonly subSections: readonly CompareCalcSubSection[];
}

const NONE = 0;
const NO_SPANS: readonly TextSpan[] = [];

function plainText(spans: readonly TextSpan[] | undefined): string {
  return (spans ?? NO_SPANS).map(({ text }) => text).join("");
}

/** The first value of each labelled row, by label. */
function firstValues(rows: readonly CalcRowView[]): Map<string, CalcRowView> {
  const values = new Map<string, CalcRowView>();
  for (const row of rows) {
    if (row.label !== null && !values.has(row.label)) {
      values.set(row.label, row);
    }
  }
  return values;
}

/** Rows of either build, in the order of the active build, then those of the compared build. */
function mergedRows(
  primary: CalcSubSectionView,
  compared: CalcSubSectionView | undefined,
): readonly CompareCalcRow[] {
  const own = firstValues(primary.rows);
  const other = firstValues(compared?.rows ?? []);
  const labels = [...new Set([...own.keys(), ...other.keys()])];
  return labels.map((label) => {
    const mine = own.get(label);
    const theirs = other.get(label);
    return {
      cellId: mine?.cells[NONE]?.id ?? theirs?.cells[NONE]?.id ?? undefined,
      color: mine?.color ?? theirs?.color ?? null,
      compared: theirs?.cells[NONE]?.text,
      label,
      primary: mine?.cells[NONE]?.text,
    };
  });
}

/**
 * Whether a row shows the same value in both builds, and the same modifiers and breakdown
 * (`calcRowMatchesBetweenBuilds`). `differing` has the cells whose breakdowns differ.
 */
function rowMatches(row: CompareCalcRow, differing: ReadonlySet<string>): boolean {
  return (
    row.primary !== undefined &&
    row.compared !== undefined &&
    plainText(row.primary) === plainText(row.compared) &&
    (row.cellId === undefined || !differing.has(row.cellId))
  );
}

function compareSubSection(
  primary: CalcSubSectionView,
  compared: CalcSubSectionView | undefined,
  differing: ReadonlySet<string> | undefined,
): CompareCalcSubSection | undefined {
  const comparedExtra = compared?.extra ?? NO_SPANS;
  const onlyDifferences = differing !== undefined;
  const rows = mergedRows(primary, compared).filter(
    (row) => differing === undefined || !rowMatches(row, differing),
  );
  const extraDiffers = plainText(primary.extra) !== plainText(comparedExtra);
  if (rows.length === NONE && !(onlyDifferences && extraDiffers)) {
    return undefined;
  }
  return { comparedExtra, label: primary.label, primaryExtra: primary.extra, rows };
}

/**
 * The sections of the active build with the rows of both builds. `differing` shows only the
 * differences: it has the cells whose modifiers or breakdowns differ. Rows that match in both
 * builds are left out, as are parts and sections without rows. `undefined` shows every row.
 */
function compareCalcSections(
  primary: readonly CalcSectionView[],
  compared: readonly CalcSectionView[],
  differing?: ReadonlySet<string>,
): readonly CompareCalcSection[] {
  const comparedById = new Map(compared.map((section) => [section.id, section]));
  return primary.flatMap((section) => {
    const other = comparedById.get(section.id)?.sub_sections ?? [];
    const subSections = section.sub_sections.flatMap((sub) => {
      const match = other.find(({ label }) => label === sub.label);
      return compareSubSection(sub, match, differing) ?? [];
    });
    if (subSections.length === NONE) {
      return [];
    }
    return [{ id: section.id, subSections }];
  });
}

export { compareCalcSections };
export type { CompareCalcRow, CompareCalcSection };
