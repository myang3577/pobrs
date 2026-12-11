// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { SidebarSection, SidebarView } from "../backend/types/calcs";
import type { BaselineStats } from "../stats/stat-delta";
import type { JSX } from "react";
import type { StatMap } from "../backend/types";
import { StatRows } from "../stats/StatRows";
import type { StatSelection } from "../stats/StatRows";

interface RowContext {
  readonly stats: StatMap;
  readonly baseline?: BaselineStats | undefined;
  readonly selection?: StatSelection | undefined;
}

interface SidebarStatsProps extends RowContext {
  readonly sidebar: SidebarView;
}

const NONE = 0;
const ONE = 1;

function warningsTitle(count: number): string {
  if (count > ONE) {
    return `${count} warnings`;
  }
  return "1 warning";
}

function renderWarnings(warnings: readonly string[]): JSX.Element {
  return (
    <section aria-label="Build warnings" className="stat-group build-warnings">
      <details open>
        <summary>
          <h3 className="stat-group-title">{warningsTitle(warnings.length)}</h3>
        </summary>
        <ul>
          {warnings.map((warning) => (
            <li key={warning}>{warning}</li>
          ))}
        </ul>
      </details>
    </section>
  );
}

function renderSection(
  section: SidebarSection,
  owner: "Minion" | "Player",
  context: RowContext,
): JSX.Element {
  let { title } = section;
  if (owner === "Minion") {
    title = `Minion ${section.title}`;
  }
  return (
    <section key={title} aria-label={title} className="stat-group">
      <details open>
        <summary>
          <h3 className="stat-group-title">{title}</h3>
        </summary>
        {section.blocks.map((rows) => (
          <StatRows
            key={rows[NONE]?.key}
            rows={rows}
            stats={context.stats}
            baseline={context.baseline}
            selection={context.selection}
          />
        ))}
      </details>
    </section>
  );
}

/** The warnings of the build, and the stats of the minion and the player in sections. */
function SidebarStats({ sidebar, stats, baseline, selection }: SidebarStatsProps): JSX.Element {
  const context = { baseline, selection, stats };
  return (
    <>
      {sidebar.warnings.length > NONE && renderWarnings(sidebar.warnings)}
      {sidebar.skill_disabled && <p className="muted skill-disabled">Main skill disabled</p>}
      {sidebar.minion.map((section) => renderSection(section, "Minion", context))}
      {sidebar.player.map((section) => renderSection(section, "Player", context))}
    </>
  );
}

export { SidebarStats };
