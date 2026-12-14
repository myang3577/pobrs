// One and zero points read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { JSX } from "react";
import type { NodeWarnings } from "./tooltip-props";
import type { ThresholdAttribute } from "../../../backend/tree-annotations";

const TRACE_TIP =
  "Tip: To reach this node by a different path, hold Shift, then trace the path and click this node";

/** The path length, or the trace length during a Shift trace, like upstream. */
function renderPathSection(
  pathLength: number,
  tracedNodes: number | undefined,
): JSX.Element | undefined {
  if (tracedNodes !== undefined) {
    return <div className="tree-path-length">{tracedNodes} nodes in trace path</div>;
  }
  if (pathLength === 0) {
    return undefined;
  }
  return (
    <div className="tree-path-length">
      <div>{pathLength} points to node</div>
      {pathLength > 1 && <div className="tree-tooltip-tip">{TRACE_TIP}</div>}
    </div>
  );
}

const ATTRIBUTE_NAMES: Readonly<Record<ThresholdAttribute, string>> = {
  dexterity: "Dexterity",
  intelligence: "Intelligence",
  strength: "Strength",
};

/**
 * The threshold jewels that a socket supports, like upstream `PassiveTreeView:AddNodeName`: the
 * nodes in its radius give 40 or more of the attribute.
 */
function renderThresholdLines(
  attributes: readonly ThresholdAttribute[] | undefined,
): JSX.Element | undefined {
  if (attributes === undefined || attributes.length === 0) {
    return undefined;
  }
  return (
    <div className="tree-tooltip-threshold">
      {attributes.map((attribute) => (
        <div key={attribute}>
          Can support <span className={`attribute-${attribute}`}>{ATTRIBUTE_NAMES[attribute]}</span>{" "}
          threshold jewels
        </div>
      ))}
    </div>
  );
}

/** The distance of an allocated socket to the class start (`PassiveTreeView:AddNodeName`). */
function renderStartDistance(distance: number | undefined): JSX.Element | undefined {
  if (distance === undefined || distance === 0) {
    return undefined;
  }
  return <div className="tree-path-length">Distance to start: {distance}</div>;
}

/**
 * The `PoE` 2 lines of upstream `AddGlobalNodeWarningsToTooltip` and of the unlock constraint of
 * the node.
 */
function renderWarnings(warnings: NodeWarnings | undefined): JSX.Element | undefined {
  if (warnings === undefined) {
    return undefined;
  }
  const { globalBlock, requiredNodes } = warnings;
  return (
    <>
      {globalBlock !== undefined && (
        <div className="tree-diff">
          <div>{globalBlock.warning}</div>
          <div className="tree-tooltip-tip">{globalBlock.tip}</div>
        </div>
      )}
      {requiredNodes.length > 0 && (
        <div className="tree-diff">
          {requiredNodes.map((name) => (
            <div key={name}>Requires allocation of node: {name}</div>
          ))}
        </div>
      )}
    </>
  );
}

/** The tips at the end of the tooltip. Shift also hides the tooltip of a socket. */
function renderHideTips(socket: boolean): JSX.Element {
  if (socket) {
    return <div className="tree-tooltip-tip">Tip: Hold Shift or Ctrl to hide this tooltip.</div>;
  }
  return (
    <div className="tree-tooltip-tip">
      <div>Tip: Hold Ctrl to hide this tooltip.</div>
      <div>Tip: Press Ctrl+C to copy this node&apos;s text.</div>
    </div>
  );
}

/** The `PoE` 2 build note of the node and how to edit it, like upstream. */
function renderNoteLines(
  note: { readonly text: string | undefined } | undefined,
): JSX.Element | undefined {
  if (note === undefined) {
    return undefined;
  }
  return (
    <div className="tree-tooltip-note">
      <div className="tree-tooltip-tip">
        Shift + Right-Click to add a build note (PoE2 .build export)
      </div>
      {note.text !== undefined && <div className="tree-tooltip-note-text">Note: {note.text}</div>}
    </div>
  );
}

export {
  renderHideTips,
  renderNoteLines,
  renderPathSection,
  renderStartDistance,
  renderThresholdLines,
  renderWarnings,
};
