import type { JSX } from "react";
import type { NodePowerEntry } from "../../../backend/types";
import { pointsText } from "./power-report";

/** Significant digits of the offence and defence, as upstream `%g` shows them. */
const SIGNIFICANT_DIGITS = 6;

/** The node power of one node, with the label of its stat. */
interface NodePowerDetail {
  readonly label: string;
  readonly entry: NodePowerEntry;
}

/** The power of a node in the tooltip: the node alone, and its path per point. */
function PowerDetails({ power }: { readonly power: NodePowerDetail }): JSX.Element {
  const { entry } = power;
  if (entry.defence !== null) {
    return (
      <div className="tree-diff">
        <div className="muted">Power ({power.label}):</div>
        <div>
          DPS power: {Number(entry.power.toPrecision(SIGNIFICANT_DIGITS))} Defence power:{" "}
          {Number(entry.defence.toPrecision(SIGNIFICANT_DIGITS))}
        </div>
      </div>
    );
  }
  return (
    <div className="tree-diff">
      <div className="muted">Power ({power.label}):</div>
      <div>This node: {entry.power_text}</div>
      <div>
        Per point: {entry.per_point_text} ({pointsText(entry)} pts)
      </div>
    </div>
  );
}

export { PowerDetails };
export type { NodePowerDetail };
