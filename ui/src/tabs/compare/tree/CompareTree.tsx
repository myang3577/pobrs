import type { CompareViewProps } from "../compare-view-props";
import type { JSX } from "react";

/** The tree view of the Compare tab. */
function CompareTree({ comparedLabel }: CompareViewProps): JSX.Element {
  return <p className="muted">{comparedLabel}</p>;
}

export { CompareTree };
