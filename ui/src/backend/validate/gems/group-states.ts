// Validator of the gem states and the active skill effects of a skill group.

// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type { ActiveSkillEffects, GemState, GroupGemStates, SkillEffect } from "../../types/gems";
import {
  expectArray,
  expectBoolean,
  expectCount,
  expectNullableNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseGemColor,
} from "../primitives";
import { parseGemState } from "./state";

function parseSkillEffect(value: unknown, command: string, field: string): SkillEffect {
  const obj = expectRecord(value, command, field);
  let color: SkillEffect["color"] = null;
  if (obj["color"] !== null) {
    color = parseGemColor(obj, command);
  }
  return {
    base_level: expectCount(obj, "base_level", command),
    base_quality: expectCount(obj, "base_quality", command),
    color,
    gem: expectNullableNumber(obj, "gem", command),
    level: expectCount(obj, "level", command),
    name: expectString(obj, "name", command),
    quality: expectCount(obj, "quality", command),
  };
}

function parseActiveSkill(value: unknown, command: string, index: number): ActiveSkillEffects {
  const field = `active_skills[${index}]`;
  const obj = expectRecord(value, command, field);
  const effects = expectArray(obj, "effects", command);
  let minion: SkillEffect | null = null;
  if (obj["minion"] !== null) {
    minion = parseSkillEffect(obj["minion"], command, `${field}.minion`);
  }
  return {
    effects: effects.map((effect, position) =>
      parseSkillEffect(effect, command, `${field}.effects[${position}]`),
    ),
    minion,
  };
}

function parseExplodeSources(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): readonly string[] | undefined {
  if (obj["explode_sources"] === undefined) {
    return undefined;
  }
  return expectArray(obj, "explode_sources", command).map((entry) => {
    if (typeof entry !== "string") {
      throw invalidResponse(command, "expected an explode source name");
    }
    return entry;
  });
}

/** Validates the gem states and the active skills of a skill group. */
function parseGroupGemStates(value: unknown, command: string): GroupGemStates {
  const obj = expectRecord(value, command, "gem states");
  const gems = expectArray(obj, "gems", command).map((entry): GemState => {
    const state = parseGemState(entry, command);
    if (state === null) {
      throw invalidResponse(command, "expected a gem state");
    }
    return state;
  });
  const skills = expectArray(obj, "active_skills", command);
  const explodeSources = parseExplodeSources(obj, command);
  const noSupports = obj["no_supports"] !== undefined && expectBoolean(obj, "no_supports", command);
  return {
    active_skills: skills.map((skill, index) => parseActiveSkill(skill, command, index)),
    ...(explodeSources !== undefined && { explode_sources: explodeSources }),
    gems,
    ...(noSupports && { no_supports: true }),
  };
}

export { parseGroupGemStates };
