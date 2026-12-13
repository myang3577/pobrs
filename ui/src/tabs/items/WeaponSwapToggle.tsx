// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Weapon set numbers 1..=3 read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { JSX } from "react";

interface WeaponSetOption {
  readonly label: string;
  readonly set: number;
  readonly slots: string;
}

/** Button text and slot names of each weapon set. */
const WEAPON_SET_OPTIONS: readonly WeaponSetOption[] = [
  { label: "Weapon Set I", set: 1, slots: "Weapon 1 / Weapon 2" },
  { label: "Weapon Set II", set: 2, slots: "Weapon 1 Swap / Weapon 2 Swap" },
  { label: "Weapon Set III", set: 3, slots: "Weapon 1 Set 3 / Weapon 2 Set 3" },
];

interface WeaponSwapToggleProps {
  readonly weaponSet: number;
  readonly weaponSetCount: number;
  readonly disabled: boolean;
  readonly onSelect: (weaponSet: number) => Promise<boolean>;
}

/** Selector for the active weapon set of the active item set. */
function WeaponSwapToggle({
  weaponSet,
  weaponSetCount,
  disabled,
  onSelect,
}: WeaponSwapToggleProps): JSX.Element {
  const visibleCount = Math.max(weaponSetCount, weaponSet);
  const options = WEAPON_SET_OPTIONS.filter((option) => option.set <= visibleCount);
  const current = options.find((option) => option.set === weaponSet) ?? WEAPON_SET_OPTIONS[0];
  return (
    <span className="weapon-swap" role="group" aria-label="Weapon Set">
      {options.map((option) => (
        <button
          key={option.set}
          type="button"
          aria-pressed={weaponSet === option.set}
          disabled={disabled}
          onClick={() => {
            if (weaponSet !== option.set) {
              void onSelect(option.set);
            }
          }}
        >
          {option.label}
        </button>
      ))}
      {current !== undefined && <span className="muted">{current.slots}</span>}
    </span>
  );
}

export { WeaponSwapToggle };
