// Props are readonly at the interface level.

import type { SidebarBlocks, SidebarView } from "../backend/types/calcs";
import type { JSX } from "react";
import { StatRows } from "../stats/StatRows";

interface SidebarStatsProps {
  readonly sidebar: SidebarView;
  /** Whether a row with a breakdown can show it. */
  readonly breakdowns: boolean;
  /** Breakdown key of the row whose breakdown is pinned. */
  readonly pinnedKey: string | undefined;
}

const FIRST = 0;

function renderBlocks(blocks: SidebarBlocks, props: SidebarStatsProps): JSX.Element[] {
  return blocks.map((rows) => (
    <StatRows
      key={rows[FIRST]?.key}
      rows={rows}
      breakdowns={props.breakdowns}
      pinnedKey={props.pinnedKey}
    />
  ));
}

/**
 * The stat list of upstream's sidebar (`RefreshStatList`): blocks of rows with gaps, the minion
 * under "Minion:" and the player under "Player:" when the skill has a minion, and "Skill
 * disabled:" before the rows of the player.
 */
function SidebarStats(props: SidebarStatsProps): JSX.Element {
  const { minion, player, skill_disabled: skillDisabled } = props.sidebar;
  return (
    <>
      {minion !== null && (
        <section aria-label="Minion" className="stat-actor">
          <h3 className="stat-actor-title">Minion:</h3>
          {renderBlocks(minion, props)}
        </section>
      )}
      <section aria-label="Player" className="stat-actor">
        {minion !== null && <h3 className="stat-actor-title">Player:</h3>}
        {skillDisabled && <p className="skill-disabled">Skill disabled:</p>}
        {renderBlocks(player, props)}
      </section>
    </>
  );
}

export { SidebarStats };
