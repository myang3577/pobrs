// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  ItemControlsMeta,
  ItemRollableMod,
  RuneOption,
  RuneSlotOption,
  VariantOption,
} from "../types";
import {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "./primitives";

function parseRuneSlot(value: unknown, command: string, field: string): RuneSlotOption {
  const obj = expectRecord(value, command, field);
  return {
    bonded: parseStringArray(obj, "bonded", command),
    kind: expectString(obj, "kind", command),
    lines: parseStringArray(obj, "lines", command),
    slot: expectString(obj, "slot", command),
  };
}

/** Validates the `list_runes` IPC catalog response. */
function parseRuneOptions(value: unknown, command: string): readonly RuneOption[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array of runes");
  }
  return value.map((entry: unknown, index) => {
    const obj = expectRecord(entry, command, `runes[${index}]`);
    return {
      name: expectString(obj, "name", command),
      slots: expectArray(obj, "slots", command).map((slot, slotIdx) =>
        parseRuneSlot(slot, command, `runes[${index}].slots[${slotIdx}]`),
      ),
    };
  });
}

function parseVariantOption(value: unknown, command: string, field: string): VariantOption {
  const obj = expectRecord(value, command, field);
  return {
    id: expectNumber(obj, "id", command),
    label: expectString(obj, "label", command),
  };
}

function parseRollableMod(value: unknown, command: string, field: string): ItemRollableMod {
  const obj = expectRecord(value, command, field);
  return {
    line_id: expectNumber(obj, "line_id", command),
    range: expectNumber(obj, "range", command),
    range_from_value: expectBoolean(obj, "range_from_value", command),
    text: expectString(obj, "text", command),
    uses_legacy_mod_range: expectBoolean(obj, "uses_legacy_mod_range", command),
  };
}

function parseNullableStringArray(
  obj: Readonly<Record<string, unknown>>,
  key: string,
  command: string,
): readonly (string | null)[] {
  return expectArray(obj, key, command).map((entry, index) => {
    if (entry === null) {
      return null;
    }
    if (typeof entry !== "string") {
      throw invalidResponse(command, `expected '${key}[${index}]' to be a string or null`);
    }
    return entry;
  });
}

/** Validates `BuildItemView.controls` metadata at the IPC boundary. */
function parseItemControlsMeta(value: unknown, command: string, field: string): ItemControlsMeta {
  const obj = expectRecord(value, command, field);
  return {
    compatible_runes: parseStringArray(obj, "compatible_runes", command),
    has_alt_variants: expectBoolean(obj, "has_alt_variants", command),
    has_base_variants: expectBoolean(obj, "has_base_variants", command),
    rollable_mods: expectArray(obj, "rollable_mods", command).map((entry, idx) =>
      parseRollableMod(entry, command, `${field}.rollable_mods[${idx}]`),
    ),
    rune_sockets: expectNumber(obj, "rune_sockets", command),
    runes: parseNullableStringArray(obj, "runes", command),
    selected_variant: expectNullableNumber(obj, "selected_variant", command),
    uses_variant_groups: expectBoolean(obj, "uses_variant_groups", command),
    variant_options: expectArray(obj, "variant_options", command).map((entry, idx) =>
      parseVariantOption(entry, command, `${field}.variant_options[${idx}]`),
    ),
  };
}

export { parseItemControlsMeta, parseRuneOptions };
