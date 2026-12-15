import { useCallback, useMemo } from "react";
import type { CompareViewProps } from "../compare-view-props";
import type { GroupGemStates } from "../../../backend/types";
import { GroupPairRow } from "./GroupPairRow";
import type { JSX } from "react";
import { groupPairs } from "./group-matching";
import { useSupportHighlight } from "./use-support-highlight";

/**
 * The Skills view of upstream `CompareTab:DrawSkills`: the socket groups of both builds side by
 * side, matched by their gems, with the gems that only one group has marked.
 */
function CompareSkills({
  primary,
  compared,
  primaryLabel,
  comparedLabel,
  index,
  workbench,
}: CompareViewProps): JSX.Element {
  const pairs = useMemo(
    () => groupPairs(primary.skills, compared.skills),
    [primary.skills, compared.skills],
  );
  const { compare, getSkillGroupGemStates } = workbench;
  const loadStates = useCallback(
    async (own: boolean, groupIndex: number): Promise<GroupGemStates> => {
      if (own) {
        return getSkillGroupGemStates(groupIndex);
      }
      return compare.comparedGroupGemStates(index, groupIndex);
    },
    [compare, getSkillGroupGemStates, index],
  );
  const highlight = useSupportHighlight(loadStates);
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
            game={primary.game}
            primary={primary.skills}
            primaryItems={primary.items}
            compared={compared.skills}
            comparedItems={compared.items}
            highlight={highlight}
          />
        ))}
      </ul>
    </section>
  );
}

export { CompareSkills };
