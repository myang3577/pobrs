// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type {
  ConfigChoice,
  ConfigHeading,
  ConfigKind,
  ConfigOption,
  ConfigOptionKind,
  ConfigScalar,
  ConfigSection,
  ConfigView,
  ModBrowserEntry,
  PartyBoxView,
  PartyView,
} from "../types/config";
import {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "./primitives";
import type { StatDelta } from "../types";
import { parseStatDelta } from "./tree";

const KINDS: readonly ConfigOptionKind[] = [
  "check",
  "count",
  "countAllowZero",
  "float",
  "integer",
  "list",
];

function parseKind(value: unknown, command: string): ConfigOptionKind {
  const kind = KINDS.find((known) => known === value);
  if (kind === undefined) {
    throw invalidResponse(command, "unknown config option kind");
  }
  return kind;
}

function parseScalar(value: unknown, command: string): ConfigScalar {
  if (typeof value === "boolean" || typeof value === "string" || typeof value === "number") {
    return value;
  }
  throw invalidResponse(command, "expected a config value");
}

function parseDefault(value: unknown, command: string): ConfigScalar | null {
  if (value === null) {
    return value;
  }
  return parseScalar(value, command);
}

function parseChoice(value: unknown, command: string): ConfigChoice {
  const obj = expectRecord(value, command, "config choice");
  return {
    boss_damage_type: expectNullableString(obj, "boss_damage_type", command),
    label: expectString(obj, "label", command),
    tooltip: expectNullableString(obj, "tooltip", command),
    value: parseScalar(obj["value"], command),
  };
}

function parseConfigOption(value: unknown, command: string): ConfigOption {
  const obj = expectRecord(value, command, "config option");
  return {
    choices: expectArray(obj, "choices", command).map((choice) => parseChoice(choice, command)),
    compare_show_all_excluded: expectBoolean(obj, "compare_show_all_excluded", command),
    default: parseDefault(obj["default"], command),
    hide_if_invalid: expectBoolean(obj, "hide_if_invalid", command),
    id: expectString(obj, "id", command),
    kind: parseKind(obj["kind"], command),
    label: expectString(obj, "label", command),
    name: expectString(obj, "name", command),
    placeholder: expectNullableNumber(obj, "placeholder", command),
    show_all_excluded: expectBoolean(obj, "show_all_excluded", command),
    tooltip: expectNullableString(obj, "tooltip", command),
  };
}

function parseConfigKind(value: unknown, command: string): ConfigKind {
  if (value === "bool" || value === "number" || value === "text") {
    return value;
  }
  throw invalidResponse(command, "expected config 'kind' to be 'bool', 'number', or 'text'");
}

function parseConfigView(value: unknown, command: string, index: number): ConfigView {
  const obj = expectRecord(value, command, `config[${index}]`);
  return {
    kind: parseConfigKind(obj["kind"], command),
    name: expectString(obj, "name", command),
    value: expectString(obj, "value", command),
  };
}

function parseConfigHeading(value: unknown, command: string): ConfigHeading {
  const obj = expectRecord(value, command, "config heading");
  return {
    before: expectNumber(obj, "before", command),
    id: expectString(obj, "id", command),
    label: expectString(obj, "label", command),
    show_all_excluded: expectBoolean(obj, "show_all_excluded", command),
  };
}

/** Validates the `list_config_options` IPC response. */
function parseConfigSections(value: unknown, command: string): readonly ConfigSection[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array of config sections");
  }
  return value.map((entry: unknown) => {
    const section = expectRecord(entry, command, "config section");
    return {
      column: expectNullableNumber(section, "column", command),
      headings: expectArray(section, "headings", command).map((heading) =>
        parseConfigHeading(heading, command),
      ),
      name: expectString(section, "name", command),
      options: expectArray(section, "options", command).map((option) =>
        parseConfigOption(option, command),
      ),
    };
  });
}

/* The Party tab. */

function parsePartyBox(value: unknown, command: string): PartyBoxView {
  const obj = expectRecord(value, command, "party box");
  return {
    label: expectString(obj, "label", command),
    name: expectString(obj, "name", command),
    summary: parseStringArray(obj, "summary", command),
    text: expectString(obj, "text", command),
  };
}

function parsePartyView(value: unknown, command: string): PartyView {
  const obj = expectRecord(value, command, "party");
  return {
    append: expectBoolean(obj, "append", command),
    boxes: expectArray(obj, "boxes", command).map((entry) => parsePartyBox(entry, command)),
    destination: expectString(obj, "destination", command),
    destinations: parseStringArray(obj, "destinations", command),
    effects_enabled: expectBoolean(obj, "effects_enabled", command),
    show_advanced_tools: expectBoolean(obj, "show_advanced_tools", command),
  };
}

function parseConfigConditionSources(
  value: unknown,
  command: string,
): Readonly<Record<string, readonly string[]>> {
  const sources = expectRecord(value, command, "config_condition_sources");
  return Object.fromEntries(
    Object.keys(sources).map((id) => [id, parseStringArray(sources, id, command)]),
  );
}

function parseConfigPreview(value: unknown, command: string): readonly StatDelta[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected config stat deltas");
  }
  return value.map((delta: unknown, index) => parseStatDelta(delta, command, index));
}

function parseModBrowserEntries(value: unknown, command: string): readonly ModBrowserEntry[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array of mod browser entries");
  }
  return value.map((entry: unknown) => {
    const obj = expectRecord(entry, command, "mod browser entry");
    return {
      sources: parseStringArray(obj, "sources", command),
      text: expectString(obj, "text", command),
    };
  });
}

function parseModLineSupport(value: unknown, command: string): readonly boolean[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array of booleans");
  }
  return value.map((entry: unknown, index) => {
    if (typeof entry !== "boolean") {
      throw invalidResponse(command, `expected boolean at index ${index}`);
    }
    return entry;
  });
}

export {
  parseConfigConditionSources,
  parseConfigPreview,
  parseConfigSections,
  parseConfigView,
  parseModBrowserEntries,
  parseModLineSupport,
  parsePartyView,
};
