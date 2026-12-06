// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConfigValue, ConfigView } from "../../backend/types";
import type { JSX } from "react";
import { POE2_QUEST_OPTIONS } from "./config-options";

interface QuestRewardsProps {
  readonly config: readonly ConfigView[];
  readonly disabled: boolean;
  readonly onChange: (name: string, value: ConfigValue) => Promise<boolean>;
}

/** PoE 2 campaign quest rewards. The engine treats any value other than `false` as enabled. */
function QuestRewards({ config, disabled, onChange }: QuestRewardsProps): JSX.Element {
  const byName = new Map(config.map((input) => [input.name, input.value]));
  return (
    <fieldset className="config-group" disabled={disabled}>
      <legend>Campaign quests</legend>
      {POE2_QUEST_OPTIONS.map(({ label, name }) => (
        <label key={name} className="check">
          <input
            type="checkbox"
            checked={byName.get(name) !== "false"}
            onChange={(event) => {
              void onChange(name, { type: "bool", value: event.target.checked });
            }}
          />
          {label}
        </label>
      ))}
    </fieldset>
  );
}

export { QuestRewards };
