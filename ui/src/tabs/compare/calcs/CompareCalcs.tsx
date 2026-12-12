import type { CompareViewProps } from "../compare-view-props";
import type { JSX } from "react";

/** The calcs view of the Compare tab. */
function CompareCalcs({ comparedLabel }: CompareViewProps): JSX.Element {
  return <p className="muted">{comparedLabel}</p>;
}

export { CompareCalcs };
