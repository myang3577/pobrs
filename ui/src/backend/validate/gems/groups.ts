// Validators of the skill groups of a build view.

// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type { GemView, OptimiseSockets, SkillGroupView } from "../../types";
import {
  expectArray,
  expectBoolean,
  expectNullableBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseGemColor,
  parseNumberArray,
  parseStringArray,
} from "../primitives";
import { parseGemCorruption, parseGroupSource, parseGroupWeaponSets, parseVaalSkills } from ".";

function optionalSkillId(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): string | null | undefined {
  if (obj["skill_id"] === undefined) {
    return undefined;
  }
  return expectNullableString(obj, "skill_id", command);
}

function parseGemView(value: unknown, command: string, index: number): GemView {
  const obj = expectRecord(value, command, `gem[${index}]`);
  const skillId = optionalSkillId(obj, command);
  const hasColor = obj["color"] !== undefined && obj["color"] !== null;
  return {
    ...(hasColor && { color: parseGemColor(obj, command) }),
    corruption: parseGemCorruption(obj["corruption"], command),
    count: expectNumber(obj, "count", command),
    enabled: expectBoolean(obj, "enabled", command),
    is_granted: expectBoolean(obj, "is_granted", command),
    is_support: expectBoolean(obj, "is_support", command),
    level: expectNullableNumber(obj, "level", command),
    name_spec: expectString(obj, "name_spec", command),
    part_count: expectNumber(obj, "part_count", command),
    quality: expectNullableNumber(obj, "quality", command),
    ...(skillId !== undefined && { skill_id: skillId }),
    skill_mine_count: expectNullableNumber(obj, "skill_mine_count", command),
    skill_part: expectNullableNumber(obj, "skill_part", command),
    skill_stage_count: expectNullableNumber(obj, "skill_stage_count", command),
    vaal_skills: parseVaalSkills(obj, command),
  };
}

const OPTIMISE_SOCKETS: readonly OptimiseSockets[] = ["disabled", "enabled", "hidden"];

function parseOptimiseSockets(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): OptimiseSockets {
  const state = OPTIMISE_SOCKETS.find((each) => each === obj["optimise_sockets"]);
  if (state === undefined) {
    throw invalidResponse(
      command,
      "expected 'optimise_sockets' to be disabled, enabled, or hidden",
    );
  }
  return state;
}

const MIN_PART_COUNT = 0;

function parseActiveSkillPartCounts(
  obj: Readonly<Record<string, unknown>>,
  activeCount: number,
  command: string,
): readonly number[] {
  const counts = expectArray(obj, "active_skill_part_counts", command).map((entry, idx) => {
    if (typeof entry !== "number" || !Number.isSafeInteger(entry) || entry < MIN_PART_COUNT) {
      throw invalidResponse(
        command,
        `expected 'active_skill_part_counts[${idx}]' to be a non-negative integer`,
      );
    }
    return entry;
  });
  if (counts.length !== activeCount) {
    throw invalidResponse(
      command,
      `expected 'active_skill_part_counts' length (${counts.length}) to match 'active_skills' length (${activeCount})`,
    );
  }
  return counts;
}

function parseSkillGroupView(value: unknown, command: string, index: number): SkillGroupView {
  const obj = expectRecord(value, command, `skills[${index}]`);
  const gems = expectArray(obj, "gems", command).map((gem, gemIndex) =>
    parseGemView(gem, command, gemIndex),
  );
  const activeSkills = parseStringArray(obj, "active_skills", command);
  const activeSkillPartCounts = parseActiveSkillPartCounts(obj, activeSkills.length, command);
  const hasDisplayLabel = obj["display_label"] !== undefined;
  return {
    active_skill_gems: parseNumberArray(obj, "active_skill_gems", command),
    active_skill_part_counts: activeSkillPartCounts,
    active_skills: activeSkills,
    ...(hasDisplayLabel && { display_label: expectString(obj, "display_label", command) }),
    enabled: expectBoolean(obj, "enabled", command),
    gems,
    granted_by: parseGroupSource(obj["granted_by"], command),
    group_count: expectNullableNumber(obj, "group_count", command),
    imbued_support: expectNullableString(obj, "imbued_support", command),
    include_in_full_dps: expectBoolean(obj, "include_in_full_dps", command),
    is_persistent_buff: expectBoolean(obj, "is_persistent_buff", command),
    label: expectNullableString(obj, "label", command),
    main_active_skill: expectNumber(obj, "main_active_skill", command),
    main_active_skill_calcs: expectNumber(obj, "main_active_skill_calcs", command),
    optimise_sockets: parseOptimiseSockets(obj, command),
    slot: expectNullableString(obj, "slot", command),
    source: expectNullableString(obj, "source", command),
    spirit_reservation_active: expectNullableBoolean(obj, "spirit_reservation_active", command),
    spirit_reserved_flat: expectNullableNumber(obj, "spirit_reserved_flat", command),
    spirit_reserved_percent: expectNullableNumber(obj, "spirit_reserved_percent", command),
    weapon_sets: parseGroupWeaponSets(obj["weapon_sets"], command),
  };
}

export { parseSkillGroupView };
export { parseSkillChoices } from "./choices";
export { parseBuildGemOptions } from "./options";
