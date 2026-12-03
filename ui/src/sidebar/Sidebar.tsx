// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game } from "../backend/types";
import type { BaselineStats } from "../stats/stat-delta";
import { GAME_LABELS } from "../game-labels";
import type { JSX } from "react";
import { SIDEBAR_SECTIONS } from "./sidebar-sections";
import { StatRows } from "../stats/StatRows";
import { isToggleableConsumableSlot } from "../header/game-metadata";
import { mergedStats } from "../stats/merged-stats";
import { visibleRows } from "../stats/stat-row";

interface SidebarProps {
  readonly game: Game;
  /** The build to show. `undefined` when no build of the active game is imported. */
  readonly build: BuildView | undefined;
  /** Stats of the pinned comparison baseline. Rows that differ show the change. */
  readonly baseline?: BaselineStats | undefined;
  readonly onToggleFlask?: (slot: string) => Promise<boolean>;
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
function Sidebar({ game, build, baseline, onToggleFlask }: SidebarProps): JSX.Element {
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
                    disabled={onToggleFlask === undefined}
                    aria-label={`Toggle ${flask.slot}`}
                    onChange={() => {
                      if (onToggleFlask !== undefined) {
                        void onToggleFlask(flask.slot);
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
      {groups.map(({ group, rows }) => (
        <section key={group.title} aria-label={group.title} className="stat-group">
          <h3>{group.title}</h3>
          <StatRows rows={rows} stats={stats} baseline={baseline} />
        </section>
      ))}
    </aside>
  );
}

export { Sidebar };
