// Skill group reorder, duplicate, and paste of the mock backend.

// 1-based positions read clearer as literals, and null values mirror Rust.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// BuildView objects are mutable types that the rule rejects.

import type { BuildView, SkillGroupView } from "../../types";
import type { GemCorruption, SkillGroupPaste, SkillGroupPasteGem } from "../../types/gems";
import { addGem, addSkillGroup } from "../../mock-edits";
import { mockGroupSkills, mockWeaponSets, updateGroup } from "../skill-groups";

function requireGroupIndex(build: BuildView, groupIndex: number): void {
  if (build.skills[groupIndex] === undefined) {
    throw new Error(`not found: skill group ${groupIndex}`);
  }
}

/** The 0-based main group index after a move, like upstream `SkillListControl:OnOrderChange`. */
function movedMainIndex(main: number, from: number, to: number): number {
  if (main === from) {
    return to;
  }
  if (from < main && main <= to) {
    return main - 1;
  }
  if (to <= main && main < from) {
    return main + 1;
  }
  return main;
}

function moveSkillGroup(build: BuildView, fromIndex: number, toIndex: number): BuildView {
  requireGroupIndex(build, fromIndex);
  requireGroupIndex(build, toIndex);
  const skills = build.skills.filter((_group, index) => index !== fromIndex);
  skills.splice(toIndex, 0, ...build.skills.slice(fromIndex, fromIndex + 1));
  const main = movedMainIndex(build.main_socket_group - 1, fromIndex, toIndex);
  return { ...build, main_socket_group: main + 1, skills };
}

/** Inserts a copy after the group. The copy has no item source and no imbued support. */
function duplicateSkillGroup(build: BuildView, groupIndex: number): BuildView {
  const group = build.skills[groupIndex];
  if (group === undefined) {
    throw new Error(`not found: skill group ${groupIndex}`);
  }
  const copy: SkillGroupView = { ...group, imbued_support: null, source: null };
  const skills = build.skills.toSpliced(groupIndex + 1, 0, copy);
  const shift = Number(build.main_socket_group - 1 > groupIndex);
  return { ...build, main_socket_group: build.main_socket_group + shift, skills };
}

/** The corruption of a pasted gem. Only PoE 2 gems have one. */
function pastedCorruption(
  build: BuildView,
  gem: SkillGroupPasteGem | undefined,
): GemCorruption | null {
  if (build.game !== "poe2") {
    return null;
  }
  return gem?.corruption ?? "none";
}

/** Appends the pasted group like upstream `PasteSocketGroup`. */
function pasteSkillGroup(build: BuildView, paste: SkillGroupPaste): BuildView {
  if (paste.gems.length === 0) {
    throw new Error("pasted skill group has no gems");
  }
  const groupIndex = build.skills.length;
  let withGems = addSkillGroup(build, paste.label ?? null, paste.slot ?? null);
  for (const gem of paste.gems) {
    withGems = addGem(withGems, {
      groupIndex,
      nameSpec: gem.name_spec,
      ...(gem.gem_id !== undefined && gem.gem_id !== null && { gemId: gem.gem_id }),
      ...(gem.skill_id !== undefined && gem.skill_id !== null && { skillId: gem.skill_id }),
      level: gem.level,
      quality: gem.quality,
    });
  }
  return updateGroup(withGems, groupIndex, (group) => {
    const gems = group.gems.map((gem, index) => ({
      ...gem,
      corruption: pastedCorruption(build, paste.gems[index]),
      count: Math.max(1, paste.gems[index]?.count ?? 1),
      enabled: paste.gems[index]?.enabled ?? true,
    }));
    return {
      ...group,
      ...mockGroupSkills(group.label, gems),
      enabled: paste.enabled,
      gems,
      include_in_full_dps: paste.include_in_full_dps,
      weapon_sets: mockWeaponSets(build.game, paste.weapon_sets, build.weapon_set_count),
    };
  });
}

export { duplicateSkillGroup, moveSkillGroup, pasteSkillGroup };
