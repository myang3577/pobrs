// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemView, SkillGroupView } from "../../../backend/types";
import { GroupColumn } from "./GroupColumn";
import type { GroupPair } from "./group-matching";
import type { JSX } from "react";
import type { SupportHighlight } from "./use-support-highlight";

interface GroupPairRowProps {
  readonly pair: GroupPair;
  readonly game: Game;
  readonly primary: readonly SkillGroupView[];
  readonly primaryItems: readonly ItemView[];
  readonly compared: readonly SkillGroupView[];
  readonly comparedItems: readonly ItemView[];
  readonly highlight: SupportHighlight;
}

/** A group of the active build beside its matched compared group. */
function GroupPairRow({
  pair,
  game,
  primary,
  primaryItems,
  compared,
  comparedItems,
  highlight,
}: GroupPairRowProps): JSX.Element {
  return (
    <li className="compare-columns">
      <GroupColumn
        game={game}
        groups={primary}
        items={primaryItems}
        index={pair.primaryIndex}
        gems={pair.primaryGems}
        side="Primary"
        highlight={highlight}
      />
      <GroupColumn
        game={game}
        groups={compared}
        items={comparedItems}
        index={pair.comparedIndex}
        gems={pair.comparedGems}
        side="Compared"
        highlight={highlight}
      />
    </li>
  );
}

export { GroupPairRow };
