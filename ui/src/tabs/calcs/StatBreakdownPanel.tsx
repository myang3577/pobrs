import type { JSX } from "react";
import type { StatBreakdown } from "../../backend/types";
import { StatBreakdownBody } from "./StatBreakdownBody";
import { statLabel } from "../../stats/stat-label";

interface StatBreakdownPanelProps {
  readonly statKey: string;
  readonly status: "error" | "loading" | "ready";
  readonly breakdown: StatBreakdown | undefined;
  readonly error?: string | undefined;
  readonly onClose: () => void;
}

function renderBody(props: StatBreakdownPanelProps): JSX.Element {
  if (props.status === "loading" && props.breakdown === undefined) {
    return <p className="muted">Loading modifier breakdown…</p>;
  }
  if (props.status === "error") {
    return (
      <p className="error" role="alert">
        {props.error ?? "Failed to load stat breakdown."}
      </p>
    );
  }
  if (props.breakdown === undefined) {
    return <p className="muted">No modifier breakdown available for {props.statKey}.</p>;
  }
  return <StatBreakdownBody breakdown={props.breakdown} />;
}

/** Detailed modifier breakdown panel for the currently selected calculated stat. */
function StatBreakdownPanel(props: StatBreakdownPanelProps): JSX.Element {
  const label = statLabel(props.statKey);
  const showKey = label !== props.statKey;
  const refreshing = props.status === "loading" && props.breakdown !== undefined;
  return (
    <section aria-label="Stat Breakdown" className="stat-breakdown-panel">
      <div className="breakdown-header">
        <div>
          <h3>
            {label}
            {showKey && <span className="breakdown-key"> ({props.statKey})</span>}
          </h3>
          {refreshing && (
            <span className="muted" role="status">
              Updating…
            </span>
          )}
        </div>
        <button type="button" aria-label="Close stat breakdown" onClick={props.onClose}>
          Close
        </button>
      </div>
      {renderBody(props)}
    </section>
  );
}

export { StatBreakdownPanel };
