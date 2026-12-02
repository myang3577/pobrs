// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type {
  MasteryEffectView,
  NodeDiffPreview,
  StatDelta,
  TreeGraphView,
  TreeNodeKind,
  TreeNodeView,
} from "./types";
import {
  expectArray,
  expectBoolean,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "./validator-primitives";

const EDGE_TUPLE_LEN = 2;
const EDGE_FROM_INDEX = 0;
const EDGE_TO_INDEX = 1;

function parseTreeNodeKind(value: unknown, command: string, index: number): TreeNodeKind {
  if (
    value === "normal" ||
    value === "notable" ||
    value === "keystone" ||
    value === "mastery" ||
    value === "socket" ||
    value === "start"
  ) {
    return value;
  }
  throw invalidResponse(command, `expected 'nodes[${index}].kind' to be a valid node kind`);
}

function parseMasteryEffectView(value: unknown, command: string, field: string): MasteryEffectView {
  const obj = expectRecord(value, command, field);
  return {
    id: expectNumber(obj, "id", command),
    stats: parseStringArray(obj, "stats", command),
  };
}

function parseTreeNodeView(value: unknown, command: string, index: number): TreeNodeView {
  const obj = expectRecord(value, command, `nodes[${index}]`);
  return {
    ascendancy: expectBoolean(obj, "ascendancy", command),
    id: expectNumber(obj, "id", command),
    kind: parseTreeNodeKind(obj["kind"], command, index),
    mastery_effects: expectArray(obj, "mastery_effects", command).map((effect, effectIdx) =>
      parseMasteryEffectView(effect, command, `nodes[${index}].mastery_effects[${effectIdx}]`),
    ),
    name: expectString(obj, "name", command),
    stats: parseStringArray(obj, "stats", command),
    x: expectNumber(obj, "x", command),
    y: expectNumber(obj, "y", command),
  };
}

function parseEdge(value: unknown, command: string, index: number): readonly [number, number] {
  if (!Array.isArray(value) || value.length !== EDGE_TUPLE_LEN) {
    throw invalidResponse(command, `expected 'edges[${index}]' to be a 2-element tuple`);
  }
  const from: unknown = value[EDGE_FROM_INDEX];
  const to: unknown = value[EDGE_TO_INDEX];
  if (
    typeof from !== "number" ||
    !Number.isFinite(from) ||
    typeof to !== "number" ||
    !Number.isFinite(to)
  ) {
    throw invalidResponse(command, `expected 'edges[${index}]' elements to be finite numbers`);
  }
  return [from, to];
}

function parseOptionalTreeGraphView(value: unknown, command: string): TreeGraphView | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "response");
  return {
    edges: expectArray(obj, "edges", command).map((edge, idx) => parseEdge(edge, command, idx)),
    nodes: expectArray(obj, "nodes", command).map((node, idx) =>
      parseTreeNodeView(node, command, idx),
    ),
    version: expectString(obj, "version", command),
  };
}

function parseStatDelta(value: unknown, command: string, index: number): StatDelta {
  const obj = expectRecord(value, command, `deltas[${index}]`);
  return {
    after: expectNumber(obj, "after", command),
    before: expectNumber(obj, "before", command),
    delta: expectNumber(obj, "delta", command),
    stat: expectString(obj, "stat", command),
  };
}

function parseNodeDiffPreview(value: unknown, command: string): NodeDiffPreview {
  const obj = expectRecord(value, command, "response");
  return {
    allocated: expectBoolean(obj, "allocated", command),
    deltas: expectArray(obj, "deltas", command).map((entry, idx) =>
      parseStatDelta(entry, command, idx),
    ),
    node_id: expectNumber(obj, "node_id", command),
  };
}

export { parseNodeDiffPreview, parseOptionalTreeGraphView };
