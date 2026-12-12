import type { CompareViewProps } from "../compare-view-props";
import type { JSX } from "react";

/** The items view of the Compare tab. */
function CompareItems({ comparedLabel }: CompareViewProps): JSX.Element {
  return <p className="muted">{comparedLabel}</p>;
}

export { CompareItems };
