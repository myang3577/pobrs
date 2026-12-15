// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  AltVariantControl,
  ClusterNotablePlace,
  ClusterNotablePosition,
  ItemAffixSlot,
  ItemClusterState,
  ItemCraftState,
  SocketLimits,
  TaggedModLine,
  VariantOption,
} from "../../types";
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
} from "../primitives";

const NOTABLE_PLACES: readonly ClusterNotablePlace[] = ["Back", "End", "Front"];

const SLOT_TYPES: readonly ItemAffixSlot["affix_type"][] = ["prefix", "suffix"];

/** Validates an affix slot of a crafted item. */
function parseAffixSlot(value: unknown, command: string): ItemAffixSlot {
  const obj = expectRecord(value, command, "affix_slots");
  const affixType = SLOT_TYPES.find((candidate) => candidate === obj["affix_type"]);
  if (affixType === undefined) {
    throw invalidResponse(command, "expected 'affix_type' to be prefix or suffix");
  }
  return {
    affix_id: expectNullableString(obj, "affix_id", command),
    affix_type: affixType,
    range: expectNumber(obj, "range", command),
  };
}

/** Validates a cluster notable and its place. */
function parseNotablePosition(value: unknown, command: string): ClusterNotablePosition {
  const obj = expectRecord(value, command, "cluster_notable_positions");
  const place = NOTABLE_PLACES.find((candidate) => candidate === obj["place"]);
  if (place === undefined) {
    throw invalidResponse(command, "expected 'place' to be Front, Back, or End");
  }
  return { name: expectString(obj, "name", command), place };
}

/** Validates a named item variant option (`{ id, label }`). */
function parseVariantOption(value: unknown, command: string, field: string): VariantOption {
  const obj = expectRecord(value, command, field);
  return {
    id: expectNumber(obj, "id", command),
    label: expectString(obj, "label", command),
  };
}

/** Validates one alternate or base variant selector. */
function parseAltVariantControl(value: unknown, command: string, field: string): AltVariantControl {
  const obj = expectRecord(value, command, field);
  return {
    options: expectArray(obj, "options", command).map((entry, idx) =>
      parseVariantOption(entry, command, `${field}.options[${idx}]`),
    ),
    selected: expectNullableNumber(obj, "selected", command),
    slot: expectNumber(obj, "slot", command),
  };
}

function parseTaggedModLine(value: unknown, command: string, field: string): TaggedModLine {
  const obj = expectRecord(value, command, field);
  return {
    tag: expectString(obj, "tag", command),
    text: expectString(obj, "text", command),
  };
}

/** Validates the enchantments of a cluster jewel. */
function parseItemClusterState(value: unknown, command: string): ItemClusterState | null {
  if (value === null) {
    return null;
  }
  const obj = expectRecord(value, command, "cluster");
  return {
    max_passives: expectNumber(obj, "max_passives", command),
    min_passives: expectNumber(obj, "min_passives", command),
    passive_count: expectNumber(obj, "passive_count", command),
    skill_id: expectNullableString(obj, "skill_id", command),
    skills: expectArray(obj, "skills", command).map((entry) => {
      const skill = expectRecord(entry, command, "cluster.skills");
      return {
        id: expectString(skill, "id", command),
        name: expectString(skill, "name", command),
      };
    }),
  };
}

/** Validates the limits of the `PoE` 1 socket controls. */
function parseSocketLimits(value: unknown, command: string): SocketLimits | null {
  if (value === null) {
    return null;
  }
  const obj = expectRecord(value, command, "socket_limits");
  return {
    abyssal: expectNumber(obj, "abyssal", command),
    new_color: expectString(obj, "new_color", command),
    selectable: expectNumber(obj, "selectable", command),
  };
}

/** Validates `ItemCraftState` attached to `ItemView` and `BuildItemView`. */
function parseItemCraftState(value: unknown, command: string, field: string): ItemCraftState {
  const obj = expectRecord(value, command, field);
  return {
    affix_slots: expectArray(obj, "affix_slots", command).map((entry) =>
      parseAffixSlot(entry, command),
    ),
    anoint_slots: expectNumber(obj, "anoint_slots", command),
    anoints: parseStringArray(obj, "anoints", command),
    base_lines: parseStringArray(obj, "base_lines", command),
    base_name: expectString(obj, "base_name", command),
    can_add_implicit: expectBoolean(obj, "can_add_implicit", command),
    can_catalyst: expectBoolean(obj, "can_catalyst", command),
    can_corrupt: expectBoolean(obj, "can_corrupt", command),
    can_socket: expectBoolean(obj, "can_socket", command),
    catalyst: expectNullableString(obj, "catalyst", command),
    catalyst_quality: expectNullableNumber(obj, "catalyst_quality", command),
    cluster: parseItemClusterState(obj["cluster"], command),
    cluster_notable_positions: expectArray(obj, "cluster_notable_positions", command).map((entry) =>
      parseNotablePosition(entry, command),
    ),
    corrupted: expectBoolean(obj, "corrupted", command),
    enchant_slots: expectNumber(obj, "enchant_slots", command),
    foulborn: expectArray(obj, "foulborn", command).map((entry) => {
      const mod = expectRecord(entry, command, "foulborn");
      return {
        active: expectBoolean(mod, "active", command),
        mutated: expectString(mod, "mutated", command),
        original: expectString(mod, "original", command),
      };
    }),
    influence_options: parseStringArray(obj, "influence_options", command),
    influences: parseStringArray(obj, "influences", command),
    mods: expectArray(obj, "mods", command).map((entry, idx) =>
      parseTaggedModLine(entry, command, `${field}.mods[${idx}]`),
    ),
    name: expectString(obj, "name", command),
    quality: expectNullableNumber(obj, "quality", command),
    rarity: expectString(obj, "rarity", command),
    socket_limits: parseSocketLimits(obj["socket_limits"], command),
    sockets: expectString(obj, "sockets", command),
    synthesised: expectBoolean(obj, "synthesised", command),
  };
}

export { parseAltVariantControl, parseItemCraftState, parseVariantOption };
