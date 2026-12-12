import type { CompareViewProps } from "../compare-view-props";
import type { JSX } from "react";

/** The summary view of the Compare tab. */
function CompareSummary({ comparedLabel }: CompareViewProps): JSX.Element {
  return <p className="muted">{comparedLabel}</p>;
}

export { CompareSummary };
