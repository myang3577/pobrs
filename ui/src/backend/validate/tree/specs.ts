// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type { SpecRefund, SpecSwitch, TreeSpecRow, TreeSpecTooltip } from "../../types/tree/specs";
import {
  expectArray,
  expectBoolean,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
} from "../primitives";
import { parseStatDelta } from "./index";

function parseRow(value: unknown, command: string): TreeSpecRow {
  const obj = expectRecord(value, command, "row");
  return {
    ascendancy_name: expectNullableString(obj, "ascendancy_name", command),
    class_name: expectString(obj, "class_name", command),
    id: expectNumber(obj, "id", command),
    points_used: expectNumber(obj, "points_used", command),
    title: expectString(obj, "title", command),
    version: expectString(obj, "version", command),
    version_is_latest: expectBoolean(obj, "version_is_latest", command),
  };
}

/** Validates the rows of `list_tree_spec_rows`. */
function parseTreeSpecRows(value: unknown, command: string): readonly TreeSpecRow[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array of rows");
  }
  return value.map((row: unknown) => parseRow(row, command));
}

function parseRefund(value: unknown, command: string): SpecRefund | null {
  if (value === null) {
    return null;
  }
  const obj = expectRecord(value, command, "refund");
  return {
    ascendancy_nodes: expectNumber(obj, "ascendancy_nodes", command),
    gold: expectNumber(obj, "gold", command),
    passive_nodes: expectNumber(obj, "passive_nodes", command),
  };
}

function parseSwitch(value: unknown, command: string): SpecSwitch | null {
  if (value === null) {
    return null;
  }
  const obj = expectRecord(value, command, "switch");
  return {
    deltas: expectArray(obj, "deltas", command).map((entry, index) =>
      parseStatDelta(entry, command, index),
    ),
    refund: parseRefund(obj["refund"], command),
  };
}

/** Validates the tooltip of `get_tree_spec_tooltip`. */
function parseTreeSpecTooltip(value: unknown, command: string): TreeSpecTooltip {
  const obj = expectRecord(value, command, "response");
  return {
    jewel_sockets: expectNumber(obj, "jewel_sockets", command),
    row: parseRow(obj["row"], command),
    switch: parseSwitch(obj["switch"], command),
  };
}

export { parseTreeSpecRows, parseTreeSpecTooltip };
