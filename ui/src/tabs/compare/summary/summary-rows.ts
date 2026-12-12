// The stat rows of the Summary view: the sidebar rows of both builds, with the change from the
// Active build to the compared build (`CompareTab:DrawStatList`).

// An empty list has length 0, and a short ternary picks the sections of the player or minion.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

import type { BuildView } from "../../../backend/types";
import type { SidebarRow } from "../../../backend/types/calcs";
import type { StatDelta } from "../../../stats/stat-delta";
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
  /** The change from the active build. `undefined` when the stat is the same. */
  readonly delta: StatDelta | undefined;
}

/** Upstream skips the rows of the skills of Full DPS: they do not fit two columns. */
function isShown(row: SidebarRow): boolean {
  return row.skill_part === null && row.key !== "SkillDPS";
}

/** The rows of the minion when either main skill has a minion, else the rows of the player. */
function rowsOf(build: BuildView, minion: boolean): readonly SidebarRow[] {
  const sections = minion ? build.sidebar.minion : build.sidebar.player;
  return sections.flatMap((section) => section.blocks.flat()).filter((row) => isShown(row));
}

const NO_VALUE = "0";

/** Rows of both builds, in the order of the active build, then the rows of the compared build. */
function summaryRows(primary: BuildView, compared: BuildView): readonly SummaryRow[] {
  const minion = primary.sidebar.minion.length > 0 || compared.sidebar.minion.length > 0;
  const own = new Map(rowsOf(primary, minion).map((row) => [row.key, row]));
  const other = new Map(rowsOf(compared, minion).map((row) => [row.key, row]));
  const keys = [...new Set([...own.keys(), ...other.keys()])];
  const primaryStats = snapshotStats(primary);
  const comparedStats = mergedStats(compared);
  return keys.flatMap((key) => {
    const row = own.get(key) ?? other.get(key);
    if (row === undefined) {
      return [];
    }
    return [
      {
        color: row.color,
        comparedText: other.get(key)?.text ?? NO_VALUE,
        delta: statDelta(comparedStats, primaryStats, row),
        key,
        label: row.label,
        primaryText: own.get(key)?.text ?? NO_VALUE,
      },
    ];
  });
}

export { summaryRows };
