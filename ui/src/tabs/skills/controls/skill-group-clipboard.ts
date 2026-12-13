// Skill group clipboard text in the upstream `CopySocketGroup` and `PasteSocketGroup` format.

// A paste payload uses null for a missing label or slot, like the Rust `Option::None`.
/* oxlint-disable unicorn/no-null */

// Zero is an empty count, which reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  GemCorruption,
  GroupWeaponSets,
  SkillGroupPaste,
  SkillGroupPasteGem,
  SkillWeaponSets,
} from "../../../backend/types/gems";
import type { SkillGroupView } from "../../../backend/types";

const DEFAULT_LEVEL = 20;
const DEFAULT_QUALITY = 0;
const MIN_LEVEL = 1;
const MIN_QUALITY = 0;
const MIN_COUNT = 1;
const DISABLED = "DISABLED";

/** `Name level/quality [DISABLED] count [C[+1|-1]]`, like upstream. PoE 2 writes the corruption. */
const GEM_LINE =
  /^(?<name>[^\r\n]+?) (?<level>\d+)\/(?<quality>\d+)\s*(?<state>[A-Z]*)\s+(?<count>\d+(?:\.\d+)?)(?:\s*C(?<change>[+-]?\d*))?(?:\s|$)/u;
const LABEL_LINE = /^Label: (?<value>.+)$/u;
const SLOT_LINE = /^Slot: (?<value>.+)$/u;
const WEAPON_SET_LINE = /^Weapon Set: (?<value>.+)$/u;

const WEAPON_SET_NUMBERS = /^Sets? (?<sets>[\d, ]+)$/u;

const ALL_WEAPON_SETS: SkillWeaponSets = { set1: true, set2: true, set3: true };

function enabledWeaponSets(flags: readonly boolean[], limit: number): readonly number[] {
  const result: number[] = [];
  for (let index = 0; index < limit; index += 1) {
    if (flags[index] === true) {
      result.push(index + 1);
    }
  }
  return result;
}

function formatEnabledSets(enabled: readonly number[]): string {
  if (enabled.length === 1) {
    return `Set ${enabled[0]}`;
  }
  return `Sets ${enabled.join(", ")}`;
}

/** Upstream `GetSocketGroupWeaponSetLabel` text of a group's weapon sets. */
function weaponSetLabel({ count, sets }: GroupWeaponSets): string {
  const flags = [sets.set1, sets.set2, sets.set3];
  const activeCount = Math.max(2, Math.min(3, count));
  if (flags.slice(0, activeCount).every(Boolean)) {
    if (activeCount === 3) {
      return "All";
    }
    return "Both";
  }
  const enabled = enabledWeaponSets(flags, activeCount);
  if (enabled.length === 0) {
    return formatEnabledSets(enabledWeaponSets(flags, 3));
  }
  return formatEnabledSets(enabled);
}

function stateText(enabled: boolean): string {
  if (enabled) {
    return "";
  }
  return DISABLED;
}

const CORRUPTION_TEXTS: Readonly<Record<GemCorruption, string>> = {
  corrupted: " C",
  level_down: " C-1",
  level_up: " C+1",
  none: "",
};

const CORRUPTIONS: readonly GemCorruption[] = ["corrupted", "level_down", "level_up", "none"];

/** The corruption of a gem line. `change` is its level change, if the line has a corruption. */
function lineCorruption(change: string | undefined): GemCorruption {
  if (change === undefined) {
    return "none";
  }
  const levels = Number(change);
  if (levels === 0) {
    return "corrupted";
  }
  if (levels > 0) {
    return "level_up";
  }
  return "level_down";
}

function groupLines(group: SkillGroupView): string[] {
  const lines: string[] = [];
  if (group.label !== null && group.label.trim() !== "") {
    lines.push(`Label: ${group.label}`);
  }
  if (group.slot !== null) {
    lines.push(`Slot: ${group.slot}`);
  }
  if (group.weapon_sets !== null) {
    lines.push(`Weapon Set: ${weaponSetLabel(group.weapon_sets)}`);
  }
  return lines;
}

/** Upstream `CopySocketGroup` text of a skill group, which PoB and this app can paste. */
function formatSkillGroup(group: SkillGroupView): string {
  const lines = groupLines(group);
  for (const gem of group.gems) {
    const state = stateText(gem.enabled);
    const level = gem.level ?? MIN_COUNT;
    const corruption = CORRUPTION_TEXTS[gem.corruption ?? "none"];
    lines.push(`${gem.name_spec} ${level}/${gem.quality ?? 0} ${state} ${gem.count}${corruption}`);
  }
  return lines.map((line) => `${line}\r\n`).join("");
}

function isRecord(value: unknown): value is Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function normalizeInt(value: unknown, fallback: number, min: number): number {
  if (typeof value === "number" && Number.isFinite(value)) {
    return Math.max(min, Math.floor(value));
  }
  return fallback;
}

function stringOrNull(value: unknown): string | null {
  if (typeof value === "string") {
    return value;
  }
  return null;
}

const SINGLE_WEAPON_SET_LABELS: Readonly<Record<string, SkillWeaponSets>> = {
  set1: { set1: true, set2: false, set3: false },
  set2: { set1: false, set2: true, set3: false },
  set3: { set1: false, set2: false, set3: true },
};

