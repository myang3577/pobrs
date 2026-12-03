// The demo edits mirror the Rust commands, including their error text.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  AddGemInput,
  BuildView,
  ConfigValue,
  ExportedBuild,
  GemView,
  SetBuildHeaderInput,
  SetCharacterChoicesInput,
  SkillGroupView,
  UpdateGemInput,
} from "./types";
import { POE1_BANDIT_CHOICES, POE1_MAJOR_GODS, POE1_MINOR_GODS } from "../header/game-metadata";
import type { ChoiceOption } from "../header/game-metadata";
import { updateGroup } from "./mock-build/skill-groups";
import { upsertBy } from "./mock-build/items";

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

function addSkillGroup(build: BuildView, label: string | null, slot: string | null): BuildView {
  const nextGroup: SkillGroupView = {
    enabled: true,
    gems: [],
    imbued_support: null,
    include_in_full_dps: false,
    label: normalizeOptional(label),
    slot: normalizeOptional(slot),
    source: null,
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
  return updateGroup(build, input.groupIndex, (group) => ({
    ...group,
    gems: [
      ...group.gems,
      {
        count: 1,
        enabled: true,
        level: Math.min(40, Math.max(1, Math.round(input.level))),
        name_spec: trimmed,
        part_count: 0,
        quality: Math.min(100, Math.max(0, Math.round(input.quality))),
        skill_part: null,
      },
    ],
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

function updateGemAt(
  build: BuildView,
  [groupIndex, gemIndex]: readonly [number, number],
  update: (gem: GemView) => GemView,
): BuildView {
  return updateGroup(build, groupIndex, (group) => {
    if (group.gems[gemIndex] === undefined) {
      throw new Error(`gem ${gemIndex} not found in the skill group`);
    }
    const gems = group.gems.map((gem, index) => {
      if (index === gemIndex) {
        return update(gem);
      }
      return gem;
    });
    return { ...group, gems };
  });
}

function toggleGem(build: BuildView, groupIndex: number, gemIndex: number): BuildView {
  return updateGemAt(build, [groupIndex, gemIndex], (gem) => ({ ...gem, enabled: !gem.enabled }));
}

function removeGem(build: BuildView, groupIndex: number, gemIndex: number): BuildView {
  return updateGroup(build, groupIndex, (group) => {
    if (group.gems[gemIndex] === undefined) {
      throw new Error(`gem ${gemIndex} of skill group ${groupIndex} not found in the active build`);
    }
    return {
      ...group,
      gems: group.gems.filter((_gem, index) => index !== gemIndex),
    };
  });
}

function updateGem(build: BuildView, input: UpdateGemInput): BuildView {
  const { gemIndex, groupIndex, level, quality } = input;
  if (level === undefined && quality === undefined) {
    throw new Error("gem update requires level or quality");
  }
  if (level !== undefined && (!Number.isInteger(level) || level < 1 || level > 40)) {
    throw new Error(`gem level ${level} is not in 1..=40`);
  }
  if (quality !== undefined && (!Number.isInteger(quality) || quality < 0 || quality > 100)) {
    throw new Error(`gem quality ${quality} is not in 0..=100`);
  }
  return updateGemAt(build, [groupIndex, gemIndex], (gem) => ({
    ...gem,
    level: level ?? gem.level,
    quality: quality ?? gem.quality,
  }));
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

function setConfig(build: BuildView, name: string, value: ConfigValue): BuildView {
  if (value.type === "number" && !Number.isFinite(value.value)) {
    throw new Error(`config value '${name}' must be a finite number`);
  }
  const entry = { kind: value.type, name, value: String(value.value) };
  return { ...build, config: upsertBy(build.config, (item) => item.name === name, entry) };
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
  setConfig,
  setGemSkillPart,
  setHeader,
  setMainSocketGroup,
  setSkillGroupFullDps,
  toggleGem,
  toggleGroup,
  updateGem,
};
export { setImbuedSupport } from "./mock-build/skill-groups";
