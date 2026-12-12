// Validator of the state of a gem of a skill group.

// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type { GemBonus, GemBonusSource, GemState, InactiveGem } from "../../types/gems";
import {
  expectArray,
  expectCount,
  expectNumber,
  expectRecord,
  invalidResponse,
  parseNumberArray,
} from "../primitives";
import type { JsonObject } from "../primitives";

const SOURCES: readonly GemBonusSource[] = ["corruption", "modifiers", "socket", "supports"];

const REASONS: readonly InactiveGem[] = [
  "cannot_apply",
  "disabled",
  "group_disabled",
  "superseded",
  "unsupported",
  "unusable",
  "weapon_set",
];

function parseBonuses(obj: JsonObject, key: string, command: string): readonly GemBonus[] {
  return expectArray(obj, key, command).map((entry, index) => {
    const bonus = expectRecord(entry, command, `${key}[${index}]`);
    const source = SOURCES.find((each) => each === bonus["source"]);
    if (source === undefined) {
      throw invalidResponse(command, `expected '${key}[${index}].source' to be a bonus source`);
    }
    return { amount: expectNumber(bonus, "amount", command), source };
  });
}

function parseInactive(value: unknown, command: string): InactiveGem | null {
  if (value === null) {
    return null;
  }
  const reason = REASONS.find((each) => each === value);
  if (reason === undefined) {
    throw invalidResponse(command, "expected 'inactive' to be a known reason or null");
  }
  return reason;
}

/** Validates the `state` of a gem tooltip. */
function parseGemState(value: unknown, command: string): GemState | null {
  if (value === null) {
    return null;
  }
  const obj = expectRecord(value, command, "state");
  return {
    inactive: parseInactive(obj["inactive"], command),
    level: expectCount(obj, "level", command),
    level_bonuses: parseBonuses(obj, "level_bonuses", command),
    quality: expectCount(obj, "quality", command),
    quality_bonuses: parseBonuses(obj, "quality_bonuses", command),
    supporting: parseNumberArray(obj, "supporting", command),
  };
}

/** Validates the gem states of a skill group. */
function parseGemStates(value: unknown, command: string): readonly GemState[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array of gem states");
  }
  return value.map((entry: unknown) => {
    const state = parseGemState(entry, command);
    if (state === null) {
      throw invalidResponse(command, "expected a gem state");
    }
    return state;
  });
}

export { parseGemState, parseGemStates };
