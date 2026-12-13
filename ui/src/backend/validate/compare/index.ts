// Runtime validation of the `compare_saved_build` payload.

// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  BuildDiff,
  BuildStatDelta,
  ConfigInputDiff,
  DiffKind,
  GemDiff,
  ItemDiffSummary,
  ItemSlotDiff,
  MasteryChange,
  SkillGroupDiff,
  TreeSpecDiff,
  WeaponSetDiff,
} from "../../types";
import {
  expectArray,
  expectBoolean,
  expectCount,
  expectNullableBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseNumberArray,
} from "../primitives";

type JsonObject = Readonly<Record<string, unknown>>;

const MIN_COUNT = 0;
const PAIR_LENGTH = 2;

const DIFF_KINDS: ReadonlySet<string> = new Set<DiffKind>(["added", "changed", "removed"]);

function isDiffKind(value: unknown): value is DiffKind {
  return typeof value === "string" && DIFF_KINDS.has(value);
}

function expectKind(obj: JsonObject, command: string): DiffKind {
  const { kind } = obj;
  if (!isDiffKind(kind)) {
    throw invalidResponse(command, "expected 'kind' to be added, removed, or changed");
  }
  return kind;
}

/** An array field of a response object. */
interface ListField {
  readonly obj: JsonObject;
  readonly key: string;
  readonly command: string;
}

/** The records of an array field, each passed to `parse`. */
function parseList<Entry>(
  { obj, key, command }: ListField,
  parse: (entry: JsonObject, command: string) => Entry,
): readonly Entry[] {
  return expectArray(obj, key, command).map((entry, index) =>
    parse(expectRecord(entry, command, `${key}[${index}]`), command),
  );
}

function isNonNegativeInt(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= MIN_COUNT;
}

function expectNullableCount(obj: JsonObject, key: string, command: string): number | null {
  const val = obj[key];
  if (val === null || val === undefined) {
    return null;
  }
  if (!isNonNegativeInt(val)) {
    throw invalidResponse(command, `expected '${key}' to be a non-negative integer or null`);
  }
  return val;
}

function parseMasteryPairs(
  obj: JsonObject,
  key: string,
  command: string,
): readonly (readonly [number, number])[] {
  return expectArray(obj, key, command).map((entry, index) => {
    const invalid = invalidResponse(
      command,
      `expected '${key}[${index}]' to be a [node, effect] pair`,
    );
    if (!Array.isArray(entry) || entry.length !== PAIR_LENGTH) {
      throw invalid;
    }
    const pair: readonly unknown[] = entry;
    const [node, effect] = pair;
    if (!isNonNegativeInt(node) || !isNonNegativeInt(effect)) {
      throw invalid;
    }
    return [node, effect] as const;
  });
}

function parseMasteryChange(obj: JsonObject, command: string): MasteryChange {
  return {
    from_effect: expectCount(obj, "from_effect", command),
    node_id: expectCount(obj, "node_id", command),
    to_effect: expectCount(obj, "to_effect", command),
  };
}

function parseWeaponSetDiff(obj: JsonObject, command: string): WeaponSetDiff {
  return {
    added_nodes: parseNumberArray(obj, "added_nodes", command),
    removed_nodes: parseNumberArray(obj, "removed_nodes", command),
    set_number: expectCount(obj, "set_number", command),
  };
}

function parseTreeSpecDiff(value: unknown, command: string): TreeSpecDiff {
  const obj = expectRecord(value, command, "'tree'");
  return {
    added_masteries: parseMasteryPairs(obj, "added_masteries", command),
    added_nodes: parseNumberArray(obj, "added_nodes", command),
    ascendancy_changed: expectBoolean(obj, "ascendancy_changed", command),
    changed_jewels: parseNumberArray(obj, "changed_jewels", command),
    changed_masteries: parseList({ command, key: "changed_masteries", obj }, parseMasteryChange),
    changed_overrides: parseNumberArray(obj, "changed_overrides", command),
    class_changed: expectBoolean(obj, "class_changed", command),
    removed_masteries: parseMasteryPairs(obj, "removed_masteries", command),
    removed_nodes: parseNumberArray(obj, "removed_nodes", command),
    shared_node_count: expectCount(obj, "shared_node_count", command),
    weapon_set_diffs: parseList({ command, key: "weapon_set_diffs", obj }, parseWeaponSetDiff),
  };
}

