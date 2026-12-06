// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ConfigOptionField } from "./ConfigOptionField";
import type { Game } from "../../backend/types";
import type { JSX } from "react";
import { QuestRewards } from "./QuestRewards";
import type { QuestRewardsProps } from "./QuestRewards";
import { visibleGroups } from "./general/config-search";

interface CombatTogglesProps extends QuestRewardsProps {
  readonly game: Game;
}

/** Engine-backed combat, charge, buff, enemy, quest, and penalty options grouped by category. */
function CombatToggles(props: CombatTogglesProps): JSX.Element {
  const { game, values, disabled, query, onChange, onRemove } = props;
  return (
    <div className="combat-toggles">
      {game === "poe2" && (
        <QuestRewards
          values={values}
          disabled={disabled}
          query={query}
          onChange={onChange}
          onRemove={onRemove}
        />
      )}
      {visibleGroups(game, query).map((group) => (
        <fieldset key={group.title} className="config-group" disabled={disabled}>
          <legend>{group.title}</legend>
          {group.entries.map((option) => (
            <ConfigOptionField
              key={option.name}
              option={option}
              value={values.get(option.name)}
              onChange={onChange}
              onRemove={onRemove}
            />
          ))}
        </fieldset>
      ))}
    </div>
  );
}

export { CombatToggles };
