// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";

/** Button text and slot names of each weapon set. */
const WEAPON_SETS = {
  false: { label: "Weapon Set I", slots: "Weapon 1 / Weapon 2" },
  true: { label: "Weapon Set II", slots: "Weapon 1 Swap / Weapon 2 Swap" },
} as const;

interface WeaponSwapToggleProps {
  readonly useSecondWeaponSet: boolean;
  readonly disabled: boolean;
  readonly onToggle: (useSecondWeaponSet: boolean) => Promise<boolean>;
}

/** Toggle between the first and the second (swap) weapon set of the active item set. */
function WeaponSwapToggle({
  useSecondWeaponSet,
  disabled,
  onToggle,
}: WeaponSwapToggleProps): JSX.Element {
  const current = WEAPON_SETS[`${useSecondWeaponSet}`];
  return (
    <span className="weapon-swap">
      <button
        type="button"
        aria-pressed={useSecondWeaponSet}
        disabled={disabled}
        onClick={() => {
          void onToggle(!useSecondWeaponSet);
        }}
      >
        {current.label}
      </button>
      <span className="muted">{current.slots}</span>
    </span>
  );
}

export { WeaponSwapToggle };
