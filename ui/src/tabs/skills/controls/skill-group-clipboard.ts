// Skill group clipboard text in the upstream `CopySocketGroup` and `PasteSocketGroup` format.

// A paste payload uses null for a missing label or slot, like the Rust `Option::None`.
/* oxlint-disable unicorn/no-null */

// Zero is an empty count, which reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

import type { SkillGroupPaste, SkillGroupPasteGem } from "../../../backend/types/gems";
import type { SkillGroupView } from "../../../backend/types";

/** Level of a gem that a plain gem name line pastes, the natural maximum of most gems. */
const PLAIN_NAME_LEVEL = 20;
const PLAIN_NAME_QUALITY = 0;
const MIN_COUNT = 1;
const DISABLED = "DISABLED";

/** `Name level/quality [DISABLED] count`, like upstream. PoE 2 can add a corruption suffix. */
const GEM_LINE =
  /^(?<name>[^\r\n]+?) (?<level>\d+)\/(?<quality>\d+)\s*(?<state>[A-Z]*)\s+(?<count>[\d.]+)/u;
const LABEL_LINE = /^Label: (?<value>.+)$/u;
const SLOT_LINE = /^Slot: (?<value>.+)$/u;

function stateText(enabled: boolean): string {
  if (enabled) {
    return "";
  }
  return DISABLED;
}

/** Upstream `CopySocketGroup` text of a skill group, which PoB and this app can paste. */
function formatSkillGroup(group: SkillGroupView): string {
  const lines: string[] = [];
  if (group.label !== null && group.label.trim() !== "") {
    lines.push(`Label: ${group.label}`);
  }
  if (group.slot !== null) {
    lines.push(`Slot: ${group.slot}`);
  }
  for (const gem of group.gems) {
    const state = stateText(gem.enabled);
    const level = gem.level ?? MIN_COUNT;
    lines.push(`${gem.name_spec} ${level}/${gem.quality ?? 0} ${state} ${gem.count}`);
  }
  return lines.map((line) => `${line}\r\n`).join("");
}

function isRecord(value: unknown): value is Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function numberOr(value: unknown, fallback: number): number {
  if (typeof value === "number" && Number.isFinite(value)) {
    return value;
  }
  return fallback;
}

function stringOrNull(value: unknown): string | null {
  if (typeof value === "string") {
    return value;
  }
  return null;
}

function jsonGem(value: unknown): SkillGroupPasteGem | undefined {
  if (!isRecord(value) || typeof value["name_spec"] !== "string") {
    return undefined;
  }
  return {
    count: numberOr(value["count"], MIN_COUNT),
    enabled: value["enabled"] !== false,
    gem_id: stringOrNull(value["gem_id"]),
    level: numberOr(value["level"], PLAIN_NAME_LEVEL),
    name_spec: value["name_spec"],
    quality: numberOr(value["quality"], PLAIN_NAME_QUALITY),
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
  };
}

function gemLine(line: string): SkillGroupPasteGem | undefined {
  const groups = GEM_LINE.exec(line)?.groups;
  if (groups === undefined) {
    return undefined;
  }
  return {
    count: Math.max(MIN_COUNT, Number(groups["count"])),
    enabled: groups["state"] !== DISABLED,
    level: Number(groups["level"]),
    name_spec: groups["name"]?.trim() ?? "",
    quality: Number(groups["quality"]),
  };
}

function plainNameGem(line: string): SkillGroupPasteGem {
  return {
    count: MIN_COUNT,
    enabled: true,
    level: PLAIN_NAME_LEVEL,
    name_spec: line,
    quality: PLAIN_NAME_QUALITY,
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

/** The gem lines. Without a `Name level/quality` line, each other line is a gem name. */
function textGems(lines: readonly string[]): readonly SkillGroupPasteGem[] {
  const gems = lines.map((line) => gemLine(line)).filter((gem) => gem !== undefined);
  if (gems.length > 0) {
    return gems;
  }
  return lines
    .filter((line) => !LABEL_LINE.test(line) && !SLOT_LINE.test(line))
    .map((line) => plainNameGem(line));
}

/** Upstream skill text, or plain gem name lines. */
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
