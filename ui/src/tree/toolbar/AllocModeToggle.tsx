// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Weapon sets are numbered 0 (Main), 1, and 2, as in the build file.
/* oxlint-disable eslint/no-magic-numbers */

import type { AllocMode, Game } from "../../backend/types";
import type { JSX } from "react";
import { WEAPON_SET_COLORS } from "../draw/weapon-sets";

interface AllocModeOption {
  readonly mode: AllocMode;
  readonly label: string;
  readonly color?: string | undefined;
}

const MODE_OPTIONS: readonly AllocModeOption[] = [
  { label: "Main", mode: 0 },
  { color: WEAPON_SET_COLORS[1].edge, label: "Set 1", mode: 1 },
  { color: WEAPON_SET_COLORS[2].edge, label: "Set 2", mode: 2 },
];

interface AllocModeToggleProps {
  readonly game: Game;
  readonly allocMode: AllocMode;
  readonly onChange: (mode: AllocMode) => void;
}

function buttonStyle(
  option: AllocModeOption,
  active: boolean,
): { readonly borderColor: string; readonly color?: string } | undefined {
  if (option.color === undefined) {
    return undefined;
  }
  if (active) {
    return { borderColor: option.color, color: option.color };
  }
  return { borderColor: option.color };
}

/** `PoE` 2 passive allocation mode selector (`Main` / `Set 1` / `Set 2`). */
function AllocModeToggle({
  game,
  allocMode,
  onChange,
}: AllocModeToggleProps): JSX.Element | undefined {
  if (game !== "poe2") {
    return undefined;
  }
  return (
    <div className="tree-alloc-mode" role="group" aria-label="Passive allocation mode">
      {MODE_OPTIONS.map((option) => (
        <button
          key={option.mode}
          type="button"
          aria-pressed={allocMode === option.mode}
          style={buttonStyle(option, allocMode === option.mode)}
          onClick={() => {
            onChange(option.mode);
          }}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export { AllocModeToggle };
