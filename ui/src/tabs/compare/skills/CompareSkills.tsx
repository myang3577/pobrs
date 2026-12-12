import type { CompareViewProps } from "../compare-view-props";
import type { JSX } from "react";

/** The skills view of the Compare tab. */
function CompareSkills({ comparedLabel }: CompareViewProps): JSX.Element {
  return <p className="muted">{comparedLabel}</p>;
}

export { CompareSkills };
