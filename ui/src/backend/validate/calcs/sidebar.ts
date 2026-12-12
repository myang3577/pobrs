import type { SidebarRow, SidebarSection, SidebarView } from "../../types/calcs";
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

function parseSection(value: unknown, command: string): SidebarSection {
  const obj = expectRecord(value, command, "sidebar section");
  return {
    blocks: expectArray(obj, "blocks", command).map((block) => parseBlock(block, command)),
    title: expectString(obj, "title", command),
  };
}

function parseSidebarView(value: unknown, command: string): SidebarView {
  const obj = expectRecord(value, command, "sidebar");
  function sections(field: string): readonly SidebarSection[] {
    return expectArray(obj, field, command).map((section) => parseSection(section, command));
  }
  return {
    minion: sections("minion"),
    player: sections("player"),
    skill_disabled: expectBoolean(obj, "skill_disabled", command),
    warnings: parseStringArray(obj, "warnings", command),
  };
}

export { parseSidebarView };
