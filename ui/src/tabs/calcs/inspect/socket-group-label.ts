// Socket group display label and PoE 2 weapon-set label (`CalcSetup.lua`, `SkillsTab:1447-1464`).

import type { Game, SkillGroupView } from "../../../backend/types";

const THREE_WEAPON_SETS = 3;
const ONE_SET = 1;
const NO_SETS = 0;

function allSetsLabel(weaponSetCount: number): string {
  if (weaponSetCount === THREE_WEAPON_SETS) {
    return "All";
  }
  return "Both";
}

function enabledIndices(flags: readonly boolean[], limit: number): readonly number[] {
  const enabled: number[] = [];
  for (let index = NO_SETS; index < limit; index += ONE_SET) {
    if (flags[index] !== false) {
      enabled.push(index + ONE_SET);
    }
  }
  return enabled;
}

function formatEnabledSetList(enabled: readonly number[]): string {
  if (enabled.length === ONE_SET) {
    return `Set ${enabled.join(", ")}`;
  }
  return `Sets ${enabled.join(", ")}`;
}

function findEnabledWeaponSetSuffix(
  flags: readonly boolean[],
  weaponSetCount: number,
  allLabel: string,
): string {
  for (const limit of [weaponSetCount, THREE_WEAPON_SETS]) {
    const enabled = enabledIndices(flags, limit);
    if (enabled.length > NO_SETS) {
      return formatEnabledSetList(enabled);
    }
  }
  return allLabel;
}

/**
 * Upstream `SkillsTab:GetSocketGroupWeaponSetLabel`: `Both`, `All`, `Set N`, or `Sets N, M`.
 */
function weaponSetSuffix(group: SkillGroupView | undefined, weaponSetCount: number): string {
  const allLabel = allSetsLabel(weaponSetCount);
  const raw = group?.weapon_sets?.sets;
  if (raw === undefined) {
    return allLabel;
  }
  const flags: readonly boolean[] = [raw.set1, raw.set2, raw.set3];
  if (flags.slice(NO_SETS, weaponSetCount).every(Boolean)) {
    return allLabel;
  }
  return findEnabledWeaponSetSuffix(flags, weaponSetCount, allLabel);
}

/** Row label of the Socket Group dropdown in `View Skill Details` (`CalcsTab:45-46,521`). */
function socketGroupRowLabel(
  game: Game,
  group: SkillGroupView | undefined,
  weaponSetCount: number,
): string {
  if (game === "poe2") {
    return `Socket Group: ${weaponSetSuffix(group, weaponSetCount)}`;
  }
  return "Socket Group";
}

export { socketGroupRowLabel };
