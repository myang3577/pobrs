// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConfigValue } from "../../backend/types";
import type { JSX } from "react";
import { visibleQuests } from "./general/config-search";

/** The select value of a quest without a chosen reward. Upstream stores no input for it. */
const NO_CHOICE = "None";
const NONE_VISIBLE = 0;

interface QuestRewardsProps {
  /** Saved config values by input name. */
  readonly values: ReadonlyMap<string, string>;
  readonly disabled: boolean;
  /** Search query of the Config tab. Only matching quests show. */
  readonly query: string;
  readonly onChange: (name: string, value: ConfigValue) => Promise<boolean>;
  readonly onRemove: (name: string) => Promise<boolean>;
}

/** One line of text for a reward choice with more than one mod line. */
function choiceLabel(choice: string): string {
  return choice.split(/\n\t?/u).join(" / ");
}

/** The saved choice of a quest. No input or an empty one is no choice, as in the engine. */
function savedChoice(values: ReadonlyMap<string, string>, name: string): string {
  const saved = values.get(name);
  if (saved === undefined || saved === "") {
    return NO_CHOICE;
  }
  return saved;
}

/** The reward choices of a quest. A saved value that is not a known choice gets its own option. */
function choiceOptions(choices: readonly string[], saved: string): readonly string[] {
  if (saved === NO_CHOICE || choices.includes(saved)) {
    return choices;
  }
  return [...choices, saved];
}

/**
 * PoE 2 campaign quest rewards. The engine treats any value other than `false` as enabled for a
 * fixed reward, and applies the text of the chosen reward for a quest with a choice.
 */
function QuestRewards({
  values,
  disabled,
  query,
  onChange,
  onRemove,
}: QuestRewardsProps): JSX.Element | undefined {
  const { rewards, choices } = visibleQuests(query);
  if (rewards.length + choices.length === NONE_VISIBLE) {
    return undefined;
  }
  return (
    <fieldset className="config-group" disabled={disabled}>
      <legend>Campaign quests</legend>
      {rewards.map(({ label, name }) => (
        <label key={name} className="check">
          <input
            type="checkbox"
            checked={values.get(name) !== "false"}
            onChange={(event) => {
              void onChange(name, { type: "bool", value: event.target.checked });
            }}
          />
          {label}
        </label>
      ))}
      {choices.map((quest) => (
        <label key={quest.name}>
          {quest.label}
          <select
            value={savedChoice(values, quest.name)}
            onChange={(event) => {
              const next = event.target.value;
              if (next === NO_CHOICE) {
                void onRemove(quest.name);
              } else {
                void onChange(quest.name, { type: "text", value: next });
              }
            }}
          >
            <option value={NO_CHOICE}>None</option>
            {choiceOptions(quest.choices, savedChoice(values, quest.name)).map((choice) => (
              <option key={choice} value={choice}>
                {choiceLabel(choice)}
              </option>
            ))}
          </select>
        </label>
      ))}
    </fieldset>
  );
}

export { QuestRewards };
export type { QuestRewardsProps };
