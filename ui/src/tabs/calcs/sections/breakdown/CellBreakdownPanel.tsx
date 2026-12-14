// Props are readonly at the interface level.

import type { CellBreakdown } from "../../../../backend/types";
import { CellBreakdownParts } from "./CellBreakdownParts";
import type { JSX } from "react";

interface CellBreakdownPanelProps {
  readonly breakdown: CellBreakdown;
  readonly onClose: () => void;
}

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
      <CellBreakdownParts breakdown={breakdown} />
    </section>
  );
}

export { CellBreakdownPanel };
