// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConfigValue, ConfigView, Game } from "../../backend/types";
import { OPTION_GROUPS, optionsFor } from "./config-options";
import { ConfigOptionField } from "./ConfigOptionField";
import type { JSX } from "react";
import { QuestRewards } from "./QuestRewards";

interface CombatTogglesProps {
  readonly game: Game;
  readonly config: readonly ConfigView[];
  readonly disabled: boolean;
  readonly onChange: (name: string, value: ConfigValue) => Promise<boolean>;
  readonly onRemove: (name: string) => Promise<boolean>;
}

const EMPTY_LENGTH = 0;

/** Engine-backed combat, charge, buff, enemy, quest, and penalty options grouped by category. */
function CombatToggles({
  game,
  config,
  disabled,
  onChange,
  onRemove,
}: CombatTogglesProps): JSX.Element {
  const byName = new Map(config.map((input) => [input.name, input.value]));
  const options = optionsFor(game);
  const groups = OPTION_GROUPS.map((title) => ({
    entries: options.filter((option) => option.group === title),
    title,
  })).filter((group) => group.entries.length > EMPTY_LENGTH);

  return (
    <div className="combat-toggles">
      {game === "poe2" && <QuestRewards config={config} disabled={disabled} onChange={onChange} />}
      {groups.map((group) => (
        <fieldset key={group.title} className="config-group" disabled={disabled}>
          <legend>{group.title}</legend>
          {group.entries.map((option) => (
            <ConfigOptionField
              key={option.name}
              option={option}
              value={byName.get(option.name)}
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
