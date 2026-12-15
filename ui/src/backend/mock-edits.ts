// The demo edits mirror the Rust commands, including their error text.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  AddGemInput,
  BuildView,
  ClassChangeInput,
  ReplaceGemInput,
  SetBuildHeaderInput,
  SetCharacterChoicesInput,
  SkillGroupView,
} from "./types";
import {
  POE1_BANDIT_CHOICES,
  POE1_MAJOR_GODS,
  POE1_MINOR_GODS,
  classesForGame,
} from "../header/game-metadata";
import { initialPoe2Fields, mockActiveSkills, updateGroup } from "./mock-build/skill-groups";
import type { ChoiceOption } from "../header/game-metadata";
import { findMockGem } from "./mock-build/gems";
import { mockDefaultGemLevel } from "./mock-build/gems/options";
import { updateGemAt } from "./mock-build/gem-edits";

/** The demo node that starts every class. */
const CLASS_START_NODE = 1;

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

function clampedLevel(level: number): number {
  return Math.min(100, Math.max(1, Math.round(level)));
}

function setHeader(build: BuildView, input: SetBuildHeaderInput): BuildView {
  const trimmedClass = input.className.trim();
  if (trimmedClass === "") {
    throw new Error("class name is empty");
  }
  return {
    ...build,
    ascend_class_name: normalizeOptional(input.ascendancyName),
    bandit: normalizeBandit(build.game, input.bandit),
    class_name: trimmedClass,
    level: clampedLevel(input.level ?? build.level),
    level_auto: input.level === null,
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

function addSkillGroup(build: BuildView, label: string | null, slot: string | null): BuildView {
  const normalizedLabel = normalizeOptional(label);
  const nextGroup: SkillGroupView = {
    active_skill_gems: [],
    active_skill_part_counts: [],
    active_skills: [],
    display_label: normalizedLabel ?? "<No active skills>",
    enabled: true,
    gems: [],
    granted_by: null,
    group_count: null,
    imbued_support: null,
    include_in_full_dps: false,
    item_sockets: null,
    label: normalizedLabel,
    main_active_skill: 1,
    main_active_skill_calcs: 1,
    optimise_sockets: "hidden",
    slot: normalizeOptional(slot),
    socket_matches: [],
    source: null,
    ...initialPoe2Fields(build),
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

function addGem(build: BuildView, input: AddGemInput): BuildView {
  const trimmed = input.nameSpec.trim();
  if (trimmed === "") {
    throw new Error("gem name is empty");
  }
  const known = findMockGem(build.game, { ...input, nameSpec: trimmed });
  const isSupport = known?.is_support ?? trimmed.endsWith(" Support");
  return updateGroup(build, input.groupIndex, (group) => {
    const gems = [
      ...group.gems,
      {
        color: known?.color,
        corruption: null,
        count: 1,
        enabled: true,
        err_msg: null,
        is_granted: false,
        is_support: isSupport,
        level: mockDefaultGemLevel(build, known),
        name_spec: known?.name ?? trimmed,
        quality: build.gem_options.default_gem_quality,
        vaal_skills: [],
      },
    ];
    return { ...group, ...mockActiveSkills(gems), gems };
  });
}

/** Mirrors desktop `replace_gem`: the new gem keeps the quality, count, and states of the gem. */
function replaceGem(build: BuildView, input: ReplaceGemInput): BuildView {
  const known = findMockGem(build.game, input);
  if (known === undefined) {
    throw new Error(`invalid input: unknown gem ${input.nameSpec}`);
  }
  const replaced = updateGemAt(build, [input.groupIndex, input.gemIndex], (gem) => ({
    ...gem,
    color: known.color,
    is_support: known.is_support,
    level: mockDefaultGemLevel(build, known),
    name_spec: known.name,
  }));
  return updateGroup(replaced, input.groupIndex, (group) => ({
    ...group,
    ...mockActiveSkills(group.gems),
  }));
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

/** The classes that keep the allocated nodes, and the level that follows them. */
function withClassState(build: BuildView): BuildView {
  const points = build.allocated_nodes.length - 1;
  const classes = classesForGame(build.game).map((entry) => entry.name);
  return {
    ...build,
    connected_classes: points > 0 ? classes.filter((name) => name === build.class_name) : classes,
    level: build.level_auto ? points + 1 : build.level,
  };
}

/** Changes the class. Without a link to the new class start, the allocated nodes go. */
function changeClass(build: BuildView, input: ClassChangeInput): BuildView {
  const linked = input.connect || build.connected_classes.includes(input.className);
  return {
    ...build,
    ...(!linked && { allocated_nodes: [CLASS_START_NODE], mastery_effects: {} }),
    ascend_class_name: input.ascendancyName,
    class_name: input.className,
  };
}

export {
  changeClass,
  withClassState,
  addGem,
  replaceGem,
  addSkillGroup,
  removeGem,
  removeSkillGroup,
  setCharacterChoices,
  setHeader,
  setMainSocketGroup,
  setSkillGroupFullDps,
  toggleGem,
  toggleGroup,
};
export { setTreeJewel } from "./mock-build/jewels";
export { removeConfig, setConfig } from "./mock-build/config";
export { createConfigMockCommands } from "./mock-build/config/commands";
export { setImbuedSupport, updateSkillGroup } from "./mock-build/skill-groups";
export { updateGem } from "./mock-build/gem-edits";
