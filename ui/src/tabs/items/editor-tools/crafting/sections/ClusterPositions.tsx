import type { ClusterNotablePosition } from "../../../../../backend/types";
import type { JSX } from "react";

const NONE = 0;

/** Upstream colours the front notables as positive. */
function placeClass(notable: ClusterNotablePosition): string | undefined {
  if (notable.place === "Front") {
    return "cluster-position-front";
  }
  return undefined;
}

interface ClusterPositionsProps {
  readonly positions: readonly ClusterNotablePosition[];
}

/** The "Notable positions (relative to entrance):" list of a cluster jewel. */
function ClusterPositions({ positions }: ClusterPositionsProps): JSX.Element | undefined {
  if (positions.length === NONE) {
    return undefined;
  }
  return (
    <div className="craft-subsection" role="group" aria-label="Notable positions">
      <span>Notable positions (relative to entrance):</span>
      <ul className="cluster-positions">
        {positions.map((notable) => (
          <li key={notable.name}>
            <span className={placeClass(notable)}>{notable.place}:</span> {notable.name}
          </li>
        ))}
      </ul>
    </div>
  );
}

export { ClusterPositions };
