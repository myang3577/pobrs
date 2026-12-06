// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  BOSS_INPUT,
  ENEMY_LEVEL_INPUT,
  ENEMY_LEVEL_MAX,
  ENEMY_LEVEL_MIN,
  bossTierOptions,
  normalizeBossTier,
} from "./config-controls";
import { ConfigNumberInput } from "./ConfigNumberInput";
import type { ConfigValue } from "../../backend/types";
import type { JSX } from "react";

interface EnemyPresetProps {
  /** Saved `enemyIsBoss` and `enemyLevel` values. `undefined` when the build has no such input. */
  readonly boss: string | undefined;
  readonly level: string | undefined;
  readonly disabled: boolean;
  readonly onChange: (name: string, value: ConfigValue) => Promise<boolean>;
  readonly onRemove: (name: string) => Promise<boolean>;
}

/** Boss tier and clearable level of the enemy. */
function EnemyPreset({ boss, level, disabled, onChange, onRemove }: EnemyPresetProps): JSX.Element {
  const savedLevel = level ?? "";
  const tier = normalizeBossTier(boss);
  return (
    <fieldset className="config-group enemy-preset" disabled={disabled}>
      <legend>Enemy preset</legend>
      <label>
        Enemy boss tier
        <select
          value={tier}
          onChange={(event) => {
            void onChange(BOSS_INPUT, { type: "text", value: event.target.value });
          }}
        >
          {bossTierOptions(tier).map((option) => (
            <option key={option} value={option}>
              {option}
            </option>
          ))}
        </select>
      </label>
      <div className="field">
        <span>Enemy level</span>
        <ConfigNumberInput
          key={`${ENEMY_LEVEL_INPUT}:${savedLevel}`}
          name="Enemy level"
          value={savedLevel}
          min={ENEMY_LEVEL_MIN}
          max={ENEMY_LEVEL_MAX}
          integer
          onCommit={async (value) => onChange(ENEMY_LEVEL_INPUT, { type: "number", value })}
          onClear={async () => onRemove(ENEMY_LEVEL_INPUT)}
        />
      </div>
    </fieldset>
  );
}

export { EnemyPreset };
