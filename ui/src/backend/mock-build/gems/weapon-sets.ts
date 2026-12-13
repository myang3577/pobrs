// Null values mirror Rust Option<T> IPC parameters; default counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildView, Game, SkillGroupView } from "../../types";
import type { GroupWeaponSets, SkillWeaponSets } from "../../types/gems";

const ALL_WEAPON_SETS: SkillWeaponSets = { set1: true, set2: true, set3: true };

/** Weapon sets of a demo group, which all sets can use. Only a PoE 2 group has them. */
function mockWeaponSets(
  game: Game,
  sets: SkillWeaponSets = ALL_WEAPON_SETS,
  count = 2,
): GroupWeaponSets | null {
  if (game !== "poe2") {
    return null;
  }
  return { count, fixed: null, sets, valid: [true, true, true] };
}

/** Spirit reservation and weapon set fields of a new group. */
function initialPoe2Fields(
  build: BuildView,
): Pick<
  SkillGroupView,
  "spirit_reservation_active" | "spirit_reserved_flat" | "spirit_reserved_percent" | "weapon_sets"
> {
  const weapon_sets = mockWeaponSets(build.game, ALL_WEAPON_SETS, build.weapon_set_count);
  if (build.game === "poe2" && build.evaluated) {
    return {
      spirit_reservation_active: true,
      spirit_reserved_flat: 0,
      spirit_reserved_percent: 0,
      weapon_sets,
    };
  }
  return {
    spirit_reservation_active: null,
    spirit_reserved_flat: null,
    spirit_reserved_percent: null,
    weapon_sets,
  };
}

export { initialPoe2Fields, mockWeaponSets };
