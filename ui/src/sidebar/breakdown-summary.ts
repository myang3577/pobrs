// Indexes, zero, and one read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BreakdownEntry, BreakdownModType, StatBreakdown } from "../backend/types";
import {
  MOD_TYPE_LABEL,
  breakdownStatLabel,
  formatBreakdownFinal,
  formatComponentValue,
  formatEntryValue,
  formatMoreMult,
  formatPlainNumber,
  formatSigned,
} from "../tabs/calcs/breakdown-format";

/** Most contributor lines in the sidebar breakdown popover. */
const MAX_SUMMARY_LINES = 6;

/** Contributor types of the popover, in display order. */
const SUMMARY_TYPES: readonly BreakdownModType[] = ["OVERRIDE", "BASE", "INC", "MORE"];

interface BreakdownSummaryLine {
  readonly key: string;
  readonly value: string;
  readonly label: string;
}

/** Compact read-only summary of a stat breakdown for the sidebar hover popover. */
interface BreakdownSummary {
  readonly title: string;
  readonly total: string;
  /** Base, increased, and more totals, or the override. Absent for a composite formula. */
  readonly formula: string | undefined;
  readonly lines: readonly BreakdownSummaryLine[];
  /** Breakdown rows that the popover leaves to the full Calcs breakdown. */
  readonly hiddenCount: number;
}

function formulaOf(breakdown: StatBreakdown): string | undefined {
  if (breakdown.override_value !== null) {
    return `Override ${formatPlainNumber(breakdown.override_value)}`;
  }
  if (breakdown.entries.length === 0) {
    return undefined;
  }
  const inc = `${formatSigned(breakdown.inc_total)}%`;
  return `Base ${formatPlainNumber(breakdown.base_total)} · Inc ${inc} · More ${formatMoreMult(breakdown.more_mult)}`;
}

function byMagnitude(left: BreakdownEntry, right: BreakdownEntry): number {
  return Math.abs(right.value) - Math.abs(left.value);
}

/**
 * Takes the largest entries of each group in turns until `limit`, so each contributor type shows
 * its top entries.
 */
function pickInTurns(
  groups: readonly (readonly BreakdownEntry[])[],
  limit: number,
): readonly BreakdownEntry[] {
  const longest = Math.max(0, ...groups.map((group) => group.length));
  const turns = Array.from({ length: longest }, (_unused, turn) =>
    groups.flatMap((group) => group.slice(turn, turn + 1)),
  );
  const picked = new Set(turns.flat().slice(0, limit));
  return groups.flat().filter((entry) => picked.has(entry));
}

function sourceOf(entry: BreakdownEntry): string {
  if (entry.source === "") {
    return entry.mod_name;
  }
  return entry.source;
}

function entryLine(entry: BreakdownEntry, index: number): BreakdownSummaryLine {
  return {
    key: `${entry.mod_type}:${index}:${entry.source}`,
    label: `${MOD_TYPE_LABEL[entry.mod_type]} · ${sourceOf(entry)}`,
    value: formatEntryValue(entry.mod_type, entry.value),
  };
}

function contributorLines(breakdown: StatBreakdown): readonly BreakdownSummaryLine[] {
  if (breakdown.entries.length === 0) {
    return (breakdown.components ?? []).map((component, index) => ({
      key: `component:${index}:${component.label}`,
      label: component.label,
      value: formatComponentValue(component.unit, component.value),
    }));
  }
  const groups = SUMMARY_TYPES.map((type) =>
    breakdown.entries
      .filter((entry) => entry.mod_type === type)
      .toSorted((left, right) => byMagnitude(left, right)),
  );
  return pickInTurns(groups, MAX_SUMMARY_LINES).map((entry, index) => entryLine(entry, index));
}

/** Title, total, formula, and the top contributors of a stat breakdown. */
function summarizeBreakdown(statKey: string, breakdown: StatBreakdown): BreakdownSummary {
  const all = contributorLines(breakdown);
  const lines = all.slice(0, MAX_SUMMARY_LINES);
  const rowCount = Math.max(breakdown.entries.length, all.length);
  return {
    formula: formulaOf(breakdown),
    hiddenCount: rowCount - lines.length,
    lines,
    title: breakdownStatLabel(statKey),
    total: formatBreakdownFinal(statKey, breakdown.final_value),
  };
}

export { summarizeBreakdown };
