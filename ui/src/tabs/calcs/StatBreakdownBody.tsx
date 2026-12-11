// Zero check for post-scaling total reads clearer as a numeric literal.
/* oxlint-disable eslint/no-magic-numbers */

// Props are readonly at the interface level.

import type { BreakdownComponent, StatBreakdown } from "../../backend/types";
import {
  formatMoreMult,
  formatPlainNumber,
  formatSigned,
  partitionEntries,
} from "./breakdown-format";
import { BreakdownTable } from "./BreakdownTable";
import { ComponentsTable } from "./ComponentsTable";
import type { JSX } from "react";

const NO_COMPONENTS: readonly BreakdownComponent[] = [];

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

function renderSummary(breakdown: StatBreakdown): JSX.Element {
  return (
    <dl className="breakdown-summary" aria-label="Breakdown formula summary">
      {renderScalingMetrics(breakdown)}
      <div className="breakdown-metric breakdown-final">
        <dt>Final</dt>
        <dd>{formatPlainNumber(breakdown.final_value)}</dd>
      </div>
    </dl>
  );
}

/** Formula, components, and modifiers of a stat. */
function StatBreakdownBody({ breakdown }: { readonly breakdown: StatBreakdown }): JSX.Element {
  const { primary, secondary } = partitionEntries(breakdown.entries);
  const components = breakdown.components ?? NO_COMPONENTS;
  return (
    <>
      {renderSummary(breakdown)}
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

export { StatBreakdownBody };
