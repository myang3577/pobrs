// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game } from "../backend/types";
import type { BaselineStats } from "../stats/stat-delta";
import { GAME_LABELS } from "../shared/game-labels";
import type { JSX } from "react";
import { PersistentBuffs } from "./PersistentBuffs";
import { SIDEBAR_SECTIONS } from "./sidebar-sections";
import { StatRows } from "../stats/StatRows";
import type { StatSelection } from "../stats/StatRows";
import { isToggleableConsumableSlot } from "../header/game-metadata";
import { mergedStats } from "../stats/merged-stats";
import { useMemo } from "react";
import { visibleRows } from "../stats/stat-row";

/** The build edits behind the sidebar toggles. */
interface SidebarToggles {
  readonly handleToggleFlask: (slot: string) => Promise<boolean>;
  readonly handleToggleGroup: (groupIndex: number) => Promise<boolean>;
}

interface SidebarProps {
  readonly game: Game;
  /** The build to show. `undefined` when no build of the active game is imported. */
  readonly build: BuildView | undefined;
  /** Stats of the pinned comparison baseline. Rows that differ show the change. */
  readonly baseline?: BaselineStats | undefined;
  /** Flask, charm, and skill group toggles. Without them, the toggles are read-only or hidden. */
  readonly toggles?: SidebarToggles | undefined;
  /** Opens the breakdown of a stat. Rows of stats with a breakdown are buttons. */
  readonly onInspectStat?: ((stat: string) => void) | undefined;
  /** Stat whose breakdown is open. */
  readonly inspectedStat?: string | undefined;
}

const NO_STATS: ReadonlySet<string> = new Set();

function breakdownStats(build: BuildView | undefined): ReadonlySet<string> {
  if (build?.evaluated !== true) {
    return NO_STATS;
  }
  return new Set(build.supported_breakdown_stats);
}

function sidebarSelection(
  onInspectStat: ((stat: string) => void) | undefined,
  selectableStats: ReadonlySet<string>,
  inspectedStat: string | undefined,
): StatSelection | undefined {
  if (onInspectStat === undefined) {
    return undefined;
  }
  return { onSelectStat: onInspectStat, selectableStats, selectedStat: inspectedStat };
}

function useSidebarSelection(
  build: BuildView | undefined,
  onInspectStat: ((stat: string) => void) | undefined,
  inspectedStat: string | undefined,
): StatSelection | undefined {
  const selectableStats = useMemo(() => breakdownStats(build), [build]);
  return useMemo(
    () => sidebarSelection(onInspectStat, selectableStats, inspectedStat),
    [inspectedStat, onInspectStat, selectableStats],
  );
}

function emptyMessage(game: Game, build: BuildView | undefined): string {
  if (build === undefined) {
    return `No ${GAME_LABELS[game]} build imported.`;
  }
  return "Load game data for this game to calculate stats.";
}

function consumablesLabel(game: Game): string {
  if (game === "poe2") {
    return "Active Flasks & Charms";
  }
  return "Active Flasks";
}

/** PoB-style stat sidebar with optional active flask and charm toggles when equipped. */
function Sidebar({
  game,
  build,
  baseline,
  toggles,
  onInspectStat,
  inspectedStat,
}: SidebarProps): JSX.Element {
  const selection = useSidebarSelection(build, onInspectStat, inspectedStat);
  const stats = mergedStats(build ?? { non_finite_stats: {}, stats: {} });
  const activeGame = build?.game ?? game;
  const consumables = (build?.items ?? []).filter((item) =>
    isToggleableConsumableSlot(activeGame, item.slot),
  );
  const consumablesHeading = consumablesLabel(activeGame);
  const groups = SIDEBAR_SECTIONS.map((group) => ({
    group,
    rows: visibleRows(group.rows, game, stats),
  })).filter(({ rows }) => rows.length > 0);
  return (
    <aside aria-label="Build stats" className="sidebar">
      {groups.length === 0 && <p className="muted">{emptyMessage(game, build)}</p>}
      {consumables.length > 0 && (
        <section aria-label={consumablesHeading} className="stat-group">
          <h3>{consumablesHeading}</h3>
          <ul className="sidebar-flasks">
            {consumables.map((flask) => (
              <li key={flask.slot}>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={flask.active}
                    disabled={toggles === undefined}
                    aria-label={`Toggle ${flask.slot}`}
                    onChange={() => {
                      if (toggles !== undefined) {
                        void toggles.handleToggleFlask(flask.slot);
                      }
                    }}
                  />
                  <span>{flask.slot}</span>
                  <span className="muted">{flask.title}</span>
                </label>
              </li>
            ))}
          </ul>
        </section>
      )}
      {build !== undefined && toggles !== undefined && (
        <PersistentBuffs build={build} onToggleGroup={toggles.handleToggleGroup} />
      )}
      {groups.map(({ group, rows }) => (
        <section key={group.title} aria-label={group.title} className="stat-group">
          <h3>{group.title}</h3>
          <StatRows rows={rows} stats={stats} baseline={baseline} selection={selection} compact />
        </section>
      ))}
    </aside>
  );
}

export { Sidebar };
