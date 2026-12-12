import type { CompareViewProps } from "../compare-view-props";
import type { JSX } from "react";

/** The config view of the Compare tab. */
function CompareConfig({ comparedLabel }: CompareViewProps): JSX.Element {
  return <p className="muted">{comparedLabel}</p>;
}

export { CompareConfig };