function parseItemSummary(obj: JsonObject, key: string, command: string): ItemDiffSummary | null {
  const value = obj[key];
  if (value === null || value === undefined) {
    return null;
  }
  const summary = expectRecord(value, command, `'${key}'`);
  return {
    base_name: expectNullableString(summary, "base_name", command),
    item_id: expectCount(summary, "item_id", command),
    name: expectNullableString(summary, "name", command),
    rarity: expectNullableString(summary, "rarity", command),
    raw_text_changed: expectBoolean(summary, "raw_text_changed", command),
  };
}

function parseItemSlotDiff(obj: JsonObject, command: string): ItemSlotDiff {
  return {
    base_active: expectNullableBoolean(obj, "base_active", command),
    base_summary: parseItemSummary(obj, "base_summary", command),
    kind: expectKind(obj, command),
    slot: expectString(obj, "slot", command),
    target_active: expectNullableBoolean(obj, "target_active", command),
    target_summary: parseItemSummary(obj, "target_summary", command),
  };
}

function parseGemDiff(obj: JsonObject, command: string): GemDiff {
  return {
    base_enabled: expectNullableBoolean(obj, "base_enabled", command),
    base_level: expectNullableCount(obj, "base_level", command),
    base_quality: expectNullableCount(obj, "base_quality", command),
    kind: expectKind(obj, command),
    name: expectString(obj, "name", command),
    target_enabled: expectNullableBoolean(obj, "target_enabled", command),
    target_level: expectNullableCount(obj, "target_level", command),
    target_quality: expectNullableCount(obj, "target_quality", command),
  };
}

function parseSkillGroupDiff(obj: JsonObject, command: string): SkillGroupDiff {
  return {
    base_enabled: expectNullableBoolean(obj, "base_enabled", command),
    base_full_dps: expectNullableBoolean(obj, "base_full_dps", command),
    gem_diffs: parseList({ command, key: "gem_diffs", obj }, parseGemDiff),
    index: expectCount(obj, "index", command),
    kind: expectKind(obj, command),
    label: expectString(obj, "label", command),
    target_enabled: expectNullableBoolean(obj, "target_enabled", command),
    target_full_dps: expectNullableBoolean(obj, "target_full_dps", command),
  };
}

function parseConfigInputDiff(obj: JsonObject, command: string): ConfigInputDiff {
  return {
    base_value: expectNullableString(obj, "base_value", command),
    key: expectString(obj, "key", command),
    kind: expectKind(obj, command),
    target_value: expectNullableString(obj, "target_value", command),
  };
}

function parseStatDelta(obj: JsonObject, command: string): BuildStatDelta {
  return {
    base_value: expectNumber(obj, "base_value", command),
    delta: expectNumber(obj, "delta", command),
    key: expectString(obj, "key", command),
    relative_delta: expectNullableNumber(obj, "relative_delta", command),
    target_value: expectNumber(obj, "target_value", command),
  };
}

/** Validates the response of `compare_saved_build`. */
function parseBuildDiff(value: unknown, command: string): BuildDiff {
  const obj = expectRecord(value, command, "response");
  return {
    config: parseList({ command, key: "config", obj }, parseConfigInputDiff),
    items: parseList({ command, key: "items", obj }, parseItemSlotDiff),
    level_base: expectCount(obj, "level_base", command),
    level_target: expectCount(obj, "level_target", command),
    same_game: expectBoolean(obj, "same_game", command),
    skills: parseList({ command, key: "skills", obj }, parseSkillGroupDiff),
    stats: parseList({ command, key: "stats", obj }, parseStatDelta),
    tree: parseTreeSpecDiff(obj["tree"], command),
    use_second_weapon_set_base: expectBoolean(obj, "use_second_weapon_set_base", command),
    use_second_weapon_set_target: expectBoolean(obj, "use_second_weapon_set_target", command),
  };
}

export { parseBuildDiff, parseTreeSpecDiff };
