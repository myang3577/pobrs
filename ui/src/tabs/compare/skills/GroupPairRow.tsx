// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { GroupColumn } from "./GroupColumn";
import type { GroupPair } from "./group-matching";
import type { JSX } from "react";
import type { SkillGroupView } from "../../../backend/types";
import type { SupportHighlight } from "./use-support-highlight";

interface GroupPairRowProps {
  readonly pair: GroupPair;
  readonly primary: readonly SkillGroupView[];
  readonly compared: readonly SkillGroupView[];
  readonly highlight: SupportHighlight;
}

/** A group of the active build beside its matched compared group. */
function GroupPairRow({ pair, primary, compared, highlight }: GroupPairRowProps): JSX.Element {
  return (
    <li className="compare-columns">
      <GroupColumn
        groups={primary}
        index={pair.primaryIndex}
        gems={pair.primaryGems}
        side="Primary"
        highlight={highlight}
      />
      <GroupColumn
        groups={compared}
        index={pair.comparedIndex}
        gems={pair.comparedGems}
        side="Compared"
        highlight={highlight}
      />
    </li>
  );
}

export { GroupPairRow };
