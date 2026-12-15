// Tauri IPC payloads of the passive tree annotations of a build view.

import type {
  AnointedNode,
  ClassStartPath,
  JewelRadiusHighlight,
  PassiveTreeAnnotations,
  ThresholdAttribute,
  ThresholdSocket,
  TimelessNodeAnnotation,
} from "../../tree-annotations";
import {
  expectArray,
  expectBoolean,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseNumberArray,
  parseStringArray,
} from "../primitives";

function parseAnointedNode(value: unknown, command: string, field: string): AnointedNode {
  const obj = expectRecord(value, command, field);
  return {
    name: expectString(obj, "name", command),
    node_id: expectNumber(obj, "node_id", command),
    source: expectString(obj, "source", command),
  };
}

function parseTimelessNode(value: unknown, command: string, field: string): TimelessNodeAnnotation {
  const obj = expectRecord(value, command, field);
  return {
    display_name: expectString(obj, "display_name", command),
    jewel_name: expectString(obj, "jewel_name", command),
    node_id: expectNumber(obj, "node_id", command),
    original_name: expectString(obj, "original_name", command),
    replaced: expectBoolean(obj, "replaced", command),
    stats: parseStringArray(obj, "stats", command),
  };
}

const NO_RADIUS = 0;

/** A jewel ring. The canvas cannot draw a ring with a negative or inverted radius. */
function parseJewelRadius(value: unknown, command: string, field: string): JewelRadiusHighlight {
  const obj = expectRecord(value, command, field);
  const inner = expectNumber(obj, "inner_radius", command);
  const outer = expectNumber(obj, "outer_radius", command);
  if (inner < NO_RADIUS || outer <= NO_RADIUS || inner > outer) {
    throw invalidResponse(
      command,
      `expected '${field}' to have 0 <= 'inner_radius' <= 'outer_radius' and 'outer_radius' > 0`,
    );
  }
  return {
    affected_nodes: parseNumberArray(obj, "affected_nodes", command),
    increased: expectBoolean(obj, "increased", command),
    inner_radius: inner,
    item_name: expectString(obj, "item_name", command),
    outer_radius: outer,
    socket_id: expectNumber(obj, "socket_id", command),
  };
}

function parseClassStartPath(value: unknown, command: string, field: string): ClassStartPath {
  const obj = expectRecord(value, command, field);
  return {
    distance: expectNumber(obj, "distance", command),
    nodes: parseNumberArray(obj, "nodes", command),
    scales_jewel: expectBoolean(obj, "scales_jewel", command),
    socket_id: expectNumber(obj, "socket_id", command),
  };
}

function parseThresholdAttribute(value: unknown, command: string): ThresholdAttribute {
  if (value === "strength" || value === "dexterity" || value === "intelligence") {
    return value;
  }
  throw invalidResponse(command, "expected 'attributes' to hold threshold attributes");
}

function parseThresholdSocket(value: unknown, command: string, field: string): ThresholdSocket {
  const obj = expectRecord(value, command, field);
  return {
    attributes: expectArray(obj, "attributes", command).map((attribute) =>
      parseThresholdAttribute(attribute, command),
    ),
    socket_id: expectNumber(obj, "socket_id", command),
  };
}

/** The `tree_annotations` field of a build view. */
function parseTreeAnnotations(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): PassiveTreeAnnotations {
  const annotations = expectRecord(obj["tree_annotations"], command, "'tree_annotations'");
  return {
    anointed_nodes: expectArray(annotations, "anointed_nodes", command).map((entry, index) =>
      parseAnointedNode(entry, command, `tree_annotations.anointed_nodes[${index}]`),
    ),
    class_start_paths: expectArray(annotations, "class_start_paths", command).map((entry, index) =>
      parseClassStartPath(entry, command, `tree_annotations.class_start_paths[${index}]`),
    ),
    jewel_radii: expectArray(annotations, "jewel_radii", command).map((entry, index) =>
      parseJewelRadius(entry, command, `tree_annotations.jewel_radii[${index}]`),
    ),
    threshold_sockets: expectArray(annotations, "threshold_sockets", command).map((entry, index) =>
      parseThresholdSocket(entry, command, `tree_annotations.threshold_sockets[${index}]`),
    ),
    timeless_nodes: expectArray(annotations, "timeless_nodes", command).map((entry, index) =>
      parseTimelessNode(entry, command, `tree_annotations.timeless_nodes[${index}]`),
    ),
  };
}

export { parseTreeAnnotations };
