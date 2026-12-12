// Indexes, zero, and one read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { MasteryEffectView, TreeNodeView } from "../../../backend/types";
import {
  renderNoteLines,
  renderPathSection,
  renderRecipeSection,
  renderThresholdLines,
} from "./node-lines";
import { GrantedSkills } from "./GrantedSkills";
import type { JSX } from "react";
import { NodeDiffSections } from "./NodeDiffSections";
import { PowerDetails } from "../power/PowerDetails";
import { TimelessDetails } from "./TimelessDetails";
import type { TreeTooltipProps } from "./tooltip-props";

const SOCKET_JEWEL_INSERT_TIP = "Right-click socket to insert jewel";

const NO_LINES: readonly number[] = [];

function lineClass(unsupported: readonly number[], index: number): string | undefined {
  if (unsupported.includes(index)) {
    return "tree-tooltip-unsupported";
  }
  return undefined;
}

/** Text lines. Like upstream, the lines that the engine does not support show in red. */
function renderLines(
  lines: readonly string[],
  prefix: string,
  unsupported: readonly number[] = NO_LINES,
): readonly JSX.Element[] {
  return lines.map((line, index) => (
    // Stat, reminder, and flavour lines have no ID and can repeat; order is static per node.
    // oxlint-disable-next-line react/no-array-index-key
    <div key={`${prefix}:${index}:${line}`} className={lineClass(unsupported, index)}>
      {line}
    </div>
  ));
}

function renderTextSection(
  lines: readonly string[] | undefined,
  className: string,
): JSX.Element | undefined {
  if (lines === undefined || lines.length === 0) {
    return undefined;
  }
  return <div className={className}>{renderLines(lines, className)}</div>;
}

function renderMasterySection(
  stats: readonly string[] | undefined,
  effects: readonly MasteryEffectView[],
  takenEffectIds: readonly number[] | undefined,
): JSX.Element | undefined {
  if (stats !== undefined && stats.length > 0) {
    return (
      <div className="tree-diff">
        <div className="muted">Active mastery:</div>
        {renderLines(stats, "active")}
      </div>
    );
  }
  const available = effects.filter((effect) => takenEffectIds?.includes(effect.id) !== true);
  if (available.length === 0) {
    return undefined;
  }
  return (
    <div className="tree-diff">
      <div className="muted">Available Mastery options:</div>
      {available.map((effect) => (
        <div key={effect.id} className="tree-mastery-option">
          {renderLines(effect.stats, String(effect.id), effect.unsupported_lines)}
        </div>
      ))}
    </div>
  );
}

function renderStartDistance(distance: number | undefined): JSX.Element | undefined {
  if (distance === undefined || distance === 0) {
    return undefined;
  }
  return <div className="tree-path-length">Distance to start: {distance}</div>;
}

/** How the user changes the choice of the node. */
function nodeChoiceTip(node: TreeNodeView): string | undefined {
  if (node.choice === undefined || node.choice.kind === "class") {
    return undefined;
  }
  if (node.choice.kind === "attribute") {
    return "Right-click to change the attribute";
  }
  if (node.kind === "mastery") {
    return "Right-click to edit the runegraft";
  }
  return "Right-click to edit the tattoo";
}

/** The body of the tooltip of a node without a socketed jewel. */
function renderNodeBody(props: TreeTooltipProps): JSX.Element {
  const { hover, pathLength, preview, masteryEffectStats, takenMasteryEffectIds } = props;
  const { anointed, canEditJewel, isAllocatedSocket, timeless, power } = props;
  const choiceTip = nodeChoiceTip(hover.node);
  const showInsertTip =
    hover.node.kind === "socket" && isAllocatedSocket === true && canEditJewel === true;
  return (
    <div className="tree-tooltip-body">
      {renderLines(hover.node.stats, "stat", hover.node.unsupported_lines)}
      <GrantedSkills skills={hover.node.granted_skills} />
      {renderRecipeSection(hover.node.recipe)}
      {anointed !== undefined && (
        <div className="tree-annotation-source">Granted by: {anointed.source}</div>
      )}
      {timeless !== undefined && <TimelessDetails change={timeless} />}
      {hover.node.replaced !== true &&
        renderMasterySection(masteryEffectStats, hover.node.mastery_effects, takenMasteryEffectIds)}
      {renderTextSection(hover.node.reminder_text, "tree-tooltip-reminder")}
      {renderTextSection(hover.node.flavour_text, "tree-tooltip-flavour")}
      {renderThresholdLines(props.thresholdAttributes)}
      {renderStartDistance(props.startDistance)}
      {renderPathSection(pathLength, props.tracedNodes)}
      {power !== undefined && <PowerDetails power={power} />}
      <NodeDiffSections
        preview={preview}
        alone={props.alone}
        pathLength={pathLength}
        goldPerPoint={props.goldPerPoint}
        ascendancy={hover.node.ascendancy}
      />
      {showInsertTip && <div className="tree-tooltip-tip">{SOCKET_JEWEL_INSERT_TIP}</div>}
      {choiceTip !== undefined && <div className="tree-tooltip-tip">{choiceTip}</div>}
      {renderNoteLines(props.note)}
    </div>
  );
}

export { renderNodeBody, renderStartDistance };
