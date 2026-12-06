// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, GemView, SkillGroupView } from "../backend/types";

const ONE_BASED = 1;

/**
 * Auras, stances, guards, Spirit buffs, and other reserving buffs of PoE 1 and PoE 2, by gem name.
 * The backend classifies groups from the game data. This list covers builds without loaded data.
 */
const PERSISTENT_BUFF_NAMES: ReadonlySet<string> = new Set([
  "Alchemist's Boon",
  "Anger",
  "Arcane Cloak",
  "Archmage",
  "Arctic Armour",
  "Attrition",
  "Blasphemy",
  "Blink",
  "Blood and Sand",
  "Bone Armour",
  "Charge Infusion",
  "Clarity",
  "Combat Frenzy",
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
  "Immortal Call",
  "Lingering Illusion",
  "Magma Barrier",
  "Malevolence",
  "Molten Shell",
  "Overwhelming Presence",
  "Petrified Blood",
  "Precision",
  "Pride",
  "Raging Spirits",
  "Sacrifice",
  "Scavenged Plating",
  "Steelskin",
  "Summon Skitterbots",
  "Tempest Shield",
  "Time of Need",
  "Trinity",
  "Vitality",
  "Wind Dancer",
  "Withering Presence",
  "Wrath",
  "Zealotry",
]);

/**
 * Name patterns of buff families: heralds, banners, aspects, purities, Vaal auras, and PoE 2
 * Cast on triggers.
 */
const PERSISTENT_BUFF_PATTERNS: readonly RegExp[] = [
  /^Herald of /u,
  / Banner$/u,
  /^Aspect of the /u,
  /^Purity of /u,
  /^Vaal (?:Clarity|Discipline|Grace|Haste|Impurity of .+|Vitality)$/u,
  /^Cast on (?:Critical|Freeze|Ignite|Shock)$/u,
];

/** PoE 1 Blasphemy supports, which make the supported curse a reserving aura. */
const BLASPHEMY_SUPPORT = /^(?:Awakened |Eldritch )?Blasphemy Support$/u;

/** Whether a gem grants a persistent buff, by name. */
function isPersistentBuffGem(gem: GemView): boolean {
  const name = gem.name_spec;
  if (gem.is_support) {
    return BLASPHEMY_SUPPORT.test(name);
  }
  return (
    PERSISTENT_BUFF_NAMES.has(name) ||
    PERSISTENT_BUFF_PATTERNS.some((pattern) => pattern.test(name))
  );
}

const NONE = 0;

/**
 * Whether the group reserves Spirit in the calculation. `spirit_reservation_active` alone does
 * not tell: the backend sets it for every enabled group of the active skill set.
 */
function reservesSpirit(group: SkillGroupView): boolean {
  return (
    (group.spirit_reserved_flat ?? NONE) > NONE || (group.spirit_reserved_percent ?? NONE) > NONE
  );
}

/** Whether an enabled gem of the group grants a persistent buff. */
function hasEnabledBuffGem(group: SkillGroupView): boolean {
  return (
    group.is_persistent_buff || group.gems.some((gem) => gem.enabled && isPersistentBuffGem(gem))
  );
}

/**
 * Whether a skill group is a persistent buff: not the main skill, and it has an enabled buff gem
 * or reserves Spirit (evaluated PoE 2). A disabled group stays a buff, so it can be turned on.
 */
function isPersistentBuffGroup(group: SkillGroupView, index: number, mainGroup: number): boolean {
  // `main_socket_group` is 1-based.
  if (index + ONE_BASED === mainGroup) {
    return false;
  }
  return hasEnabledBuffGem(group) || reservesSpirit(group);
}

interface BuffGroup {
  readonly index: number;
  readonly label: string;
  readonly enabled: boolean;
}

/** The user label, else the enabled active gems, else all active gems. */
function groupLabel(group: SkillGroupView): string {
  const label = group.label?.trim() ?? "";
  if (label !== "") {
    return label;
  }
  const active = group.gems.filter((gem) => !gem.is_support).map((gem) => gem.name_spec);
  const enabled = group.gems
    .filter((gem) => !gem.is_support && gem.enabled)
    .map((gem) => gem.name_spec);
  return enabled.join(", ") || active.join(", ") || "Unnamed group";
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
