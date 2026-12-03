// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game } from "../backend/types";
import { GAME_LABELS } from "../game-labels";
import type { JSX } from "react";
import { SIDEBAR_SECTIONS } from "./sidebar-sections";
import { StatRows } from "../stats/StatRows";
import { visibleRows } from "../stats/stat-row";

interface SidebarProps {
  readonly game: Game;
  /** The build to show. `undefined` when no build of the active game is imported. */
  readonly build: BuildView | undefined;
}

function emptyMessage(game: Game, build: BuildView | undefined): string {
  if (build === undefined) {
    return `No ${GAME_LABELS[game]} build imported.`;
  }
  return "Load game data for this game to calculate stats.";
}

/** PoB-style stat sidebar. */
function Sidebar({ game, build }: SidebarProps): JSX.Element {
  const stats = build?.stats ?? {};
  const groups = SIDEBAR_SECTIONS.map((group) => ({
    group,
    rows: visibleRows(group.rows, game, stats),
  })).filter(({ rows }) => rows.length > 0);
  return (
    <aside aria-label="Build stats" className="sidebar">
      {groups.length === 0 && <p className="muted">{emptyMessage(game, build)}</p>}
      {groups.map(({ group, rows }) => (
        <section key={group.title} aria-label={group.title} className="stat-group">
          <h3>{group.title}</h3>
          <StatRows rows={rows} stats={stats} />
        </section>
      ))}
    </aside>
  );
}

export { Sidebar };
