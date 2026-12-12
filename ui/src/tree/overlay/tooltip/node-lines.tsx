// One and zero points read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { JSX } from "react";
import { OilRecipeChips } from "../../../assets/ui-art/OilRecipeChips";
import type { ThresholdAttribute } from "../../../backend/tree-annotations";

function pathLabel(length: number): string {
  if (length === 1) {
    return "Path: 1 point";
  }
  return `Path: ${length} points`;
}

const TRACE_TIP =
  "Tip: To reach this node by a different path, hold Shift, then trace the path and click this node";

/** The path length, or the trace length during a Shift trace, like upstream. */
function renderPathSection(pathLength: number, tracedNodes: number | undefined): JSX.Element[] {
  if (tracedNodes !== undefined) {
    return [
      <div key="trace" className="tree-path-length">
        {tracedNodes} nodes in trace path
      </div>,
    ];
  }
  if (pathLength === 0) {
    return [];
  }
  const lines = [
    <div key="path" className="tree-path-length">
      {pathLabel(pathLength)}
    </div>,
  ];
  if (pathLength > 1) {
    lines.push(
      <div key="tip" className="tree-tooltip-tip">
        {TRACE_TIP}
      </div>,
    );
  }
  return lines;
}

/** The oils or emotions of an anoint or instill of the node. */
function renderRecipeSection(recipe: readonly string[] | undefined): JSX.Element | undefined {
  if (recipe === undefined || recipe.length === 0) {
    return undefined;
  }
  return (
    <div className="tree-tooltip-recipe" aria-label="Anoint recipe">
      <OilRecipeChips recipe={recipe} />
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

export { renderNoteLines, renderPathSection, renderRecipeSection, renderThresholdLines };
