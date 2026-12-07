// Popover coordinates change on every hover.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, RefObject } from "react";
import type { GetStatBreakdown } from "./use-sidebar-breakdown";
import { summarizeBreakdown } from "./breakdown-summary";
import { useSidebarBreakdown } from "./use-sidebar-breakdown";

const NONE = 0;

interface SidebarBreakdownPopoverProps {
  /** The sidebar whose breakdown stat buttons the popover follows. */
  readonly sidebarRef: RefObject<HTMLElement | null>;
  readonly getStatBreakdown: GetStatBreakdown;
  /** Changes with each build update. Cached breakdowns of older revisions are stale. */
  readonly buildRevision: number;
}

/**
 * Read-only breakdown summary beside the hovered or focused sidebar stat, like PoB's sidebar stat
 * tooltip. It takes no pointer events, so every sidebar row stays clickable.
 */
function SidebarBreakdownPopover({
  sidebarRef,
  getStatBreakdown,
  buildRevision,
}: SidebarBreakdownPopoverProps): JSX.Element | undefined {
  const shown = useSidebarBreakdown(sidebarRef, getStatBreakdown, buildRevision);
  if (shown === undefined) {
    return undefined;
  }
  const summary = summarizeBreakdown(shown.stat, shown.breakdown);
  return (
    <div
      className="sidebar-breakdown-popover"
      role="tooltip"
      aria-label={`${summary.title} breakdown summary`}
      style={{ left: shown.anchor.left, top: shown.anchor.top }}
    >
      <div className="sidebar-breakdown-head">
        <strong>{summary.title}</strong>
        <span>{summary.total}</span>
      </div>
      {summary.formula !== undefined && (
        <div className="muted sidebar-breakdown-formula">{summary.formula}</div>
      )}
      {summary.lines.length > NONE && (
        <ul className="sidebar-breakdown-lines">
          {summary.lines.map((line) => (
            <li key={line.key}>
              <span className="sidebar-breakdown-value">{line.value}</span>
              <span className="sidebar-breakdown-label">{line.label}</span>
            </li>
          ))}
        </ul>
      )}
      {summary.hiddenCount > NONE && (
        <div className="muted sidebar-breakdown-more">
          +{summary.hiddenCount} more — click to open full breakdown in Calcs
        </div>
      )}
    </div>
  );
}

export { SidebarBreakdownPopover };
