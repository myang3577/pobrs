// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { BreakdownTable } from "../BreakdownTable";
import type { CellBreakdown } from "../../../backend/types";
import type { JSX } from "react";
import { StatBreakdownBody } from "../StatBreakdownBody";
import { withKeys } from "../../../shared/with-keys";

interface CellBreakdownPanelProps {
  readonly breakdown: CellBreakdown;
  readonly onClose: () => void;
}

const NONE = 0;

/** Breakdown of the cell that is open in the Calcs tab. */
function CellBreakdownPanel({ breakdown, onClose }: CellBreakdownPanelProps): JSX.Element {
  return (
    <section aria-label="Stat Breakdown" className="stat-breakdown-panel">
      <div className="breakdown-header">
        <h3>{breakdown.label}</h3>
        <button type="button" aria-label="Close stat breakdown" onClick={onClose}>
          Close
        </button>
      </div>
      {withKeys(breakdown.parts, (part) => part.label ?? "").map(({ item, key }) => (
        <div key={key}>
          {item.stat !== undefined && <StatBreakdownBody breakdown={item.stat} />}
          {item.mods.length > NONE && (
            <BreakdownTable title={item.label ?? "Modifiers"} entries={item.mods} />
          )}
        </div>
      ))}
    </section>
  );
}

export { CellBreakdownPanel };
