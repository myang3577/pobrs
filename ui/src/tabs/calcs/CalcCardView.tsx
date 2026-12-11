// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, StatMap } from "../../backend/types";
import { sidebarRow, visibleRows } from "../../stats/stat-row";
import type { BaselineStats } from "../../stats/stat-delta";
import type { CalcCard } from "./calc-cards";
import type { JSX } from "react";
import { StatRows } from "../../stats/StatRows";
import type { StatSelection } from "../../stats/StatRows";

interface CalcCardViewProps {
  readonly card: CalcCard;
  readonly game: Game;
  readonly stats: StatMap;
  readonly baseline?: BaselineStats | undefined;
  readonly selection?: StatSelection | undefined;
}

/** One card. A section that has no values for the build stays hidden. */
function CalcCardView({ card, game, stats, baseline, selection }: CalcCardViewProps): JSX.Element {
  const sections = card.sections
    .map((section) => ({
      ...section,
      rows: visibleRows(section.rows, game, stats).map((row) => sidebarRow(stats, row)),
    }))
    .filter(({ rows }) => rows.length > 0);
  return (
    <section aria-label={`${card.title} card`} className="calc-card">
      <h3>{card.title}</h3>
      {sections.length === 0 && <p className="muted">No values for this build.</p>}
      {sections.map(({ rows, title }) => (
        <section key={title} aria-label={`${card.title}: ${title}`}>
          <h4>{title}</h4>
          <StatRows rows={rows} stats={stats} baseline={baseline} selection={selection} />
        </section>
      ))}
    </section>
  );
}

export { CalcCardView };
