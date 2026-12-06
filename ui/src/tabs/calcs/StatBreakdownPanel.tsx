// Zero check for post-scaling total reads clearer as a numeric literal.
/* oxlint-disable eslint/no-magic-numbers */

import type { BreakdownComponent, StatBreakdown } from "../../backend/types";
import {
  breakdownStatLabel,
  formatBreakdownFinal,
  formatMoreMult,
  formatPlainNumber,
  formatSigned,
  partitionEntries,
} from "./breakdown-format";
import { BreakdownTable } from "./BreakdownTable";
import { ComponentsTable } from "./ComponentsTable";
import type { JSX } from "react";

const NO_COMPONENTS: readonly BreakdownComponent[] = [];

interface StatBreakdownPanelProps {
  readonly statKey: string;
  readonly status: "error" | "loading" | "ready";
  readonly breakdown: StatBreakdown | undefined;
  readonly error?: string | undefined;
  readonly onClose: () => void;
}

function renderScalingMetrics(breakdown: StatBreakdown): JSX.Element {
  if (breakdown.override_value !== null) {
    return (
      <div className="breakdown-metric">
        <dt>Override</dt>
        <dd>{formatPlainNumber(breakdown.override_value)}</dd>
      </div>
    );
  }
  return (
    <>
      <div className="breakdown-metric">
        <dt>Base</dt>
        <dd>{formatPlainNumber(breakdown.base_total)}</dd>
      </div>
      <div className="breakdown-metric">
        <dt>Increased</dt>
        <dd>{formatSigned(breakdown.inc_total)}%</dd>
      </div>
      <div className="breakdown-metric">
        <dt>More</dt>
        <dd>{formatMoreMult(breakdown.more_mult)}</dd>
      </div>
      {breakdown.post_scaling_total !== 0 && (
        <div className="breakdown-metric">
          <dt>Post-scaling</dt>
          <dd>{formatSigned(breakdown.post_scaling_total)}</dd>
        </div>
      )}
    </>
  );
}

function renderSummary(statKey: string, breakdown: StatBreakdown): JSX.Element {
  return (
    <dl className="breakdown-summary" aria-label="Breakdown formula summary">
      {renderScalingMetrics(breakdown)}
      <div className="breakdown-metric breakdown-final">
        <dt>Final</dt>
        <dd>{formatBreakdownFinal(statKey, breakdown.final_value)}</dd>
      </div>
    </dl>
  );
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
  const { primary, secondary } = partitionEntries(props.breakdown.entries);
  const components = props.breakdown.components ?? NO_COMPONENTS;
  return (
    <>
      {renderSummary(props.statKey, props.breakdown)}
      {components.length > 0 && <ComponentsTable components={components} />}
      {primary.length > 0 && <BreakdownTable title="Primary contributors" entries={primary} />}
      {secondary.length > 0 && (
        <BreakdownTable title="Supporting contributors" entries={secondary} />
      )}
      {primary.length === 0 && secondary.length === 0 && components.length === 0 && (
        <p className="muted">No modifier entries recorded.</p>
      )}
    </>
  );
}

/** Detailed modifier breakdown panel for the currently selected calculated stat. */
function StatBreakdownPanel(props: StatBreakdownPanelProps): JSX.Element {
  const label = breakdownStatLabel(props.statKey);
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
