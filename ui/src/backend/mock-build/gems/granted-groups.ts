// Null values mirror Rust Option<T> IPC fields.
/* oxlint-disable unicorn/no-null */

// Group numbers and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, GemView, ItemView, SkillGroupView } from "../../types";
import { initialPoe2Fields, mockActiveSkills } from "../skill-groups";

/** A skill that an equipped item grants. */
interface Grant {
  readonly source: string;
  readonly item: string;
  readonly slot: string;
  readonly skill: string;
  readonly level: number;
}

/** `Grants Level 20 Envy` (PoE 1) and `Grants Skill: Level 20 Envy` (PoE 2). */
const GRANT_LINE = /^Grants (?:Skill: )?Level (?<level>\d+) (?<skill>.+?)(?: Skill)?$/u;

/** Position of a group that a list does not have. */
const MISSING = -1;

function grantsOf(item: ItemView): readonly Grant[] {
  return item.raw.split("\n").flatMap((line) => {
    const groups = GRANT_LINE.exec(line.trim())?.groups;
    const skill = groups?.["skill"];
    const level = groups?.["level"];
    if (skill === undefined || level === undefined) {
      return [];
    }
    const source = `Item:${item.id}:${item.title}`;
    return [{ item: item.title, level: Number(level), skill, slot: item.slot, source }];
  });
}

function isGroupOf(group: SkillGroupView, grant: Grant): boolean {
  const [first] = group.gems;
  return (
    group.source === grant.source && group.slot === grant.slot && first?.name_spec === grant.skill
  );
}

function grantedGem(grant: Grant): GemView {
  return {
    corruption: null,
    count: 1,
    enabled: true,
    is_granted: true,
    is_support: false,
    level: grant.level,
    name_spec: grant.skill,
    part_count: 0,
    quality: 0,
    skill_mine_count: null,
    skill_part: null,
    skill_stage_count: null,
    vaal_skills: [],
  };
}

function grantedGroup(build: BuildView, grant: Grant): SkillGroupView {
  const gems = [grantedGem(grant)];
  return {
    ...mockActiveSkills(gems),
    ...initialPoe2Fields(build),
    display_label: grant.skill,
    enabled: true,
    gems,
    granted_by: { name: grant.item },
    group_count: null,
    imbued_support: null,
    include_in_full_dps: false,
    is_persistent_buff: false,
    label: "",
    main_active_skill: 1,
    main_active_skill_calcs: 1,
    optimise_sockets: "hidden",
    slot: grant.slot,
    source: grant.source,
  };
}

/**
 * The number of the main group after the groups of `build` become `skills`. In PoE 2 it follows
 * its group; in PoE 1 it stays. It stays in the list.
 */
function mainGroupNumber(build: BuildView, skills: readonly SkillGroupView[]): number {
  const mainGroup = build.skills.at(build.main_socket_group - 1);
  let main = build.main_socket_group;
  if (build.game === "poe2" && mainGroup !== undefined) {
    const followed = skills.indexOf(mainGroup);
    if (followed !== MISSING) {
      main = followed + 1;
    }
  }
  return Math.min(Math.max(skills.length, 1), main);
}

/**
 * The build with a socket group for each skill that an equipped item grants, and without the
 * item groups whose skill nothing grants, as the engines keep them.
 */
function withGrantedGroups(build: BuildView): BuildView {
  const grants = build.items.flatMap(grantsOf);
  const kept = build.skills.filter(
    (group) =>
      group.source?.startsWith("Item:") !== true || grants.some((grant) => isGroupOf(group, grant)),
  );
  const added = grants
    .filter((grant) => !kept.some((group) => isGroupOf(group, grant)))
    .map((grant) => grantedGroup(build, grant));
  if (added.length === 0 && kept.length === build.skills.length) {
    return build;
  }
  const skills = [...kept, ...added];
  return { ...build, main_socket_group: mainGroupNumber(build, skills), skills };
}

export { withGrantedGroups };
