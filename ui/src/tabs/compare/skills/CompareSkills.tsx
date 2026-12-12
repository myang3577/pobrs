import type { CompareViewProps } from "../compare-view-props";
import { GroupPairRow } from "./GroupPairRow";
import type { JSX } from "react";
import { groupPairs } from "./group-matching";
import { useMemo } from "react";

/**
 * The Skills view of upstream `CompareTab:DrawSkills`: the socket groups of both builds side by
 * side, matched by their gems, with the gems that only one group has marked.
 */
function CompareSkills({
  primary,
  compared,
  primaryLabel,
  comparedLabel,
}: CompareViewProps): JSX.Element {
  const pairs = useMemo(
    () => groupPairs(primary.skills, compared.skills),
    [primary.skills, compared.skills],
  );
  return (
    <section aria-label="Compared skills" className="compare-skills-view">
      <div className="compare-columns">
        <h3 className="compare-added">{primaryLabel}</h3>
        <h3>{comparedLabel}</h3>
      </div>
      <ul className="compare-group-pairs" aria-label="Socket groups">
        {pairs.map((pair) => (
          <GroupPairRow
            key={pair.key}
            pair={pair}
            primary={primary.skills}
            compared={compared.skills}
          />
        ))}
      </ul>
    </section>
  );
}

export { CompareSkills };
