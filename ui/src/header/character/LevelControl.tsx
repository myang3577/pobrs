// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null mirrors the Rust `Option<u32>` of the level.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView } from "../../backend/types";
import { ConfigNumberInput } from "../../tabs/config/ConfigNumberInput";
import type { JSX } from "react";

const MIN_LEVEL = 1;
const MAX_LEVEL = 100;

interface LevelControlProps {
  readonly build: BuildView;
  /** Sets the level. `null` makes it follow the allocated points. */
  readonly onSetLevel: (level: number | null) => Promise<boolean>;
}

/** The level that the switch of the level mode sets. */
function switchedLevel(build: BuildView): number | null {
  if (build.level_auto) {
    return build.level;
  }
  return null;
}

function modeLabel(auto: boolean): string {
  if (auto) {
    return "Auto";
  }
  return "Manual";
}

/** The character level, and whether it follows the allocated passive points. */
function LevelControl({ build, onSetLevel }: LevelControlProps): JSX.Element {
  return (
    <div className="header-field">
      <span className="muted">Lv</span>
      <ConfigNumberInput
        key={`${build.game}:${build.level}`}
        name="Character level"
        className="header-level"
        min={MIN_LEVEL}
        max={MAX_LEVEL}
        integer
        value={String(build.level)}
        onCommit={onSetLevel}
      />
      <button
        type="button"
        aria-label="Automatic level"
        aria-pressed={build.level_auto}
        title="In Auto, the level follows the allocated passive points."
        onClick={() => {
          void onSetLevel(switchedLevel(build));
        }}
      >
        {modeLabel(build.level_auto)}
      </button>
    </div>
  );
}

export { LevelControl };
