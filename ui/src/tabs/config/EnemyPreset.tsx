// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  BOSS_INPUT,
  BOSS_TIERS,
  DEFAULT_BOSS_TIER,
  ENEMY_LEVEL_INPUT,
  ENEMY_LEVEL_MAX,
  ENEMY_LEVEL_MIN,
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
}

/** Boss tier and level of the enemy. */
function EnemyPreset({ boss, level, disabled, onChange }: EnemyPresetProps): JSX.Element {
  const savedLevel = level ?? "";
  return (
    <fieldset className="config-group enemy-preset" disabled={disabled}>
      <legend>Enemy preset</legend>
      <label>
        Enemy boss tier
        <select
          value={boss ?? DEFAULT_BOSS_TIER}
          onChange={(event) => {
            void onChange(BOSS_INPUT, { type: "text", value: event.target.value });
          }}
        >
          {BOSS_TIERS.map((tier) => (
            <option key={tier} value={tier}>
              {tier}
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
        />
      </div>
    </fieldset>
  );
}

export { EnemyPreset };
