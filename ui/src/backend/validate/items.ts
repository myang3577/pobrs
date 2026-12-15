// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  AltVariantControl,
  BuildView,
  CharacterRuneSlot,
  DisplayItemView,
  ItemAffixPreviews,
  ItemControlsMeta,
  ItemRollableMod,
  ItemView,
  RuneOption,
  RuneSlotOption,
} from "../types";
import {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseNumberMap,
  parseStringArray,
} from "./primitives";
import { parseAltVariantControl, parseItemCraftState, parseVariantOption } from "./item-craft";
import { parseItemCards } from "./item-craft/card";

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

function parseAltVariantsField(
  obj: Readonly<Record<string, unknown>>,
  command: string,
  field: string,
): readonly AltVariantControl[] {
  if (obj["alt_variants"] === undefined) {
    return [];
  }
  return expectArray(obj, "alt_variants", command).map((entry, idx) =>
    parseAltVariantControl(entry, command, `${field}.alt_variants[${idx}]`),
  );
}

function parseSelectorField(
  obj: Readonly<Record<string, unknown>>,
  key: "base_variant" | "version",
  context: { readonly command: string; readonly field: string },
): AltVariantControl | null {
  const raw = obj[key];
  if (raw === undefined || raw === null) {
    return null;
  }
  return parseAltVariantControl(raw, context.command, `${context.field}.${key}`);
}

/** Validates `BuildItemView.controls` metadata at the IPC boundary. */
function parseItemControlsMeta(value: unknown, command: string, field: string): ItemControlsMeta {
  const obj = expectRecord(value, command, field);
  return {
    alt_variants: parseAltVariantsField(obj, command, field),
    base_variant: parseSelectorField(obj, "base_variant", { command, field }),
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
    version: parseSelectorField(obj, "version", { command, field }),
  };
}

/** Validates an equipped `ItemView` entry at the IPC boundary. */
function parseItemView(value: unknown, command: string, index: number): ItemView {
  const obj = expectRecord(value, command, `items[${index}]`);
  return {
    active: expectBoolean(obj, "active", command),
    craft_state: parseItemCraftState(obj["craft_state"], command, `items[${index}].craft_state`),
    id: expectNumber(obj, "id", command),
    raw: expectString(obj, "raw", command),
    slot: expectString(obj, "slot", command),
    title: expectString(obj, "title", command),
  };
}

/** Validates the display item of the Items tab. `null` when none shows. */
function parseDisplayItem(value: unknown, command: string): DisplayItemView | null {
  if (value === null || value === undefined) {
    return null;
  }
  const obj = expectRecord(value, command, "display_item");
  return {
    controls: parseItemControlsMeta(obj["controls"], command, "display_item.controls"),
    craft_state: parseItemCraftState(obj["craft_state"], command, "display_item.craft_state"),
    equipped_slot: expectNullableString(obj, "equipped_slot", command),
    id: expectNumber(obj, "id", command),
    raw: expectString(obj, "raw", command),
    saved_id: expectNullableNumber(obj, "saved_id", command),
  };
}

function parseCharacterRunes(
  build: Readonly<Record<string, unknown>>,
  command: string,
): readonly CharacterRuneSlot[] {
  return expectArray(build, "character_runes", command).map((entry, index) => {
    const obj = expectRecord(entry, command, `character_runes[${index}]`);
    return {
      options: expectArray(obj, "options", command).map((option) => {
        const fields = expectRecord(option, command, `character_runes[${index}].options`);
        return {
          lines: parseStringArray(fields, "lines", command),
          name: expectString(fields, "name", command),
        };
      }),
      rune: expectNullableString(obj, "rune", command),
      slot: expectString(obj, "slot", command),
    };
  });
}

/** Validates the equipment of a build view at the IPC boundary. */
/** Validates the occupied slots and their item IDs, by item set ID. */
function parseItemSetSlots(
  build: Readonly<Record<string, unknown>>,
  command: string,
): BuildView["item_set_slots"] {
  const sets = expectRecord(build["item_set_slots"], command, "item_set_slots");
  return Object.fromEntries(Object.keys(sets).map((id) => [id, parseNumberMap(sets, id, command)]));
}

function parseEquipment(
  build: Readonly<Record<string, unknown>>,
  command: string,
): Pick<BuildView, "character_runes" | "display_item" | "item_cards" | "item_set_slots" | "items"> {
  return {
    character_runes: parseCharacterRunes(build, command),
    display_item: parseDisplayItem(build["display_item"], command),
    item_cards: parseItemCards(build["item_cards"], command),
    item_set_slots: parseItemSetSlots(build, command),
    items: expectArray(build, "items", command).map((entry, index) =>
      parseItemView(entry, command, index),
    ),
  };
}

/** Validates the `item_affix_previews` response. */
function parseAffixPreviews(value: unknown, command: string): ItemAffixPreviews {
  const obj = expectRecord(value, command, "previews");
  return {
    slot: expectNullableString(obj, "slot", command),
    texts: parseNullableStringArray(obj, "texts", command),
  };
}

export { parseAffixPreviews, parseEquipment, parseItemControlsMeta, parseRuneOptions };
