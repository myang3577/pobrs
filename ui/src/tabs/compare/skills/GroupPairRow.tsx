import { GroupColumn } from "./GroupColumn";
import type { GroupPair } from "./group-matching";
import type { JSX } from "react";
import type { SkillGroupView } from "../../../backend/types";

interface GroupPairRowProps {
  readonly pair: GroupPair;
  readonly primary: readonly SkillGroupView[];
  readonly compared: readonly SkillGroupView[];
}

/** A group of the active build beside its matched compared group. */
function GroupPairRow({ pair, primary, compared }: GroupPairRowProps): JSX.Element {
  return (
    <li className="compare-columns">
      <GroupColumn
        groups={primary}
        index={pair.primaryIndex}
        gems={pair.primaryGems}
        side="Primary"
      />
      <GroupColumn
        groups={compared}
        index={pair.comparedIndex}
        gems={pair.comparedGems}
        side="Compared"
      />
    </li>
  );
}

export { GroupPairRow };
