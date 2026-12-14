// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Set numbers and indices 1..=3 read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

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

type SetKey = keyof SkillWeaponSets;

interface WeaponSetOption {
  readonly key: SetKey;
  readonly label: "Set 1" | "Set 2" | "Set 3";
  readonly checked: boolean;
  readonly valid: boolean;
  /** The choice after a click on the set. */
  readonly toggled: SkillWeaponSets;
}

const FIXED_REASONS: Readonly<Record<FixedWeaponSets, string>> = {
  default_attack: "Default attack skills can only be used in the weapon set that grants them.",
  item: "Skills granted by items in weapon slots can only be used in that item's weapon set.",
  reserves_in_all_sets:
    "This skill reserves Spirit in all weapon sets and must be enabled in all sets.",
};

const SET_DESCRIPTORS: readonly {
  readonly index: 0 | 1 | 2;
  readonly key: SetKey;
  readonly label: "Set 1" | "Set 2" | "Set 3";
}[] = [
  { index: 0, key: "set1", label: "Set 1" },
  { index: 1, key: "set2", label: "Set 2" },
  { index: 2, key: "set3", label: "Set 3" },
];

function optionsOf({ count, sets, valid }: GroupWeaponSets): readonly WeaponSetOption[] {
  return SET_DESCRIPTORS.slice(0, count).map(({ index, key, label }) => ({
    checked: sets[key],
    key,
    label,
    toggled: { ...sets, [key]: !sets[key] },
    valid: valid[index],
  }));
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
  const options = optionsOf(weaponSets);
  const enabledCount = options.filter((option) => option.checked).length;
  return (
    <>
      {options.map((option) => {
        const onlySet = option.checked && enabledCount <= 1;
        return (
          <label
            key={option.label}
            className={labelClass(option.valid)}
            title={tooltip(weaponSets.fixed, option)}
          >
            {option.label}:{" "}
            <input
              type="checkbox"
              aria-label={`${option.label} of ${groupTitle}`}
              checked={option.checked}
              disabled={weaponSets.fixed !== null || !option.valid || onlySet}
              onChange={() => {
                onChange(option.toggled);
              }}
            />
          </label>
        );
      })}
    </>
  );
}

export { WeaponSetControls };
