// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, and one read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";

const LABELS: readonly string[] = ["I", "II", "III"];

interface WeaponSwapToggleProps {
  readonly weaponSet: number;
  readonly weaponSetCount: number;
  readonly onSelect: (weaponSet: number) => Promise<boolean>;
}

/** Upstream's "Weapon Set:" buttons on the "Equipped items:" header row. */
function WeaponSwapToggle({
  weaponSet,
  weaponSetCount,
  onSelect,
}: WeaponSwapToggleProps): JSX.Element {
  const buttons = LABELS.slice(0, weaponSetCount).map((label, index) => ({
    label,
    set: index + 1,
  }));
  return (
    <span className="weapon-swap" role="group" aria-label="Weapon Set">
      <span>Weapon Set:</span>
      {buttons.map(({ label, set }) => (
        <button
          key={label}
          type="button"
          aria-label={`Weapon Set ${label}`}
          aria-pressed={weaponSet === set}
          onClick={() => {
            if (weaponSet !== set) {
              void onSelect(set);
            }
          }}
        >
          {label}
        </button>
      ))}
    </span>
  );
}

export { WeaponSwapToggle };
