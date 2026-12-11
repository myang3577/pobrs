// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type {
  FixedWeaponSets,
  GroupWeaponSets,
  SkillWeaponSets,
} from "../../../../backend/types/gems";
import type { JSX } from "react";

interface WeaponSetControlsProps {
  readonly weaponSets: GroupWeaponSets;
  readonly groupTitle: string;
  readonly onChange: (sets: SkillWeaponSets) => void;
}

interface WeaponSetOption {
  readonly label: "Set 1" | "Set 2";
  readonly checked: boolean;
  readonly valid: boolean;
  /** The choice after a click on the set. A group always uses at least one set. */
  readonly toggled: SkillWeaponSets;
}

const FIXED_REASONS: Readonly<Record<FixedWeaponSets, string>> = {
  default_attack: "Default attack skills can only be used in the weapon set that grants them.",
  item: "Skills granted by items in weapon slots can only be used in that item's weapon set.",
  reserves_in_all_sets:
    "This skill reserves Spirit in all weapon sets and must be enabled in both sets.",
};

function toggledSets(sets: SkillWeaponSets, other: "set1" | "set2"): SkillWeaponSets {
  if (sets === "both") {
    return other;
  }
  return "both";
}

function optionsOf({ sets, set1_valid, set2_valid }: GroupWeaponSets): readonly WeaponSetOption[] {
  return [
    {
      checked: sets !== "set2",
      label: "Set 1",
      toggled: toggledSets(sets, "set2"),
      valid: set1_valid,
    },
    {
      checked: sets !== "set1",
      label: "Set 2",
      toggled: toggledSets(sets, "set1"),
      valid: set2_valid,
    },
  ];
}

function labelClass(valid: boolean): string {
  if (valid) {
    return "check";
  }
  return "check weapon-set-invalid";
}

function tooltip(fixed: FixedWeaponSets | null, option: WeaponSetOption): string | undefined {
  if (fixed !== null) {
    return FIXED_REASONS[fixed];
  }
  if (!option.valid) {
    return `This skill cannot be used with the weapons equipped in ${option.label}.`;
  }
  return undefined;
}

/** The weapon sets that a PoE 2 skill group uses. */
function WeaponSetControls({
  weaponSets,
  groupTitle,
  onChange,
}: WeaponSetControlsProps): JSX.Element {
  return (
    <>
      {optionsOf(weaponSets).map((option) => {
        const onlySet = option.checked && weaponSets.sets !== "both";
        return (
          <label
            key={option.label}
            className={labelClass(option.valid)}
            title={tooltip(weaponSets.fixed, option)}
          >
            <input
              type="checkbox"
              aria-label={`${option.label} of ${groupTitle}`}
              checked={option.checked}
              disabled={weaponSets.fixed !== null || !option.valid || onlySet}
              onChange={() => {
                onChange(option.toggled);
              }}
            />{" "}
            {option.label}
          </label>
        );
      })}
    </>
  );
}

export { WeaponSetControls };
