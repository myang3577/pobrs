// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  AltVariantControl,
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
  parseStringArray,
} from "../primitives";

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
    anoint_slots: expectNumber(obj, "anoint_slots", command),
    anoints: parseStringArray(obj, "anoints", command),
    base_lines: parseStringArray(obj, "base_lines", command),
    base_name: expectString(obj, "base_name", command),
    can_catalyst: expectBoolean(obj, "can_catalyst", command),
    can_influence: expectBoolean(obj, "can_influence", command),
    can_socket: expectBoolean(obj, "can_socket", command),
    catalyst: expectNullableString(obj, "catalyst", command),
    catalyst_quality: expectNullableNumber(obj, "catalyst_quality", command),
    cluster: parseItemClusterState(obj["cluster"], command),
    corrupted: expectBoolean(obj, "corrupted", command),
    foulborn: expectArray(obj, "foulborn", command).map((entry) => {
      const mod = expectRecord(entry, command, "foulborn");
      return {
        active: expectBoolean(mod, "active", command),
        mutated: expectString(mod, "mutated", command),
        original: expectString(mod, "original", command),
      };
    }),
    influences: parseStringArray(obj, "influences", command),
    mirrored: expectBoolean(obj, "mirrored", command),
    mods: expectArray(obj, "mods", command).map((entry, idx) =>
      parseTaggedModLine(entry, command, `${field}.mods[${idx}]`),
    ),
    name: expectString(obj, "name", command),
    quality: expectNullableNumber(obj, "quality", command),
    rarity: expectString(obj, "rarity", command),
    socket_limits: parseSocketLimits(obj["socket_limits"], command),
    sockets: expectString(obj, "sockets", command),
    synthesised: expectBoolean(obj, "synthesised", command),
    twice_corrupted: expectBoolean(obj, "twice_corrupted", command),
  };
}

export { parseAltVariantControl, parseItemCraftState, parseVariantOption };