function weaponSetsFromLabel(value: string): SkillWeaponSets {
  const legacy = SINGLE_WEAPON_SET_LABELS[value];
  if (legacy !== undefined) {
    return legacy;
  }
  const match = WEAPON_SET_NUMBERS.exec(value)?.groups?.["sets"];
  if (match === undefined) {
    return ALL_WEAPON_SETS;
  }
  const parsed: SkillWeaponSets = {
    set1: match.includes("1"),
    set2: match.includes("2"),
    set3: match.includes("3"),
  };
  if (parsed.set1 || parsed.set2 || parsed.set3) {
    return parsed;
  }
  return ALL_WEAPON_SETS;
}

/** The choice of a `SkillWeaponSets` value or of its upstream label. Other values mean all sets. */
function weaponSets(value: unknown): SkillWeaponSets {
  if (isRecord(value)) {
    const parsed: SkillWeaponSets = {
      set1: value["set1"] !== false,
      set2: value["set2"] !== false,
      set3: value["set3"] !== false,
    };
    if (parsed.set1 || parsed.set2 || parsed.set3) {
      return parsed;
    }
    return ALL_WEAPON_SETS;
  }
  if (typeof value === "string") {
    return weaponSetsFromLabel(value);
  }
  return ALL_WEAPON_SETS;
}

function jsonGem(value: unknown): SkillGroupPasteGem | undefined {
  if (!isRecord(value) || typeof value["name_spec"] !== "string") {
    return undefined;
  }
  return {
    corruption: CORRUPTIONS.find((entry) => entry === value["corruption"]) ?? "none",
    count: normalizeInt(value["count"], MIN_COUNT, MIN_COUNT),
    enabled: value["enabled"] !== false,
    gem_id: stringOrNull(value["gem_id"]),
    level: normalizeInt(value["level"], DEFAULT_LEVEL, MIN_LEVEL),
    name_spec: value["name_spec"],
    quality: normalizeInt(value["quality"], DEFAULT_QUALITY, MIN_QUALITY),
    skill_id: stringOrNull(value["skill_id"]),
  };
}

/** A `SkillGroupPaste` JSON object, or `undefined` when the text is not one. */
function parseJsonGroup(text: string): SkillGroupPaste | undefined {
  let value: unknown = null;
  try {
    value = JSON.parse(text);
  } catch {
    return undefined;
  }
  if (!isRecord(value) || !Array.isArray(value["gems"])) {
    return undefined;
  }
  const gems = value["gems"].map((gem) => jsonGem(gem)).filter((gem) => gem !== undefined);
  return {
    enabled: value["enabled"] !== false,
    gems,
    include_in_full_dps: value["include_in_full_dps"] === true,
    label: stringOrNull(value["label"]),
    slot: stringOrNull(value["slot"]),
    weapon_sets: weaponSets(value["weapon_sets"]),
  };
}

function gemLine(line: string): SkillGroupPasteGem | undefined {
  const groups = GEM_LINE.exec(line)?.groups;
  if (groups === undefined) {
    return undefined;
  }
  return {
    corruption: lineCorruption(groups["change"]),
    count: normalizeInt(Number(groups["count"]), MIN_COUNT, MIN_COUNT),
    enabled: groups["state"] !== DISABLED,
    level: normalizeInt(Number(groups["level"]), DEFAULT_LEVEL, MIN_LEVEL),
    name_spec: groups["name"]?.trim() ?? "",
    quality: normalizeInt(Number(groups["quality"]), DEFAULT_QUALITY, MIN_QUALITY),
  };
}

function lineValue(lines: readonly string[], pattern: Readonly<RegExp>): string | null {
  for (const line of lines) {
    const value = pattern.exec(line)?.groups?.["value"]?.trim();
    if (value !== undefined && value !== "") {
      return value;
    }
  }
  return null;
}

/** Structured `Name level/quality [DISABLED] count` gem lines, matching upstream PoB. */
function textGems(lines: readonly string[]): readonly SkillGroupPasteGem[] {
  return lines.map((line) => gemLine(line)).filter((gem) => gem !== undefined);
}

/** Upstream `CopySocketGroup` text. */
function parseTextGroup(text: string): SkillGroupPaste {
  const lines = text
    .split(/\r?\n/u)
    .map((line) => line.trim())
    .filter((line) => line !== "");
  return {
    enabled: true,
    gems: textGems(lines),
    include_in_full_dps: false,
    label: lineValue(lines, LABEL_LINE),
    slot: lineValue(lines, SLOT_LINE),
    weapon_sets: weaponSets(lineValue(lines, WEAPON_SET_LINE)),
  };
}

/** Parses clipboard text into a skill group. `undefined` when the text names no gem. */
function parseSkillGroupText(text: string): SkillGroupPaste | undefined {
  const trimmed = text.trim();
  const paste = parseJsonGroup(trimmed) ?? parseTextGroup(trimmed);
  const gems = paste.gems.filter((gem) => gem.name_spec.trim() !== "");
  if (gems.length === 0) {
    return undefined;
  }
  return { ...paste, gems };
}

export { formatSkillGroup, parseSkillGroupText };
