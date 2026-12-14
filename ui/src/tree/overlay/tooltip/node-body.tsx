// Zero reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

import type { MasteryEffectView, TreeNodeView } from "../../../backend/types";
import {
  renderHideTips,
  renderNoteLines,
  renderPathSection,
  renderStartDistance,
  renderThresholdLines,
  renderWarnings,
} from "./node-lines";
import type { JSX } from "react";
import { NodeDiffSections } from "./NodeDiffSections";
import { NodeGold } from "./NodeGold";
import { NodeStats } from "./NodeStats";
import type { TreeTooltipProps } from "./tooltip-props";

function renderTextSection(
  lines: readonly string[] | undefined,
  className: string,
): JSX.Element | undefined {
  if (lines === undefined || lines.length === 0) {
    return undefined;
  }
  return (
    <div className={className}>
      {lines.map((line, index) => (
        // Reminder and flavour lines have no ID and can repeat; their order is static.
        // oxlint-disable-next-line react/no-array-index-key
        <div key={`${index}:${line}`}>{line}</div>
      ))}
    </div>
  );
}

/** A tattoo replaces a passive and a runegraft replaces a mastery. */
function editTypeOf(node: TreeNodeView): string {
  if (node.kind === "mastery") {
    return "runegraft";
  }
  return "tattoo";
}

/** The tattoo or runegraft tip of a `PoE` 1 node that accepts one, like upstream. */
function tattooTip(node: TreeNodeView): JSX.Element | undefined {
  if (node.choice?.kind !== "tattoo") {
    return undefined;
  }
  return (
    <div className="tree-tooltip-tip">
      Tip: Right click to edit the {editTypeOf(node)} for this node
    </div>
  );
}

/** The thresholds and the start distance of a socket, under its name. */
function renderSocketLines(props: TreeTooltipProps): JSX.Element {
  return (
    <>
      {renderThresholdLines(props.thresholdAttributes)}
      {renderStartDistance(props.startDistance)}
    </>
  );
}

/** The effects that the active and the compared spec allocate on the hovered mastery. */
interface MasteryEffects {
  readonly masteryEffect: MasteryEffectView | undefined;
  readonly comparedEffect: MasteryEffectView | undefined;
}

/**
 * The body of the node tooltip, in the order of upstream `PassiveTreeView:AddNodeTooltip`: the
 * socket lines, the stat lines, the reminder and flavour text, the tattoo tip, the stat changes,
 * the path, the gold, the `PoE` 2 warnings, and the tips. `node` is the node as the build shows it.
 */
function renderNodeBody(
  props: TreeTooltipProps,
  node: TreeNodeView,
  mastery: MasteryEffects,
): JSX.Element {
  const { pathLength, preview } = props;
  return (
    <div className="tree-tooltip-body">
      {renderSocketLines(props)}
      <NodeStats
        node={node}
        masteryEffect={mastery.masteryEffect}
        comparedEffect={mastery.comparedEffect}
        takenMasteryEffectIds={props.takenMasteryEffectIds}
      />
      {renderTextSection(node.reminder_text, "tree-tooltip-reminder")}
      {renderTextSection(node.flavour_text, "tree-tooltip-flavour")}
      {tattooTip(node)}
      <NodeDiffSections preview={preview} alone={props.alone} pathLength={pathLength} />
      {renderPathSection(pathLength, props.tracedNodes)}
      <NodeGold preview={preview} goldPerPoint={props.goldPerPoint} ascendancy={node.ascendancy} />
      {renderWarnings(props.warnings)}
      {renderHideTips(node.kind === "socket")}
      {renderNoteLines(props.note)}
    </div>
  );
}

export { renderNodeBody, renderSocketLines };
export type { MasteryEffects };
