import type { JSX } from "react";
import type { StatDelta } from "./stat-delta";

/** The change of a stat against the baseline, green when it is better and red when it is worse. */
function DeltaBadge({ delta }: { readonly delta: StatDelta }): JSX.Element {
  return (
    <span className="stat-delta" data-direction={delta.direction}>
      {delta.text}
    </span>
  );
}

export { DeltaBadge };
