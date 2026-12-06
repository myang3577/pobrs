// The demo edits mirror the Rust commands, including their error text.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  AddGemInput,
  BuildView,
  ExportedBuild,
  SetBuildHeaderInput,
  SetCharacterChoicesInput,
  SkillGroupView,
} from "./types";
import { POE1_BANDIT_CHOICES, POE1_MAJOR_GODS, POE1_MINOR_GODS } from "../header/game-metadata";
import { mockActiveSkills, updateGroup } from "./mock-build/skill-groups";
import type { ChoiceOption } from "../header/game-metadata";
import { mockGems } from "./mock-build/gems";
import { updateGemAt } from "./mock-build/gem-edits";

function normalizeBandit(game: BuildView["game"], bandit: string | null): string | null {
  if (game !== "poe1" || bandit === null) {
    return null;
  }
  const trimmed = bandit.trim();
  if (trimmed === "" || trimmed === "None" || trimmed === "Eramir") {
    return null;
  }
  if (trimmed === "Alira" || trimmed === "Kraityn" || trimmed === "Oak") {
    return trimmed;
  }
  throw new Error(`unknown bandit '${trimmed}'`);
}

function normalizeOptional(value: string | null): string | null {
  if (value === null) {
    return null;
  }
  const trimmed = value.trim();
  if (trimmed === "" || trimmed === "None") {
    return null;
  }
  return trimmed;
}

function setHeader(build: BuildView, input: SetBuildHeaderInput): BuildView {
  const trimmedClass = input.className.trim();
  if (trimmedClass === "") {
    throw new Error("class name is empty");
  }
  const clampedLevel = Math.min(100, Math.max(1, Math.round(input.level)));
  return {
    ...build,
    ascend_class_name: normalizeOptional(input.ascendancyName),
    bandit: normalizeBandit(build.game, input.bandit),
    class_name: trimmedClass,
    level: clampedLevel,
  };
}

function normalizeChoice(
  label: string,
  value: string,
  options: readonly ChoiceOption[],
): string | null {
  const trimmed = value.trim();
  if (trimmed === "" || trimmed === "None") {
    return null;
  }
  if (options.some((option) => option.value === trimmed)) {
    return trimmed;
  }
  throw new Error(`unknown ${label} '${trimmed}'`);
}

function resolveChoice(
  current: string | null,
  next: string | undefined,
  parse: (value: string) => string | null,
): string | null {
  if (next === undefined) {
    return current;
  }
  return parse(next);
}

function setCharacterChoices(build: BuildView, input: SetCharacterChoicesInput): BuildView {
  if (build.game !== "poe1") {
    throw new Error("bandit and pantheon choices are only for PoE 1 builds");
  }
  const { bandit, pantheonMajor, pantheonMinor } = input;
  if (bandit === undefined && pantheonMajor === undefined && pantheonMinor === undefined) {
    throw new Error("character choices update requires at least one field");
  }
  return {
    ...build,
    bandit: resolveChoice(build.bandit, bandit, (value) =>
      normalizeChoice("bandit", value, POE1_BANDIT_CHOICES),
    ),
    pantheon_major: resolveChoice(build.pantheon_major, pantheonMajor, (value) =>
      normalizeChoice("major god", value, POE1_MAJOR_GODS),
    ),
    pantheon_minor: resolveChoice(build.pantheon_minor, pantheonMinor, (value) =>
      normalizeChoice("minor god", value, POE1_MINOR_GODS),
    ),
  };
}

function setMainSocketGroup(build: BuildView, mainSocketGroup: number): BuildView {
  if (mainSocketGroup < 1 || build.skills[mainSocketGroup - 1] === undefined) {
    throw new Error(`skill group ${mainSocketGroup - 1} not found in the active build`);
  }
  return { ...build, main_socket_group: mainSocketGroup };
}

function initialSpiritFields(
  build: BuildView,
): Pick<
  SkillGroupView,
  "spirit_reservation_active" | "spirit_reserved_flat" | "spirit_reserved_percent"
> {
  if (build.game === "poe2" && build.evaluated) {
    return {
      spirit_reservation_active: true,
      spirit_reserved_flat: 0,
      spirit_reserved_percent: 0,
    };
  }
  return {
    spirit_reservation_active: null,
    spirit_reserved_flat: null,
    spirit_reserved_percent: null,
  };
}

function addSkillGroup(build: BuildView, label: string | null, slot: string | null): BuildView {
  const nextGroup: SkillGroupView = {
    active_skill_gems: [],
    active_skill_part_counts: [],
    active_skills: [],
    enabled: true,
    gems: [],
    group_count: null,
    imbued_support: null,
    include_in_full_dps: false,
    label: normalizeOptional(label),
    main_active_skill: 1,
    slot: normalizeOptional(slot),
    source: null,
    ...initialSpiritFields(build),
  };
  return { ...build, skills: [...build.skills, nextGroup] };
}

