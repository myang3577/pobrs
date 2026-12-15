import type { SidebarBlocks, SidebarRow, SidebarView } from "../../types/calcs";
import {
  expectArray,
  expectBoolean,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "../primitives";
import type { JsonObject } from "../primitives";

function parseRow(value: unknown, command: string): SidebarRow {
  const obj = expectRecord(value, command, "sidebar row");
  return {
    breakdown: expectNullableString(obj, "breakdown", command),
    color: expectNullableString(obj, "color", command),
    key: expectString(obj, "key", command),
    label: expectString(obj, "label", command),
    lower_is_better: expectBoolean(obj, "lower_is_better", command),
    negative: expectBoolean(obj, "negative", command),
    note: expectNullableString(obj, "note", command),
    scale: expectNumber(obj, "scale", command),
    skill_part: expectNullableString(obj, "skill_part", command),
    source: expectNullableString(obj, "source", command),
    text: expectString(obj, "text", command),
  };
}

function parseBlock(value: unknown, command: string): readonly SidebarRow[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected a block of sidebar rows");
  }
  return value.map((row: unknown) => parseRow(row, command));
}

function parseBlocks(obj: JsonObject, field: string, command: string): SidebarBlocks {
  return expectArray(obj, field, command).map((block) => parseBlock(block, command));
}

/** The rows of the minion. A build without a minion has none. */
function parseMinionBlocks(obj: JsonObject, command: string): SidebarBlocks | null {
  if (obj["minion"] === null) {
    // oxlint-disable-next-line unicorn/no-null
    return null;
  }
  return parseBlocks(obj, "minion", command);
}

function parseSidebarView(value: unknown, command: string): SidebarView {
  const obj = expectRecord(value, command, "sidebar");
  return {
    minion: parseMinionBlocks(obj, command),
    player: parseBlocks(obj, "player", command),
    skill_disabled: expectBoolean(obj, "skill_disabled", command),
    warnings: parseStringArray(obj, "warnings", command),
  };
}

export { parseSidebarView };
