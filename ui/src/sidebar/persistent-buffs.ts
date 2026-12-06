// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, SkillGroupView } from "../backend/types";

const ONE_BASED = 1;

/** Auras, stances, guards, and other reserving buffs of PoE 1 and PoE 2, by gem name. */
const PERSISTENT_BUFF_NAMES: ReadonlySet<string> = new Set([
  "Anger",
  "Archmage",
  "Arctic Armour",
  "Berserk",
  "Blood and Sand",
  "Clarity",
  "Determination",
  "Discipline",
  "Elemental Conflux",
  "Envy",
  "Flesh and Stone",
  "Ghost Dance",
  "Grace",
  "Grim Feast",
  "Haste",
  "Hatred",
  "Magma Barrier",
  "Malevolence",
  "Petrified Blood",
  "Precision",
  "Pride",
  "Summon Skitterbots",
  "Tempest Shield",
  "Trinity",
  "Vitality",
  "Wind Dancer",
  "Wrath",
  "Zealotry",
]);

/** Name patterns of buff families: heralds, banners, aspects, and purities. */
const PERSISTENT_BUFF_PATTERNS: readonly RegExp[] = [
  /^Herald of /u,
  / Banner$/u,
  /^Aspect of the /u,
  /^Purity of /u,
];

/** Whether an active gem grants a persistent buff. */
function isPersistentBuffGem(name: string): boolean {
  return (
    PERSISTENT_BUFF_NAMES.has(name) ||
    PERSISTENT_BUFF_PATTERNS.some((pattern) => pattern.test(name))
  );
}

/**
 * Whether a skill group is a persistent buff: not the main skill, and it reserves Spirit
 * (evaluated PoE 2) or has an active gem of a known buff.
 */
function isPersistentBuffGroup(group: SkillGroupView, index: number, mainGroup: number): boolean {
  // `main_socket_group` is 1-based.
  if (index + ONE_BASED === mainGroup) {
    return false;
  }
  if (group.spirit_reservation_active === true) {
    return true;
  }
  return group.gems.some((gem) => !gem.is_support && isPersistentBuffGem(gem.name_spec));
}

interface BuffGroup {
  readonly index: number;
  readonly label: string;
  readonly enabled: boolean;
}

function groupLabel(group: SkillGroupView): string {
  const active = group.gems.filter((gem) => !gem.is_support).map((gem) => gem.name_spec);
  return group.label ?? (active.join(", ") || "Unnamed group");
}

/** The persistent buff groups of the build, in skill group order. */
function persistentBuffGroups(build: BuildView): readonly BuffGroup[] {
  return build.skills.flatMap((group, index) => {
    if (!isPersistentBuffGroup(group, index, build.main_socket_group)) {
      return [];
    }
    return [{ enabled: group.enabled, index, label: groupLabel(group) }];
  });
}

export { isPersistentBuffGroup, persistentBuffGroups };