function removeSkillGroup(build: BuildView, groupIndex: number): BuildView {
  if (build.skills[groupIndex] === undefined) {
    throw new Error(`skill group ${groupIndex} not found in the active build`);
  }
  const skills = build.skills.filter((_group, index) => index !== groupIndex);
  const currentIdx = build.main_socket_group - 1;
  let nextMain = build.main_socket_group;
  if (skills.length === 0 || groupIndex === currentIdx) {
    nextMain = 1;
  } else if (groupIndex < currentIdx) {
    nextMain = Math.max(1, build.main_socket_group - 1);
  }
  return { ...build, main_socket_group: nextMain, skills };
}

function isMockSupport(game: BuildView["game"], input: AddGemInput, name: string): boolean {
  const catalog = mockGems(game);
  const byId = catalog.find(
    (entry) =>
      (input.gemId !== undefined && entry.gem_id === input.gemId) ||
      (input.skillId !== undefined && entry.skill_id === input.skillId),
  );
  if (byId !== undefined) {
    return byId.is_support;
  }
  const byName = catalog.find((entry) => entry.name === name);
  if (byName !== undefined) {
    return byName.is_support;
  }
  return name.endsWith(" Support");
}

function addGem(build: BuildView, input: AddGemInput): BuildView {
  const trimmed = input.nameSpec.trim();
  if (trimmed === "") {
    throw new Error("gem name is empty");
  }
  const isSupport = isMockSupport(build.game, input, trimmed);
  return updateGroup(build, input.groupIndex, (group) => {
    const gems = [
      ...group.gems,
      {
        count: 1,
        enabled: true,
        is_support: isSupport,
        level: Math.min(40, Math.max(1, Math.round(input.level))),
        name_spec: trimmed,
        part_count: 0,
        quality: Math.min(100, Math.max(0, Math.round(input.quality))),
        skill_mine_count: null,
        skill_part: null,
        skill_stage_count: null,
      },
    ];
    return { ...group, ...mockActiveSkills(gems), gems };
  });
}

function setSkillGroupFullDps(
  build: BuildView,
  groupIndex: number,
  includeInFullDps: boolean,
): BuildView {
  return updateGroup(build, groupIndex, (group) => ({
    ...group,
    include_in_full_dps: includeInFullDps,
  }));
}

function toggleGroup(build: BuildView, groupIndex: number): BuildView {
  return updateGroup(build, groupIndex, (group) => ({ ...group, enabled: !group.enabled }));
}

function toggleGem(build: BuildView, groupIndex: number, gemIndex: number): BuildView {
  const toggled = updateGemAt(build, [groupIndex, gemIndex], (gem) => ({
    ...gem,
    enabled: !gem.enabled,
  }));
  return updateGroup(toggled, groupIndex, (group) => ({
    ...group,
    ...mockActiveSkills(group.gems),
  }));
}

function removeGem(build: BuildView, groupIndex: number, gemIndex: number): BuildView {
  return updateGroup(build, groupIndex, (group) => {
    if (group.gems[gemIndex] === undefined) {
      throw new Error(`gem ${gemIndex} of skill group ${groupIndex} not found in the active build`);
    }
    const gems = group.gems.filter((_gem, index) => index !== gemIndex);
    return { ...group, ...mockActiveSkills(gems), gems };
  });
}

/** Mirrors the desktop rules: parts are 1-based and limited to the part count when it is known. */
function setGemSkillPart(
  build: BuildView,
  position: readonly [number, number],
  skillPart: number,
): BuildView {
  return updateGemAt(build, position, (gem) => {
    if (!Number.isInteger(skillPart) || skillPart < 1 || skillPart > Math.max(gem.part_count, 1)) {
      throw new Error(`skill part ${skillPart} is not in 1..=${Math.max(gem.part_count, 1)}`);
    }
    return { ...gem, skill_part: skillPart };
  });
}

function escapeXml(text: string): string {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

/** A small stand-in for the XML and share code that the backend writes. */
function exportOf(build: BuildView): ExportedBuild {
  let root = "PathOfBuilding";
  if (build.game === "poe2") {
    root = "PathOfBuilding2";
  }
  const nodes = build.allocated_nodes.join(",");
  const xml =
    `<${root}><Build level="${build.level}"/>` +
    `<Tree activeSpec="1"><Spec nodes="${nodes}"/></Tree>` +
    `<Notes>${escapeXml(build.notes)}</Notes></${root}>`;
  const share_code = btoa(xml).replaceAll("+", "-").replaceAll("/", "_");
  return { share_code, xml };
}

export {
  addGem,
  addSkillGroup,
  exportOf,
  removeGem,
  removeSkillGroup,
  setCharacterChoices,
  setGemSkillPart,
  setHeader,
  setMainSocketGroup,
  setSkillGroupFullDps,
  toggleGem,
  toggleGroup,
};
export { allocateNodes, mockNodePower, toggleNode } from "./mock-build/passive";
export { setTreeJewel } from "./mock-build/jewels";
export { removeConfig, setConfig, setCustomModBlocks } from "./mock-build/config";
export { setImbuedSupport, updateSkillGroup } from "./mock-build/skill-groups";
export { updateGem } from "./mock-build/gem-edits";
