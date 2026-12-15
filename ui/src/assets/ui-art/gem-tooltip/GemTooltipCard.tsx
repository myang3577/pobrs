// The card and its line list are one unit.
/* oxlint-disable react/no-multi-comp */

// Props and line records are readonly at the interface level, which the rule does not see.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemColor, GemTooltip, GemTooltipLine } from "../../../backend/types/gems";
import type { GemTooltipState } from "./gem-tooltip-loader";
import type { JSX } from "react";
import { gemColorClass } from "./gem-color";
import { withKeys } from "../../../shared/with-keys";

const FIRST = 0;

function lineKey(line: GemTooltipLine): string {
  return `${line.style}:${line.spans.map((span) => span.text).join("")}`;
}

/** The CSS class of a line. The first line, the gem name, has the attribute color of the gem. */
function lineClass(line: GemTooltipLine, index: number, color: GemColor): string {
  if (line.style === "title" && index === FIRST) {
    return `gem-tooltip-name ${gemColorClass(color)}`;
  }
  if (line.style === "title") {
    return "gem-tooltip-effect-name";
  }
  return `gem-tooltip-${line.style}`;
}

interface TooltipLineProps {
  readonly line: GemTooltipLine;
  readonly className: string;
}

/** A line in its upstream colors. A separator is a rule. */
function TooltipLine({ line, className }: TooltipLineProps): JSX.Element {
  if (line.style === "separator") {
    return <hr className="gem-tooltip-separator" />;
  }
  return (
    <p className={className}>
      {withKeys(line.spans, (span) => span.text).map(({ key, item }) => (
        <span key={key} data-color={item.color}>
          {item.text}
        </span>
      ))}
    </p>
  );
}

interface GemTooltipLinesProps {
  readonly lines: readonly GemTooltipLine[];
  readonly color: GemColor;
}

/** The lines of a gem tooltip. */
function GemTooltipLines({ lines, color }: GemTooltipLinesProps): JSX.Element {
  return (
    <div className="gem-tooltip-lines">
      {withKeys(lines, lineKey).map(({ key, item }, index) => (
        <TooltipLine key={key} line={item} className={lineClass(item, index, color)} />
      ))}
    </div>
  );
}

interface GemTooltipCardProps {
  /** The gem name to show while the tooltip loads or when it failed. */
  readonly nameSpec: string;
  readonly state: GemTooltipState;
}

function readyTooltip(state: GemTooltipState): GemTooltip | undefined {
  if (state.status === "ready") {
    return state.tooltip;
  }
  return undefined;
}

/** The lines of the gem tooltip, or the gem name while the tooltip loads or when it failed. */
function GemTooltipCard({ nameSpec, state }: GemTooltipCardProps): JSX.Element {
  const tooltip = readyTooltip(state);
  return (
    <div className="gem-tooltip-body">
      {tooltip === undefined && (
        <p className={`gem-tooltip-name ${gemColorClass("none")}`}>{nameSpec}</p>
      )}
      {tooltip !== undefined && <GemTooltipLines lines={tooltip.lines} color={tooltip.color} />}
      {state.status === "loading" && <p className="muted">Loading gem details…</p>}
      {state.status === "error" && <p className="muted">{state.message}</p>}
    </div>
  );
}

export { GemTooltipCard, GemTooltipLines };
