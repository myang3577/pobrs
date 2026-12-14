// The stat rows of the Summary view: the sidebar rows of both builds grouped into their
// Upstream spacer blocks, with the change from the active build to the compared build.

// An empty list has length 0, and a short ternary picks the sections of the player or minion.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// ReadonlyMap and StatMap are read-only at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BaselineStats, StatDelta } from "../../../stats/stat-delta";
import type { BuildView, StatMap } from "../../../backend/types";
import type { SidebarRow } from "../../../backend/types/calcs";
import { mergedStats } from "../../../stats/merged-stats";
import { snapshotStats } from "../../../state/use-baseline-comparison";
import { statDelta } from "../../../stats/stat-delta";

interface SummaryRow {
  readonly key: string;
  readonly label: string;
  /** Upstream color name of the label. */
  readonly color: string | null;
  readonly primaryText: string;
  readonly comparedText: string;
  /** The change from the active build. `undefined` when the stat is the same or label-only. */
  readonly delta: StatDelta | undefined;
}

interface BuildRowContext {
  readonly own: ReadonlyMap<string, SidebarRow>;
  readonly other: ReadonlyMap<string, SidebarRow>;
  readonly primaryStats: BaselineStats;
  readonly comparedStats: StatMap;
}

const NO_NUMERIC_VALUE = "0";
const NO_LABEL_VALUE = "-";

/** Upstream skips the rows of the skills of Full DPS: they do not fit two columns. */
function isShown(row: SidebarRow): boolean {
  return row.skill_part === null && row.key !== "SkillDPS";
}

/** The non-empty stat blocks of the minion when either main skill has a minion, else the player. */
function blocksOf(build: BuildView, minion: boolean): readonly (readonly SidebarRow[])[] {
  const sections = minion ? build.sidebar.minion : build.sidebar.player;
  return sections
    .flatMap((section) => section.blocks)
    .map((block) => block.filter((row) => isShown(row)))
    .filter((block) => block.length > 0);
}

/**
 * A label-only row (upstream `labelStat`, such as `Chaos Resistance: Immune`) has a note and a key
 * that is not a stat. It shows its note on a build that has it, else `"-"`, with no change.
 */
function isLabelOnly(
  row: SidebarRow,
  primaryStats: BaselineStats,
  comparedStats: StatMap,
): boolean {
  return row.note !== null && !(row.key in primaryStats) && !(row.key in comparedStats);
}

function labelOnlyText(row: SidebarRow | undefined): string {
  return row?.note ?? NO_LABEL_VALUE;
}

function toSummaryRow(key: string, context: BuildRowContext): SummaryRow | undefined {
  const { own, other, primaryStats, comparedStats } = context;
  const row = own.get(key) ?? other.get(key);
  if (row === undefined) {
    return undefined;
  }
  const base = { color: row.color, key, label: row.label };
  if (isLabelOnly(row, primaryStats, comparedStats)) {
    return {
      ...base,
      comparedText: labelOnlyText(other.get(key)),
      delta: undefined,
      primaryText: labelOnlyText(own.get(key)),
    };
  }
  return {
    ...base,
    comparedText: other.get(key)?.text ?? NO_NUMERIC_VALUE,
    delta: statDelta(comparedStats, primaryStats, row),
    primaryText: own.get(key)?.text ?? NO_NUMERIC_VALUE,
  };
}

function blockRows(
  sourceBlock: readonly SidebarRow[],
  seen: Set<string>,
  context: BuildRowContext,
): readonly SummaryRow[] {
  const rows: SummaryRow[] = [];
  for (const entry of sourceBlock) {
    if (!seen.has(entry.key)) {
      seen.add(entry.key);
      const summary = toSummaryRow(entry.key, context);
      if (summary !== undefined) {
        rows.push(summary);
      }
    }
  }
  return rows;
}

/**
 * Stat blocks of both builds, preserving upstream spacer gaps between blocks.
 * Blocks follow the active build first, then any extra blocks from the compared build.
 */
function summaryBlocks(
  primary: BuildView,
  compared: BuildView,
): readonly (readonly SummaryRow[])[] {
  const minion = primary.sidebar.minion.length > 0 || compared.sidebar.minion.length > 0;
  const ownBlocks = blocksOf(primary, minion);
  const otherBlocks = blocksOf(compared, minion);
  const context: BuildRowContext = {
    comparedStats: mergedStats(compared),
    other: new Map(otherBlocks.flat().map((row) => [row.key, row])),
    own: new Map(ownBlocks.flat().map((row) => [row.key, row])),
    primaryStats: snapshotStats(primary),
  };
  const seen = new Set<string>();
  return [...ownBlocks, ...otherBlocks]
    .map((sourceBlock) => blockRows(sourceBlock, seen, context))
    .filter((rows) => rows.length > 0);
}

export { summaryBlocks };
